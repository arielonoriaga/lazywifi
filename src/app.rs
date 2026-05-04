use std::collections::{HashMap, VecDeque};
use std::time::Instant;

use crate::nm::{ConnProfile, IfaceKind, Network, SavedProfile};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptPurpose {
    Connect,
    Qr,
}

#[derive(Debug, Clone)]
pub enum Mode {
    Normal,
    PasswordPrompt {
        ssid: String,
        buffer: String,
        purpose: PromptPurpose,
    },
    /// Yes/no overlay for destructive connection profile actions.
    ConfirmDelete { name: String },
}

/// Outcome of pressing the QR key on the currently selected network.
/// Pure state classification — caller performs the I/O (render or prompt).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QrTrigger {
    NoSelection,
    Generate {
        ssid: String,
        security: String,
        password: Option<String>,
    },
    Prompt {
        ssid: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    List,
    Tabs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Details,
    Connections,
    Qr,
    Traffic,
    Logs,
}

impl Tab {
    pub const ALL: &'static [Tab] = &[
        Tab::Details,
        Tab::Connections,
        Tab::Qr,
        Tab::Traffic,
        Tab::Logs,
    ];

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|t| *t == self).unwrap()
    }

    pub fn next(self) -> Self {
        Self::ALL[(self.index() + 1) % Self::ALL.len()]
    }

    pub fn title(self) -> &'static str {
        match self {
            Tab::Details => "Info",
            Tab::Connections => "Connections",
            Tab::Qr => "QR",
            Tab::Traffic => "Traffic",
            Tab::Logs => "Logs",
        }
    }
}

/// Cap on traffic history ring buffer. 60 samples × 250ms tick = 15s window.
pub const TRAFFIC_HISTORY_CAP: usize = 60;

pub struct App {
    pub networks: Vec<Network>,
    pub selected: usize,
    pub tab: Tab,
    pub status: String,
    pub show_help: bool,
    pub is_scanning: bool,
    pub traffic: crate::traffic::TrafficSampler,
    pub traffic_last: crate::traffic::TrafficStats,
    pub traffic_history: VecDeque<(u64, u64)>,
    pub qr_cache: Option<(String, String)>,
    /// Last QR generation error for inline render in QR pane. Cleared on
    /// successful generation or when user navigates to a different SSID.
    pub qr_error: Option<String>,
    pub mode: Mode,
    pub is_connecting: bool,
    pub saved_profiles: Vec<SavedProfile>,
    /// In-memory only; lost on app exit. v1 acceptable — no persistent
    /// secret store. Populated when user enters a password and connect
    /// succeeds, used by QR generation for protected networks.
    pub password_cache: HashMap<String, String>,
    /// Last traffic error string (for L2: only stomp status on transitions).
    pub last_traffic_error: Option<String>,
    pub focus: Pane,
    pub tick_count: u64,
    pub ascii_mode: bool,

    // --- E1-E3 wifi radio + adapter ---
    pub wifi_radio_enabled: Option<bool>,
    pub has_wifi_adapter: bool,

    // --- E4 iface ---
    pub iface_name: Option<String>,
    pub iface_kind: IfaceKind,

    // --- E5-E8 connections pane ---
    /// Selection cursor for `Tab::Connections`. Note: cursor follows the focused
    /// TAB, not a separate Pane variant — when tab == Connections and Pane::Tabs
    /// is focused, j/k drive `conn_selected`; otherwise they drive `selected`.
    pub conn_selected: usize,
    pub connections: Vec<ConnProfile>,
    pub is_loading_conns: bool,
    pub last_conn_refresh: Option<Instant>,
}

impl App {
    pub fn new() -> Self {
        Self::with_traffic(crate::traffic::TrafficSampler::without_iface())
    }

    pub fn with_traffic(traffic: crate::traffic::TrafficSampler) -> Self {
        Self {
            networks: Vec::new(),
            selected: 0,
            tab: Tab::Details,
            status: String::new(),
            show_help: false,
            is_scanning: false,
            traffic,
            traffic_last: crate::traffic::TrafficStats::default(),
            traffic_history: VecDeque::with_capacity(TRAFFIC_HISTORY_CAP),
            qr_cache: None,
            qr_error: None,
            mode: Mode::Normal,
            is_connecting: false,
            saved_profiles: Vec::new(),
            password_cache: HashMap::new(),
            last_traffic_error: None,
            focus: Pane::List,
            tick_count: 0,
            ascii_mode: std::env::var("LAZYWIFI_ASCII")
                .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
                .unwrap_or(false),
            wifi_radio_enabled: None,
            has_wifi_adapter: true,
            iface_name: None,
            iface_kind: IfaceKind::Other,
            conn_selected: 0,
            connections: Vec::new(),
            is_loading_conns: false,
            last_conn_refresh: None,
        }
    }

