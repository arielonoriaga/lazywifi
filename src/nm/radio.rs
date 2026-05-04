use anyhow::{anyhow, Result};
use tokio::process::Command;

/// Query NetworkManager wifi radio state.
///
/// Uses `nmcli -t radio wifi` which prints `enabled` or `disabled`.
pub async fn wifi_enabled() -> Result<bool> {
    let output = Command::new("nmcli")
        .args(["-t", "radio", "wifi"])
        .output()
        .await
        .map_err(|e| anyhow!("failed to spawn nmcli: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(anyhow!("nmcli radio wifi failed: {}", stderr.trim()));
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    parse_radio_status(&stdout)
}

/// Toggle the wifi radio. Equivalent to `nmcli radio wifi on|off`.
pub async fn set_wifi(enabled: bool) -> Result<()> {
    let arg = if enabled { "on" } else { "off" };
    let output = Command::new("nmcli")
        .args(["radio", "wifi", arg])
        .output()
        .await
        .map_err(|e| anyhow!("failed to spawn nmcli: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(anyhow!("nmcli radio wifi {arg} failed: {}", stderr.trim()));
    }
    Ok(())
}

/// Pure parser for `nmcli -t radio wifi` output.
pub fn parse_radio_status(stdout: &str) -> Result<bool> {
    match stdout.trim() {
        "enabled" => Ok(true),
        "disabled" => Ok(false),
        other => Err(anyhow!("unexpected radio status: {other:?}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_enabled() {
        assert!(parse_radio_status("enabled\n").unwrap());
        assert!(parse_radio_status("enabled").unwrap());
    }

    #[test]
    fn parses_disabled() {
        assert!(!parse_radio_status("disabled\n").unwrap());
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_radio_status("yes").is_err());
        assert!(parse_radio_status("").is_err());
    }
}
