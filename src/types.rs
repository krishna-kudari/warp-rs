/// Status of a command block
#[derive(Debug, Clone, PartialEq)]
pub enum BlockStatus {
    Running,
    Success { exit_code: i32, duration_ms: u64 },
    Failed  { exit_code: i32, duration_ms: u64 },
}

/// A single command + its captured output, rendered as a visual block
#[derive(Debug, Clone)]
pub struct CommandBlock {
    pub id: usize,
    pub command: String,
    pub output_lines: Vec<String>,
    pub status: BlockStatus,
}

impl CommandBlock {
    /// Number of visual lines this block occupies when rendered
    pub fn visual_height(&self) -> usize {
        // header (1) + output lines (N) + footer (1) + spacer (1)
        self.output_lines.len() + 3
    }
}

/// Input field state with cursor tracking
#[derive(Debug, Default, Clone)]
pub struct InputState {
    pub buffer: String,
    pub cursor: usize, // byte offset into buffer
}

impl InputState {
    pub fn insert(&mut self, ch: char) {
        self.buffer.insert(self.cursor, ch);
        self.cursor += ch.len_utf8();
    }

    pub fn backspace(&mut self) {
        if self.cursor > 0 {
            let prev = self.buffer[..self.cursor]
                .char_indices()
                .next_back()
                .map(|(i, _)| i)
                .unwrap_or(0);
            self.buffer.remove(prev);
            self.cursor = prev;
        }
    }

    pub fn delete_word(&mut self) {
        // delete back to previous word boundary (like Ctrl+W)
        while self.cursor > 0 {
            let prev = self.buffer[..self.cursor]
                .char_indices()
                .next_back()
                .map(|(i, c)| (i, c));
            match prev {
                Some((i, c)) if c == ' ' && i < self.cursor - 1 => break,
                Some((i, _)) => {
                    self.buffer.remove(i);
                    self.cursor = i;
                }
                None => break,
            }
        }
    }

    pub fn move_left(&mut self) {
        if self.cursor > 0 {
            self.cursor = self.buffer[..self.cursor]
                .char_indices()
                .next_back()
                .map(|(i, _)| i)
                .unwrap_or(0);
        }
    }

    pub fn move_right(&mut self) {
        if self.cursor < self.buffer.len() {
            self.cursor = self.buffer[self.cursor..]
                .char_indices()
                .nth(1)
                .map(|(i, _)| self.cursor + i)
                .unwrap_or(self.buffer.len());
        }
    }

    pub fn move_home(&mut self) { self.cursor = 0; }
    pub fn move_end(&mut self)  { self.cursor = self.buffer.len(); }

    pub fn clear(&mut self) {
        self.buffer.clear();
        self.cursor = 0;
    }
}

/// Application mode / state machine
#[derive(Debug, Clone, PartialEq)]
pub enum AppMode {
    /// Normal shell input
    Normal,
    /// User is typing a natural-language AI query (Ctrl+K)
    AiQuery,
    /// Waiting for AI to respond (spinner shown)
    AiThinking,
    /// AI returned a suggestion — it's in input.buffer, user can edit/accept
    AiSuggested,
}

/// Events sent from background tasks back to the main loop
#[derive(Debug)]
pub enum AppEvent {
    CommandDone {
        id: usize,
        output: Vec<String>,
        exit_code: i32,
        duration_ms: u64,
    },
    AiSuggestion(String),
    AiError(String),
}
