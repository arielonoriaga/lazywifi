use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Paragraph};
use ratatui::Frame;

use super::theme;
use crate::app::App;

pub fn draw(f: &mut Frame, _app: &App, area: Rect, name: &str) {
    let area = centered(60, 25, area);
    f.render_widget(Clear, area);

    let body = vec![
        Line::from(""),
        Line::from(vec![
            Span::raw(" "),
            Span::styled(
                "Delete connection profile ",
                Style::default().fg(theme::VALUE),
            ),
            Span::styled(
                name.to_string(),
                Style::default()
                    .fg(theme::ERR)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled("?", Style::default().fg(theme::VALUE)),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::raw(" "),
            Span::styled(
                "y",
                Style::default()
                    .fg(theme::KEY)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(" delete  ", Style::default().fg(theme::VALUE)),
            Span::styled(
                "n / Esc",
                Style::default()
                    .fg(theme::KEY)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(" cancel", Style::default().fg(theme::VALUE)),
        ]),
    ];

    let title = Span::styled(
        " Confirm delete ",
        Style::default()
            .fg(theme::ERR)
            .add_modifier(Modifier::BOLD),
    );

    let p = Paragraph::new(body).block(
        Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(theme::ERR))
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
