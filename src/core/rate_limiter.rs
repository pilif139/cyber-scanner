use std::time::Duration;

use color_eyre::{Result, eyre::eyre};
use reqwest::header::HeaderMap;
use tokio::time::Instant;

use super::http_helpers::{parse_rate_limit_remaining, parse_rate_limit_reset, parse_retry_after};

pub struct RateLimitInfo {
    pub retry_after: Option<Duration>,
    pub remaining: Option<u64>,
    pub reset_after: Option<Duration>,
}

impl RateLimitInfo {
    pub fn new(headers: &HeaderMap) -> Self {
        Self {
            retry_after: parse_retry_after(headers),
            remaining: parse_rate_limit_remaining(headers),
            reset_after: parse_rate_limit_reset(headers),
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum Admission {
    Go,
    WaitUntil(Instant),
}

pub enum Outcome {
    Success,
    Throttled,
}

#[derive(Debug)]
pub struct RateLimiter {
    rps: f64,
    min_rps: f64,
    max_rps: f64,

    increase_step: f64,
    decrease_factor: f64,

    default_backoff: Duration,
    max_penalty: Duration, // if some Retry-After is very very big just ignore it

    next_slot: Instant,
    penalty_until: Instant,
    last_throttle_at: Option<Instant>,
}

impl RateLimiter {
    pub fn acquire(&mut self, now: Instant) -> Admission {
        let ready_at = self.next_slot.max(self.penalty_until);
        if now < ready_at {
            return Admission::WaitUntil(ready_at);
        }

        self.next_slot = now + Duration::from_secs_f64(1.0 / self.rps);
        Admission::Go
    }

    /// Report what happend to a request sended at `sent_at` with response arriving at `now`
    pub fn on_outcome(
        &mut self,
        now: Instant,
        sent_at: Instant,
        outcome: Outcome,
        mut info: RateLimitInfo,
    ) {
        // check if response is stale - if its request was sent before we last reacted to a throttle
        let stale = self.last_throttle_at.is_some_and(|t| sent_at < t);

        match outcome {
            Outcome::Success => {
                if stale {
                    return;
                }

                if let Some(n) = info.remaining
                    && let Some(d) = info.reset_after
                    && n > 0
                    && d > Duration::from_secs(0)
                {
                    let secs = d.as_secs_f64();
                    let target_rps = (n as f64 / secs).clamp(self.min_rps, self.max_rps);
                    self.rps = self.rps.min(target_rps);
                } else if let Some(n) = info.remaining
                    && n == 0
                {
                    let wait = info
                        .reset_after
                        .unwrap_or(self.default_backoff)
                        .min(self.max_penalty);

                    self.penalty_until = self.penalty_until.max(now + wait);
                } else {
                    self.rps = (self.rps + self.increase_step).min(self.max_rps);
                }
            }
            Outcome::Throttled => {
                let retry_after = info.retry_after.unwrap_or(self.default_backoff);

                let reset_after = info
                    .reset_after
                    .take_if(|r| {
                        let secs = r.as_secs_f64();
                        let mut remaining = info.remaining;
                        return remaining.take_if(|rm| *rm == 0).is_some() && secs > 0.0;
                    })
                    .unwrap_or(self.default_backoff);

                let wait = retry_after.max(reset_after).min(self.max_penalty);

                self.penalty_until = self.penalty_until.max(now + wait);

                if !stale {
                    self.rps = (self.rps * self.decrease_factor).max(self.min_rps);
                    self.last_throttle_at = Some(now);
                }
            }
        }
    }

    pub fn rps(&self) -> f64 {
        self.rps
    }
}

pub struct RateLimiterBuilder {
    rps: f64,
    min_rps: f64,
    max_rps: f64,
    increase_step: f64,
    decrease_factor: f64,
    default_backoff: Duration,
    max_penalty: Duration,
}

impl RateLimiterBuilder {
    pub fn new() -> Self {
        Self {
            rps: 1.0,
            min_rps: 0.1,
            max_rps: 10.0,
            increase_step: 0.05,
            decrease_factor: 0.5,
            default_backoff: Duration::from_secs(5),
            max_penalty: Duration::from_secs(300),
        }
    }

    pub fn rps(mut self, value: f64) -> Self {
        self.rps = value;
        self
    }

    pub fn min_rps(mut self, value: f64) -> Self {
        self.min_rps = value;
        self
    }

    pub fn max_rps(mut self, value: f64) -> Self {
        self.max_rps = value;
        self
    }

    /// Used when a 429 arrives without a usable Retry-After header.
    pub fn default_backoff(mut self, value: Duration) -> Self {
        self.default_backoff = value;
        self
    }

    /// Upper bound for any single penalty, so a bogus Retry-After can't park us for hours.
    pub fn max_penalty(mut self, value: Duration) -> Self {
        self.max_penalty = value;
        self
    }

    pub fn build(self) -> Result<RateLimiter> {
        let rates = [self.rps, self.min_rps, self.max_rps];
        if rates.iter().any(|r| !r.is_finite() || *r <= 0.0) {
            return Err(eyre!("rps, min_rps and max_rps must be finite and > 0"));
        }
        if !(self.min_rps <= self.rps && self.rps <= self.max_rps) {
            return Err(eyre!("expected min_rps <= rps <= max_rps"));
        }
        if !(0.0 < self.decrease_factor && self.decrease_factor < 1.0) {
            return Err(eyre!("decrease_factor must be in (0, 1)"));
        }

        let now = Instant::now();
        Ok(RateLimiter {
            rps: self.rps,
            min_rps: self.min_rps,
            max_rps: self.max_rps,
            increase_step: self.increase_step,
            decrease_factor: self.decrease_factor,
            default_backoff: self.default_backoff,
            max_penalty: self.max_penalty,
            next_slot: now,
            penalty_until: now,
            last_throttle_at: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limiter() -> RateLimiter {
        RateLimiterBuilder::new()
            .rps(1.0)
            .min_rps(0.1)
            .max_rps(10.0)
            .build()
            .unwrap()
    }

    fn rate_limit_info(retry_after: Duration) -> RateLimitInfo {
        RateLimitInfo {
            retry_after: Some(retry_after),
            remaining: None,
            reset_after: None,
        }
    }

    #[test]
    fn second_acquire_must_wait_one_interval() {
        let mut l = limiter();
        let t0 = Instant::now();
        assert_eq!(l.acquire(t0), Admission::Go);
        assert_eq!(
            l.acquire(t0),
            Admission::WaitUntil(t0 + Duration::from_secs(1))
        );
        assert_eq!(l.acquire(t0 + Duration::from_secs(1)), Admission::Go);
    }

    #[test]
    fn shorter_retry_after_does_not_shorten_penalty() {
        let mut l = limiter();
        let t0 = Instant::now();
        l.on_outcome(
            t0,
            t0,
            Outcome::Throttled,
            rate_limit_info(Duration::from_secs(60)),
        );
        l.on_outcome(
            t0,
            t0,
            Outcome::Throttled,
            rate_limit_info(Duration::from_secs(5)),
        );
        assert_eq!(
            l.acquire(t0),
            Admission::WaitUntil(t0 + Duration::from_secs(60))
        );
    }

    #[test]
    fn in_flight_throttles_decrease_rps_once() {
        let mut l = limiter();
        let t0 = Instant::now();
        let now = t0 + Duration::from_secs(1);
        // five requests sent at t0 all come back throttled at t0 + 1s
        for _ in 0..5 {
            l.on_outcome(
                now,
                t0,
                Outcome::Throttled,
                rate_limit_info(Duration::from_secs(1)),
            );
        }
        assert_eq!(l.rps(), 0.5); // 1.0 * 0.5, applied once
    }

    #[test]
    fn stale_success_does_not_increase_rps() {
        let mut l = limiter();
        let t0 = Instant::now();
        let now = t0 + Duration::from_secs(1);
        l.on_outcome(
            now,
            t0,
            Outcome::Throttled,
            rate_limit_info(Duration::from_secs(1)),
        );
        l.on_outcome(
            now,
            t0,
            Outcome::Success,
            rate_limit_info(Duration::from_secs(1)),
        ); // sent before the throttle
        assert_eq!(l.rps(), 0.5);
    }

    #[test]
    fn penalty_is_capped() {
        let mut l = limiter();
        let t0 = Instant::now();
        l.on_outcome(
            t0,
            t0,
            Outcome::Throttled,
            rate_limit_info(Duration::from_secs(86_400)),
        );
        assert_eq!(
            l.acquire(t0),
            Admission::WaitUntil(t0 + Duration::from_secs(300))
        );
    }

    #[test]
    fn builder_rejects_bad_ranges() {
        assert!(RateLimiterBuilder::new().rps(0.0).build().is_err());
        assert!(
            RateLimiterBuilder::new()
                .rps(20.0)
                .max_rps(10.0)
                .build()
                .is_err()
        );
        assert!(RateLimiterBuilder::new().rps(f64::NAN).build().is_err());
    }
}
