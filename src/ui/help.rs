use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Paragraph};
use ratatui::Frame;

use super::theme;
use crate::app::App;

const GROUPS: &[(&str, &[(&str, &str)])] = &[
    (
        "Global",
        &[
            ("q / Esc", "quit"),
            ("j / Down", "move down"),
            ("k / Up", "move up"),
            ("h / Left", "focus list"),
            ("l / Right", "focus tabs"),
            ("Tab", "cycle right pane tabs"),
            ("?", "toggle this help"),
        ],
    ),
    (
        "Wifi list",
        &[
            ("r", "rescan"),
            ("c", "connect"),
            ("d", "forget"),
            ("s", "share (QR)"),
            ("w", "toggle wifi radio"),
        ],
    ),
    (
        "Connections",
        &[
            ("u", "bring profile up"),
            ("D", "bring profile down"),
            ("x", "delete profile"),
        ],
    ),
];

pub fn render(f: &mut Frame, _app: &App, area: Rect) {
    let area = centered(60, 70, area);
    f.render_widget(Clear, area);

    let key_st = Style::default()
        .fg(theme::KEY)
        .add_modifier(Modifier::BOLD);
    let val_st = Style::default().fg(theme::VALUE);
    let hdr_st = Style::default()
        .fg(theme::ACCENT)
        .add_modifier(Modifier::BOLD);

    let key_width = GROUPS
        .iter()
        .flat_map(|(_, e)| e.iter())
        .map(|(k, _)| k.len())
        .max()
        .unwrap_or(0);

    let mut lines: Vec<Line> = Vec::new();
    for (group, entries) in GROUPS {
        lines.push(Line::from(""));
        lines.push(Line::from(vec![
            Span::raw("  "),
            Span::styled((*group).to_string(), hdr_st),
        ]));
        for (k, d) in entries.iter() {
            let pad = " ".repeat(key_width - k.len() + 2);
            lines.push(Line::from(vec![
                Span::raw("  "),
                Span::styled((*k).to_string(), key_st),
                Span::raw(pad),
                Span::styled((*d).to_string(), val_st),
            ]));
        }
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
