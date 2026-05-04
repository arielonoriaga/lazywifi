mod app;
mod keys;
mod nm;
mod qr;
mod traffic;
mod ui;

use std::io;
use std::time::{Duration, Instant};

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

use crate::app::{App, Mode, Pane, PromptPurpose, QrTrigger, Tab};
use crate::keys::{key_to_action, KeyAction};
use crate::nm::iface::PickedIface;
use crate::nm::{name_for_ssid, ConnProfile, SavedProfile};

// Cadence for traffic counter refresh; 250ms keeps bps readout responsive without burning cycles.
const TICK: Duration = Duration::from_millis(250);
/// Auto-refresh of `nmcli con show` while Connections tab is focused.
const CONN_REFRESH_INTERVAL: Duration = Duration::from_secs(5);

#[derive(Debug)]
pub enum ConnAction {
    Up,
    Down,
    Delete,
}

impl ConnAction {
    fn label(&self) -> &'static str {
        match self {
            ConnAction::Up => "up",
            ConnAction::Down => "down",
            ConnAction::Delete => "delete",
        }
    }
}

enum Msg {
    ScanDone(Result<(Vec<nm::Network>, Vec<SavedProfile>, Option<String>)>),
    ConnectDone {
        ssid: String,
        password: Option<String>,
        result: std::result::Result<(), String>,
    },
    RadioDone(std::result::Result<bool, String>),
    ConnListDone(std::result::Result<Vec<ConnProfile>, String>),
    ConnDone {
        action: ConnAction,
        name: String,
        result: std::result::Result<(), String>,
    },
    IfaceRefreshed(Option<PickedIface>),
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
    let picked = nm::iface::detect_iface().await;
    let has_adapter = nm::iface::detect_has_wifi_adapter().await;

    let traffic = match &picked {
        Some(p) => traffic::TrafficSampler::new(p.name.clone()),
        None => traffic::TrafficSampler::without_iface(),
    };
    let mut app = App::with_traffic(traffic);
    app.has_wifi_adapter = has_adapter;
    if let Some(p) = &picked {
        app.iface_name = Some(p.name.clone());
        app.iface_kind = p.kind;
    }

    app.status = if !has_adapter {
        "no wifi adapter".into()
    } else {
        match &picked {
            Some(_) => "scanning…".into(),
            None => "no wifi iface — scanning…".into(),
        }
    };

    let (tx, mut rx) = mpsc::channel::<Msg>(8);
    spawn_radio(tx.clone());
    if has_adapter {
        app.is_scanning = true;
        spawn_scan(tx.clone());
    }

    let mut events = EventStream::new();
    let mut tick = interval(TICK);

