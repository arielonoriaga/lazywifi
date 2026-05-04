use anyhow::Result;

#[derive(Debug, Clone, Copy, Default)]
#[allow(dead_code)]
pub struct TrafficStats {
    pub rx_bps: u64,
    pub tx_bps: u64,
}

pub struct TrafficSampler;

impl TrafficSampler {
    pub fn sample() -> Result<TrafficStats> {
        // TODO: read /proc/net/dev or sysfs counters and diff over the tick interval.
        Ok(TrafficStats::default())
    }
}
