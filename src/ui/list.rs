use ratatui::layout::{Alignment, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, List, ListItem, ListState, Paragraph};
use ratatui::Frame;

use super::theme;
use crate::app::{App, Pane};

pub fn render(f: &mut Frame, app: &App, area: Rect) {
    let ascii = app.ascii_mode;

    let border_color = if app.focus == Pane::List {
        theme::FOCUSED
    } else {
        theme::UNFOCUSED
    };

    let title = format!(" {} Networks ", theme::scan_glyph(ascii));
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(border_color))
        .title(Span::styled(
            title,
            Style::default()
                .fg(theme::ACCENT)
                .add_modifier(Modifier::BOLD),
        ));

    // Empty states: no adapter, radio off, or just no networks yet.
    if !app.has_wifi_adapter {
        render_empty(
            f,
            area,
            block,
            theme::wifi_off_glyph(ascii),
            "no wifi adapter detected",
            "requires NetworkManager + a wifi device",
        );
        return;
    }
    if app.wifi_radio_enabled == Some(false) {
        render_empty(
            f,
            area,
            block,
            theme::wifi_off_glyph(ascii),
            "wifi disabled",
            "press w to enable",
        );
        return;
    }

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

    let list = List::new(items)
        .block(block)
        .highlight_style(
            Style::default()
                .bg(theme::SELECTION_BG)
                .fg(theme::SELECTION_FG)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("> ");

    f.render_stateful_widget(list, area, &mut state);
}

fn render_empty(f: &mut Frame, area: Rect, block: Block, glyph: &str, headline: &str, hint: &str) {
    let inner = block.inner(area);
    f.render_widget(block, area);
    if inner.height == 0 || inner.width == 0 {
        return;
    }

    let pad = inner.height.saturating_sub(3) / 2;
    let mut lines: Vec<Line> = (0..pad).map(|_| Line::from("")).collect();
    lines.push(Line::from(Span::styled(
        glyph.to_string(),
        Style::default()
            .fg(theme::WARN)
            .add_modifier(Modifier::BOLD),
    )));
    lines.push(Line::from(Span::styled(
        headline.to_string(),
        Style::default()
            .fg(theme::VALUE)
            .add_modifier(Modifier::BOLD),
    )));
    lines.push(Line::from(Span::styled(
        hint.to_string(),
        Style::default().fg(theme::UNFOCUSED),
    )));

    let p = Paragraph::new(lines).alignment(Alignment::Center);
    f.render_widget(p, inner);
}