    /// Mem-replace the password prompt out of `app.mode`, then explicitly
    /// clear the extracted buffer so the cleared bytes apply to the actual
    /// allocation rather than a no-op on a value about to be dropped wholesale.
    pub fn cancel_password_prompt(&mut self) {
        if let Mode::PasswordPrompt { mut buffer, .. } =
            std::mem::replace(&mut self.mode, Mode::Normal)
        {
            buffer.clear();
            drop(buffer);
        }
    }

    /// Drop a `ConfirmDelete` modal back to `Normal`. No-op for other modes.
    pub fn cancel_confirm_delete(&mut self) {
        if matches!(self.mode, Mode::ConfirmDelete { .. }) {
            self.mode = Mode::Normal;
        }
    }

    /// Pure helper: classify the QR keypress outcome without mutating state.
    /// `Generate` for open networks or those with a cached password;
    /// `Prompt` for protected networks lacking cached password;
    /// `NoSelection` when the wifi list cursor points at nothing.
    pub fn qr_trigger(&self) -> QrTrigger {
        let Some(n) = self.current() else {
            return QrTrigger::NoSelection;
        };
        let ssid = n.ssid.clone();
        let security = n.security.clone();
        if crate::qr::is_open(&security) {
            return QrTrigger::Generate { ssid, security, password: None };
        }
        match self.password_cache.get(&ssid).cloned() {
            Some(pw) if !pw.is_empty() => QrTrigger::Generate {
                ssid,
                security,
                password: Some(pw),
            },
            _ => QrTrigger::Prompt { ssid },
        }
    }

    /// Enter `Mode::PasswordPrompt` for the QR flow. No-op if list is empty.
    pub fn start_qr_prompt(&mut self) {
        if let Some(n) = self.current() {
            let ssid = n.ssid.clone();
            self.mode = Mode::PasswordPrompt {
                ssid: ssid.clone(),
                buffer: String::new(),
                purpose: PromptPurpose::Qr,
            };
            self.status = format!("password for QR — {ssid}");
        }
    }

    pub fn set_networks(&mut self, list: Vec<Network>) {
        let prev_ssid = self.networks.get(self.selected).map(|n| n.ssid.clone());
        self.networks = list;
        match prev_ssid.and_then(|ssid| self.networks.iter().position(|n| n.ssid == ssid)) {
            Some(idx) => self.selected = idx,
            None => {
                if self.selected >= self.networks.len() {
                    self.selected = self.networks.len().saturating_sub(1);
                }
            }
        }
    }

    /// True when j/k should drive the connections cursor (focused on Connections tab).
    pub fn connections_cursor_active(&self) -> bool {
        self.tab == Tab::Connections && self.focus == Pane::Tabs
    }

    pub fn next_list(&mut self) {
        if self.networks.is_empty() {
            return;
        }
        self.selected = (self.selected + 1) % self.networks.len();
        self.qr_error = None;
    }

    pub fn prev_list(&mut self) {
        if self.networks.is_empty() {
            return;
        }
        if self.selected == 0 {
            self.selected = self.networks.len() - 1;
        } else {
            self.selected -= 1;
        }
        self.qr_error = None;
    }

    pub fn next_conn(&mut self) {
        if self.connections.is_empty() {
            return;
        }
        self.conn_selected = (self.conn_selected + 1) % self.connections.len();
    }

    pub fn prev_conn(&mut self) {
        if self.connections.is_empty() {
            return;
        }
        if self.conn_selected == 0 {
            self.conn_selected = self.connections.len() - 1;
        } else {
            self.conn_selected -= 1;
        }
    }

    pub fn cycle_tab(&mut self) {
        self.tab = self.tab.next();
    }

    pub fn current(&self) -> Option<&Network> {
        self.networks.get(self.selected)
    }

    pub fn current_conn(&self) -> Option<&ConnProfile> {
        self.connections.get(self.conn_selected)
    }

    pub fn focus_list(&mut self) {
        self.focus = Pane::List;
    }

    pub fn focus_tabs(&mut self) {
        self.focus = Pane::Tabs;
    }

    pub fn set_connections(&mut self, list: Vec<ConnProfile>) {
        let prev_name = self
            .connections
            .get(self.conn_selected)
            .map(|c| c.name.clone());
        self.connections = list;
        match prev_name.and_then(|n| self.connections.iter().position(|c| c.name == n)) {
            Some(idx) => self.conn_selected = idx,
            None => {
                if self.conn_selected >= self.connections.len() {
                    self.conn_selected = self.connections.len().saturating_sub(1);
                }
            }
        }
    }

