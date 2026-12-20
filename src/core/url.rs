/// Defaults scheme-less URLs to http and returns them if valid.
pub fn normalize_url(url: &str) -> Option<String> {
    let url = url.trim();
    let normalized = if url.contains("://") {
        url.to_string()
    } else {
        format!("http://{url}")
    };
    is_valid_url(&normalized).then_some(normalized)
}

pub fn is_valid_url(url: &str) -> bool {
    if url.is_empty() || url.chars().any(char::is_whitespace) {
        return false;
    }

    // if there is a protocol in url check if its valid
    let rest = match url.split_once("://") {
        Some(("http" | "https", rest)) => rest,
        Some(_) => return false,
        None => url,
    };

    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() {
        return false;
    }

    let host = match authority.rsplit_once(':') {
        Some((h, p)) if !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()) => {
            if p.parse::<u16>().is_err() {
                return false;
            }
            h
        }
        Some((_, _)) => return false,
        None => authority,
    };

    if host.is_empty() {
        return false;
    }

    if host == "localhost" || host.parse::<std::net::Ipv4Addr>().is_ok() {
        return true;
    }

    match host.rsplit_once('.') {
        Some((_, tld)) if !tld.is_empty() && tld.chars().any(|c| c.is_ascii_alphabetic()) => {}
        _ => return false,
    }

    host.split('.').all(|label| {
        !label.is_empty() && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    })
}

#[cfg(test)]
mod tests {
    use crate::core::url::{is_valid_url, normalize_url};

    #[test]
    fn normalizes_url_without_protocol() {
        assert_eq!(
            normalize_url("localhost:3000").as_deref(),
            Some("http://localhost:3000")
        );
        assert_eq!(
            normalize_url("  google.com/search?q=rust#top  ").as_deref(),
            Some("http://google.com/search?q=rust#top")
        );
    }

    #[test]
    fn keeps_existing_protocol_when_normalizing() {
        assert_eq!(
            normalize_url("https://google.com").as_deref(),
            Some("https://google.com")
        );
    }

    #[test]
    fn reject_invalid_url_when_normalizing() {
        assert!(normalize_url("").is_none());
        assert!(normalize_url("ftp://google.com").is_none());
        assert!(normalize_url("http:/google.com").is_none());
        assert!(normalize_url("user@google.com").is_none());
    }

    #[test]
    fn correct_url() {
        let result = is_valid_url("https://google.com");

        assert!(result);
    }

    #[test]
    fn correct_url_with_trailing_dash() {
        let result = is_valid_url("https://google.com/");

        assert!(result);
    }

    #[test]
    fn correct_local_url() {
        let result = is_valid_url("https://localhost:3000");

        assert!(result);
    }

    #[test]
    fn correct_local_url_without_cert() {
        let result = is_valid_url("http://localhost:3000");

        assert!(result);
    }

    #[test]
    fn incorrect_local_url_port() {
        let result = is_valid_url("http://localhost:300000000");

        assert!(!result);
    }

    #[test]
    fn incorrect_url() {
        let result = is_valid_url("htp:/xd..com");

        assert!(!result);
    }

    #[test]
    fn url_without_protocol() {
        assert!(is_valid_url("google.com"));
        assert!(is_valid_url("google.com/"));
        assert!(is_valid_url("google.com/search?q=rust#top"));
        assert!(is_valid_url("sub.example.com:8080/api"));
        assert!(is_valid_url("localhost:3000"));
        assert!(is_valid_url("localhost"));
        assert!(is_valid_url("127.0.0.1"));
        assert!(is_valid_url("127.0.0.1:8080"));
        assert!(is_valid_url("example.xn--p1ai"));
    }

    #[test]
    fn valid_urls_with_protocol() {
        assert!(is_valid_url("http://example.com"));
        assert!(is_valid_url("http://localhost"));
        assert!(is_valid_url(
            "https://sub.example-site.org:8443/v1/test?a=1#b"
        ));
        assert!(is_valid_url("https://example.com:65535"));
    }

    #[test]
    fn invalid_protocols() {
        assert!(!is_valid_url("ftp://google.com"));
        assert!(!is_valid_url("://google.com"));
        assert!(!is_valid_url("http:/google.com"));
        assert!(!is_valid_url("https://"));
    }

    #[test]
    fn invalid_inputs_and_hosts() {
        assert!(!is_valid_url(""));
        assert!(!is_valid_url("   "));
        assert!(!is_valid_url("https://google .com"));
        assert!(!is_valid_url("https://:8080"));
        assert!(!is_valid_url(":8080"));
        assert!(!is_valid_url("google..com"));
        assert!(!is_valid_url(".google.com"));
        assert!(!is_valid_url("google.com:65536"));
        assert!(!is_valid_url("google.com:abc"));
        assert!(!is_valid_url("google.com:"));
        assert!(!is_valid_url("user@google.com"));
        assert!(!is_valid_url("bad_host.com"));
        assert!(!is_valid_url("google"));
        assert!(!is_valid_url("google:8080"));
        assert!(!is_valid_url("example.123"));
        assert!(!is_valid_url("example.123:8080"));
    }
}
