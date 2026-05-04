use crate::nm::Network;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Details,
    Qr,
    Traffic,
    Logs,
}

impl Tab {
    pub fn next(self) -> Self {
        match self {
            Tab::Details => Tab::Qr,
            Tab::Qr => Tab::Traffic,
            Tab::Traffic => Tab::Logs,
            Tab::Logs => Tab::Details,
        }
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

pub struct App {
    pub networks: Vec<Network>,
    pub selected: usize,
    pub tab: Tab,
    pub status: String,
    pub show_help: bool,
}

impl App {
    pub fn new() -> Self {
        Self {
            networks: Vec::new(),
            selected: 0,
            tab: Tab::Details,
            status: String::new(),
            show_help: false,
        }
    }

    pub fn set_networks(&mut self, list: Vec<Network>) {
        self.networks = list;
        if self.selected >= self.networks.len() {
            self.selected = self.networks.len().saturating_sub(1);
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
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}
