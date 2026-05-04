use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, List, ListItem, ListState, Paragraph, Sparkline, Tabs};
use ratatui::Frame;

use super::theme;
use crate::app::{App, Pane, Tab};

pub fn render(f: &mut Frame, app: &App, area: Rect) {
    let layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(1)])
        .split(area);

    let border_color = if app.focus == Pane::Tabs {
        theme::FOCUSED
    } else {
        theme::UNFOCUSED
    };

    let titles: Vec<Line> = Tab::ALL
        .iter()
        .map(|t| Line::from(Span::styled(
            format!(" {} ", t.title()),
            Style::default().fg(theme::UNFOCUSED),
        )))
        .collect();
    let tabs = Tabs::new(titles)
        .select(app.tab.index())
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(border_color)),
        )
        .style(Style::default().bg(theme::TABS_BG))
        .highlight_style(
            Style::default()
                .fg(theme::ACCENT)
                .add_modifier(Modifier::BOLD | Modifier::UNDERLINED),
        );
    f.render_widget(tabs, layout[0]);

    let body_block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(border_color));
    let body_area = layout[1];

    match app.tab {
        Tab::Details => render_details(f, app, body_area, body_block),
        Tab::Connections => render_connections(f, app, body_area, body_block),
        Tab::Qr => render_qr(f, app, body_area, body_block),
        Tab::Traffic => render_traffic(f, app, body_area, body_block),
        Tab::Logs => {
            f.render_widget(
                Paragraph::new(Span::styled(
                    "(no logs yet)",
                    Style::default().fg(theme::UNFOCUSED),
                ))
                .block(body_block),
                body_area,
            );
        }
    }
}

fn render_details(f: &mut Frame, app: &App, area: Rect, block: Block) {
    let key_st = Style::default().fg(theme::KEY).add_modifier(Modifier::BOLD);
    let val_st = Style::default().fg(theme::VALUE);
    let err_st = Style::default().fg(theme::ERR);
    let ok_st = Style::default().fg(theme::OK).add_modifier(Modifier::BOLD);

    let lines: Vec<Line> = match app.current() {
        Some(n) => {
            let saved = match n.saved {
                Some(true) => ("yes", val_st),
                Some(false) => ("no", val_st),
                None => ("unknown", err_st),
            };
            let in_use_marker = if n.in_use {
                Span::styled(
                    format!("{} ", theme::in_use_glyph(app.ascii_mode)),
                    ok_st,
                )
            } else {
                Span::raw("")
            };
            let in_use_text = if n.in_use {
                Span::styled("yes", ok_st)
            } else {
                Span::styled("no", val_st)
            };
            vec![
                Line::from(vec![
                    Span::styled("SSID:     ", key_st),
                    Span::styled(n.ssid.clone(), val_st),
                ]),
                Line::from(vec![
                    Span::styled("Signal:   ", key_st),
                    Span::styled(
                        format!("{}%", n.signal),
                        Style::default().fg(theme::signal_color(n.signal)),
                    ),
                ]),
                Line::from(vec![
                    Span::styled("Security: ", key_st),
                    Span::styled(n.security.clone(), val_st),
                ]),
                Line::from(vec![
                    Span::styled("In use:   ", key_st),
                    in_use_marker,
                    in_use_text,
                ]),
                Line::from(vec![
                    Span::styled("Saved:    ", key_st),
                    Span::styled(saved.0, saved.1),
                ]),
            ]
        }
        None => vec![Line::from(Span::styled(
            "(no network selected)",
            Style::default().fg(theme::UNFOCUSED),
        ))],
    };
    f.render_widget(Paragraph::new(lines).block(block), area);
}

