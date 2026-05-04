pub mod connect;
pub mod parse;
pub mod scan;

pub use scan::scan;

#[derive(Debug, Clone)]
pub struct Network {
    pub ssid: String,
    pub signal: u8,
    pub security: String,
    pub in_use: bool,
    #[allow(dead_code)]
    pub saved: bool,
}
