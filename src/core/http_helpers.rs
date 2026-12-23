use std::time::{Duration, SystemTime};

use httpdate::parse_http_date;
use reqwest::header::HeaderMap;

pub fn parse_rate_limit_remaining(headers: &HeaderMap) -> Option<u64> {
    let h1 = headers
        .get("X-RateLimit-Remaining")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok());
    let h2 = headers
        .get("RateLimit-Remaining")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok());

    if let Some(h1) = h1
        && let Some(h2) = h2
    {
        return Some(h1.min(h2));
    } else {
        return h1.or(h2);
    }
}

pub fn parse_rate_limit_reset(headers: &HeaderMap) -> Option<Duration> {
    let h1 = headers
        .get("X-RateLimit-Reset")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok())
        .filter(|&seconds| seconds > 0)
        .map(Duration::from_secs);
    let h2 = headers
        .get("RateLimit-Reset")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok())
        .filter(|&seconds| seconds > 0)
        .map(Duration::from_secs);

    if let Some(h1) = h1
        && let Some(h2) = h2
    {
        return Some(h1.min(h2));
    } else {
        return h1.or(h2);
    }
}

pub fn parse_retry_after(headers: &HeaderMap) -> Option<Duration> {
    let retry_after_header = headers.get("retry-after").and_then(|v| v.to_str().ok())?;

    let retry_after_secs = retry_after_header
        .parse::<u64>()
        .ok()
        .filter(|&n| n > 0)
        .map(|n| Duration::from_secs(n));

    if retry_after_secs.is_some() {
        return retry_after_secs;
    }

    let date = parse_http_date(retry_after_header).ok()?;

    date.duration_since(SystemTime::now()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_retry_after_header_with_u64_value() {
        let mut headers = HeaderMap::new();
        headers.insert("retry-after", "5".parse().unwrap());

        let duration = parse_retry_after(&headers);
        assert_eq!(duration, Some(Duration::from_secs(5)));
    }

    #[test]
    fn parse_retry_after_with_http_date_fails_if_in_past() {
        let mut headers = HeaderMap::new();
        headers.insert(
            "retry-after",
            "Wed, 21 Oct 2015 07:28:00 GMT".parse().unwrap(),
        );

        let duration = parse_retry_after(&headers);
        assert!(duration.is_none());
    }

    #[test]
    fn parse_retry_after_header_with_http_date_value() {
        let now = SystemTime::now();
        let future = now + Duration::from_secs(60);
        let mut headers = HeaderMap::new();
        headers.insert(
            "retry-after",
            httpdate::fmt_http_date(future).parse().unwrap(),
        );

        let duration = parse_retry_after(&headers).unwrap();
        assert!(
            Duration::from_secs(60) - now.elapsed().unwrap() - duration < Duration::from_secs(1)
        );
    }
}
