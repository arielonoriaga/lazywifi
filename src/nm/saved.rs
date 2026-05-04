use std::collections::HashSet;

use anyhow::{anyhow, Result};
use tokio::process::Command;

use super::parse::split_unescaped_colons;

pub async fn list_saved() -> Result<HashSet<String>> {
    let output = Command::new("nmcli")
        .args(["-t", "-f", "NAME,TYPE", "con", "show"])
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

/// Pure parser: filter rows where TYPE == `802-11-wireless`, collect NAME.
pub fn parse_saved_list(stdout: &str) -> HashSet<String> {
    let mut out = HashSet::new();
    for line in stdout.lines() {
        let fields = split_unescaped_colons(line);
        if fields.len() < 2 {
            continue;
        }
        if fields[1].trim() == "802-11-wireless" {
            let name = fields[0].trim();
            if !name.is_empty() {
                out.insert(name.to_string());
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_saved_wifi_only() {
        let s = "HomeNet:802-11-wireless\nWired:802-3-ethernet\nCafe:802-11-wireless\n";
        let saved = parse_saved_list(s);
        assert_eq!(saved.len(), 2);
        assert!(saved.contains("HomeNet"));
        assert!(saved.contains("Cafe"));
        assert!(!saved.contains("Wired"));
    }

    #[test]
    fn parses_escaped_colon_in_name() {
        let s = r"weird\:name:802-11-wireless";
        let saved = parse_saved_list(s);
        assert!(saved.contains("weird:name"));
    }
}
