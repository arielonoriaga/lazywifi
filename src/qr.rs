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

/// Build a `WIFI:` payload and render it as an ANSI/unicode QR.
/// `security` is the nmcli SECURITY column; we map common cases to WPA / WEP / nopass.
pub fn wifi_qr(ssid: &str, security: &str, password: Option<&str>) -> String {
    let kind = security_to_qr_type(security);
    let payload = format!(
        "WIFI:T:{};S:{};P:{};;",
        kind,
        escape_wifi(ssid),
        password.map(escape_wifi).unwrap_or_default()
    );
    match QrCode::new(payload.as_bytes()) {
        Ok(code) => code
            .render::<Dense1x2>()
            .dark_color(Dense1x2::Light)
            .light_color(Dense1x2::Dark)
            .build(),
        Err(e) => format!("(qr error: {e})"),
    }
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
}

fn escape_wifi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' | ';' | ',' | ':' | '"' => {
                out.push('\\');
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}
