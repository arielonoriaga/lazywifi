use std::collections::HashSet;

use anyhow::{anyhow, Result};
use tokio::process::Command;

use super::parse::parse_wifi_list;
use super::saved::list_saved;
use super::Network;

pub async fn scan() -> Result<(Vec<Network>, Option<String>)> {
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
        Ok(set) => (Some(set), None),
        Err(e) => (None, Some(format!("saved: {e}"))),
    };

    annotate_saved(&mut networks, saved.as_ref());
    Ok((networks, warning))
}

/// Pure: stamp each network's `saved` field from the saved-set.
/// `None` saved-set means we couldn't fetch it; leave `saved` as `None` (unknown).
pub fn annotate_saved(networks: &mut [Network], saved: Option<&HashSet<String>>) {
    if let Some(set) = saved {
        for n in networks.iter_mut() {
            n.saved = Some(set.contains(&n.ssid));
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

    #[test]
    fn annotate_saved_marks_membership() {
        let mut nets = vec![net("A"), net("B"), net("C")];
        let mut set = HashSet::new();
        set.insert("A".to_string());
        set.insert("C".to_string());
        annotate_saved(&mut nets, Some(&set));
        assert_eq!(nets[0].saved, Some(true));
        assert_eq!(nets[1].saved, Some(false));
        assert_eq!(nets[2].saved, Some(true));
    }

    #[test]
    fn annotate_saved_leaves_unknown_when_none() {
        let mut nets = vec![net("A")];
        annotate_saved(&mut nets, None);
        assert_eq!(nets[0].saved, None);
    }
}