    /// True if the wifi list/scan should be suppressed (no adapter, or radio off).
    pub fn wifi_list_disabled(&self) -> bool {
        !self.has_wifi_adapter || self.wifi_radio_enabled == Some(false)
    }

    /// Pure state transition: apply a freshly-detected iface (or absence).
    /// Swaps traffic sampler only when the iface name actually changes,
    /// avoiding a mid-stream baseline reset on no-op refreshes.
    pub fn apply_iface_refresh(&mut self, picked: Option<crate::nm::iface::PickedIface>) {
        match picked {
            Some(p) => {
                let changed = self.iface_name.as_deref() != Some(p.name.as_str());
                self.iface_name = Some(p.name.clone());
                self.iface_kind = p.kind;
                if changed {
                    self.traffic = crate::traffic::TrafficSampler::new(p.name);
                }
            }
            None => {
                let changed = self.iface_name.is_some();
                self.iface_name = None;
                self.iface_kind = IfaceKind::Other;
                if changed {
                    self.traffic = crate::traffic::TrafficSampler::without_iface();
                }
            }
        }
    }

    /// Push a sample into the traffic ring buffer, evicting oldest beyond cap.
    /// Invariant: `traffic_history.len() <= TRAFFIC_HISTORY_CAP` after call.
    pub fn push_traffic_sample(&mut self, rx_bps: u64, tx_bps: u64) {
        if self.traffic_history.len() == TRAFFIC_HISTORY_CAP {
            self.traffic_history.pop_front();
        }
        self.traffic_history.push_back((rx_bps, tx_bps));
    }
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn net(ssid: &str) -> Network {
        Network {
            ssid: ssid.into(),
            signal: 50,
            security: "WPA2".into(),
            in_use: false,
            saved: None,
        }
    }

    #[test]
    fn tab_index_roundtrip() {
        for t in Tab::ALL {
            assert_eq!(Tab::ALL[t.index()], *t);
        }
    }

    #[test]
    fn tab_next_wraps() {
        let mut t = Tab::Details;
        for _ in 0..Tab::ALL.len() {
            t = t.next();
        }
        assert_eq!(t, Tab::Details);
    }

    #[test]
    fn set_networks_preserves_selection_by_ssid() {
        let mut app = App::new();
        app.networks = vec![net("A"), net("B"), net("C")];
        app.selected = 1; // B

        app.set_networks(vec![net("Z"), net("A"), net("B")]);
        assert_eq!(app.selected, 2);
        assert_eq!(app.networks[app.selected].ssid, "B");
    }

    #[test]
    fn set_networks_clamps_when_ssid_gone() {
        let mut app = App::new();
        app.networks = vec![net("A"), net("B"), net("C")];
        app.selected = 2; // C

        app.set_networks(vec![net("X"), net("Y")]);
        assert_eq!(app.selected, 1);
    }

    #[test]
    fn traffic_history_caps_at_60() {
        let mut app = App::new();
        for i in 0..200u64 {
            app.push_traffic_sample(i, i * 2);
        }
        assert!(app.traffic_history.len() <= TRAFFIC_HISTORY_CAP);
        assert_eq!(app.traffic_history.len(), TRAFFIC_HISTORY_CAP);
        // newest preserved (oldest evicted)
        assert_eq!(app.traffic_history.back(), Some(&(199u64, 398u64)));
    }

    #[test]
    fn focus_toggles() {
        let mut app = App::new();
        assert_eq!(app.focus, Pane::List);
        app.focus_tabs();
        assert_eq!(app.focus, Pane::Tabs);
        app.focus_list();
        assert_eq!(app.focus, Pane::List);
    }

    #[test]
    fn connections_cursor_active_only_when_tab_focused() {
        let mut app = App::new();
        app.tab = Tab::Connections;
        assert!(!app.connections_cursor_active());
        app.focus_tabs();
        assert!(app.connections_cursor_active());
        app.tab = Tab::Details;
        assert!(!app.connections_cursor_active());
    }

    #[test]
    fn next_drives_conn_cursor_when_active() {
        let mut app = App::new();
        app.tab = Tab::Connections;
        app.focus_tabs();
        app.connections = vec![
            ConnProfile {
                name: "A".into(),
                kind: "vpn".into(),
                device: String::new(),
                state: crate::nm::ConnState::Deactivated,
            },
            ConnProfile {
                name: "B".into(),
                kind: "vpn".into(),
                device: String::new(),
                state: crate::nm::ConnState::Deactivated,
            },
        ];
        app.next_conn();
        assert_eq!(app.conn_selected, 1);
        assert_eq!(app.selected, 0);
        app.next_conn();
        assert_eq!(app.conn_selected, 0);
    }

