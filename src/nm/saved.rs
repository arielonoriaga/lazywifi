use anyhow::{anyhow, Result};
use futures::future::join_all;
use tokio::process::Command;

use super::parse::split_unescaped_colons;

/// One saved NetworkManager profile.
///
/// - `name`: NM connection NAME (the identifier `nmcli con delete` consumes).
/// - `uuid`: NM connection UUID — stable identity, safe to pass to nmcli even
///   when NAME contains colons/spaces or collides with another profile.
/// - `ssid`: broadcast SSID from `802-11-wireless.ssid`. Usually matches NAME
///   but can diverge after rename or for ad-hoc profiles, hence the split.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedProfile {
    pub name: String,
    pub uuid: String,
    pub ssid: String,
}

/// List saved wifi profiles via two-pass nmcli.
///
/// Pass 1: `nmcli -t -f NAME,UUID,TYPE con show` → enumerate profiles, keep
/// only `802-11-wireless`.
///
/// Pass 2 (concurrent, per profile): `nmcli -t -g 802-11-wireless.ssid con
/// show <uuid>` → fetch SSID. Per-profile failure falls back to NAME and is
/// recorded as best-effort, never aborts the whole list.
///
/// `802-11-wireless.ssid` is a per-connection PROPERTY field, only valid in
/// detail mode (`con show <id>`), not in the listing form. The previous
/// single-call version triggered `Error: invalid field '802-11-wireless.ssid'`.
pub async fn list_saved() -> Result<Vec<SavedProfile>> {
    let output = Command::new("nmcli")
        .args(["-t", "-f", "NAME,UUID,TYPE", "con", "show"])
        .output()
        .await
        .map_err(|e| anyhow!("failed to spawn nmcli: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(anyhow!("nmcli con show failed: {}", stderr.trim()));
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let conns = parse_con_show_list(&stdout);

    // Concurrent pass-2: bounded by profile count (typically <50).
    let futs = conns.into_iter().map(|c| async move {
        let ssid = fetch_ssid(&c.uuid).await.unwrap_or_else(|_| c.name.clone());
        let ssid = if ssid.is_empty() { c.name.clone() } else { ssid };
        SavedProfile { name: c.name, uuid: c.uuid, ssid }
    });
    let profiles = join_all(futs).await;
    Ok(profiles)
}

/// Fetch `802-11-wireless.ssid` for a single connection by UUID.
/// Uses `-g` (get-values) → single line, no field label, trimmed.
/// Empty value → returns empty string (caller decides fallback).
async fn fetch_ssid(uuid: &str) -> Result<String> {
    let output = Command::new("nmcli")
        .args(["-t", "-g", "802-11-wireless.ssid", "con", "show", uuid])
        .output()
        .await
        .map_err(|e| anyhow!("failed to spawn nmcli: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(anyhow!(
            "nmcli con show {} failed: {}",
            uuid,
            stderr.trim()
        ));
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(parse_get_ssid_value(&stdout))
}

/// Look up the NM connection NAME for a given SSID in a saved-profile list.
pub fn name_for_ssid<'a>(profiles: &'a [SavedProfile], ssid: &str) -> Option<&'a str> {
    profiles
        .iter()
        .find(|p| p.ssid == ssid)
        .map(|p| p.name.as_str())
}

/// Pure parser for top-level `nmcli -t -f NAME,UUID,TYPE con show` output.
/// Keeps only `TYPE == 802-11-wireless` rows. Survives escaped colons in NAME.
pub fn parse_con_show_list(stdout: &str) -> Vec<WifiConn> {
    let mut out = Vec::new();
    for line in stdout.lines() {
        let fields = split_unescaped_colons(line);
        if fields.len() < 3 {
            continue;
        }
        if fields[2].trim() != "802-11-wireless" {
            continue;
        }
        let name = fields[0].trim().to_string();
        let uuid = fields[1].trim().to_string();
        if name.is_empty() || uuid.is_empty() {
            continue;
        }
        out.push(WifiConn { name, uuid });
    }
    out
}

/// Pure parser for `nmcli -t -g 802-11-wireless.ssid` output.
/// Single line, trim trailing newline / whitespace. Empty stays empty.
pub fn parse_get_ssid_value(stdout: &str) -> String {
    stdout.trim_end_matches(['\n', '\r']).trim().to_string()
}

/// (name, uuid) pair for a wifi profile prior to SSID resolution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WifiConn {
    pub name: String,
    pub uuid: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_con_show_list_filters_non_wifi_and_keeps_uuid() {
        let s = "HomeNet:11111111-1111-1111-1111-111111111111:802-11-wireless\n\
                 Wired:22222222-2222-2222-2222-222222222222:802-3-ethernet\n\
                 Cafe:33333333-3333-3333-3333-333333333333:802-11-wireless\n";
        let conns = parse_con_show_list(s);
        assert_eq!(conns.len(), 2);
        assert_eq!(conns[0].name, "HomeNet");
        assert_eq!(conns[0].uuid, "11111111-1111-1111-1111-111111111111");
        assert_eq!(conns[1].name, "Cafe");
        assert_eq!(conns[1].uuid, "33333333-3333-3333-3333-333333333333");
    }

    #[test]
    fn parse_con_show_list_survives_escaped_colon_in_name() {
        let s = r"weird\:name:abcd-uuid:802-11-wireless";
        let conns = parse_con_show_list(s);
        assert_eq!(conns.len(), 1);
        assert_eq!(conns[0].name, "weird:name");
        assert_eq!(conns[0].uuid, "abcd-uuid");
    }

    #[test]
    fn parse_con_show_list_skips_short_or_empty_rows() {
        let s = "\nincomplete:row\n:uuid:802-11-wireless\nName::802-11-wireless\n";
        let conns = parse_con_show_list(s);
        // empty NAME and empty UUID rows both rejected.
        assert_eq!(conns.len(), 0);
    }

    #[test]
    fn parse_get_ssid_value_trims_newline() {
        assert_eq!(parse_get_ssid_value("MyHome\n"), "MyHome");
        assert_eq!(parse_get_ssid_value("MyHome\r\n"), "MyHome");
        assert_eq!(parse_get_ssid_value("  MyHome  \n"), "MyHome");
    }

    #[test]
    fn parse_get_ssid_value_empty_stays_empty() {
        assert_eq!(parse_get_ssid_value(""), "");
        assert_eq!(parse_get_ssid_value("\n"), "");
    }

    #[test]
    fn name_for_ssid_resolves_or_returns_none() {
        let list = vec![
            SavedProfile {
                name: "Home (renamed)".into(),
                uuid: "u1".into(),
                ssid: "MyHome".into(),
            },
            SavedProfile {
                name: "Cafe".into(),
                uuid: "u2".into(),
                ssid: "Cafe".into(),
            },
        ];
        assert_eq!(name_for_ssid(&list, "MyHome"), Some("Home (renamed)"));
        assert_eq!(name_for_ssid(&list, "Cafe"), Some("Cafe"));
        assert_eq!(name_for_ssid(&list, "Unknown"), None);
    }

    #[test]
    fn keys_on_ssid_when_name_differs() {
        // user renamed profile from "MyHome" to "Home (renamed)";
        // SavedProfile is built directly here (parser is now two-pass).
        let saved = vec![SavedProfile {
            name: "Home (renamed)".into(),
            uuid: "u1".into(),
            ssid: "MyHome".into(),
        }];
        assert_eq!(name_for_ssid(&saved, "MyHome"), Some("Home (renamed)"));
        assert_eq!(name_for_ssid(&saved, "Home (renamed)"), None);
    }
}
