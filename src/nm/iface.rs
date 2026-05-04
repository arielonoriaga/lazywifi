use std::fs;

use tokio::process::Command;

use super::parse::split_unescaped_colons;

/// Detect the active wifi interface name.
///
/// Resolution order:
/// 1. env `LAZYWIFI_IFACE` (user override always wins)
/// 2. `nmcli -t -f DEVICE,TYPE,STATE dev` first row with TYPE == `wifi` whose
///    STATE is not `unavailable` or `unmanaged` (skip dead radios; keep
///    `disconnected` since that's a legit, just-not-connected state).
/// 3. first iface in `/proc/net/dev` whose name starts with `wl`
pub async fn detect_wifi_iface() -> Option<String> {
    if let Ok(name) = std::env::var("LAZYWIFI_IFACE") {
        let trimmed = name.trim().to_string();
        if !trimmed.is_empty() {
            return Some(trimmed);
        }
    }
    if let Some(name) = detect_via_nmcli().await {
        return Some(name);
    }
    detect_via_proc_net_dev()
}

async fn detect_via_nmcli() -> Option<String> {
    let output = Command::new("nmcli")
        .args(["-t", "-f", "DEVICE,TYPE,STATE", "dev"])
        .output()
        .await
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    parse_nmcli_devices(&stdout)
}

/// Pure: pick first `wifi` device whose STATE is usable.
/// Skip `unavailable` (radio off / rfkill) and `unmanaged` (NM not in charge).
/// Keep `disconnected`, `connecting`, `connected`.
pub fn parse_nmcli_devices(stdout: &str) -> Option<String> {
    for line in stdout.lines() {
        let fields = split_unescaped_colons(line);
        if fields.len() < 3 {
            continue;
        }
        if fields[1].trim() != "wifi" {
            continue;
        }
        let state = fields[2].trim();
        if state == "unavailable" || state == "unmanaged" {
            continue;
        }
        let dev = fields[0].trim();
        if !dev.is_empty() {
            return Some(dev.to_string());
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
    fn nmcli_devices_picks_first_usable_wifi() {
        let s = "lo:loopback:unmanaged\neth0:ethernet:connected\nwlan0:wifi:disconnected\nwlan1:wifi:connected\n";
        assert_eq!(parse_nmcli_devices(s).as_deref(), Some("wlan0"));
    }

    #[test]
    fn nmcli_devices_skips_unavailable() {
        let s = "wlan0:wifi:unavailable\nwlan1:wifi:disconnected\n";
        assert_eq!(parse_nmcli_devices(s).as_deref(), Some("wlan1"));
    }

    #[test]
    fn nmcli_devices_skips_unmanaged() {
        let s = "wlan0:wifi:unmanaged\nwlan1:wifi:connected\n";
        assert_eq!(parse_nmcli_devices(s).as_deref(), Some("wlan1"));
    }

    #[test]
    fn nmcli_devices_none_when_all_dead() {
        let s = "wlan0:wifi:unavailable\nwlan1:wifi:unmanaged\n";
        assert!(parse_nmcli_devices(s).is_none());
    }

    #[test]
    fn nmcli_devices_none_when_no_wifi() {
        let s = "lo:loopback:unmanaged\neth0:ethernet:connected\n";
        assert!(parse_nmcli_devices(s).is_none());
    }

    #[test]
    fn proc_net_dev_finds_wl_iface() {
        let s = "Inter-|...\n face |...\n   lo: 0\n  eth0: 0\n  wlp3s0: 0\n";
        assert_eq!(parse_first_wl_iface(s).as_deref(), Some("wlp3s0"));
    }
}
