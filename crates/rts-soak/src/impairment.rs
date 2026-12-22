//! Deterministic network impairment modeling for simulated WebSocket clients.
//!
//! Models asymmetric one-way latency, bounded jitter, periodic delay bursts
//! (bufferbloat / Wi-Fi stalls), and mid-match disconnect/reconnect windows.

use std::cmp::Ordering;
use std::collections::BinaryHeap;
use std::time::{Duration, Instant};

use rts_sim::types::Rng;

/// Per-client simulated network link characteristics.
#[derive(Debug, Clone, Copy)]
pub struct ClientLinkProfile {
    pub client_idx: usize,
    /// Base one-way uplink delay (client -> server) in milliseconds.
    pub base_up_ms: u64,
    /// Base one-way downlink delay (server -> client) in milliseconds.
    pub base_down_ms: u64,
    /// Maximum random jitter (+/- ms) applied per packet.
    pub jitter_ms: u64,
    /// Probability (0.0..=1.0) of a transient delay burst on any packet.
    pub burst_prob: f32,
    /// Extra delay added during a delay burst (ms).
    pub burst_extra_ms: u64,
}

impl ClientLinkProfile {
    /// Generates a realistic heterogeneous RTT profile (30 ms .. 240 ms RTT)
    /// across up to 32 concurrent players.
    pub fn heterogeneous(client_idx: usize, seed: u64) -> Self {
        let mut rng =
            Rng::new(seed ^ ((client_idx as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15)));
        // Spread clients across regional tiers: LAN/near (30-60ms), regional (70-140ms),
        // cross-continent (150-240ms).
        let rtt_ms: u64 = match client_idx % 4 {
            0 => 30 + (rng.next_u32() as u64 % 31),
            1 => 65 + (rng.next_u32() as u64 % 55),
            2 => 120 + (rng.next_u32() as u64 % 60),
            _ => 175 + (rng.next_u32() as u64 % 66),
        };
        let half = rtt_ms / 2;
        let asym = (rng.next_u32() as u64 % 11).saturating_sub(5);
        let base_up_ms = half.saturating_add(asym).max(10);
        let base_down_ms = rtt_ms.saturating_sub(base_up_ms).max(10);
        let jitter_ms = 4 + (rng.next_u32() as u64 % 22);
        let burst_prob = 0.02 + rng.next_f32() * 0.04;
        let burst_extra_ms = 40 + (rng.next_u32() as u64 % 110);

        Self {
            client_idx,
            base_up_ms,
            base_down_ms,
            jitter_ms,
            burst_prob,
            burst_extra_ms,
        }
    }

    /// Samples a one-way uplink delay while preserving FIFO ordering if desired via caller.
    pub fn sample_up_delay(&self, rng: &mut Rng) -> Duration {
        self.sample_dir(self.base_up_ms, rng)
    }

    /// Samples a one-way downlink delay.
    pub fn sample_down_delay(&self, rng: &mut Rng) -> Duration {
        self.sample_dir(self.base_down_ms, rng)
    }

    fn sample_dir(&self, base_ms: u64, rng: &mut Rng) -> Duration {
        let span = self.jitter_ms.saturating_mul(2).saturating_add(1);
        let raw_jitter = (rng.next_u32() as u64) % span;
        let mut ms = base_ms
            .saturating_add(raw_jitter)
            .saturating_sub(self.jitter_ms)
            .max(5);
        if rng.next_f32() < self.burst_prob {
            ms = ms.saturating_add(self.burst_extra_ms);
        }
        Duration::from_millis(ms)
    }
}

/// Configuration for a soak match's network impairment & reconnect schedule.
#[derive(Debug, Clone)]
pub struct NetworkImpairmentConfig {
    pub seed: u64,
    pub player_count: usize,
    pub disconnect_schedule: Vec<DisconnectEvent>,
}

/// A planned mid-match disconnect + offline hold + reconnect event for a client.
#[derive(Debug, Clone, Copy)]
pub struct DisconnectEvent {
    pub client_idx: usize,
    /// Match tick at which the client abruptly drops its WebSocket connection.
    pub drop_at_tick: u32,
    /// Duration the client stays offline before reconnecting with its token.
    pub offline_duration: Duration,
}

