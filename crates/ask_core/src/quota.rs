//! Tokens-per-minute guard for one gateway key.
//!
//! A 60-second sliding window of token use (prompt + completion of every call: agent rounds,
//! history summaries, chunk summaries, tests). Before a request is sent, its estimate
//! (prompt tokens + `max_tokens`) is *reserved*; after the response the reservation is settled
//! to the real usage. A request waits until `used + estimate` fits under `limit × threshold%`.
//! A 429 blocks the window until its `Retry-After` has passed.
//!
//! Time is passed in as milliseconds so the logic is testable without sleeping.

use std::collections::VecDeque;

pub const WINDOW_MS: u64 = 60_000;
/// Small margin after an entry expires, so we don't send right on the edge.
const MARGIN_MS: u64 = 250;

#[derive(Debug, Clone)]
struct Entry {
    id: u64,
    at_ms: u64,
    tokens: u64,
}

#[derive(Debug, Clone)]
pub struct TokenWindow {
    window_ms: u64,
    entries: VecDeque<Entry>,
    blocked_until_ms: u64,
    next_id: u64,
}

impl Default for TokenWindow {
    fn default() -> Self {
        Self::new(WINDOW_MS)
    }
}

/// What to do with a request now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gate {
    /// send it
    Go,
    /// wait this long, then ask again
    Wait { ms: u64 },
}

impl TokenWindow {
    pub fn new(window_ms: u64) -> Self {
        Self { window_ms, entries: VecDeque::new(), blocked_until_ms: 0, next_id: 1 }
    }

    fn prune(&mut self, now_ms: u64) {
        while let Some(e) = self.entries.front() {
            if e.at_ms + self.window_ms <= now_ms {
                self.entries.pop_front();
            } else {
                break;
            }
        }
    }

    /// Tokens used (or reserved) in the last window.
    pub fn used(&mut self, now_ms: u64) -> u64 {
        self.prune(now_ms);
        self.entries.iter().map(|e| e.tokens).sum()
    }

    /// The token budget a request may use up to: `limit × pct / 100` (pct clamped to 10–100).
    pub fn budget(limit: u64, threshold_pct: u8) -> u64 {
        limit * u64::from(threshold_pct.clamp(10, 100)) / 100
    }

    /// May a request of `estimate` tokens go now? `limit == 0` means no limit.
    pub fn check(&mut self, now_ms: u64, estimate: u64, limit: u64, threshold_pct: u8) -> Gate {
        if now_ms < self.blocked_until_ms {
            return Gate::Wait { ms: self.blocked_until_ms - now_ms };
        }
        if limit == 0 {
            return Gate::Go;
        }
        let budget = Self::budget(limit, threshold_pct);
        let used = self.used(now_ms);
        if used + estimate <= budget {
            return Gate::Go;
        }
        // A request bigger than the budget on its own can only go into an empty window.
        let must_free = if estimate > budget { used } else { used + estimate - budget };
        let mut freed = 0;
        for e in &self.entries {
            freed += e.tokens;
            if freed >= must_free {
                let ready = e.at_ms + self.window_ms + MARGIN_MS;
                return Gate::Wait { ms: ready.saturating_sub(now_ms).max(1) };
            }
        }
        Gate::Go
    }

    /// Reserve `tokens` for a request being sent now. Returns the reservation id.
    pub fn reserve(&mut self, now_ms: u64, tokens: u64) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.entries.push_back(Entry { id, at_ms: now_ms, tokens });
        id
    }

    /// Replace a reservation with the real usage (keeps its time).
    pub fn settle(&mut self, id: u64, actual: u64) {
        if let Some(e) = self.entries.iter_mut().find(|e| e.id == id) {
            e.tokens = actual;
        }
    }

    /// Drop a reservation (the request never reached the model).
    pub fn release(&mut self, id: u64) {
        self.entries.retain(|e| e.id != id);
    }

    /// 429: nothing goes out until `until_ms`.
    pub fn block_until(&mut self, until_ms: u64) {
        self.blocked_until_ms = self.blocked_until_ms.max(until_ms);
    }

    pub fn blocked_until(&self) -> u64 {
        self.blocked_until_ms
    }
}

/// `Retry-After` is either seconds or an HTTP date. Returns seconds to wait (capped at 10 min).
pub fn parse_retry_after(value: &str, now_unix_secs: u64) -> Option<u64> {
    let v = value.trim();
    if let Ok(s) = v.parse::<f64>() {
        if s.is_finite() && s >= 0.0 {
            return Some((s.ceil() as u64).min(600));
        }
        return None;
    }
    let at = httpdate_to_unix(v)?;
    Some(at.saturating_sub(now_unix_secs).min(600))
}

