use super::Network;

/// Split a single nmcli `-t` line on unescaped colons.
/// nmcli escapes literal colons inside fields as `\:` and literal backslashes as `\\`.
pub fn split_unescaped_colons(line: &str) -> Vec<String> {
    let mut fields: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(&next) = chars.peek() {
                current.push(next);
                chars.next();
            }
        } else if c == ':' {
            fields.push(std::mem::take(&mut current));
        } else {
            current.push(c);
        }
    }
    fields.push(current);
    fields
}

pub fn parse_wifi_list(stdout: &str) -> Vec<Network> {
    stdout
        .lines()
        .filter_map(|line| {
            if line.trim().is_empty() {
                return None;
            }
            let fields = split_unescaped_colons(line);
            // Expected: IN-USE, SSID, SIGNAL, SECURITY
            if fields.len() < 4 {
                return None;
            }
            let in_use = fields[0].trim() == "*";
            let ssid = fields[1].trim().to_string();
            if ssid.is_empty() {
                return None;
            }
            // TODO: distinguish parse-failure from genuine 0
            let signal: u8 = fields[2].trim().parse().unwrap_or(0);
            let security = fields[3].trim().to_string();
            Some(Network {
                ssid,
                signal,
                security,
                in_use,
                saved: None,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_basic_lines() {
        let input = "*:HomeNet:78:WPA2\n :Cafe:55:WPA2\n :OpenNet:30:\n";
        let nets = parse_wifi_list(input);
        assert_eq!(nets.len(), 3);
        assert!(nets[0].in_use);
        assert_eq!(nets[0].ssid, "HomeNet");
        assert_eq!(nets[0].signal, 78);
        assert_eq!(nets[2].security, "");
    }

    #[test]
    fn handles_escaped_colons_in_ssid() {
        let input = r":weird\:ssid:42:WPA2";
        let nets = parse_wifi_list(input);
        assert_eq!(nets.len(), 1);
        assert_eq!(nets[0].ssid, "weird:ssid");
        assert_eq!(nets[0].signal, 42);
    }

    #[test]
    fn skips_empty_ssids() {
        let input = ":::WPA2\n*:Real:99:WPA2";
        let nets = parse_wifi_list(input);
        assert_eq!(nets.len(), 1);
        assert_eq!(nets[0].ssid, "Real");
    }
}
