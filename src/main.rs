mod app;
mod keys;
mod nm;
mod qr;
mod traffic;
mod ui;

use std::io;
use std::time::Duration;

use anyhow::Result;
use crossterm::event::{Event, EventStream, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use futures::StreamExt;
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;
use tokio::sync::mpsc;
use tokio::time::interval;

use crate::app::{App, Mode, Tab};
use crate::keys::{key_to_action, KeyAction};

// Cadence for traffic counter refresh; 250ms keeps bps readout responsive without burning cycles.
const TICK: Duration = Duration::from_millis(250);

enum Msg {
    ScanDone(Result<(Vec<nm::Network>, Option<String>)>),
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    install_panic_hook();
    let mut terminal = setup_terminal()?;
    let res = run(&mut terminal).await;
    restore_terminal(&mut terminal)?;
    res
}

async fn run<B: ratatui::backend::Backend>(terminal: &mut Terminal<B>) -> Result<()> {
    let detected = nm::iface::detect_wifi_iface().await;
    let traffic = match detected.clone() {
        Some(name) => traffic::TrafficSampler::new(name),
        None => traffic::TrafficSampler::without_iface(),
    };
    let mut app = App::with_traffic(traffic);
    app.status = match detected {
        Some(_) => "scanning…".into(),
        None => "no wifi iface — scanning…".into(),
    };

    let (tx, mut rx) = mpsc::channel::<Msg>(1);
    app.is_scanning = true;
    spawn_scan(tx.clone());

    let mut events = EventStream::new();
    let mut tick = interval(TICK);

    loop {
        terminal.draw(|f| ui::draw(f, &app))?;

        tokio::select! {
            maybe_event = events.next() => {
                if let Some(Ok(Event::Key(key))) = maybe_event {
                    if key.kind != KeyEventKind::Press { continue; }
                    // Modal input: password prompt eats keys before normal keymap.
                    if matches!(app.mode, Mode::PasswordPrompt { .. }) {
                        let ctrl_c = key.modifiers.contains(KeyModifiers::CONTROL)
                            && matches!(key.code, KeyCode::Char('c'));
                        match key.code {
                            KeyCode::Esc => {
                                if let Mode::PasswordPrompt { buffer, .. } = &mut app.mode {
                                    buffer.clear();
                                }
                                app.mode = Mode::Normal;
                                app.status = "connect: cancelled".into();
                            }
                            _ if ctrl_c => {
                                if let Mode::PasswordPrompt { buffer, .. } = &mut app.mode {
                                    buffer.clear();
                                }
                                app.mode = Mode::Normal;
                                app.status = "connect: cancelled".into();
                            }
                            KeyCode::Enter => {
                                // Take the buffer out so we don't keep the password in memory longer.
                                // NOTE: best-effort zeroization — String allocations may still leave
                                // residue in heap pages. v1 does not pull in `zeroize`.
                                let (ssid, mut buffer) = match std::mem::replace(&mut app.mode, Mode::Normal) {
                                    Mode::PasswordPrompt { ssid, buffer } => (ssid, buffer),
                                    _ => unreachable!(),
                                };
                                app.is_connecting = true;
                                // v1 tradeoff: blocking await in keypress handler. The TUI is
                                // briefly unresponsive during nmcli connect (a few seconds).
                                // Acceptable for v1; revisit with a oneshot if it bites.
                                let result = nm::connect(&ssid, Some(&buffer)).await;
                                buffer.clear();
                                let _ = buffer; // shadow drop
                                app.is_connecting = false;
                                match result {
                                    Ok(()) => {
                                        app.status = format!("connected: {ssid}");
                                        if !app.is_scanning {
                                            app.is_scanning = true;
                                            spawn_scan(tx.clone());
                                        }
                                    }
                                    Err(e) => app.status = format!("connect: {e}"),
                                }
                            }
                            KeyCode::Backspace => {
                                if let Mode::PasswordPrompt { buffer, .. } = &mut app.mode {
                                    buffer.pop();
                                }
                            }
                            KeyCode::Char(c) => {
                                if let Mode::PasswordPrompt { buffer, .. } = &mut app.mode {
                                    buffer.push(c);
                                }
                            }
                            _ => {}
                        }
                        continue;
                    }
                    match key_to_action(key) {
                        KeyAction::Quit => break,
                        KeyAction::Next => app.next(),
                        KeyAction::Prev => app.prev(),
                        KeyAction::Rescan => {
                            if app.is_scanning {
                                app.status = "already scanning…".into();
                            } else {
                                app.is_scanning = true;
                                app.status = "scanning…".into();
                                spawn_scan(tx.clone());
                            }
                        }
                        KeyAction::Connect => {
                            match app.current() {
                                Some(n) => {
                                    let ssid = n.ssid.clone();
                                    let security = n.security.clone();
                                    let open = security.is_empty() || security == "--";
                                    if open {
                                        app.is_connecting = true;
                                        let result = nm::connect(&ssid, None).await;
                                        app.is_connecting = false;
                                        match result {
                                            Ok(()) => {
                                                app.status = format!("connected: {ssid}");
                                                if !app.is_scanning {
                                                    app.is_scanning = true;
                                                    spawn_scan(tx.clone());
                                                }
                                            }
                                            Err(e) => app.status = format!("connect: {e}"),
                                        }
                                    } else {
                                        app.mode = Mode::PasswordPrompt {
                                            ssid: ssid.clone(),
                                            buffer: String::new(),
                                        };
                                        app.status = format!("password for {ssid}");
                                    }
                                }
                                None => app.status = "connect: no network selected".into(),
                            }
                        }
                        KeyAction::Forget => {
                            let ssid = app.current().map(|n| n.ssid.clone());
                            if let Some(ssid) = ssid {
                                match nm::forget(&ssid).await {
                                    Ok(()) => {
                                        app.status = format!("forgot: {ssid}");
                                        if !app.is_scanning {
                                            app.is_scanning = true;
                                            spawn_scan(tx.clone());
                                        }
                                    }
                                    Err(e) => app.status = format!("forget: {e}"),
                                }
                            } else {
                                app.status = "forget: no network selected".into();
                            }
                        }
                        KeyAction::Qr => {
                            if let Some(n) = app.current() {
                                let ssid = n.ssid.clone();
                                let security = n.security.clone();
                                let ansi = qr::wifi_qr(&ssid, &security, None);
                                app.qr_cache = Some((ssid.clone(), ansi));
                                app.tab = Tab::Qr;
                                app.status = format!(
                                    "QR shown for {ssid} — password unknown, edit to add"
                                );
                            } else {
                                app.status = "qr: no network selected".into();
                            }
                        }
                        KeyAction::CycleTab => app.cycle_tab(),
                        KeyAction::ToggleHelp => app.show_help = !app.show_help,
                        KeyAction::None => {}
                    }
                }
            }
            _ = tick.tick() => {
                match app.traffic.sample() {
                    Ok(stats) => app.traffic_last = stats,
                    Err(e) => app.status = format!("traffic: {e}"),
                }
            }
            Some(msg) = rx.recv() => {
                match msg {
                    Msg::ScanDone(Ok((list, warning))) => {
                        let n = list.len();
                        app.set_networks(list);
                        app.status = match warning {
                            Some(w) => format!("found {n} networks ({w})"),
                            None => format!("found {n} networks"),
                        };
                    }
                    Msg::ScanDone(Err(e)) => {
                        app.status = format!("scan failed: {e}");
                    }
                }
                app.is_scanning = false;
            }
        }
    }

    Ok(())
}

fn spawn_scan(tx: mpsc::Sender<Msg>) {
    tokio::spawn(async move {
        let res = nm::scan().await;
        let _ = tx.try_send(Msg::ScanDone(res));
    });
}

fn setup_terminal() -> Result<Terminal<CrosstermBackend<io::Stdout>>> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let terminal = Terminal::new(backend)?;
    Ok(terminal)
}

fn restore_terminal<B: ratatui::backend::Backend + std::io::Write>(
    terminal: &mut Terminal<B>,
) -> Result<()> {
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;
    Ok(())
}

fn install_panic_hook() {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen);
        prev(info);
    }));
}
