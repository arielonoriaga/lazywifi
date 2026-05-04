use anyhow::{anyhow, Result};
use tokio::process::Command;

use super::parse::parse_wifi_list;
use super::Network;

pub async fn scan() -> Result<Vec<Network>> {
    let output = Command::new("nmcli")
        .args(["-t", "-f", "IN-USE,SSID,SIGNAL,SECURITY", "dev", "wifi", "list"])
        .output()
        .await
        .map_err(|e| anyhow!("failed to spawn nmcli: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(anyhow!(
            "nmcli dev wifi list failed (status {:?}): {}",
            output.status.code(),
            stderr.trim()
        ));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(parse_wifi_list(&stdout))
}
