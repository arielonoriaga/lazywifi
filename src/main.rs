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
use crate::nm::{name_for_ssid, SavedProfile};

// Cadence for traffic counter refresh; 250ms keeps bps readout responsive without burning cycles.
const TICK: Duration = Duration::from_millis(250);

enum Msg {
    ScanDone(Result<(Vec<nm::Network>, Vec<SavedProfile>, Option<String>)>),
    /// Connect attempt finished. Carries the SSID, optional password (for cache
    /// on success), and the result. We pass owned values rather than borrows
    /// because the connect runs in a spawned task.
    ConnectDone {
        ssid: String,
        password: Option<String>,
        result: std::result::Result<(), String>,
    },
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

    let (tx, mut rx) = mpsc::channel::<Msg>(4);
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
                                app.cancel_password_prompt();
                                app.status = "connect: cancelled".into();
                            }
                            _ if ctrl_c => {
                                app.cancel_password_prompt();
                                app.status = "connect: cancelled".into();
                            }
                            KeyCode::Enter => {
                                let (ssid, buffer) = match std::mem::replace(&mut app.mode, Mode::Normal) {
                                    Mode::PasswordPrompt { ssid, buffer } => (ssid, buffer),
                                    _ => unreachable!(),
                                };
                                start_connect(&mut app, &tx, ssid, Some(buffer), terminal)?;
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
                                    if qr::is_open(&security) {
                                        start_connect(&mut app, &tx, ssid, None, terminal)?;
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
                            let selected = app.current().map(|n| (n.ssid.clone(), n.in_use));
                            if let Some((ssid, in_use)) = selected {
                                match name_for_ssid(&app.saved_profiles, &ssid) {
                                    Some(name) => {
                                        let name = name.to_string();
                                        if in_use {
                                            app.status = format!(
                                                "forget {ssid}: was in-use, disconnected"
                                            );
                                        }
                                        match nm::forget(&name).await {
                                            Ok(()) => {
                                                if !in_use {
                                                    app.status = format!("forgot: {ssid}");
                                                }
                                                app.password_cache.remove(&ssid);
                                                if !app.is_scanning {
                                                    app.is_scanning = true;
                                                    spawn_scan(tx.clone());
                                                }
                                            }
                                            Err(e) => app.status = format!("forget: {e}"),
                                        }
                                    }
                                    None => {
                                        app.status = format!("no saved profile for SSID {ssid}");
                                    }
                                }
                            } else {
                                app.status = "forget: no network selected".into();
                            }
                        }
                        KeyAction::Qr => {
                            if let Some(n) = app.current() {
                                let ssid = n.ssid.clone();
                                let security = n.security.clone();
                                let password = app.password_cache.get(&ssid).cloned();
                                match qr::wifi_qr(&ssid, &security, password.as_deref()) {
                                    Ok(ansi) => {
                                        app.qr_cache = Some((ssid.clone(), ansi));
                                        app.tab = Tab::Qr;
                                        app.status = if qr::is_open(&security) {
                                            format!("QR shown for {ssid}")
                                        } else {
                                            format!("QR shown for {ssid} (cached password)")
                                        };
                                    }
                                    Err(e) => app.status = format!("{e}"),
                                }
                            } else {
                                app.status = "qr: no network selected".into();
                            }
                        }
                        KeyAction::CycleTab => app.cycle_tab(),
                        KeyAction::ToggleHelp => app.show_help = !app.show_help,
                        KeyAction::FocusList => app.focus_list(),
                        KeyAction::FocusTabs => app.focus_tabs(),
                        KeyAction::None => {}
                    }
                }
            }
            _ = tick.tick() => {
                app.tick_count = app.tick_count.wrapping_add(1);
                match app.traffic.sample() {
                    Ok(stats) => {
                        app.traffic_last = stats;
                        app.push_traffic_sample(stats.rx_bps, stats.tx_bps);
                        // L2: only clear status if it currently holds the prior traffic error.
                        if let Some(prev) = app.last_traffic_error.take() {
                            let prev_status = format!("traffic: {prev}");
                            if app.status == prev_status {
                                app.status.clear();
                            }
                        }
                    }
                    Err(e) => {
                        let msg = e.to_string();
                        // Only stomp status on transition (new error or first error).
                        if app.last_traffic_error.as_deref() != Some(msg.as_str()) {
                            app.status = format!("traffic: {msg}");
                            app.last_traffic_error = Some(msg);
                        }
                    }
                }
            }
            Some(msg) = rx.recv() => {
                match msg {
                    Msg::ScanDone(Ok((list, saved, warning))) => {
                        let n = list.len();
                        app.set_networks(list);
                        app.saved_profiles = saved;
                        app.status = match warning {
                            Some(w) => format!("found {n} networks ({w})"),
                            None => format!("found {n} networks"),
                        };
                        app.is_scanning = false;
                    }
                    Msg::ScanDone(Err(e)) => {
                        app.status = format!("scan failed: {e}");
                        app.is_scanning = false;
                    }
                    Msg::ConnectDone { ssid, password, result } => {
                        app.is_connecting = false;
                        match result {
                            Ok(()) => {
                                app.status = format!("connected: {ssid}");
                                if let Some(pw) = password {
                                    if !pw.is_empty() {
                                        app.password_cache.insert(ssid.clone(), pw);
                                    }
                                }
                                if !app.is_scanning {
                                    app.is_scanning = true;
                                    spawn_scan(tx.clone());
                                }
                            }
                            Err(e) => app.status = format!("connect: {e}"),
                        }
                    }
                }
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

/// Mark connecting, push a status, force one redraw so the user sees
/// `connecting…` before the nmcli call blocks, then spawn the connect on a
/// task so the event loop stays responsive. Result returns via `Msg::ConnectDone`.
fn start_connect<B: ratatui::backend::Backend>(
    app: &mut App,
    tx: &mpsc::Sender<Msg>,
    ssid: String,
    password: Option<String>,
    terminal: &mut Terminal<B>,
) -> Result<()> {
    app.is_connecting = true;
    app.status = format!("connecting to {ssid}…");
    terminal.draw(|f| ui::draw(f, app))?;

    let tx = tx.clone();
    tokio::spawn(async move {
        let result = nm::connect(&ssid, password.as_deref())
            .await
            .map_err(|e| e.to_string());
        let _ = tx
            .send(Msg::ConnectDone {
                ssid,
                password,
                result,
            })
            .await;
    });
    Ok(())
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