    loop {
        terminal.draw(|f| ui::draw(f, &app))?;

        // Periodic refresh of connections list while tab focused.
        if app.tab == Tab::Connections
            && !app.is_loading_conns
            && app
                .last_conn_refresh
                .map(|t| t.elapsed() >= CONN_REFRESH_INTERVAL)
                .unwrap_or(true)
        {
            app.is_loading_conns = true;
            app.last_conn_refresh = Some(Instant::now());
            spawn_conn_list(tx.clone());
        }

        tokio::select! {
            maybe_event = events.next() => {
                if let Some(Ok(Event::Key(key))) = maybe_event {
                    if key.kind != KeyEventKind::Press { continue; }

                    // Modal: confirm-delete eats keys first.
                    if let Mode::ConfirmDelete { .. } = &app.mode {
                        let ctrl_c = key.modifiers.contains(KeyModifiers::CONTROL)
                            && matches!(key.code, KeyCode::Char('c'));
                        match key.code {
                            KeyCode::Char('y') | KeyCode::Char('Y') => {
                                let name = match std::mem::replace(&mut app.mode, Mode::Normal) {
                                    Mode::ConfirmDelete { name } => name,
                                    _ => unreachable!(),
                                };
                                start_conn_action(&mut app, &tx, ConnAction::Delete, name);
                            }
                            KeyCode::Esc | KeyCode::Char('n') | KeyCode::Char('N') => {
                                app.cancel_confirm_delete();
                                app.status = "delete: cancelled".into();
                            }
                            _ if ctrl_c => {
                                app.cancel_confirm_delete();
                                app.status = "delete: cancelled".into();
                            }
                            _ => {}
                        }
                        continue;
                    }

                    // Modal input: password prompt eats keys before normal keymap.
                    if matches!(app.mode, Mode::PasswordPrompt { .. }) {
                        let ctrl_c = key.modifiers.contains(KeyModifiers::CONTROL)
                            && matches!(key.code, KeyCode::Char('c'));
                        match key.code {
                            KeyCode::Esc => {
                                let label = match &app.mode {
                                    Mode::PasswordPrompt { purpose: PromptPurpose::Qr, .. } => "qr",
                                    _ => "connect",
                                };
                                app.cancel_password_prompt();
                                app.status = format!("{label}: cancelled");
                            }
                            _ if ctrl_c => {
                                let label = match &app.mode {
                                    Mode::PasswordPrompt { purpose: PromptPurpose::Qr, .. } => "qr",
                                    _ => "connect",
                                };
                                app.cancel_password_prompt();
                                app.status = format!("{label}: cancelled");
                            }
                            KeyCode::Enter => {
                                let (ssid, buffer, purpose) = match std::mem::replace(&mut app.mode, Mode::Normal) {
                                    Mode::PasswordPrompt { ssid, buffer, purpose } => (ssid, buffer, purpose),
                                    _ => unreachable!(),
                                };
                                match purpose {
                                    PromptPurpose::Connect => {
                                        start_connect(&mut app, &tx, ssid, Some(buffer), terminal)?;
                                    }
                                    PromptPurpose::Qr => {
                                        // Cache password (in-memory only) so subsequent QR or
                                        // connect skips the prompt, then render the QR locally.
                                        let security = app
                                            .networks
                                            .iter()
                                            .find(|n| n.ssid == ssid)
                                            .map(|n| n.security.clone())
                                            .unwrap_or_default();
                                        if !buffer.is_empty() {
                                            app.password_cache.insert(ssid.clone(), buffer.clone());
                                        }
                                        generate_qr(&mut app, &ssid, &security, Some(&buffer));
                                    }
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
                        KeyAction::Next => match (app.focus, app.tab) {
                            (Pane::List, _) => app.next_list(),
                            (Pane::Tabs, Tab::Connections) => app.next_conn(),
                            (Pane::Tabs, _) => {}
                        },
                        KeyAction::Prev => match (app.focus, app.tab) {
                            (Pane::List, _) => app.prev_list(),
                            (Pane::Tabs, Tab::Connections) => app.prev_conn(),
                            (Pane::Tabs, _) => {}
                        },
                        KeyAction::Rescan => {
                            if app.wifi_list_disabled() {
                                app.status = if !app.has_wifi_adapter {
                                    "rescan: no wifi adapter".into()
                                } else {
                                    "rescan: wifi disabled (press w)".into()
                                };
                            } else if app.is_scanning {
                                app.status = "already scanning…".into();
                            } else {
                                app.is_scanning = true;
                                app.status = "scanning…".into();
                                spawn_scan(tx.clone());
                            }
                        }
                        KeyAction::Connect => {
                            if app.wifi_list_disabled() {
                                app.status = "connect: wifi disabled or no adapter".into();
                            } else {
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
                                                purpose: PromptPurpose::Connect,
                                            };
                                            app.status = format!("password for {ssid}");
                                        }
                                    }
                                    None => app.status = "connect: no network selected".into(),
                                }
                            }
                        }
                        KeyAction::Forget => {
                            if app.wifi_list_disabled() {
                                app.status = "forget: wifi disabled or no adapter".into();
                            } else {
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
                        }
                        KeyAction::Qr => match app.qr_trigger() {
                            QrTrigger::NoSelection => {
                                app.status = "qr: no network selected".into();
                            }
                            QrTrigger::Generate { ssid, security, password } => {
                                generate_qr(&mut app, &ssid, &security, password.as_deref());
                            }
                            QrTrigger::Prompt { .. } => {
                                app.start_qr_prompt();
                            }
                        },
                        KeyAction::CycleTab => {
                            app.cycle_tab();
                            // Trigger eager refresh on entry.
                            if app.tab == Tab::Connections {
                                app.last_conn_refresh = None;
                            }
                        }
                        KeyAction::ToggleHelp => app.show_help = !app.show_help,
                        KeyAction::FocusList => app.focus_list(),
                        KeyAction::FocusTabs => app.focus_tabs(),
                        KeyAction::ToggleWifiRadio => {
                            if !app.has_wifi_adapter {
                                app.status = "wifi: no adapter detected".into();
                            } else {
                                let target = !app.wifi_radio_enabled.unwrap_or(false);
                                app.status = if target {
                                    "enabling wifi…".into()
                                } else {
                                    "disabling wifi…".into()
                                };
                                spawn_set_radio(tx.clone(), target);
                            }
                        }
                        KeyAction::ConnUp => {
                            if app.connections_cursor_active() {
                                if let Some(c) = app.current_conn() {
                                    let name = c.name.clone();
                                    start_conn_action(&mut app, &tx, ConnAction::Up, name);
                                } else {
                                    app.status = "up: no connection selected".into();
                                }
                            }
                        }
                        KeyAction::ConnDown => {
                            if app.connections_cursor_active() {
                                if let Some(c) = app.current_conn() {
                                    let name = c.name.clone();
                                    start_conn_action(&mut app, &tx, ConnAction::Down, name);
                                } else {
                                    app.status = "down: no connection selected".into();
                                }
                            }
                        }
                        KeyAction::ConnDelete => {
                            if app.connections_cursor_active() {
                                let target = app.current_conn().map(|c| c.name.clone());
                                match target {
                                    Some(name) => {
                                        app.status = format!("delete {name}? y/n");
                                        app.mode = Mode::ConfirmDelete { name };
                                    }
                                    None => app.status = "delete: no connection selected".into(),
                                }
                            }
                        }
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
                        if let Some(prev) = app.last_traffic_error.take() {
                            let prev_status = format!("traffic: {prev}");
                            if app.status == prev_status {
                                app.status.clear();
                            }
                        }
                    }
                    Err(e) => {
                        let msg = e.to_string();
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
                                if !app.is_scanning && !app.wifi_list_disabled() {
                                    app.is_scanning = true;
                                    spawn_scan(tx.clone());
                                }
                                // Iface may now be connected wifi → refresh kind.
                                spawn_refresh_iface(tx.clone());
                            }
                            Err(e) => app.status = format!("connect: {e}"),
                        }
                    }
                    Msg::RadioDone(Ok(state)) => {
                        let prev = app.wifi_radio_enabled;
                        app.wifi_radio_enabled = Some(state);
                        // After a toggle, set status; on pure poll, only set if changed.
                        if prev != Some(state) && prev.is_some() {
                            app.status = if state {
                                "wifi enabled".into()
                            } else {
                                "wifi disabled".into()
                            };
                        }
                        // If just enabled and we have an adapter, kick off rescan.
                        if state && app.has_wifi_adapter && !app.is_scanning {
                            app.is_scanning = true;
                            spawn_scan(tx.clone());
                        }
                        // Either direction: connected iface may have shifted
                        // (wifi up may steal default route, wifi down hands it
                        // back to ethernet). Refresh asynchronously.
                        spawn_refresh_iface(tx.clone());
                    }
                    Msg::RadioDone(Err(e)) => {
                        app.status = format!("radio: {e}");
                    }
                    Msg::ConnListDone(Ok(list)) => {
                        app.set_connections(list);
                        app.is_loading_conns = false;
                    }
                    Msg::ConnListDone(Err(e)) => {
                        app.is_loading_conns = false;
                        app.status = format!("connections: {e}");
                    }
                    Msg::ConnDone { action, name, result } => {
                        match result {
                            Ok(()) => {
                                app.status = format!("{} {}: ok", action.label(), name);
                            }
                            Err(e) => {
                                app.status = format!("{} {}: {e}", action.label(), name);
                            }
                        }
                        // Always refresh list + iface after any conn action.
                        if !app.is_loading_conns {
                            app.is_loading_conns = true;
                            app.last_conn_refresh = Some(Instant::now());
                            spawn_conn_list(tx.clone());
                        }
                        spawn_radio(tx.clone());
                        spawn_refresh_iface(tx.clone());
                    }
                    Msg::IfaceRefreshed(picked) => {
                        app.apply_iface_refresh(picked);
                    }
                }
            }
        }
    }

    Ok(())
}

