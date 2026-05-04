use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph, Tabs};
use ratatui::Frame;

use crate::app::{App, Tab};

pub fn render(f: &mut Frame, app: &App, area: Rect) {
    let layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(1)])
        .split(area);

    let titles: Vec<Line> = [Tab::Details, Tab::Qr, Tab::Traffic, Tab::Logs]
        .iter()
        .map(|t| Line::from(Span::raw(t.title())))
        .collect();
    let selected = match app.tab {
        Tab::Details => 0,
        Tab::Qr => 1,
        Tab::Traffic => 2,
        Tab::Logs => 3,
    };
    let tabs = Tabs::new(titles)
        .select(selected)
        .block(Block::default().borders(Borders::ALL))
        .highlight_style(Style::default().add_modifier(Modifier::BOLD | Modifier::REVERSED));
    f.render_widget(tabs, layout[0]);

    let body_block = Block::default().borders(Borders::ALL);
    let body_area = layout[1];

    match app.tab {
        Tab::Details => {
            let txt = match app.current() {
                Some(n) => format!(
                    "SSID:     {}\nSignal:   {}%\nSecurity: {}\nIn use:   {}\nSaved:    {}",
                    n.ssid, n.signal, n.security, n.in_use, n.saved
                ),
                None => "(no network selected)".into(),
            };
            f.render_widget(Paragraph::new(txt).block(body_block), body_area);
        }
        Tab::Qr => {
            let txt = match app.current() {
                Some(n) => format!("QR for {} — not implemented (stub)", n.ssid),
                None => "(no network selected)".into(),
            };
            f.render_widget(Paragraph::new(txt).block(body_block), body_area);
        }
        Tab::Traffic => {
            f.render_widget(
                Paragraph::new("rx: 0 B/s   tx: 0 B/s  (stub)").block(body_block),
                body_area,
            );
        }
        Tab::Logs => {
            f.render_widget(
                Paragraph::new("(no logs yet)").block(body_block),
                body_area,
            );
        }
    }
}
