use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Paragraph};
use ratatui::Frame;

use super::theme;
use crate::app::App;

const ENTRIES: &[(&str, &str)] = &[
    ("q / Esc", "quit"),
    ("j / Down", "next network"),
    ("k / Up", "previous network"),
    ("h / Left", "focus list"),
    ("l / Right", "focus tabs"),
    ("r", "rescan"),
    ("c", "connect"),
    ("d", "forget"),
    ("Q", "QR panel"),
    ("Tab", "cycle right pane tabs"),
    ("?", "toggle this help"),
];

pub fn render(f: &mut Frame, _app: &App, area: Rect) {
    let area = centered(60, 60, area);
    f.render_widget(Clear, area);

    let key_st = Style::default()
        .fg(theme::KEY)
        .add_modifier(Modifier::BOLD);
    let val_st = Style::default().fg(theme::VALUE);

    let key_width = ENTRIES.iter().map(|(k, _)| k.len()).max().unwrap_or(0);

    let mut lines: Vec<Line> = vec![Line::from("")];
    for (k, d) in ENTRIES {
        let pad = " ".repeat(key_width - k.len() + 2);
        lines.push(Line::from(vec![
            Span::raw("  "),
            Span::styled((*k).to_string(), key_st),
            Span::raw(pad),
            Span::styled((*d).to_string(), val_st),
        ]));
    }

    let title = Span::styled(
        "  Help ",
        Style::default()
            .fg(theme::ACCENT)
            .add_modifier(Modifier::BOLD),
    );
    let p = Paragraph::new(lines).block(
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
