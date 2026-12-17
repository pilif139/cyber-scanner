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
                next_spawn: Instant::now(),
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

    pub fn next_spawn(self, value: Instant) -> Self {
        Self {
            rate_limiter: RateLimiter {
                next_spawn: value,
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

        if self.rate_limiter.next_spawn < Instant::now() {
            return Err(eyre!("next_spawn must be in the future or now"));
        }

        Ok(self.rate_limiter)
    }
}

pub struct RateLimiter {
    rps: f64,
    min_rps: f64,
    max_rps: f64,
    next_spawn: Instant,
}

impl RateLimiter {
    pub fn advance(&mut self) {
        self.next_spawn = Instant::now() + Duration::from_secs_f64(1.0 / self.rps);
    }

    pub fn advance_by(&mut self, duration: Duration) {
        self.next_spawn += duration;
    }

    pub fn can_spawn(&self) -> bool {
        self.next_spawn <= Instant::now()
    }

    pub fn decrease(&mut self) {
        self.rps = (self.rps * 0.9).max(self.min_rps); // 10% multiplicative decrease
    }

    pub fn increase(&mut self) {
        self.rps = (self.rps + 0.25).min(self.max_rps);
    }

    pub fn wait(&self) -> Sleep {
        sleep_until(self.next_spawn)
    }
}
