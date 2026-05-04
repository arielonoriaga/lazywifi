use std::collections::{HashMap, VecDeque};

use crate::nm::{Network, SavedProfile};

#[derive(Debug, Clone)]
pub enum Mode {
    Normal,
    PasswordPrompt { ssid: String, buffer: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    List,
    Tabs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Details,
    Qr,
    Traffic,
    Logs,
}

impl Tab {
    pub const ALL: &'static [Tab] = &[Tab::Details, Tab::Qr, Tab::Traffic, Tab::Logs];

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|t| *t == self).unwrap()
    }

    pub fn next(self) -> Self {
        Self::ALL[(self.index() + 1) % Self::ALL.len()]
    }

    pub fn title(self) -> &'static str {
        match self {
            Tab::Details => "Details",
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

    pub fn next(&mut self) {
        if self.networks.is_empty() {
            return;
        }
        self.selected = (self.selected + 1) % self.networks.len();
    }

    pub fn prev(&mut self) {
        if self.networks.is_empty() {
            return;
        }
        if self.selected == 0 {
            self.selected = self.networks.len() - 1;
        } else {
            self.selected -= 1;
        }
    }

    pub fn cycle_tab(&mut self) {
        self.tab = self.tab.next();
    }

    pub fn current(&self) -> Option<&Network> {
        self.networks.get(self.selected)
    }

    pub fn focus_list(&mut self) {
        self.focus = Pane::List;
    }

    pub fn focus_tabs(&mut self) {
        self.focus = Pane::Tabs;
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
}
