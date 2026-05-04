use anyhow::{anyhow, Result};
use tokio::process::Command;

use super::parse::parse_wifi_list;
use super::saved::{list_saved, SavedProfile};
use super::Network;

pub async fn scan() -> Result<(Vec<Network>, Vec<SavedProfile>, Option<String>)> {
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
    let mut networks = parse_wifi_list(&stdout);

    let (saved, warning) = match list_saved().await {
        Ok(list) => (Some(list), None),
        Err(e) => (None, Some(format!("saved: {e}"))),
    };

    annotate_saved(&mut networks, saved.as_deref());
    Ok((networks, saved.unwrap_or_default(), warning))
}

/// Pure: stamp each network's `saved` field by looking up the SSID in the
/// saved-profile list. Invariant: `n.saved == Some(true)` ⟺ a profile with
/// matching `802-11-wireless.ssid` exists. `None` saved-list means we couldn't
/// fetch it; leave `saved` as `None` (unknown).
pub fn annotate_saved(networks: &mut [Network], saved: Option<&[SavedProfile]>) {
    if let Some(list) = saved {
        for n in networks.iter_mut() {
            n.saved = Some(list.iter().any(|p| p.ssid == n.ssid));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn net(ssid: &str) -> Network {
        Network {
            ssid: ssid.into(),
            signal: 0,
            security: String::new(),
            in_use: false,
            saved: None,
        }
    }

    fn prof(name: &str, ssid: &str) -> SavedProfile {
        SavedProfile {
            name: name.into(),
            uuid: format!("uuid-{name}"),
            ssid: ssid.into(),
        }
    }

    #[test]
    fn annotate_saved_marks_membership() {
        let mut nets = vec![net("A"), net("B"), net("C")];
        let list = vec![prof("A", "A"), prof("C", "C")];
        annotate_saved(&mut nets, Some(&list));
        assert_eq!(nets[0].saved, Some(true));
        assert_eq!(nets[1].saved, Some(false));
        assert_eq!(nets[2].saved, Some(true));
    }

    #[test]
    fn annotate_saved_keys_on_ssid_not_name() {
        let mut nets = vec![net("MyHome")];
        // profile renamed; NAME != SSID
        let list = vec![prof("Home (renamed)", "MyHome")];
        annotate_saved(&mut nets, Some(&list));
        assert_eq!(nets[0].saved, Some(true));
    }

    #[test]
    fn annotate_saved_leaves_unknown_when_none() {
        let mut nets = vec![net("A")];
        annotate_saved(&mut nets, None);
        assert_eq!(nets[0].saved, None);
    }
}
