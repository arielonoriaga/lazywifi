use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Paragraph};
use ratatui::Frame;

use super::theme;
use crate::app::{App, PromptPurpose};

pub fn draw(
    f: &mut Frame,
    app: &App,
    area: Rect,
    ssid: &str,
    masked_buffer: &str,
    purpose: PromptPurpose,
) {
    let area = centered(60, 25, area);
    f.render_widget(Clear, area);

    // Blink cursor at end based on tick count (advance every ~500ms).
    let cursor = if (app.tick_count / 2) % 2 == 0 { "_" } else { " " };

    let input_line = Line::from(vec![
        Span::raw(" "),
        Span::styled(
            format!("{masked_buffer}{cursor}"),
            Style::default()
                .fg(theme::VALUE)
                .bg(theme::INPUT_BG),
        ),
    ]);

    let action_label = match purpose {
        PromptPurpose::Connect => " connect  ",
        PromptPurpose::Qr => " generate QR  ",
    };
    let hint = Line::from(vec![
        Span::raw(" "),
        Span::styled(
            "Enter",
            Style::default()
                .fg(theme::KEY)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(action_label, Style::default().fg(theme::VALUE)),
        Span::styled(
            "Esc",
            Style::default()
                .fg(theme::KEY)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" cancel", Style::default().fg(theme::VALUE)),
    ]);

    let body = vec![Line::from(""), input_line, Line::from(""), hint];

    let title = Line::from(vec![
        Span::raw(" "),
        Span::styled(
            theme::connect_glyph(app.ascii_mode),
            Style::default()
                .fg(theme::ACCENT)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(" "),
        Span::styled(
            match purpose {
                PromptPurpose::Connect => "Connect to ",
                PromptPurpose::Qr => "Password for QR — ",
            },
            Style::default()
                .fg(theme::ACCENT)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            ssid.to_string(),
            Style::default().fg(theme::VALUE).add_modifier(Modifier::BOLD),
        ),
        Span::raw(" "),
    ]);

    let p = Paragraph::new(body).block(
        Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(theme::FOCUSED))
            .title(title),
    );
    f.render_widget(p, area);
}

fn centered(pct_x: u16, pct_y: u16, area: Rect) -> Rect {
    let v = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - pct_y) / 2),
            Constraint::Percentage(pct_y),
            Constraint::Percentage((100 - pct_y) / 2),
        ])
        .split(area);
    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - pct_x) / 2),
            Constraint::Percentage(pct_x),
            Constraint::Percentage((100 - pct_x) / 2),
        ])
        .split(v[1])[1]
}