/// RFC 7231 IMF-fixdate, e.g. `Wed, 21 Oct 2015 07:28:00 GMT`.
fn httpdate_to_unix(s: &str) -> Option<u64> {
    let parts: Vec<&str> = s.split_whitespace().collect();
    if parts.len() != 6 || parts[5] != "GMT" {
        return None;
    }
    let day: u64 = parts[1].parse().ok()?;
    let month = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"].iter().position(|m| *m == parts[2])? as u64 + 1;
    let year: u64 = parts[3].parse().ok()?;
    let hms: Vec<u64> = parts[4].split(':').filter_map(|x| x.parse().ok()).collect();
    if hms.len() != 3 || !(1..=31).contains(&day) || year < 1970 {
        return None;
    }
    // days from civil (Howard Hinnant)
    let (y, m) = if month <= 2 { (year - 1, month + 9) } else { (year, month - 3) };
    let era = y / 400;
    let yoe = y - era * 400;
    let doy = (153 * m + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + hms[0] * 3600 + hms[1] * 60 + hms[2])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_under_threshold_goes() {
        let mut w = TokenWindow::default();
        assert_eq!(w.check(0, 40_000, 50_000, 90), Gate::Go);
        w.reserve(0, 40_000);
        assert_eq!(w.used(1), 40_000);
        // 40k + 5k = 45k = 90% of 50k: still fits
        assert_eq!(w.check(1, 5_000, 50_000, 90), Gate::Go);
    }

    #[test]
    fn over_threshold_waits_until_enough_expires() {
        let mut w = TokenWindow::default();
        w.reserve(0, 20_000);
        w.reserve(10_000, 20_000);
        // used 40k; +10k = 50k > 45k: must free 5k → the first entry, expiring at 60s
        match w.check(15_000, 10_000, 50_000, 90) {
            Gate::Wait { ms } => assert_eq!(ms, 60_000 + MARGIN_MS - 15_000),
            g => panic!("expected wait, got {g:?}"),
        }
        // after it expired, the request fits
        assert_eq!(w.check(60_000 + MARGIN_MS, 10_000, 50_000, 90), Gate::Go);
        assert_eq!(w.used(60_000 + MARGIN_MS), 20_000);
    }

    #[test]
    fn oversized_request_waits_for_an_empty_window() {
        let mut w = TokenWindow::default();
        w.reserve(0, 1_000);
        w.reserve(30_000, 1_000);
        match w.check(31_000, 48_000, 50_000, 90) {
            Gate::Wait { ms } => assert_eq!(ms, 90_000 + MARGIN_MS - 31_000),
            g => panic!("expected wait, got {g:?}"),
        }
        assert_eq!(w.check(90_000 + MARGIN_MS, 48_000, 50_000, 90), Gate::Go);
    }

    #[test]
    fn settle_and_release_adjust_usage() {
        let mut w = TokenWindow::default();
        let a = w.reserve(0, 30_000);
        let b = w.reserve(0, 5_000);
        w.settle(a, 12_000);
        assert_eq!(w.used(1), 17_000);
        w.release(b);
        assert_eq!(w.used(1), 12_000);
    }

    #[test]
    fn block_after_429_wins_over_free_budget() {
        let mut w = TokenWindow::default();
        w.block_until(20_000);
        assert_eq!(w.check(5_000, 10, 50_000, 90), Gate::Wait { ms: 15_000 });
        assert_eq!(w.check(20_000, 10, 50_000, 90), Gate::Go);
        // an earlier block never shortens a later one
        w.block_until(40_000);
        w.block_until(30_000);
        assert_eq!(w.blocked_until(), 40_000);
    }

    #[test]
    fn zero_limit_means_unlimited() {
        let mut w = TokenWindow::default();
        w.reserve(0, 1_000_000);
        assert_eq!(w.check(1, 1_000_000, 0, 90), Gate::Go);
    }

    #[test]
    fn retry_after_seconds_and_dates() {
        assert_eq!(parse_retry_after("7", 0), Some(7));
        assert_eq!(parse_retry_after(" 1.2 ", 0), Some(2));
        assert_eq!(parse_retry_after("99999", 0), Some(600));
        assert_eq!(parse_retry_after("soon", 0), None);
        // Wed, 21 Oct 2015 07:28:00 GMT = 1445412480
        assert_eq!(parse_retry_after("Wed, 21 Oct 2015 07:28:00 GMT", 1_445_412_450), Some(30));
        assert_eq!(parse_retry_after("Wed, 21 Oct 2015 07:28:00 GMT", 1_445_412_490), Some(0));
    }
}
