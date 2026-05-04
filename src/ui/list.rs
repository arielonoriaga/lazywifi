use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, ListState};
use ratatui::Frame;

use crate::app::App;

pub fn render(f: &mut Frame, app: &App, area: Rect) {
    let items: Vec<ListItem> = app
        .networks
        .iter()
        .map(|n| {
            let bars = signal_bars(n.signal);
            let lock = if n.security.is_empty() || n.security == "--" {
                ' '
            } else {
                '#'
            };
            let saved_mark = if n.saved == Some(true) { '*' } else { ' ' };
            let prefix = if n.in_use { '>' } else { ' ' };
            let line = format!(
                "{prefix} {saved_mark} {bars} {lock} {:>3}%  {}",
                n.signal, n.ssid
            );
            let style = if n.in_use {
                Style::default()
                    .fg(Color::Green)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            };
            ListItem::new(Line::from(Span::styled(line, style)))
        })
        .collect();

    let mut state = ListState::default();
    if !app.networks.is_empty() {
        state.select(Some(app.selected));
    }

    let list = List::new(items)
        .block(Block::default().borders(Borders::ALL).title(" Networks "))
        .highlight_style(Style::default().add_modifier(Modifier::REVERSED))
        .highlight_symbol("> ");

    f.render_stateful_widget(list, area, &mut state);
}

fn signal_bars(signal: u8) -> &'static str {
    match signal {
        0..=20 => "▁    ",
        21..=40 => "▁▃   ",
        41..=60 => "▁▃▅  ",
        61..=80 => "▁▃▅▇ ",
        _ => "▁▃▅▇█",
    }
}
