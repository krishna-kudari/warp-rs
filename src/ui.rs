use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph},
};

use crate::{
    app::App,
    types::{AppMode, BlockStatus, CommandBlock},
};

// ── Design tokens (tuikit dark theme) ────────────────────────────────────────

const BG:          Color = Color::Rgb(0x0d, 0x11, 0x17);
const FG:          Color = Color::Rgb(0xe6, 0xed, 0xf3);
const FG_MUTED:    Color = Color::Rgb(0x8b, 0x94, 0x9e);
const FG_SUBTLE:   Color = Color::Rgb(0x48, 0x4f, 0x58);
const BORDER:      Color = Color::Rgb(0x30, 0x36, 0x3d);
const PRIMARY:     Color = Color::Rgb(0x58, 0xa6, 0xff);
const SUCCESS:     Color = Color::Rgb(0x3f, 0xb9, 0x50);
const DESTRUCTIVE: Color = Color::Rgb(0xf8, 0x51, 0x49);
const WARNING:     Color = Color::Rgb(0xd2, 0x99, 0x22);
const AI_COLOR:    Color = Color::Rgb(0xd2, 0xa8, 0xff); // purple for AI

const SPINNER_FRAMES: &[&str] = &["⠋","⠙","⠹","⠸","⠼","⠴","⠦","⠧","⠇","⠏"];

// ── Top-level render ──────────────────────────────────────────────────────────

pub fn render(f: &mut Frame, app: &App) {
    let area = f.area();

    // Background fill
    f.render_widget(
        Block::default().style(Style::default().bg(BG)),
        area,
    );

    // Layout: title bar (3) | blocks area (flex) | input area (3 or 5) | status (3)
    let input_height = match app.mode {
        AppMode::AiSuggested => 5, // extra line for the hint
        _ => 3,
    };

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),           // title bar
            Constraint::Min(0),              // blocks area
            Constraint::Length(input_height),// input
            Constraint::Length(3),           // status bar
        ])
        .split(area);

    render_title_bar(f, chunks[0]);
    render_blocks(f, chunks[1], app);
    render_input(f, chunks[2], app);
    render_status_bar(f, chunks[3], app);
}

// ── Title bar ─────────────────────────────────────────────────────────────────

fn render_title_bar(f: &mut Frame, area: Rect) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(PRIMARY))
        .style(Style::default().bg(BG));

    let title = Paragraph::new(Line::from(vec![
        Span::styled("  warp-rs  ", Style::default().fg(PRIMARY).add_modifier(Modifier::BOLD)),
        Span::styled("v0.1.0  ", Style::default().fg(FG_MUTED)),
        Span::styled("A Warp-inspired terminal with AI", Style::default().fg(FG_SUBTLE)),
    ]))
    .block(block);

    f.render_widget(title, area);
}

// ── Command blocks area ───────────────────────────────────────────────────────

fn render_blocks(f: &mut Frame, area: Rect, app: &App) {
    let outer = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(BORDER))
        .style(Style::default().bg(BG));

    let inner_area = outer.inner(area);
    f.render_widget(outer, area);

    if app.blocks.is_empty() {
        let empty = Paragraph::new(Line::from(vec![
            Span::styled("  Type a command below. Press ", Style::default().fg(FG_SUBTLE)),
            Span::styled("Ctrl+K", Style::default().fg(PRIMARY).add_modifier(Modifier::BOLD)),
            Span::styled(" to ask AI for help.", Style::default().fg(FG_SUBTLE)),
        ]))
        .style(Style::default().bg(BG));
        f.render_widget(empty, inner_area);
        return;
    }

    let width = inner_area.width;
    let mut all_lines: Vec<Line<'static>> = Vec::new();

    for block in &app.blocks {
        let lines = build_block_lines(block, width, app.tick);
        all_lines.extend(lines);
    }

    let para = Paragraph::new(all_lines)
        .scroll((app.scroll_offset, 0))
        .style(Style::default().bg(BG).fg(FG));

    f.render_widget(para, inner_area);
}

