use anyhow::{anyhow, Result};
use tokio::process::Command;

use super::parse::split_unescaped_colons;

/// One saved NetworkManager profile. `name` is the NM connection NAME
/// (the identifier `nmcli con delete` consumes); `ssid` is the broadcast SSID
/// from `802-11-wireless.ssid`. They usually match but can diverge after rename
/// or for ad-hoc profiles, hence the two fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedProfile {
    pub name: String,
    pub ssid: String,
}

pub async fn list_saved() -> Result<Vec<SavedProfile>> {
    // Single-call form works on stock nmcli >= 1.20 for static field names like
    // `802-11-wireless.ssid`. Saves us a fan-out per profile.
    let output = Command::new("nmcli")
        .args([
            "-t",
            "-f",
            "NAME,TYPE,802-11-wireless.ssid",
            "con",
            "show",
        ])
        .output()
        .await
        .map_err(|e| anyhow!("failed to spawn nmcli: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(anyhow!("nmcli con show failed: {}", stderr.trim()));
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(parse_saved_list(&stdout))
}

/// Look up the NM connection NAME for a given SSID in a saved-profile list.
pub fn name_for_ssid<'a>(profiles: &'a [SavedProfile], ssid: &str) -> Option<&'a str> {
    profiles
        .iter()
        .find(|p| p.ssid == ssid)
        .map(|p| p.name.as_str())
}

/// Pure parser: keep rows where TYPE == `802-11-wireless`. Use the
/// `802-11-wireless.ssid` field as the SSID; if empty (ad-hoc / rare),
/// fall back to NAME so membership checks still work.
pub fn parse_saved_list(stdout: &str) -> Vec<SavedProfile> {
    let mut out = Vec::new();
    for line in stdout.lines() {
        let fields = split_unescaped_colons(line);
        if fields.len() < 3 {
            continue;
        }
        if fields[1].trim() != "802-11-wireless" {
            continue;
        }
        let name = fields[0].trim().to_string();
        if name.is_empty() {
            continue;
        }
        let raw_ssid = fields[2].trim();
        // nmcli renders unset properties as `--`; treat that like empty.
        let ssid = if raw_ssid.is_empty() || raw_ssid == "--" {
            name.clone()
        } else {
            raw_ssid.to_string()
        };
        out.push(SavedProfile { name, ssid });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_saved_wifi_only() {
        let s = "HomeNet:802-11-wireless:HomeNet\nWired:802-3-ethernet:\nCafe:802-11-wireless:Cafe\n";
        let saved = parse_saved_list(s);
        assert_eq!(saved.len(), 2);
        assert_eq!(saved[0].name, "HomeNet");
        assert_eq!(saved[0].ssid, "HomeNet");
        assert_eq!(saved[1].name, "Cafe");
    }

    #[test]
    fn keys_on_ssid_when_name_differs() {
        // user renamed the profile from "MyHome" to "Home (renamed)".
        let s = "Home (renamed):802-11-wireless:MyHome\n";
        let saved = parse_saved_list(s);
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].name, "Home (renamed)");
        assert_eq!(saved[0].ssid, "MyHome");
        assert_eq!(name_for_ssid(&saved, "MyHome"), Some("Home (renamed)"));
        assert_eq!(name_for_ssid(&saved, "Home (renamed)"), None);
    }

    #[test]
    fn falls_back_to_name_when_ssid_field_empty() {
        let s = "AdHoc:802-11-wireless:\nDashed:802-11-wireless:--\n";
        let saved = parse_saved_list(s);
        assert_eq!(saved.len(), 2);
        assert_eq!(saved[0].ssid, "AdHoc");
        assert_eq!(saved[1].ssid, "Dashed");
    }

    #[test]
    fn name_for_ssid_resolves_or_returns_none() {
        let list = vec![
            SavedProfile { name: "Home (renamed)".into(), ssid: "MyHome".into() },
            SavedProfile { name: "Cafe".into(), ssid: "Cafe".into() },
        ];
        assert_eq!(name_for_ssid(&list, "MyHome"), Some("Home (renamed)"));
        assert_eq!(name_for_ssid(&list, "Cafe"), Some("Cafe"));
        assert_eq!(name_for_ssid(&list, "Unknown"), None);
    }

    #[test]
    fn parses_escaped_colon_in_name() {
        let s = r"weird\:name:802-11-wireless:weird\:name";
        let saved = parse_saved_list(s);
        assert_eq!(saved[0].name, "weird:name");
        assert_eq!(saved[0].ssid, "weird:name");
    }
}
