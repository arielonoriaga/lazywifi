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

    let titles: Vec<Line> = Tab::ALL
        .iter()
        .map(|t| Line::from(Span::raw(t.title())))
        .collect();
    let tabs = Tabs::new(titles)
        .select(app.tab.index())
        .block(Block::default().borders(Borders::ALL))
        .highlight_style(Style::default().add_modifier(Modifier::BOLD | Modifier::REVERSED));
    f.render_widget(tabs, layout[0]);

    let body_block = Block::default().borders(Borders::ALL);
    let body_area = layout[1];

    match app.tab {
        Tab::Details => {
            let txt = match app.current() {
                Some(n) => {
                    let saved = match n.saved {
                        Some(true) => "yes",
                        Some(false) => "no",
                        None => "unknown",
                    };
                    format!(
                        "SSID:     {}\nSignal:   {}%\nSecurity: {}\nIn use:   {}\nSaved:    {}",
                        n.ssid, n.signal, n.security, n.in_use, saved
                    )
                }
                None => "(no network selected)".into(),
            };
            f.render_widget(Paragraph::new(txt).block(body_block), body_area);
        }
        Tab::Qr => {
            let txt = match (app.current(), &app.qr_cache) {
                (Some(n), Some((ssid, ansi))) if ssid == &n.ssid => ansi.clone(),
                (Some(n), _) => format!("press Q to generate QR for {}", n.ssid),
                (None, _) => "(no network selected)".into(),
            };
            f.render_widget(Paragraph::new(txt).block(body_block), body_area);
        }
        Tab::Traffic => {
            let txt = format!(
                "rx: {} B/s   tx: {} B/s",
                app.traffic_last.rx_bps, app.traffic_last.tx_bps
            );
            f.render_widget(Paragraph::new(txt).block(body_block), body_area);
        }
        Tab::Logs => {
            f.render_widget(
                Paragraph::new("(no logs yet)").block(body_block),
                body_area,
            );
        }
    }
}
