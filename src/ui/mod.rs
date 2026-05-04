mod confirm;
mod help;
mod list;
mod prompt;
mod tabs;
pub mod theme;

use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

use crate::app::{App, Mode};

pub fn draw(f: &mut Frame, app: &App) {
    let outer = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(1),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .split(f.area());

    let body = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(40), Constraint::Percentage(60)])
        .split(outer[0]);

    list::render(f, app, body[0]);
    tabs::render(f, app, body[1]);

    render_status(f, app, outer[1]);
    render_hint(f, app, outer[2]);

    if app.show_help {
        help::render(f, app, f.area());
    }

    match &app.mode {
        Mode::PasswordPrompt { ssid, buffer, purpose } => {
            let masked: String = "\u{2022}".repeat(buffer.chars().count());
            prompt::draw(f, app, f.area(), ssid, &masked, *purpose);
        }
        Mode::ConfirmDelete { name } => {
            confirm::draw(f, app, f.area(), name);
        }
        Mode::Normal => {}
    }
}

fn render_status(f: &mut Frame, app: &App, area: ratatui::layout::Rect) {
    let style = theme::status_style(&app.status, app.is_scanning, app.is_connecting);
    let mut spans: Vec<Span> = Vec::new();
    spans.push(Span::raw(" "));
    if app.is_scanning {
        spans.push(Span::styled(
            theme::spinner(app.tick_count),
            Style::default().fg(theme::WARN),
        ));
        spans.push(Span::raw(" "));
    } else if app.is_connecting {
        spans.push(Span::styled(
            theme::spinner(app.tick_count),
            Style::default().fg(theme::ACCENT),
        ));
        spans.push(Span::raw(" "));
    }
    let prefix = if app.is_connecting {
        "[connecting] "
    } else {
        ""
    };
    spans.push(Span::styled(
        format!("{prefix}{}", app.status),
        style,
    ));

    // Iface badge on the right side of status bar.
    if let Some(name) = &app.iface_name {
        spans.push(Span::raw("  "));
        spans.push(Span::styled(
            theme::iface_kind_glyph(app.iface_kind, app.ascii_mode).to_string(),
            Style::default().fg(theme::INFO),
        ));
        spans.push(Span::raw(" "));
        spans.push(Span::styled(
            name.clone(),
            Style::default().fg(theme::VALUE),
        ));
    }

    let p = Paragraph::new(Line::from(spans)).style(Style::default());
    f.render_widget(p, area);
}

fn render_hint(f: &mut Frame, _app: &App, area: ratatui::layout::Rect) {
    let key = Style::default().fg(theme::KEY);
    let dim = Style::default().fg(theme::UNFOCUSED);
    let val = Style::default().fg(theme::VALUE);
    let sep = Span::styled(" \u{00B7} ", dim);
    let pair = |k: &'static str, d: &'static str| {
        vec![Span::styled(k, key), Span::raw(" "), Span::styled(d, val)]
    };
    let mut spans: Vec<Span> = Vec::new();
    spans.push(Span::raw(" "));
    spans.extend(pair("q", "quit"));
    spans.push(sep.clone());
    spans.extend(pair("j/k", "move"));
    spans.push(sep.clone());
    spans.extend(pair("h/l", "focus"));
    spans.push(sep.clone());
    spans.extend(pair("r", "rescan"));
    spans.push(sep.clone());
    spans.extend(pair("c", "connect"));
    spans.push(sep.clone());
    spans.extend(pair("d", "forget"));
    spans.push(sep.clone());
    spans.extend(pair("w", "wifi"));
    spans.push(sep.clone());
    spans.extend(pair("u/D/x", "up/down/del"));
    spans.push(sep.clone());
    spans.extend(pair("s", "share"));
    spans.push(sep.clone());
    spans.extend(pair("Tab", "cycle"));
    spans.push(sep);
    spans.extend(pair("?", "help"));
    f.render_widget(Paragraph::new(Line::from(spans)), area);
}
