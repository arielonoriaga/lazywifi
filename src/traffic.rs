use std::fs;
use std::time::Instant;

use anyhow::{anyhow, Context, Result};

#[derive(Debug, Clone, Copy, Default)]
pub struct TrafficStats {
    pub rx_bps: u64,
    pub tx_bps: u64,
}

pub struct TrafficSampler {
    iface: Option<String>,
    last: Option<(u64, u64, Instant)>,
}

impl TrafficSampler {
    pub fn new(iface: String) -> Self {
        Self {
            iface: Some(iface),
            last: None,
        }
    }

    pub fn without_iface() -> Self {
        Self {
            iface: None,
            last: None,
        }
    }

    pub fn sample(&mut self) -> Result<TrafficStats> {
        let (rx, tx) = self.read_counters()?;
        let now = Instant::now();
        let stats = match self.last {
            None => TrafficStats::default(),
            Some((prev_rx, prev_tx, prev_t)) => {
                let dt = now.duration_since(prev_t).as_secs_f64();
                if dt <= 0.0 {
                    TrafficStats::default()
                } else {
                    let drx = rx.saturating_sub(prev_rx) as f64;
                    let dtx = tx.saturating_sub(prev_tx) as f64;
                    TrafficStats {
                        rx_bps: (drx / dt) as u64,
                        tx_bps: (dtx / dt) as u64,
                    }
                }
            }
        };
        self.last = Some((rx, tx, now));
        Ok(stats)
    }

    fn read_counters(&self) -> Result<(u64, u64)> {
        let Some(iface) = self.iface.as_deref() else {
            return Ok((0, 0));
        };
        let content = fs::read_to_string("/proc/net/dev")
            .with_context(|| "reading /proc/net/dev".to_string())?;
        parse_proc_net_dev(&content, iface)
            .ok_or_else(|| anyhow!("iface {iface} not found in /proc/net/dev"))
    }
}

/// Pure parser for `/proc/net/dev`. Returns `(rx_bytes, tx_bytes)` for `iface`.
///
/// Format: two header lines, then rows like
/// `  iface: rx_bytes rx_packets ... tx_bytes tx_packets ...`
/// (16 numeric fields after the iface label; rx_bytes = field[0], tx_bytes = field[8]).
///
/// Counter width: u64 on 64-bit Linux; 32-bit kernels wrap at 4GB —
/// under-reports across wrap, not fixed here.
pub fn parse_proc_net_dev(content: &str, iface: &str) -> Option<(u64, u64)> {
    for line in content.lines() {
        let trimmed = line.trim_start();
        let Some((name, rest)) = trimmed.split_once(':') else {
            continue;
        };
        if name.trim() != iface {
            continue;
        }
        let fields: Vec<&str> = rest.split_whitespace().collect();
        if fields.len() < 9 {
            return None;
        }
        let rx = fields[0].parse::<u64>().ok()?;
        let tx = fields[8].parse::<u64>().ok()?;
        return Some((rx, tx));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_sample_returns_zeros() {
        let mut s = TrafficSampler::without_iface();
        let stats = s.sample().unwrap();
        assert_eq!(stats.rx_bps, 0);
        assert_eq!(stats.tx_bps, 0);
    }

    #[test]
    fn second_sample_does_not_panic_with_zero_counters() {
        let mut s = TrafficSampler::without_iface();
        let _ = s.sample().unwrap();
        let stats = s.sample().unwrap();
        assert_eq!(stats.rx_bps, 0);
        assert_eq!(stats.tx_bps, 0);
    }

    #[test]
    fn parses_proc_net_dev() {
        let content = "Inter-|   Receive                                                |  Transmit\n\
 face |bytes    packets errs drop fifo frame compressed multicast|bytes    packets errs drop fifo colls carrier compressed\n\
    lo: 12345      67    0    0    0     0          0         0    12345      67    0    0    0     0       0          0\n\
 wlan0: 9876543   1234   0    0    0     0          0         0   1234567     890   0    0    0     0       0          0\n";
        let res = parse_proc_net_dev(content, "wlan0").unwrap();
        assert_eq!(res, (9876543, 1234567));
    }

    #[test]
    fn parse_returns_none_for_missing_iface() {
        let content = "Inter-|...\n face |...\n  lo: 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16\n";
        assert!(parse_proc_net_dev(content, "wlan0").is_none());
    }
}