fn spawn_refresh_iface(tx: mpsc::Sender<Msg>) {
    tokio::spawn(async move {
        let picked = nm::iface::detect_iface().await;
        let _ = tx.send(Msg::IfaceRefreshed(picked)).await;
    });
}

fn spawn_scan(tx: mpsc::Sender<Msg>) {
    tokio::spawn(async move {
        let res = nm::scan().await;
        let _ = tx.try_send(Msg::ScanDone(res));
    });
}

fn spawn_radio(tx: mpsc::Sender<Msg>) {
    tokio::spawn(async move {
        let res = nm::wifi_enabled().await.map_err(|e| e.to_string());
        let _ = tx.send(Msg::RadioDone(res)).await;
    });
}

fn spawn_set_radio(tx: mpsc::Sender<Msg>, target: bool) {
    tokio::spawn(async move {
        let res = match nm::set_wifi(target).await {
            Ok(()) => Ok(target),
            Err(e) => Err(e.to_string()),
        };
        let _ = tx.send(Msg::RadioDone(res)).await;
    });
}

fn spawn_conn_list(tx: mpsc::Sender<Msg>) {
    tokio::spawn(async move {
        let res = nm::list_connections().await.map_err(|e| e.to_string());
        let _ = tx.send(Msg::ConnListDone(res)).await;
    });
}

