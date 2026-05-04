use ratatui::style::{Color, Modifier, Style};

pub const FOCUSED: Color = Color::Cyan;
pub const UNFOCUSED: Color = Color::DarkGray;
pub const ACCENT: Color = Color::Magenta;
pub const KEY: Color = Color::Yellow;
pub const VALUE: Color = Color::White;
pub const ERR: Color = Color::Red;
pub const OK: Color = Color::Green;
pub const WARN: Color = Color::Yellow;
pub const INFO: Color = Color::Cyan;
pub const RX: Color = Color::Green;
pub const TX: Color = Color::Blue;
pub const SELECTION_BG: Color = Color::Cyan;
pub const SELECTION_FG: Color = Color::Black;
pub const INPUT_BG: Color = Color::DarkGray;
pub const TABS_BG: Color = Color::Reset;

const SPINNER_FRAMES: &[&str] = &[
    "\u{280B}", "\u{2819}", "\u{2839}", "\u{2838}", "\u{283C}", "\u{2834}", "\u{2826}", "\u{2827}",
    "\u{2807}", "\u{280F}",
];

// Nerd-font glyphs (Material Design Icons / Font Awesome ranges).
// If a codepoint renders as a tofu box, set LAZYWIFI_ASCII=1.
const NF_SIGNAL_0: &str = "\u{F092F}"; // 󰤯 wifi-strength-outline
const NF_SIGNAL_1: &str = "\u{F091F}"; // 󰤟 wifi-strength-1
const NF_SIGNAL_2: &str = "\u{F0922}"; // 󰤢 wifi-strength-2
const NF_SIGNAL_3: &str = "\u{F0925}"; // 󰤥 wifi-strength-3
const NF_SIGNAL_4: &str = "\u{F0928}"; // 󰤨 wifi-strength-4
const NF_LOCK: &str = "\u{F033E}"; // 󰌾 lock
const NF_LOCK_OPEN: &str = "\u{F033D}"; // 󰌽 lock-open
const NF_IN_USE: &str = "\u{F0133}"; // 󰄳 check-circle (in-use marker)
const NF_SAVED: &str = "\u{F02DC}"; // 󰋜 home (saved marker)
const NF_SCAN: &str = "\u{F0349}"; // 󰍉 magnify
#[allow(dead_code)]
const NF_WARN: &str = "\u{F0026}"; // 󰀦 alert
const NF_CONNECT: &str = "\u{F06A9}"; // 󰚩 link / plug
const NF_DISCONNECT: &str = "\u{F0AAB}"; // 󰪫 link-off
const NF_QR: &str = "\u{F0432}"; // 󰐲 qrcode

pub fn signal_color(signal: u8) -> Color {
    match signal {
        s if s >= 75 => Color::LightGreen,
        s if s >= 50 => Color::Yellow,
        s if s >= 25 => Color::LightRed,
        _ => Color::Red,
    }
}

pub fn signal_glyph(signal: u8, ascii: bool) -> &'static str {
    if ascii {
        return match signal {
            0..=20 => "[.   ]",
            21..=40 => "[..  ]",
            41..=60 => "[... ]",
            61..=80 => "[....]",
            _ => "[####]",
        };
    }
    match signal {
        0..=20 => NF_SIGNAL_0,
        21..=40 => NF_SIGNAL_1,
        41..=60 => NF_SIGNAL_2,
        61..=80 => NF_SIGNAL_3,
        _ => NF_SIGNAL_4,
    }
}

pub fn security_glyph(security: &str, ascii: bool) -> &'static str {
    let open = security.is_empty() || security == "--";
    if ascii {
        return if open { "[OPEN]" } else { "[WPA]" };
    }
    if open {
        NF_LOCK_OPEN
    } else {
        NF_LOCK
    }
}

pub fn in_use_glyph(ascii: bool) -> &'static str {
    if ascii {
        ">"
    } else {
        NF_IN_USE
    }
}

pub fn saved_glyph(ascii: bool) -> &'static str {
    if ascii {
        "*"
    } else {
        NF_SAVED
    }
}

pub fn scan_glyph(ascii: bool) -> &'static str {
    if ascii {
        "?"
    } else {
        NF_SCAN
    }
}