fn render_connections(f: &mut Frame, app: &App, area: Rect, block: Block) {
    let title = Span::styled(
        " Connections ",
        Style::default()
            .fg(theme::ACCENT)
            .add_modifier(Modifier::BOLD),
    );
    let block = block.title(title);

    if app.connections.is_empty() {
        let msg = if app.is_loading_conns {
            "loading…"
        } else {
            "(no connection profiles)"
        };
        f.render_widget(
            Paragraph::new(Span::styled(msg, Style::default().fg(theme::UNFOCUSED)))
                .block(block),
            area,
        );
        return;
    }

    let key_st = Style::default().fg(theme::KEY).add_modifier(Modifier::BOLD);
    let val_st = Style::default().fg(theme::VALUE);
    let dim_st = Style::default().fg(theme::UNFOCUSED);

    let max_name = app
        .connections
        .iter()
        .map(|c| c.name.chars().count())
        .max()
        .unwrap_or(8)
        .clamp(8, 28);

    let items: Vec<ListItem> = app
        .connections
        .iter()
        .map(|c| {
            let glyph = theme::conn_type_glyph(&c.kind, app.ascii_mode);
            let state_st = theme::conn_state_style(c.state);
            let device_span = if c.device.is_empty() {
                Span::styled("--", dim_st)
            } else {
                Span::styled(c.device.clone(), val_st)
            };
            let name_disp = pad_to(&c.name, max_name);
            ListItem::new(Line::from(vec![
                Span::styled(format!("{glyph} "), key_st),
                Span::styled(name_disp, val_st),
                Span::raw(" "),
                device_span,
                Span::raw(" "),
                Span::styled(c.state.label().to_string(), state_st),
            ]))
        })
        .collect();

    let mut state = ListState::default();
    state.select(Some(app.conn_selected.min(app.connections.len().saturating_sub(1))));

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

fn pad_to(s: &str, n: usize) -> String {
    let len = s.chars().count();
    if len >= n {
        s.chars().take(n).collect()
    } else {
        format!("{s}{}", " ".repeat(n - len))
    }
}

fn render_qr(f: &mut Frame, app: &App, area: Rect, block: Block) {
    let title = match app.current() {
        Some(n) => format!(" {} QR — {} ", theme::qr_glyph(app.ascii_mode), n.ssid),
        None => format!(" {} QR ", theme::qr_glyph(app.ascii_mode)),
    };
    let block = block.title(Span::styled(
        title,
        Style::default()
            .fg(theme::ACCENT)
            .add_modifier(Modifier::BOLD),
    ));
    let dim = Style::default().fg(theme::UNFOCUSED);
    let err = Style::default().fg(theme::ERR).add_modifier(Modifier::BOLD);
    let val = Style::default().fg(theme::VALUE);
    let key = Style::default().fg(theme::KEY).add_modifier(Modifier::BOLD);

    let lines: Vec<Line> = match (app.current(), &app.qr_cache) {
        (Some(n), Some((ssid, ansi))) if ssid == &n.ssid => ansi
            .lines()
            .map(|l| Line::from(l.to_string()))
            .collect(),
        (Some(n), _) => {
            let mut v: Vec<Line> = Vec::new();
            v.push(Line::from(""));
            if let Some(e) = &app.qr_error {
                v.push(Line::from(Span::styled(e.clone(), err)));
                v.push(Line::from(""));
            }
            v.push(Line::from(Span::styled("no QR yet", dim)));
            v.push(Line::from(vec![
                Span::styled("press ", val),
                Span::styled("s", key),
                Span::styled(format!(" to generate for {}", n.ssid), val),
            ]));
            v
        }
        (None, _) => vec![Line::from(Span::styled(
            "(no network selected)",
            dim,
        ))],
    };
    f.render_widget(Paragraph::new(lines).block(block), area);
}

fn render_traffic(f: &mut Frame, app: &App, area: Rect, block: Block) {
    let rx_now = app.traffic_last.rx_bps;
    let tx_now = app.traffic_last.tx_bps;
    let kind_glyph = theme::iface_kind_glyph(app.iface_kind, app.ascii_mode);
    let iface_label = match &app.iface_name {
        Some(n) => format!(" on {n}"),
        None => " (no iface)".to_string(),
    };
    let title = format!(
        " {} {} \u{2193}   {} \u{2191} {} {}",
        theme::connect_glyph(app.ascii_mode),
        theme::human_bps(rx_now),
        theme::human_bps(tx_now),
        kind_glyph,
        iface_label.trim_start(),
    );
    let titled = block.title(Span::styled(
        title,
        Style::default()
            .fg(theme::ACCENT)
            .add_modifier(Modifier::BOLD),
    ));
    let inner = titled.inner(area);
    f.render_widget(titled, area);

    if inner.height < 2 {
        return;
    }

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(inner);

    let rx_data: Vec<u64> = app.traffic_history.iter().map(|(r, _)| *r).collect();
    let tx_data: Vec<u64> = app.traffic_history.iter().map(|(_, t)| *t).collect();

    let rx_spark = Sparkline::default()
        .block(
            Block::default()
                .borders(Borders::NONE)
                .title(Span::styled(
                    format!(" rx {} ", theme::human_bps(rx_now)),
                    Style::default().fg(theme::RX).add_modifier(Modifier::BOLD),
                )),
        )
        .data(&rx_data)
        .style(Style::default().fg(theme::RX));
    f.render_widget(rx_spark, rows[0]);

    let tx_spark = Sparkline::default()
        .block(
            Block::default()
                .borders(Borders::NONE)
                .title(Span::styled(
                    format!(" tx {} ", theme::human_bps(tx_now)),
                    Style::default().fg(theme::TX).add_modifier(Modifier::BOLD),
                )),
        )
        .data(&tx_data)
        .style(Style::default().fg(theme::TX));
    f.render_widget(tx_spark, rows[1]);
}
