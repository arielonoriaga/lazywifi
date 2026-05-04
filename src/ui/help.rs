use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};
use ratatui::Frame;

const HELP: &str = "\
 lazywifi — keys

 q          quit
 j / Down   next network
 k / Up     previous network
 r          rescan
 c          connect (stub)
 d          forget (stub)
 Q          QR panel
 Tab        cycle right pane
 ?          toggle this help
";

pub fn render(f: &mut Frame, area: Rect) {
    let area = centered(60, 50, area);
    f.render_widget(Clear, area);
    let p = Paragraph::new(HELP).block(Block::default().borders(Borders::ALL).title(" Help "));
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
