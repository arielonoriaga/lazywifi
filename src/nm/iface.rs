use std::fs;

use tokio::process::Command;

use super::parse::split_unescaped_colons;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IfaceKind {
    Wifi,
    Ethernet,
    Other,
}

impl IfaceKind {
    pub fn from_nmcli_type(s: &str) -> Self {
        match s {
            "wifi" | "802-11-wireless" => IfaceKind::Wifi,
            "ethernet" | "802-3-ethernet" => IfaceKind::Ethernet,
            _ => IfaceKind::Other,
        }
    }

    pub fn from_proc_name(name: &str) -> Self {
        if name.starts_with("wl") {
            IfaceKind::Wifi
        } else if name.starts_with("en") || name.starts_with("eth") {
            IfaceKind::Ethernet
        } else {
            IfaceKind::Other
        }
    }
}

#[derive(Debug, Clone)]
pub struct PickedIface {
    pub name: String,
    pub kind: IfaceKind,
}

/// Detect a wifi-only iface (legacy entrypoint kept for callers that still want
/// strictly wifi). Prefer [`detect_iface`] which returns kind too and falls
/// back to ethernet/other for traffic display.
#[allow(dead_code)]
pub async fn detect_wifi_iface() -> Option<String> {
    detect_iface().await.and_then(|p| {
        if p.kind == IfaceKind::Wifi {
            Some(p.name)
        } else {
            None
        }
    })
}

/// Detect the best iface for traffic display.
///
/// Resolution order:
/// 1. env `LAZYWIFI_IFACE` (user override; assumed wifi unless name suggests else)
/// 2. nmcli connected device of any TYPE — wifi > ethernet > other
/// 3. nmcli first usable wifi (legacy fallback)
/// 4. /proc/net/dev wl* (wifi)
/// 5. /proc/net/dev en*/eth* (ethernet)
pub async fn detect_iface() -> Option<PickedIface> {
    if let Ok(name) = std::env::var("LAZYWIFI_IFACE") {
        let trimmed = name.trim().to_string();
        if !trimmed.is_empty() {
            let kind = IfaceKind::from_proc_name(&trimmed);
            return Some(PickedIface { name: trimmed, kind });
        }
    }
    if let Some(picked) = detect_via_nmcli().await {
        return Some(picked);
    }
    detect_via_proc_net_dev()
}

async fn detect_via_nmcli() -> Option<PickedIface> {
    let output = Command::new("nmcli")
        .args(["-t", "-f", "DEVICE,TYPE,STATE", "dev"])
        .output()
        .await
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    pick_connected(&stdout).or_else(|| {
        // legacy fallback: first usable wifi by old rules
        parse_nmcli_devices(&stdout).map(|name| PickedIface { name, kind: IfaceKind::Wifi })
    })
}

/// Pure: pick the best CONNECTED device. Wifi > Ethernet > Other.
/// State must be `connected`.
pub fn pick_connected(stdout: &str) -> Option<PickedIface> {
    let mut best: Option<PickedIface> = None;
    for line in stdout.lines() {
        let fields = split_unescaped_colons(line);
        if fields.len() < 3 {
            continue;
        }
        let dev = fields[0].trim();
        let kind = IfaceKind::from_nmcli_type(fields[1].trim());
        let state = fields[2].trim();
        if state != "connected" || dev.is_empty() {
            continue;
        }
        let cand = PickedIface { name: dev.to_string(), kind };
        match (&best, kind) {
            (None, _) => best = Some(cand),
            (Some(b), IfaceKind::Wifi) if b.kind != IfaceKind::Wifi => best = Some(cand),
            (Some(b), IfaceKind::Ethernet) if b.kind == IfaceKind::Other => best = Some(cand),
            _ => {}
        }
    }
    best
}

/// Pure: legacy wifi-first picker — first wifi with usable state.
/// Skip `unavailable` (radio off / rfkill) and `unmanaged`.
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

/// True iff nmcli reports any device with TYPE == wifi.
pub fn has_wifi_adapter(stdout: &str) -> bool {
    for line in stdout.lines() {
        let fields = split_unescaped_colons(line);
        if fields.len() < 2 {
            continue;
        }
        if IfaceKind::from_nmcli_type(fields[1].trim()) == IfaceKind::Wifi {
            return true;
        }
    }
    false
}

