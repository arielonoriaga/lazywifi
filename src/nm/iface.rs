use std::fs;

use tokio::process::Command;

use super::parse::split_unescaped_colons;

/// Detect the active wifi interface name.
///
/// Resolution order:
/// 1. `nmcli -t -f DEVICE,TYPE dev` first row with TYPE == `wifi`
/// 2. env `LAZYWIFI_IFACE`
/// 3. first iface in `/proc/net/dev` whose name starts with `wl`
pub async fn detect_wifi_iface() -> Option<String> {
    if let Some(name) = detect_via_nmcli().await {
        return Some(name);
    }
    if let Ok(name) = std::env::var("LAZYWIFI_IFACE") {
        let trimmed = name.trim().to_string();
        if !trimmed.is_empty() {
            return Some(trimmed);
        }
    }
    detect_via_proc_net_dev()
}

async fn detect_via_nmcli() -> Option<String> {
    let output = Command::new("nmcli")
        .args(["-t", "-f", "DEVICE,TYPE", "dev"])
        .output()
        .await
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    parse_nmcli_devices(&stdout)
}

pub fn parse_nmcli_devices(stdout: &str) -> Option<String> {
    for line in stdout.lines() {
        let fields = split_unescaped_colons(line);
        if fields.len() < 2 {
            continue;
        }
        if fields[1].trim() == "wifi" {
            let dev = fields[0].trim();
            if !dev.is_empty() {
                return Some(dev.to_string());
            }
        }
    }
    None
}

fn detect_via_proc_net_dev() -> Option<String> {
    let content = fs::read_to_string("/proc/net/dev").ok()?;
    parse_first_wl_iface(&content)
}

pub fn parse_first_wl_iface(content: &str) -> Option<String> {
    for line in content.lines() {
        let trimmed = line.trim_start();
        let Some((name, _)) = trimmed.split_once(':') else {
            continue;
        };
        let name = name.trim();
        if name.starts_with("wl") {
            return Some(name.to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nmcli_devices_picks_first_wifi() {
        let s = "lo:loopback\neth0:ethernet\nwlan0:wifi\nwlan1:wifi\n";
        assert_eq!(parse_nmcli_devices(s).as_deref(), Some("wlan0"));
    }

    #[test]
    fn nmcli_devices_none_when_no_wifi() {
        let s = "lo:loopback\neth0:ethernet\n";
        assert!(parse_nmcli_devices(s).is_none());
    }

    #[test]
    fn proc_net_dev_finds_wl_iface() {
        let s = "Inter-|...\n face |...\n   lo: 0\n  eth0: 0\n  wlp3s0: 0\n";
        assert_eq!(parse_first_wl_iface(s).as_deref(), Some("wlp3s0"));
    }
}
