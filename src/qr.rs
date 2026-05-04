use anyhow::{anyhow, Result};
use qrcode::render::unicode::Dense1x2;
use qrcode::QrCode;

/// Map nmcli SECURITY column to a `WIFI:T:` qr-payload type.
pub fn security_to_qr_type(security: &str) -> &'static str {
    match security.to_ascii_uppercase().as_str() {
        "" | "--" | "NONE" => "nopass",
        s if s.contains("WEP") => "WEP",
        _ => "WPA",
    }
}

pub fn is_open(security: &str) -> bool {
    security_to_qr_type(security) == "nopass"
}

/// Build a `WIFI:` payload and render it as an ANSI/unicode QR.
///
/// Refuses to render a useless empty-password payload for protected networks:
/// phones reject `WIFI:T:WPA;S:foo;P:;;`. Caller must supply `password` for
/// any non-`nopass` security, or this returns Err.
pub fn wifi_qr(ssid: &str, security: &str, password: Option<&str>) -> Result<String> {
    let kind = security_to_qr_type(security);
    let pw = match (kind, password) {
        ("nopass", _) => String::new(),
        (_, Some(p)) if !p.is_empty() => escape_wifi(p),
        _ => {
            return Err(anyhow!(
                "QR for {ssid} needs password — connect first to cache"
            ))
        }
    };
    let payload = format!("WIFI:T:{};S:{};P:{};;", kind, escape_wifi(ssid), pw);
    let code = QrCode::new(payload.as_bytes()).map_err(|e| anyhow!("qr error: {e}"))?;
    Ok(code
        .render::<Dense1x2>()
        .dark_color(Dense1x2::Light)
        .light_color(Dense1x2::Dark)
        .build())
}

fn escape_wifi(s: &str) -> String {
    // WFA Wi-Fi QR spec reserves: backslash, semicolon, comma, double-quote.
    // `:` is NOT reserved — over-escaping breaks parsers on some phones.
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' | ';' | ',' | '"' => {
                out.push('\\');
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn security_mapping() {
        assert_eq!(security_to_qr_type(""), "nopass");
        assert_eq!(security_to_qr_type("--"), "nopass");
        assert_eq!(security_to_qr_type("none"), "nopass");
        assert_eq!(security_to_qr_type("WEP"), "WEP");
        assert_eq!(security_to_qr_type("WPA2"), "WPA");
        assert_eq!(security_to_qr_type("WPA3"), "WPA");
    }

    #[test]
    fn open_network_renders_without_password() {
        let out = wifi_qr("MyNet", "", None).unwrap();
        assert!(!out.is_empty());
    }

    #[test]
    fn protected_without_password_refuses() {
        let err = wifi_qr("MyNet", "WPA2", None).unwrap_err();
        assert!(err.to_string().contains("needs password"));
    }

    #[test]
    fn protected_with_empty_password_refuses() {
        let err = wifi_qr("MyNet", "WPA2", Some("")).unwrap_err();
        assert!(err.to_string().contains("needs password"));
    }

    #[test]
    fn protected_with_password_renders() {
        let out = wifi_qr("MyNet", "WPA2", Some("hunter2")).unwrap();
        assert!(!out.is_empty());
    }

    #[test]
    fn escape_does_not_escape_colon() {
        assert_eq!(escape_wifi("foo:bar"), "foo:bar");
        assert_eq!(escape_wifi("a;b"), r"a\;b");
        assert_eq!(escape_wifi("a,b"), r"a\,b");
        assert_eq!(escape_wifi(r"a\b"), r"a\\b");
        assert_eq!(escape_wifi("a\"b"), "a\\\"b");
    }
}
