use std::time::Duration;

use color_eyre::{Result, eyre::eyre};
use tokio::time::{Instant, Sleep, sleep_until};

pub struct RateLimiterBuilder {
    rate_limiter: RateLimiter,
}

impl RateLimiterBuilder {
    pub fn new() -> Self {
        Self {
            rate_limiter: RateLimiter {
                rps: 1.0,
                min_rps: 0.1,
                max_rps: 10.0,
                next_allowed_at: Instant::now(),
            },
        }
    }

    pub fn rps(self, value: f64) -> Self {
        Self {
            rate_limiter: RateLimiter {
                rps: value,
                ..self.rate_limiter
            },
        }
    }

    pub fn min_rps(self, value: f64) -> Self {
        Self {
            rate_limiter: RateLimiter {
                min_rps: value,
                ..self.rate_limiter
            },
        }
    }

    pub fn max_rps(self, value: f64) -> Self {
        Self {
            rate_limiter: RateLimiter {
                max_rps: value,
                ..self.rate_limiter
            },
        }
    }

    pub fn build(self) -> Result<RateLimiter> {
        if self.rate_limiter.rps <= 0.0
            || self.rate_limiter.min_rps <= 0.0
            || self.rate_limiter.max_rps <= 0.0
        {
            return Err(eyre!("rps, min_rps, and max_rps must be greater than 0"));
        }

        if self.rate_limiter.rps > self.rate_limiter.max_rps
            || self.rate_limiter.min_rps > self.rate_limiter.rps
            || self.rate_limiter.rps < self.rate_limiter.min_rps
        {
            return Err(eyre!("expression min_rps < rps < max_rps is false"));
        }

        // we dont validate next_allowed_at, if its in the past rate limiter would just allow it to happen

        Ok(self.rate_limiter)
    }
}

pub struct RateLimiter {
    rps: f64,
    min_rps: f64,
    max_rps: f64,
    next_allowed_at: Instant,
}

impl RateLimiter {
    pub fn record_request(&mut self) {
        self.next_allowed_at = Instant::now() + Duration::from_secs_f64(1.0 / self.rps);
    }

    pub fn defer_next_allowed_by(&mut self, duration: Duration) {
        self.next_allowed_at = Instant::now() + duration;
    }

    pub fn is_ready(&self) -> bool {
        self.next_allowed_at <= Instant::now()
    }

    pub fn record_throttling(&mut self) {
        self.rps = (self.rps * 0.9).max(self.min_rps); // 10% multiplicative decrease
        tracing::debug!("record_throttling: rps={}", self.rps);
    }

    pub fn record_success(&mut self) {
        self.rps = (self.rps + 0.25).min(self.max_rps);
    }

    pub fn wait(&self) -> Sleep {
        sleep_until(self.next_allowed_at)
    }
}
