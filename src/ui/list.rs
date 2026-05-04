use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, List, ListItem, ListState};
use ratatui::Frame;

use super::theme;
use crate::app::{App, Pane};

pub fn render(f: &mut Frame, app: &App, area: Rect) {
    let ascii = app.ascii_mode;
    let items: Vec<ListItem> = app
        .networks
        .iter()
        .map(|n| {
            let bars = theme::signal_glyph(n.signal, ascii);
            let lock = theme::security_glyph(&n.security, ascii);
            let saved_mark = if n.saved == Some(true) {
                theme::saved_glyph(ascii)
            } else {
                " "
            };
            let prefix = if n.in_use {
                theme::in_use_glyph(ascii)
            } else {
                " "
            };
            let sig_color = theme::signal_color(n.signal);
            let base = if n.in_use {
                Style::default().fg(theme::OK).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme::VALUE)
            };
            let spans = vec![
                Span::styled(
                    format!("{prefix} "),
                    Style::default().fg(theme::OK).add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("{saved_mark} "),
                    Style::default().fg(theme::ACCENT),
                ),
                Span::styled(format!("{bars} "), Style::default().fg(sig_color)),
                Span::styled(format!("{lock} "), Style::default().fg(theme::WARN)),
                Span::styled(format!("{:>3}% ", n.signal), Style::default().fg(sig_color)),
                Span::styled(n.ssid.clone(), base),
            ];
            ListItem::new(Line::from(spans))
        })
        .collect();

    let mut state = ListState::default();
    if !app.networks.is_empty() {
        state.select(Some(app.selected));
    }

    let border_color = if app.focus == Pane::List {
        theme::FOCUSED
    } else {
        theme::UNFOCUSED
    };

    let title = format!(" {} Networks ", theme::scan_glyph(app.ascii_mode));
    let list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(border_color))
                .title(Span::styled(
                    title,
                    Style::default()
                        .fg(theme::ACCENT)
                        .add_modifier(Modifier::BOLD),
                )),
        )
        .highlight_style(
            Style::default()
                .bg(theme::SELECTION_BG)
                .fg(theme::SELECTION_FG)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("> ");

    f.render_stateful_widget(list, area, &mut state);
}
