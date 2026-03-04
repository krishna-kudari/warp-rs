mod app;
mod claude;
mod ollama;
mod shell;
mod types;
mod ui;

use std::io;
use std::time::Duration;

use color_eyre::Result;
use crossterm::{
    event::{self, Event, KeyEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{backend::CrosstermBackend, Terminal};
use tokio::sync::mpsc;

use app::App;
use types::AppEvent;

#[tokio::main]
async fn main() -> Result<()> {
    color_eyre::install()?;

    // ── Terminal setup ────────────────────────────────────────────────────────
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;
    terminal.clear()?;

    // ── App + channel ─────────────────────────────────────────────────────────
    let (tx, mut rx) = mpsc::unbounded_channel::<AppEvent>();
    let mut app = App::new(tx);

    // Estimate viewport height for scroll calculations (updated each frame)
    let mut viewport_height: u16 = 20;

    // ── Main loop ─────────────────────────────────────────────────────────────
    loop {
        // Drain all pending background events
        while let Ok(event) = rx.try_recv() {
            app.handle_app_event(event, viewport_height);
        }

        // Draw frame
        terminal.draw(|f| {
            let area = f.area();
            // blocks area height = total - title(3) - input(3-5) - status(3)
            viewport_height = area.height.saturating_sub(12);
            ui::render(f, &app);
        })?;

        // Tick for animations
        app.tick();

        // Poll for input events with 50ms timeout (gives ~20fps + animation)
        if event::poll(Duration::from_millis(50))? {
            match event::read()? {
                Event::Key(key) if key.kind == KeyEventKind::Press => {
                    app.handle_key(key);
                }
                Event::Resize(_, _) => {
                    terminal.autoresize()?;
                }
                _ => {}
            }
        }

        if app.should_quit {
            break;
        }
    }

    // ── Cleanup ───────────────────────────────────────────────────────────────
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    Ok(())
}
