use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tokio::sync::mpsc::UnboundedSender;

use crate::{
    claude, ollama, shell,
    types::{AppEvent, AppMode, BlockStatus, CommandBlock, InputState},
};

/// AI backend: Claude (cloud) or Ollama (local).
#[derive(Clone)]
pub enum AiBackend {
    Claude { api_key: String },
    Ollama { base_url: String, model: String },
}

impl Default for AiBackend {
    fn default() -> Self {
        let base_url = std::env::var("OLLAMA_BASE_URL")
            .unwrap_or_else(|_| "http://localhost:11434".to_string());
        let model = std::env::var("OLLAMA_MODEL").unwrap_or_else(|_| "llama3.2".to_string());
        AiBackend::Ollama { base_url, model }
    }
}

impl AiBackend {
    fn from_env() -> Option<AiBackend> {
        match std::env::var("WARP_AI_BACKEND").as_deref() {
            Ok("claude") => std::env::var("ANTHROPIC_API_KEY").ok().map(|api_key| AiBackend::Claude { api_key }),
            Ok("ollama") | Ok("") | Err(_) => Some(AiBackend::default()),
            _ => None,
        }
    }
}

pub struct App {
    /// Completed and in-progress command blocks
    pub blocks: Vec<CommandBlock>,
    /// Current text input state
    pub input: InputState,
    /// Current application mode
    pub mode: AppMode,
    /// Vertical scroll offset in visual lines (blocks area)
    pub scroll_offset: u16,
    /// Monotonically increasing ID for new blocks
    pub next_id: usize,
    /// Frame counter — drives spinner animations
    pub tick: u64,
    /// Set to true to exit the main loop
    pub should_quit: bool,
    /// AI backend (Ollama by default; set WARP_AI_BACKEND=claude + ANTHROPIC_API_KEY for Claude)
    pub ai_backend: Option<AiBackend>,
    /// The original AI query (stored while in AiThinking/AiSuggested)
    pub ai_query: Option<String>,
    /// Last error message to display in the status bar
    pub last_error: Option<String>,
    /// Channel back to the main loop
    tx: UnboundedSender<AppEvent>,
}

impl App {
    pub fn new(tx: UnboundedSender<AppEvent>) -> Self {
        let ai_backend = AiBackend::from_env();
        Self {
            blocks: Vec::new(),
            input: InputState::default(),
            mode: AppMode::Normal,
            scroll_offset: 0,
            next_id: 0,
            tick: 0,
            should_quit: false,
            ai_backend,
            ai_query: None,
            last_error: None,
            tx,
        }
    }

    // ── Tick (called every ~50ms) ─────────────────────────────────────────────

    pub fn tick(&mut self) {
        self.tick = self.tick.wrapping_add(1);
    }

    // ── Scrolling ─────────────────────────────────────────────────────────────

    pub fn total_visual_lines(&self) -> usize {
        self.blocks.iter().map(|b| b.visual_height()).sum()
    }

    pub fn scroll_up(&mut self, amount: u16) {
        self.scroll_offset = self.scroll_offset.saturating_sub(amount);
    }

    pub fn scroll_down(&mut self, amount: u16, viewport_height: u16) {
        let total = self.total_visual_lines() as u16;
        let max = total.saturating_sub(viewport_height);
        self.scroll_offset = (self.scroll_offset + amount).min(max);
    }

    pub fn scroll_to_bottom(&mut self, viewport_height: u16) {
        let total = self.total_visual_lines() as u16;
        self.scroll_offset = total.saturating_sub(viewport_height);
    }

    // ── Command execution ─────────────────────────────────────────────────────

    fn submit_command(&mut self, command: String) {
        if command.trim().is_empty() {
            return;
        }

        // Handle built-in "clear"
        if command.trim() == "clear" {
            self.blocks.clear();
            self.scroll_offset = 0;
            self.input.clear();
            return;
        }

        let id = self.next_id;
        self.next_id += 1;

        self.blocks.push(CommandBlock {
            id,
            command: command.clone(),
            output_lines: Vec::new(),
            status: BlockStatus::Running,
        });

        self.input.clear();
        self.mode = AppMode::Normal;
        self.last_error = None;

        let tx = self.tx.clone();
        tokio::spawn(async move {
            let (output, exit_code, duration_ms) = shell::run_command(command).await;
            let _ = tx.send(AppEvent::CommandDone {
                id,
                output,
                exit_code,
                duration_ms,
            });
        });
    }

    // ── AI query ──────────────────────────────────────────────────────────────

    fn submit_ai_query(&mut self, query: String) {
        let backend = match &self.ai_backend {
            Some(b) => b.clone(),
            None => {
                self.last_error = Some(
                    "No AI backend: set WARP_AI_BACKEND=ollama (default) or WARP_AI_BACKEND=claude and ANTHROPIC_API_KEY".to_string(),
                );
                self.mode = AppMode::Normal;
                return;
            }
        };

        self.ai_query = Some(query.clone());
        self.mode = AppMode::AiThinking;
        self.input.clear();
        self.last_error = None;

        let tx = self.tx.clone();
        tokio::spawn(async move {
            let result = match &backend {
                AiBackend::Claude { api_key } => claude::suggest_command(&query, api_key).await,
                AiBackend::Ollama { base_url, model } => ollama::suggest_command(&query, base_url, model).await,
            };
            match result {
                Ok(cmd) => { let _ = tx.send(AppEvent::AiSuggestion(cmd)); }
                Err(e)  => { let _ = tx.send(AppEvent::AiError(e)); }
            }
        });
    }

    // ── Event handling ────────────────────────────────────────────────────────