/// Packet buffered inside a deterministic FIFO-preserving delay queue.
#[derive(Debug)]
pub struct ScheduledPacket<T> {
    pub deliver_at: Instant,
    pub seq: u64,
    pub payload: T,
}

impl<T> PartialEq for ScheduledPacket<T> {
    fn eq(&self, other: &Self) -> bool {
        self.deliver_at == other.deliver_at && self.seq == other.seq
    }
}

impl<T> Eq for ScheduledPacket<T> {}

impl<T> PartialOrd for ScheduledPacket<T> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<T> Ord for ScheduledPacket<T> {
    fn cmp(&self, other: &Self) -> Ordering {
        // Min-heap by deliver_at, tie-broken by FIFO sequence number.
        other
            .deliver_at
            .cmp(&self.deliver_at)
            .then_with(|| other.seq.cmp(&self.seq))
    }
}

/// TCP/WebSocket-faithful FIFO delay queue (jitter never reorders frames on a single socket).
#[derive(Debug)]
pub struct DelayQueue<T> {
    heap: BinaryHeap<ScheduledPacket<T>>,
    next_seq: u64,
    last_deliver_at: Option<Instant>,
}

impl<T> Default for DelayQueue<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> DelayQueue<T> {
    pub fn new() -> Self {
        Self {
            heap: BinaryHeap::new(),
            next_seq: 0,
            last_deliver_at: None,
        }
    }

    /// Enqueues `payload` for delivery at `now + delay`, clamped to remain monotonic
    /// with previously scheduled frames on the same reliable TCP/WebSocket stream.
    pub fn push(&mut self, now: Instant, delay: Duration, payload: T) {
        let mut deliver_at = now + delay;
        if let Some(prev) = self.last_deliver_at {
            if deliver_at < prev {
                deliver_at = prev;
            }
        }
        self.last_deliver_at = Some(deliver_at);
        let seq = self.next_seq;
        self.next_seq += 1;
        self.heap.push(ScheduledPacket {
            deliver_at,
            seq,
            payload,
        });
    }

    pub fn next_deadline(&self) -> Option<Instant> {
        self.heap.peek().map(|p| p.deliver_at)
    }

    pub fn pop_ready(&mut self, now: Instant) -> Option<T> {
        if let Some(top) = self.heap.peek() {
            if top.deliver_at <= now {
                return self.heap.pop().map(|p| p.payload);
            }
        }
        None
    }

    pub fn len(&self) -> usize {
        self.heap.len()
    }

    pub fn is_empty(&self) -> bool {
        self.heap.is_empty()
    }

    pub fn clear(&mut self) {
        self.heap.clear();
        self.last_deliver_at = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heterogeneous_profiles_cover_30ms_to_240ms_rtt() {
        let mut min_rtt = u64::MAX;
        let mut max_rtt = 0;
        for i in 0..32 {
            let p = ClientLinkProfile::heterogeneous(i, 42);
            let rtt = p.base_up_ms + p.base_down_ms;
            min_rtt = min_rtt.min(rtt);
            max_rtt = max_rtt.max(rtt);
            assert!(
                (25..=250).contains(&rtt),
                "unexpected rtt {rtt} for client {i}"
            );
        }
        assert!(min_rtt <= 65, "expected low-RTT clients, min={min_rtt}");
        assert!(max_rtt >= 175, "expected high-RTT clients, max={max_rtt}");
    }

    #[test]
    fn delay_queue_preserves_tcp_fifo_order() {
        let mut q = DelayQueue::new();
        let t0 = Instant::now();
        q.push(t0, Duration::from_millis(120), 1u32);
        q.push(t0, Duration::from_millis(20), 2u32);
        q.push(t0, Duration::from_millis(50), 3u32);

        assert!(q.pop_ready(t0 + Duration::from_millis(100)).is_none());
        let t1 = t0 + Duration::from_millis(125);
        assert_eq!(q.pop_ready(t1), Some(1));
        assert_eq!(q.pop_ready(t1), Some(2));
        assert_eq!(q.pop_ready(t1), Some(3));
        assert!(q.is_empty());
    }
}