#[allow(dead_code)]
pub fn warn_glyph(ascii: bool) -> &'static str {
    if ascii {
        "!"
    } else {
        NF_WARN
    }
}

pub fn connect_glyph(ascii: bool) -> &'static str {
    if ascii {
        "+"
    } else {
        NF_CONNECT
    }
}

#[allow(dead_code)]
pub fn disconnect_glyph(ascii: bool) -> &'static str {
    if ascii {
        "-"
    } else {
        NF_DISCONNECT
    }
}

pub fn qr_glyph(ascii: bool) -> &'static str {
    if ascii {
        "[QR]"
    } else {
        NF_QR
    }
}

pub fn spinner(tick: u64) -> &'static str {
    SPINNER_FRAMES[(tick as usize) % SPINNER_FRAMES.len()]
}

pub fn status_style(status: &str, scanning: bool, connecting: bool) -> Style {
    let lower = status.to_ascii_lowercase();
    if lower.starts_with("error") || lower.contains("failed") {
        return Style::default()
            .fg(VALUE)
            .bg(ERR)
            .add_modifier(Modifier::BOLD);
    }
    if lower.starts_with("connected:") {
        return Style::default().fg(OK).add_modifier(Modifier::BOLD);
    }
    if connecting {
        return Style::default().fg(ACCENT).add_modifier(Modifier::BOLD);
    }
    if scanning {
        return Style::default().fg(WARN).add_modifier(Modifier::BOLD);
    }
    Style::default().fg(INFO)
}

pub fn human_bps(bps: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    const GB: u64 = MB * 1024;
    if bps >= GB {
        format!("{:.1} GB/s", bps as f64 / GB as f64)
    } else if bps >= MB {
        format!("{:.1} MB/s", bps as f64 / MB as f64)
    } else if bps >= KB {
        format!("{:.1} KB/s", bps as f64 / KB as f64)
    } else {
        format!("{bps} B/s")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signal_color_boundaries() {
        assert_eq!(signal_color(0), Color::Red);
        assert_eq!(signal_color(24), Color::Red);
        assert_eq!(signal_color(25), Color::LightRed);
        assert_eq!(signal_color(49), Color::LightRed);
        assert_eq!(signal_color(50), Color::Yellow);
        assert_eq!(signal_color(74), Color::Yellow);
        assert_eq!(signal_color(75), Color::LightGreen);
        assert_eq!(signal_color(100), Color::LightGreen);
    }

    #[test]
    fn human_bps_cases() {
        assert_eq!(human_bps(0), "0 B/s");
        assert_eq!(human_bps(1023), "1023 B/s");
        assert_eq!(human_bps(1024), "1.0 KB/s");
        assert_eq!(human_bps(1024 * 1024 * 3 / 2), "1.5 MB/s");
        assert_eq!(human_bps(2 * 1024 * 1024 * 1024), "2.0 GB/s");
    }

    #[test]
    fn status_style_states() {
        // idle
        let s = status_style("found 5 networks", false, false);
        assert_eq!(s.fg, Some(INFO));
        // scanning
        let s = status_style("scanning…", true, false);
        assert_eq!(s.fg, Some(WARN));
        // connecting
        let s = status_style("connecting to foo…", false, true);
        assert_eq!(s.fg, Some(ACCENT));
        // success
        let s = status_style("connected: foo", false, false);
        assert_eq!(s.fg, Some(OK));
        // error
        let s = status_style("error: nope", false, false);
        assert_eq!(s.bg, Some(ERR));
        let s = status_style("scan failed: x", false, false);
        assert_eq!(s.bg, Some(ERR));
    }

    #[test]
    fn spinner_indexes_modulo() {
        let a = spinner(0);
        let b = spinner(SPINNER_FRAMES.len() as u64);
        assert_eq!(a, b);
    }

    #[test]
    fn ascii_fallback_glyphs() {
        assert_eq!(signal_glyph(100, true), "[####]");
        assert_eq!(security_glyph("WPA2", true), "[WPA]");
        assert_eq!(security_glyph("", true), "[OPEN]");
        assert_eq!(in_use_glyph(true), ">");
        assert_eq!(saved_glyph(true), "*");
        assert_eq!(qr_glyph(true), "[QR]");
    }
}
