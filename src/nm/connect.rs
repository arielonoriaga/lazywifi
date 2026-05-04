use anyhow::{anyhow, Result};

pub async fn connect(_ssid: &str, _password: Option<&str>) -> Result<()> {
    // TODO: nmcli dev wifi connect <ssid> password <pwd>
    Err(anyhow!("nm::connect not implemented"))
}

#[allow(dead_code)]
pub async fn disconnect(_ssid: &str) -> Result<()> {
    // TODO: nmcli con down <ssid>
    Err(anyhow!("nm::disconnect not implemented"))
}

pub async fn forget(_ssid: &str) -> Result<()> {
    // TODO: nmcli con delete <ssid>
    Err(anyhow!("nm::forget not implemented"))
}