fn start_conn_action(app: &mut App, tx: &mpsc::Sender<Msg>, action: ConnAction, name: String) {
    app.status = format!("{} {name}…", action.label());
    let tx = tx.clone();
    let name_for_task = name.clone();
    tokio::spawn(async move {
        let result = match action {
            ConnAction::Up => nm::con_up(&name_for_task).await,
            ConnAction::Down => nm::con_down(&name_for_task).await,
            ConnAction::Delete => nm::con_delete(&name_for_task).await,
        }
        .map_err(|e| e.to_string());
        let _ = tx
            .send(Msg::ConnDone {
                action,
                name: name_for_task,
                result,
            })
            .await;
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

/// Generate a QR for `ssid`/`security` using `password`, update caches/status,
/// switch to the QR tab on success, and stash error text inline on failure.
fn generate_qr(app: &mut App, ssid: &str, security: &str, password: Option<&str>) {
    match qr::wifi_qr(ssid, security, password) {
        Ok(ansi) => {
            app.qr_cache = Some((ssid.to_string(), ansi));
            app.qr_error = None;
            app.tab = Tab::Qr;
            app.status = if qr::is_open(security) {
                format!("QR shown for {ssid}")
            } else {
                format!("QR shown for {ssid} (cached password)")
            };
        }
        Err(e) => {
            let s = e.to_string();
            app.qr_error = Some(s.clone());
            app.tab = Tab::Qr;
            app.status = s;
        }
    }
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
