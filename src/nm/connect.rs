use anyhow::{anyhow, Result};
use tokio::process::Command;

pub async fn connect(ssid: &str, password: Option<&str>) -> Result<()> {
    let mut cmd = Command::new("nmcli");
    cmd.args(["dev", "wifi", "connect", ssid]);
    if let Some(pw) = password {
        cmd.arg("password").arg(pw);
    }
    let output = cmd
        .output()
        .await
        .map_err(|e| anyhow!("failed to spawn nmcli: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(anyhow!("nmcli connect failed: {}", stderr.trim()));
    }
    Ok(())
}

#[allow(dead_code)]
pub async fn disconnect(_ssid: &str) -> Result<()> {
    // TODO: nmcli con down <ssid>
    Err(anyhow!("nm::disconnect not implemented"))
}

/// Delete a saved NM profile by connection NAME (not SSID — caller resolves
/// the NAME from the saved-profile list, since they may diverge after rename).
pub async fn forget(name: &str) -> Result<()> {
    let output = Command::new("nmcli")
        .args(["con", "delete", name])
        .output()
        .await
        .map_err(|e| anyhow!("failed to spawn nmcli: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(anyhow!("nmcli con delete failed: {}", stderr.trim()));
    }
    Ok(())
}
