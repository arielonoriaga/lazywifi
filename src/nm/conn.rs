use anyhow::{anyhow, Result};
use tokio::process::Command;

use super::parse::split_unescaped_colons;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnProfile {
    pub name: String,
    pub kind: String,
    pub device: String,
    pub state: ConnState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnState {
    Activated,
    Activating,
    Deactivating,
    Deactivated,
    Unknown,
}

impl ConnState {
    pub fn from_str(s: &str) -> Self {
        match s.trim() {
            "activated" => ConnState::Activated,
            "activating" => ConnState::Activating,
            "deactivating" => ConnState::Deactivating,
            "deactivated" | "" => ConnState::Deactivated,
            _ => ConnState::Unknown,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ConnState::Activated => "activated",
            ConnState::Activating => "activating",
            ConnState::Deactivating => "deactivating",
            ConnState::Deactivated => "deactivated",
            ConnState::Unknown => "unknown",
        }
    }
}

pub async fn list_connections() -> Result<Vec<ConnProfile>> {
    let output = Command::new("nmcli")
        .args(["-t", "-f", "NAME,TYPE,DEVICE,STATE", "con", "show"])
        .output()
        .await
        .map_err(|e| anyhow!("failed to spawn nmcli: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(anyhow!("nmcli con show failed: {}", stderr.trim()));
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(parse_con_show(&stdout))
}

pub async fn con_up(name: &str) -> Result<()> {
    run_nmcli(&["con", "up", name], "con up").await
}

pub async fn con_down(name: &str) -> Result<()> {
    run_nmcli(&["con", "down", name], "con down").await
}

pub async fn con_delete(name: &str) -> Result<()> {
    run_nmcli(&["con", "delete", name], "con delete").await
}

async fn run_nmcli(args: &[&str], label: &str) -> Result<()> {
    let output = Command::new("nmcli")
        .args(args)
        .output()
        .await
        .map_err(|e| anyhow!("failed to spawn nmcli: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(anyhow!("nmcli {label} failed: {}", stderr.trim()));
    }
    Ok(())
}

/// Pure parser for `nmcli -t -f NAME,TYPE,DEVICE,STATE con show`.
pub fn parse_con_show(stdout: &str) -> Vec<ConnProfile> {
    let mut out = Vec::new();
    for line in stdout.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let f = split_unescaped_colons(line);
        if f.len() < 4 {
            continue;
        }
        let name = f[0].trim().to_string();
        if name.is_empty() {
            continue;
        }
        out.push(ConnProfile {
            name,
            kind: f[1].trim().to_string(),
            device: f[2].trim().to_string(),
            state: ConnState::from_str(&f[3]),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_multi_row() {
        let s = "Home:802-11-wireless:wlan0:activated\n\
                 Work VPN:vpn::deactivated\n\
                 Wired:802-3-ethernet:eth0:activated\n";
        let v = parse_con_show(s);
        assert_eq!(v.len(), 3);
        assert_eq!(v[0].name, "Home");
        assert_eq!(v[0].kind, "802-11-wireless");
        assert_eq!(v[0].device, "wlan0");
        assert_eq!(v[0].state, ConnState::Activated);
        assert_eq!(v[1].state, ConnState::Deactivated);
        assert_eq!(v[2].kind, "802-3-ethernet");
    }

    #[test]
    fn parses_escaped_colon_name() {
        let s = r"weird\:name:vpn::activating";
        let v = parse_con_show(s);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].name, "weird:name");
        assert_eq!(v[0].state, ConnState::Activating);
    }

    #[test]
    fn skips_empty_and_short() {
        let s = "\n:vpn::\nshort:row\nGood:vpn::activated";
        let v = parse_con_show(s);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].name, "Good");
    }

    #[test]
    fn empty_state_is_deactivated() {
        let s = "X:vpn::";
        let v = parse_con_show(s);
        assert_eq!(v[0].state, ConnState::Deactivated);
    }
}