fn build_block_lines(block: &CommandBlock, width: u16, tick: u64) -> Vec<Line<'static>> {
    let w = width as usize;
    let mut lines: Vec<Line<'static>> = Vec::new();

    // ── Header line ───────────────────────────────────────────────────────────
    let (status_str, status_color) = match &block.status {
        BlockStatus::Running => {
            let frame = SPINNER_FRAMES[(tick as usize / 2) % SPINNER_FRAMES.len()];
            (format!("{frame} running"), PRIMARY)
        }
        BlockStatus::Success { duration_ms, .. } => {
            let t = if *duration_ms < 1000 {
                format!("{duration_ms}ms")
            } else {
                format!("{:.1}s", *duration_ms as f64 / 1000.0)
            };
            (format!("✓ {t}"), SUCCESS)
        }
        BlockStatus::Failed { exit_code, duration_ms } => {
            let t = if *duration_ms < 1000 {
                format!("{duration_ms}ms")
            } else {
                format!("{:.1}s", *duration_ms as f64 / 1000.0)
            };
            (format!("✗ exit {exit_code} · {t}"), DESTRUCTIVE)
        }
    };

    // Truncate command if too long
    let cmd_max = w.saturating_sub(16 + status_str.len());
    let cmd_display = if block.command.len() > cmd_max && cmd_max > 4 {
        format!("{}…", &block.command[..cmd_max - 1])
    } else {
        block.command.clone()
    };

    let left_part  = format!("╭─ $ {cmd_display} ");
    let right_part = format!(" {status_str} ─╮");
    let fill_len   = w.saturating_sub(left_part.len() + right_part.len());

    lines.push(Line::from(vec![
        Span::styled(left_part,              Style::default().fg(BORDER)),
        Span::styled(cmd_display.clone(),    Style::default().fg(FG).add_modifier(Modifier::BOLD)),
        Span::styled(" ",                    Style::default().fg(BORDER)),
        Span::styled("─".repeat(fill_len),   Style::default().fg(BORDER)),
        Span::styled(format!(" {status_str} ─╮"), Style::default().fg(status_color)),
    ]));

    // ── Output lines ──────────────────────────────────────────────────────────
    if block.output_lines.is_empty() && block.status == BlockStatus::Running {
        lines.push(Line::from(vec![
            Span::styled("│ ", Style::default().fg(BORDER)),
            Span::styled("…",  Style::default().fg(FG_SUBTLE)),
        ]));
    } else {
        for output_line in &block.output_lines {
            // Strip ANSI codes (basic) — trim to available width
            let content_width = w.saturating_sub(2);
            let display_line = if output_line.len() > content_width && content_width > 1 {
                format!("{}…", &output_line[..content_width - 1])
            } else {
                output_line.clone()
            };

            lines.push(Line::from(vec![
                Span::styled("│ ", Style::default().fg(BORDER)),
                Span::styled(display_line, Style::default().fg(FG)),
            ]));
        }
    }

    // ── Footer line ───────────────────────────────────────────────────────────
    lines.push(Line::from(vec![
        Span::styled(
            format!("╰{}", "─".repeat(w.saturating_sub(1))),
            Style::default().fg(BORDER),
        ),
    ]));

    // ── Spacer ────────────────────────────────────────────────────────────────
    lines.push(Line::from(""));

    lines
}

// ── Input area ────────────────────────────────────────────────────────────────

