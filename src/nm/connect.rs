use anyhow::Result;

#[allow(dead_code)]
pub async fn connect(_ssid: &str, _password: Option<&str>) -> Result<()> {
    // TODO: nmcli dev wifi connect <ssid> password <pwd>
    Ok(())
}

#[allow(dead_code)]
pub async fn disconnect(_ssid: &str) -> Result<()> {
    // TODO: nmcli con down <ssid>
    Ok(())
}

#[allow(dead_code)]
pub async fn forget(_ssid: &str) -> Result<()> {
    // TODO: nmcli con delete <ssid>
    Ok(())
}
