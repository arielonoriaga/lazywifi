pub mod connect;
pub mod iface;
pub mod parse;
pub mod saved;
pub mod scan;

pub use connect::{connect, forget};
pub use scan::scan;

#[derive(Debug, Clone)]
pub struct Network {
    pub ssid: String,
    pub signal: u8,
    pub security: String,
    pub in_use: bool,
    pub saved: Option<bool>,
}
