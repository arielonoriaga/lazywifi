mod app;
mod keys;
mod nm;
mod qr;
mod traffic;
mod ui;

use std::io;
use std::time::Duration;

use anyhow::Result;
use crossterm::event::{DisableMouseCapture, EnableMouseCapture, Event, EventStream, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use futures::StreamExt;
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;
use tokio::sync::mpsc;
use tokio::time::interval;

use crate::app::{App, Tab};
use crate::keys::{key_to_action, KeyAction};

enum Msg {
    ScanDone(Result<Vec<nm::Network>>),
}

#[tokio::main]
async fn main() -> Result<()> {
    install_panic_hook();
    let mut terminal = setup_terminal()?;
    let res = run(&mut terminal).await;
    restore_terminal(&mut terminal)?;
    res
}

async fn run<B: ratatui::backend::Backend>(terminal: &mut Terminal<B>) -> Result<()> {
    let mut app = App::new();
    app.status = "scanning…".into();

    let (tx, mut rx) = mpsc::unbounded_channel::<Msg>();
    spawn_scan(tx.clone());

    let mut events = EventStream::new();
    let mut tick = interval(Duration::from_millis(250));

    loop {
        terminal.draw(|f| ui::draw(f, &app))?;

        tokio::select! {
            maybe_event = events.next() => {
                if let Some(Ok(Event::Key(key))) = maybe_event {
                    if key.kind != KeyEventKind::Press { continue; }
                    match key_to_action(key) {
                        KeyAction::Quit => break,
                        KeyAction::Next => app.next(),
                        KeyAction::Prev => app.prev(),
                        KeyAction::Rescan => {
                            app.status = "scanning…".into();
                            spawn_scan(tx.clone());
                        }
                        KeyAction::Connect => {
                            app.status = "connect: not implemented".into();
                        }
                        KeyAction::Forget => {
                            app.status = "forget: not implemented".into();
                        }
                        KeyAction::Qr => {
                            app.tab = Tab::Qr;
                            app.status = "qr: not implemented (stub render)".into();
                        }
                        KeyAction::CycleTab => app.cycle_tab(),
                        KeyAction::ToggleHelp => app.show_help = !app.show_help,
                        KeyAction::None => {}
                    }
                }
            }
            _ = tick.tick() => {
                // Traffic refresh tick — sampler is a stub for now.
                let _ = traffic::TrafficSampler::sample();
            }
            Some(msg) = rx.recv() => {
                match msg {
                    Msg::ScanDone(Ok(list)) => {
                        let n = list.len();
                        app.set_networks(list);
                        app.status = format!("found {n} networks");
                    }
                    Msg::ScanDone(Err(e)) => {
                        app.status = format!("scan failed: {e}");
                    }
                }
            }
        }
    }

    Ok(())
}

fn spawn_scan(tx: mpsc::UnboundedSender<Msg>) {
    tokio::spawn(async move {
        let res = nm::scan().await;
        let _ = tx.send(Msg::ScanDone(res));
    });
}

fn setup_terminal() -> Result<Terminal<CrosstermBackend<io::Stdout>>> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let terminal = Terminal::new(backend)?;
    Ok(terminal)
}

fn restore_terminal<B: ratatui::backend::Backend + std::io::Write>(
    terminal: &mut Terminal<B>,
) -> Result<()> {
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen, DisableMouseCapture)?;
    terminal.show_cursor()?;
    Ok(())
}

fn install_panic_hook() {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen, DisableMouseCapture);
        prev(info);
    }));
}