fn render_input(f: &mut Frame, area: Rect, app: &App) {
    let (border_color, block_title, prompt_icon, prompt_color) = match &app.mode {
        AppMode::Normal       => (PRIMARY,  " shell ",  "❯ ", FG),
        AppMode::AiQuery      => (AI_COLOR, " ask AI ", "✦ ", AI_COLOR),
        AppMode::AiThinking   => (AI_COLOR, " asking AI… ", "✦ ", AI_COLOR),
        AppMode::AiSuggested  => (AI_COLOR, " AI suggestion — ↵ run · Esc cancel ", "✦ ", AI_COLOR),
    };

    let outer = Block::default()
        .title(Span::styled(
            block_title,
            Style::default().fg(border_color).add_modifier(Modifier::BOLD),
        ))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(border_color))
        .style(Style::default().bg(BG));

    let inner_area = outer.inner(area);
    f.render_widget(outer, area);

    match &app.mode {
        AppMode::AiThinking => {
            let frame = SPINNER_FRAMES[(app.tick as usize / 2) % SPINNER_FRAMES.len()];
            let query = app.ai_query.as_deref().unwrap_or("");
            let para = Paragraph::new(Line::from(vec![
                Span::styled(format!("{frame} "), Style::default().fg(AI_COLOR)),
                Span::styled(
                    format!("thinking about {query}"),
                    Style::default().fg(FG_MUTED),
                ),
            ]))
            .style(Style::default().bg(BG));
            f.render_widget(para, inner_area);
        }

        _ => {
            // Build cursor-split input display
            let buf = &app.input.buffer;
            let cur = app.input.cursor.min(buf.len());

            let before   = &buf[..cur];
            let at_cursor = if cur < buf.len() {
                buf[cur..].chars().next().map(|c| c.to_string())
            } else {
                None
            };
            let after = if cur < buf.len() {
                let next = buf[cur..].char_indices().nth(1)
                    .map(|(i, _)| cur + i)
                    .unwrap_or(buf.len());
                buf[next..].to_string()
            } else {
                String::new()
            };

            let mut spans = vec![
                Span::styled(prompt_icon, Style::default().fg(prompt_color).add_modifier(Modifier::BOLD)),
                Span::styled(before.to_string(), Style::default().fg(FG)),
            ];

            match at_cursor {
                Some(ch) => spans.push(Span::styled(
                    ch,
                    Style::default().fg(BG).bg(FG).add_modifier(Modifier::BOLD),
                )),
                None => spans.push(Span::styled(
                    " ",
                    Style::default().fg(BG).bg(FG),
                )),
            }

            spans.push(Span::styled(after, Style::default().fg(FG)));

            let input_line = Paragraph::new(Line::from(spans))
                .style(Style::default().bg(BG));
            f.render_widget(input_line, inner_area);

            // Position the real terminal cursor
            let cursor_x = inner_area.x + (prompt_icon.len() + before.chars().count()) as u16;
            let cursor_y = inner_area.y;
            if cursor_x < area.x + area.width && cursor_y < area.y + area.height {
                f.set_cursor_position((cursor_x, cursor_y));
            }
        }
    }
}

// ── Status bar ────────────────────────────────────────────────────────────────

fn render_status_bar(f: &mut Frame, area: Rect, app: &App) {
    let outer = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(BORDER))
        .style(Style::default().bg(BG));

    let inner_area = outer.inner(area);
    f.render_widget(outer, area);

    // If there's an error, show it
    if let Some(ref err) = app.last_error {
        f.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled("⚠ ", Style::default().fg(WARNING)),
                Span::styled(err.clone(), Style::default().fg(WARNING)),
            ]))
            .style(Style::default().bg(BG)),
            inner_area,
        );
        return;
    }

    // Key hints change based on mode
    let hints: &[(&str, &str)] = match app.mode {
        AppMode::Normal => &[
            ("↵",       "run"),
            ("Ctrl+K",  "ask AI"),
            ("PgUp/Dn", "scroll"),
            ("Ctrl+L",  "clear"),
            ("Ctrl+D",  "quit"),
        ],
        AppMode::AiQuery => &[
            ("↵",   "submit query"),
            ("Esc", "cancel"),
        ],
        AppMode::AiThinking => &[
            ("Ctrl+C", "cancel"),
        ],
        AppMode::AiSuggested => &[
            ("↵",      "run suggestion"),
            ("Esc",    "cancel"),
            ("type",   "edit command"),
        ],
    };

    let mut spans: Vec<Span<'static>> = Vec::new();
    spans.push(Span::styled("  ", Style::default()));

    for (i, (key, label)) in hints.iter().enumerate() {
        if i > 0 {
            spans.push(Span::styled("   ", Style::default().fg(FG_SUBTLE)));
        }
        spans.push(Span::styled(
            key.to_string(),
            Style::default().fg(PRIMARY).add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::styled(
            format!(" {label}"),
            Style::default().fg(FG_MUTED),
        ));
    }

    // Show block count on the right
    let block_count = app.blocks.len();
    if block_count > 0 {
        let count_str = format!("  {block_count} block{}", if block_count == 1 { "" } else { "s" });
        spans.push(Span::styled(count_str, Style::default().fg(FG_SUBTLE)));
    }

    f.render_widget(
        Paragraph::new(Line::from(spans)).style(Style::default().bg(BG)),
        inner_area,
    );
}