/// Async wrapper: query nmcli for a wifi adapter presence.
/// Falls back to /proc/net/dev wl* probe on error.
pub async fn detect_has_wifi_adapter() -> bool {
    if let Ok(out) = Command::new("nmcli")
        .args(["-t", "-f", "DEVICE,TYPE", "dev"])
        .output()
        .await
    {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout);
            return has_wifi_adapter(&s);
        }
    }
    if let Ok(content) = fs::read_to_string("/proc/net/dev") {
        return parse_first_wl_iface(&content).is_some();
    }
    false
}

fn detect_via_proc_net_dev() -> Option<PickedIface> {
    let content = fs::read_to_string("/proc/net/dev").ok()?;
    if let Some(name) = parse_first_wl_iface(&content) {
        return Some(PickedIface { name, kind: IfaceKind::Wifi });
    }
    if let Some(name) = parse_first_en_iface(&content) {
        return Some(PickedIface { name, kind: IfaceKind::Ethernet });
    }
    None
}

pub fn parse_first_wl_iface(content: &str) -> Option<String> {
    parse_first_named_iface(content, |n| n.starts_with("wl"))
}

pub fn parse_first_en_iface(content: &str) -> Option<String> {
    parse_first_named_iface(content, |n| n.starts_with("en") || n.starts_with("eth"))
}

fn parse_first_named_iface(content: &str, pred: impl Fn(&str) -> bool) -> Option<String> {
    for line in content.lines() {
        let trimmed = line.trim_start();
        let Some((name, _)) = trimmed.split_once(':') else {
            continue;
        };
        let name = name.trim();
        if pred(name) {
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

    #[test]
    fn pick_connected_prefers_wifi_over_ethernet() {
        let s = "eth0:ethernet:connected\nwlan0:wifi:connected\n";
        let p = pick_connected(s).unwrap();
        assert_eq!(p.name, "wlan0");
        assert_eq!(p.kind, IfaceKind::Wifi);
    }

    #[test]
    fn pick_connected_falls_back_to_ethernet() {
        let s = "eth0:ethernet:connected\nwlan0:wifi:disconnected\n";
        let p = pick_connected(s).unwrap();
        assert_eq!(p.name, "eth0");
        assert_eq!(p.kind, IfaceKind::Ethernet);
    }

    #[test]
    fn pick_connected_skips_disconnected() {
        let s = "eth0:ethernet:disconnected\nwlan0:wifi:disconnected\n";
        assert!(pick_connected(s).is_none());
    }

    #[test]
    fn pick_connected_other_when_only_other() {
        let s = "tun0:tun:connected\n";
        let p = pick_connected(s).unwrap();
        assert_eq!(p.kind, IfaceKind::Other);
    }

    #[test]
    fn has_wifi_adapter_detects() {
        assert!(has_wifi_adapter("eth0:ethernet:connected\nwlan0:wifi:disconnected\n"));
        assert!(!has_wifi_adapter("eth0:ethernet:connected\nlo:loopback:unmanaged\n"));
    }

    #[test]
    fn from_proc_name_classifies() {
        assert_eq!(IfaceKind::from_proc_name("wlan0"), IfaceKind::Wifi);
        assert_eq!(IfaceKind::from_proc_name("wlp3s0"), IfaceKind::Wifi);
        assert_eq!(IfaceKind::from_proc_name("eth0"), IfaceKind::Ethernet);
        assert_eq!(IfaceKind::from_proc_name("enp0s31f6"), IfaceKind::Ethernet);
        assert_eq!(IfaceKind::from_proc_name("tun0"), IfaceKind::Other);
        assert_eq!(IfaceKind::from_proc_name("lo"), IfaceKind::Other);
    }

    #[test]
    fn parse_first_en_iface_works() {
        let s = "  lo: 0\n  enp0s31f6: 0\n  wlp3s0: 0\n";
        assert_eq!(parse_first_en_iface(s).as_deref(), Some("enp0s31f6"));
    }
}