    /// Handle an event from a background task (command done, AI response, etc.)
    pub fn handle_app_event(&mut self, event: AppEvent, viewport_height: u16) {
        match event {
            AppEvent::CommandDone { id, output, exit_code, duration_ms } => {
                if let Some(block) = self.blocks.iter_mut().find(|b| b.id == id) {
                    block.output_lines = output;
                    block.status = if exit_code == 0 {
                        BlockStatus::Success { exit_code, duration_ms }
                    } else {
                        BlockStatus::Failed { exit_code, duration_ms }
                    };
                }
                self.scroll_to_bottom(viewport_height);
            }
            AppEvent::AiSuggestion(cmd) => {
                self.input.buffer = cmd;
                self.input.cursor = self.input.buffer.len();
                self.mode = AppMode::AiSuggested;
            }
            AppEvent::AiError(e) => {
                self.last_error = Some(format!("AI error: {e}"));
                self.mode = AppMode::Normal;
                self.input.clear();
                self.ai_query = None;
            }
        }
    }

    /// Handle a keypress from the user
    pub fn handle_key(&mut self, key: KeyEvent) {
        // Global: Ctrl+C always cancels
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            match self.mode {
                AppMode::AiThinking | AppMode::AiQuery | AppMode::AiSuggested => {
                    self.mode = AppMode::Normal;
                    self.input.clear();
                    self.ai_query = None;
                }
                AppMode::Normal => {
                    self.input.clear();
                }
            }
            return;
        }

        // Global: Ctrl+Q or Ctrl+D to quit
        if (key.code == KeyCode::Char('q') || key.code == KeyCode::Char('d'))
            && key.modifiers.contains(KeyModifiers::CONTROL)
        {
            self.should_quit = true;
            return;
        }

        match self.mode {
            AppMode::AiThinking => {
                // ignore all input while waiting for AI
            }

            AppMode::Normal => self.handle_key_normal(key),
            AppMode::AiQuery => self.handle_key_ai_query(key),
            AppMode::AiSuggested => self.handle_key_ai_suggested(key),
        }
    }

    fn handle_key_normal(&mut self, key: KeyEvent) {
        match key.code {
            // Scroll
            KeyCode::PageUp   => self.scroll_up(10),
            KeyCode::PageDown => self.scroll_down(10, 40),
            KeyCode::Up if key.modifiers.contains(KeyModifiers::ALT)   => self.scroll_up(3),
            KeyCode::Down if key.modifiers.contains(KeyModifiers::ALT) => self.scroll_down(3, 40),

            // Switch to AI query mode
            KeyCode::Char('k') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.mode = AppMode::AiQuery;
                self.input.clear();
                self.last_error = None;
            }

            // Submit command
            KeyCode::Enter => {
                let cmd = self.input.buffer.clone();
                self.submit_command(cmd);
            }

            // Text editing
            KeyCode::Backspace => self.input.backspace(),
            KeyCode::Delete    => {} // TODO: forward-delete
            KeyCode::Left      => self.input.move_left(),
            KeyCode::Right     => self.input.move_right(),
            KeyCode::Home      => self.input.move_home(),
            KeyCode::End       => self.input.move_end(),
            KeyCode::Char('a') if key.modifiers.contains(KeyModifiers::CONTROL) => self.input.move_home(),
            KeyCode::Char('e') if key.modifiers.contains(KeyModifiers::CONTROL) => self.input.move_end(),
            KeyCode::Char('w') if key.modifiers.contains(KeyModifiers::CONTROL) => self.input.delete_word(),
            KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => self.input.clear(),
            KeyCode::Char('l') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.blocks.clear();
                self.scroll_offset = 0;
            }

            KeyCode::Char(c) => self.input.insert(c),

            KeyCode::Esc => self.input.clear(),

            _ => {}
        }
    }

    fn handle_key_ai_query(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => {
                self.mode = AppMode::Normal;
                self.input.clear();
            }
            KeyCode::Enter => {
                let query = self.input.buffer.clone();
                if !query.trim().is_empty() {
                    self.submit_ai_query(query);
                } else {
                    self.mode = AppMode::Normal;
                    self.input.clear();
                }
            }
            KeyCode::Backspace => self.input.backspace(),
            KeyCode::Left      => self.input.move_left(),
            KeyCode::Right     => self.input.move_right(),
            KeyCode::Home      => self.input.move_home(),
            KeyCode::End       => self.input.move_end(),
            KeyCode::Char('w') if key.modifiers.contains(KeyModifiers::CONTROL) => self.input.delete_word(),
            KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => self.input.clear(),
            KeyCode::Char(c)   => self.input.insert(c),
            _ => {}
        }
    }

    fn handle_key_ai_suggested(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => {
                self.mode = AppMode::Normal;
                self.input.clear();
                self.ai_query = None;
            }
            // Accept and run
            KeyCode::Enter => {
                let cmd = self.input.buffer.clone();
                self.ai_query = None;
                self.submit_command(cmd);
            }
            // Allow editing of the suggestion
            KeyCode::Backspace => self.input.backspace(),
            KeyCode::Left      => self.input.move_left(),
            KeyCode::Right     => self.input.move_right(),
            KeyCode::Home      => self.input.move_home(),
            KeyCode::End       => self.input.move_end(),
            KeyCode::Char('w') if key.modifiers.contains(KeyModifiers::CONTROL) => self.input.delete_word(),
            KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => self.input.clear(),
            KeyCode::Char(c)   => {
                // Once user starts typing, drop the "suggested" framing
                self.mode = AppMode::Normal;
                self.input.insert(c);
            }
            _ => {}
        }
    }
}
