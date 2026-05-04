mod help;
mod list;
mod tabs;

use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{Block, Borders, Paragraph};
use ratatui::Frame;

use crate::app::App;

pub fn draw(f: &mut Frame, app: &App) {
    let outer = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(1),
            Constraint::Length(1),
        ])
        .split(f.area());

    let status = Paragraph::new(format!(" lazywifi  ─  {}", app.status))
        .style(Style::default().add_modifier(Modifier::BOLD));
    f.render_widget(status, outer[0]);

    let body = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(40), Constraint::Percentage(60)])
        .split(outer[1]);

    list::render(f, app, body[0]);
    tabs::render(f, app, body[1]);

    let hint = Paragraph::new(" q quit · j/k move · r rescan · c connect · d forget · Q qr · Tab cycle · ? help ")
        .block(Block::default().borders(Borders::TOP));
    f.render_widget(hint, outer[2]);

    if app.show_help {
        help::render(f, f.area());
    }
}
