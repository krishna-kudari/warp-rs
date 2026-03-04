# warp-rs

A Warp-inspired terminal built with Rust + Ratatui. Runs inside your existing terminal.

```
╭────────────────────────────────────────────────────────────╮
│  warp-rs  v0.1.0          A Warp-inspired terminal with AI │
╰────────────────────────────────────────────────────────────╯
╭───────────────────────────────────────────────────────────╮
│                                                           │
│ ╭─ $ ls -la ─────────────────────────────────── ✓ 12ms ─╮│
│ │ total 48                                               ││
│ │ drwxr-xr-x  8 user  staff   256 Mar  4 10:23 .        ││
│ ╰────────────────────────────────────────────────────────╯│
│                                                           │
│ ╭─ $ git status ──────────────────────────────── ✓ 45ms ─╮│
│ │ On branch main                                         ││
│ │ nothing to commit, working tree clean                  ││
│ ╰────────────────────────────────────────────────────────╯│
│                                                           │
╰───────────────────────────────────────────────────────────╯
╭─ shell ────────────────────────────────────────────────────╮
│ ❯ █                                                        │
╰────────────────────────────────────────────────────────────╯
╭────────────────────────────────────────────────────────────╮
│  ↵ run   Ctrl+K ask AI   PgUp/Dn scroll   Ctrl+D quit     │
╰────────────────────────────────────────────────────────────╯
```

## Features

- **Command blocks** — each command and its output rendered as a visual bordered block
- **AI command suggestions** — press `Ctrl+K`, describe what you want, Claude suggests the command
- **Live cursor** — full cursor movement within the input line
- **Scroll** — `PgUp`/`PgDn` through command history
- **Theme** — tuikit dark theme (swap via `src/ui.rs` color tokens)

## Setup

```bash
# 1. Clone / copy the project
cd warp-rs

# 2. Set your Anthropic API key (for AI suggestions)
export ANTHROPIC_API_KEY=sk-ant-...

# 3. Build and run
cargo run --release
```

Requires Rust 1.75+ and an `ANTHROPIC_API_KEY` for AI features (shell commands work without it).

## Key bindings

| Key | Action |
|---|---|
| `Enter` | Run command |
| `Ctrl+K` | Enter AI query mode |
| `Esc` | Clear input / cancel AI |
| `PgUp` / `PgDn` | Scroll command history |
| `Ctrl+L` | Clear all blocks |
| `Ctrl+W` | Delete word backward |
| `Ctrl+U` | Clear input line |
| `Ctrl+A` / `Ctrl+E` | Jump to start / end of line |
| `←` `→` | Move cursor |
| `Ctrl+D` | Quit |

## AI workflow

1. Press `Ctrl+K` — input border turns purple, prompt changes to `✦`
2. Type what you want: *"find all .rs files modified in the last day"*
3. Press `Enter` — spinner shows while Claude thinks
4. Claude returns: `find . -name "*.rs" -mtime -1`
5. Press `Enter` again to run it, or edit it first, or `Esc` to cancel

## Architecture

```
src/
├── main.rs      Entry point, tokio runtime, event loop
├── app.rs       App state, key handling, command dispatch  
├── shell.rs     Async command execution (sh -c)
├── claude.rs    Claude API client (suggest_command)
├── ui.rs        Ratatui rendering (blocks, input, status bar)
└── types.rs     Shared types (CommandBlock, AppMode, AppEvent)
```

**Event flow:**
```
User presses Enter
  → app.submit_command()
    → tokio::spawn(shell::run_command())
      → AppEvent::CommandDone sent via mpsc channel
        → app.handle_app_event() updates block status
          → ui redraws

User presses Ctrl+K, types query, Enter
  → app.submit_ai_query()
    → tokio::spawn(claude::suggest_command())
      → AppEvent::AiSuggestion sent via channel
        → suggestion lands in input buffer
          → user presses Enter → runs like a normal command
```

## Limitations vs real Warp

- No PTY — interactive commands (vim, ssh, python REPL) won't work
- No persistent shell state — each command runs in a fresh `sh -c` subshell
- No command history persistence (yet)
- No syntax highlighting in input (yet)

These are all solvable with `portable-pty` (PTY emulation) and a persistent shell process — good next steps.

## License

MIT
