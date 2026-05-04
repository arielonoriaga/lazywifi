use std::time::Instant;

use anyhow::Result;

#[derive(Debug, Clone, Copy, Default)]
#[allow(dead_code)]
pub struct TrafficStats {
    pub rx_bps: u64,
    pub tx_bps: u64,
}

#[derive(Default)]
pub struct TrafficSampler {
    last: Option<(u64, u64, Instant)>,
}

impl TrafficSampler {
    pub fn new() -> Self {
        Self { last: None }
    }

    pub fn sample(&mut self) -> Result<TrafficStats> {
        let (rx, tx) = read_counters()?;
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
}

fn read_counters() -> Result<(u64, u64)> {
    // TODO: read /proc/net/dev or sysfs counters for active wifi iface.
    Ok((0, 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_sample_returns_zeros() {
        let mut s = TrafficSampler::new();
        let stats = s.sample().unwrap();
        assert_eq!(stats.rx_bps, 0);
        assert_eq!(stats.tx_bps, 0);
    }

    #[test]
    fn second_sample_does_not_panic_with_zero_counters() {
        let mut s = TrafficSampler::new();
        let _ = s.sample().unwrap();
        let stats = s.sample().unwrap();
        assert_eq!(stats.rx_bps, 0);
        assert_eq!(stats.tx_bps, 0);
    }
}