    #[test]
    fn next_list_wraps() {
        let mut app = App::new();
        app.networks = vec![net("A"), net("B")];
        app.next_list();
        assert_eq!(app.selected, 1);
        app.next_list();
        assert_eq!(app.selected, 0);
        app.prev_list();
        assert_eq!(app.selected, 1);
    }

    #[test]
    fn apply_iface_refresh_swaps_sampler_when_name_changes() {
        let mut app = App::new();
        app.iface_name = Some("wlan0".into());
        app.iface_kind = IfaceKind::Wifi;
        // Same name → no swap, kind preserved.
        app.apply_iface_refresh(Some(crate::nm::iface::PickedIface {
            name: "wlan0".into(),
            kind: IfaceKind::Wifi,
        }));
        assert_eq!(app.iface_name.as_deref(), Some("wlan0"));
        assert_eq!(app.iface_kind, IfaceKind::Wifi);

        // Name change → swap to ethernet.
        app.apply_iface_refresh(Some(crate::nm::iface::PickedIface {
            name: "eth0".into(),
            kind: IfaceKind::Ethernet,
        }));
        assert_eq!(app.iface_name.as_deref(), Some("eth0"));
        assert_eq!(app.iface_kind, IfaceKind::Ethernet);

        // None → cleared.
        app.apply_iface_refresh(None);
        assert!(app.iface_name.is_none());
        assert_eq!(app.iface_kind, IfaceKind::Other);
    }

    #[test]
    fn qr_trigger_no_selection_when_list_empty() {
        let app = App::new();
        assert_eq!(app.qr_trigger(), QrTrigger::NoSelection);
    }

    #[test]
    fn qr_trigger_generate_for_open_network() {
        let mut app = App::new();
        app.networks = vec![Network {
            ssid: "open".into(),
            signal: 80,
            security: "".into(),
            in_use: false,
            saved: None,
        }];
        match app.qr_trigger() {
            QrTrigger::Generate { ssid, password, .. } => {
                assert_eq!(ssid, "open");
                assert!(password.is_none());
            }
            other => panic!("expected Generate, got {other:?}"),
        }
    }

    #[test]
    fn qr_trigger_prompt_for_protected_no_cache() {
        let mut app = App::new();
        app.networks = vec![net("locked")];
        match app.qr_trigger() {
            QrTrigger::Prompt { ssid } => assert_eq!(ssid, "locked"),
            other => panic!("expected Prompt, got {other:?}"),
        }
    }

    #[test]
    fn qr_trigger_generate_for_protected_with_cached_password() {
        let mut app = App::new();
        app.networks = vec![net("home")];
        app.password_cache.insert("home".into(), "hunter2".into());
        match app.qr_trigger() {
            QrTrigger::Generate { ssid, password, .. } => {
                assert_eq!(ssid, "home");
                assert_eq!(password.as_deref(), Some("hunter2"));
            }
            other => panic!("expected Generate, got {other:?}"),
        }
    }

    #[test]
    fn start_qr_prompt_transitions_to_password_prompt_with_qr_purpose() {
        let mut app = App::new();
        app.networks = vec![net("locked")];
        app.start_qr_prompt();
        match &app.mode {
            Mode::PasswordPrompt { ssid, buffer, purpose } => {
                assert_eq!(ssid, "locked");
                assert!(buffer.is_empty());
                assert_eq!(*purpose, PromptPurpose::Qr);
            }
            other => panic!("expected PasswordPrompt(Qr), got {other:?}"),
        }
    }

    #[test]
    fn start_qr_prompt_noop_on_empty_list() {
        let mut app = App::new();
        app.start_qr_prompt();
        assert!(matches!(app.mode, Mode::Normal));
    }

    #[test]
    fn cancel_password_prompt_clears_qr_purpose_too() {
        let mut app = App::new();
        app.mode = Mode::PasswordPrompt {
            ssid: "x".into(),
            buffer: "abc".into(),
            purpose: PromptPurpose::Qr,
        };
        app.cancel_password_prompt();
        assert!(matches!(app.mode, Mode::Normal));
    }

    #[test]
    fn cancel_confirm_delete_returns_to_normal() {
        let mut app = App::new();
        app.mode = Mode::ConfirmDelete { name: "foo".into() };
        app.cancel_confirm_delete();
        assert!(matches!(app.mode, Mode::Normal));
    }
}
