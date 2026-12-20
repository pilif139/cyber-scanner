use std::{
    collections::{HashSet, VecDeque},
    time::Duration,
};

use reqwest::Url;
use scraper::{Html, Selector};
use tokio::{sync::mpsc, task::JoinSet};
use tracing::{debug, warn};

use crate::core::{config::Config, rate_limiter::RateLimiterBuilder};

pub enum CrawlOutcome {
    RateLimited(String, Option<usize>),
    Ok(String, Vec<String>),
}

#[derive(Debug, Clone)]
pub enum CrawlEvent {
    UrlVisited(String),
    RateLimited(String, Option<usize>),
    Error(String),
}

pub type CrawlerSender = mpsc::Sender<CrawlEvent>;
pub type CrawlerReceiver = mpsc::Receiver<CrawlEvent>;

#[derive(Debug)]
pub struct Crawler {
    config: Config,
    sender: CrawlerSender,
}

impl Crawler {
    pub fn new(config: Config, sender: CrawlerSender) -> Self {
        Self { config, sender }
    }

    pub async fn crawl(&self) -> color_eyre::Result<()> {
        let client = reqwest::Client::new();
        let mut visited = HashSet::new();
        let mut queue = VecDeque::new();
        let mut join_set = JoinSet::new();

        let mut start_url = Url::parse(&self.config.url)?;
        start_url.set_query(None);
        start_url.set_fragment(None);
        let start = start_url.to_string();

        visited.insert(start.clone());
        queue.push_back(start.clone());
        debug!(%start, max_concurrency = self.config.max_concurency, "starting crawl");

        let mut rate_limiter = RateLimiterBuilder::new()
            .rps(5.0)
            .min_rps(0.5)
            .max_rps(50.0)
            .build()
            .unwrap();

        while !queue.is_empty() || !join_set.is_empty() {
            let can_spawn = !queue.is_empty() && join_set.len() < self.config.max_concurency;
            if can_spawn && rate_limiter.is_ready() {
                let url = queue.pop_front().unwrap();
                rate_limiter.record_request();
                debug!(%url, queue_len = queue.len(), in_flight = join_set.len(), "spawning fetch");

                let client_clone = client.clone();
                join_set.spawn(async move {
                    let resp = client_clone.get(&url).send().await?;
                    let status = resp.status();

                    let retry_after = resp
                        .headers()
                        .get("retry-after")
                        .and_then(|v| v.to_str().ok())
                        .and_then(|v| v.parse::<usize>().ok())
                        .filter(|&n| n > 0);

                    if let Some(retry_after) = retry_after {
                        debug!(%url, %status, retry_after, "rate limited via retry-after header");
                        return Ok::<_, color_eyre::Report>(CrawlOutcome::RateLimited(
                            url,
                            Some(retry_after),
                        ));
                    }

                    let status_code_429 = status == reqwest::StatusCode::TOO_MANY_REQUESTS;
                    if status_code_429 {
                        debug!(%url, %status, "rate limited via 429 status");
                        return Ok::<_, color_eyre::Report>(CrawlOutcome::RateLimited(url, None));
                    }

                    let page_url = resp.url().clone();
                    let body = resp.text().await?;
                    debug!(%url, %page_url, %status, body_len = body.len(), "fetched page");
                    Ok::<_, color_eyre::Report>(CrawlOutcome::Ok(
                        url,
                        Crawler::extract_links(&body, &page_url),
                    ))
                });
                continue;
            }

            tokio::select! {
                _ = rate_limiter.wait(), if can_spawn => {}
                Some(res) = join_set.join_next(), if !join_set.is_empty() => {
                    match res {
                        Ok(Ok(outcome)) => match outcome {
                            CrawlOutcome::Ok(url, links) => {
                                rate_limiter.record_success();
                                let _ = self.sender.send(CrawlEvent::UrlVisited(url)).await;
                                let mut added = 0;
                                for link in links {
                                    if visited.insert(link.clone()) {
                                        let _ = self.sender.send(CrawlEvent::UrlVisited(link.clone())).await;
                                        added += 1;
                                        queue.push_back(link);
                                    }
                                }
                                debug!(added, queue_len = queue.len(), visited_len = visited.len(), "processed extracted links");
                            }
                            CrawlOutcome::RateLimited(url, retry_after) => {
                                if let Some(retry_after) = retry_after {
                                    let _ = self.sender.send(
                                        CrawlEvent::RateLimited(url.clone(), Some(retry_after))
                                    ).await;
                                    rate_limiter.defer_next_allowed_by(Duration::from_secs(retry_after as u64));
                                } else {
                                    let _ = self.sender.send(CrawlEvent::RateLimited(url.clone(), None)).await;
                                }
                                rate_limiter.record_throttling();
                                debug!(%url, ?retry_after, "requeued rate-limited url");
                                queue.push_back(url);
                            }
                        },
                        Ok(Err(err)) => {
                            warn!(?err, "fetch task failed");
                            let _ = self.sender.send(CrawlEvent::Error(err.to_string())).await;
                        }
                        Err(err) => {
                            warn!(?err, "fetch task panicked or was cancelled");
                            let _ = self.sender.send(CrawlEvent::Error(err.to_string())).await;
                        }
                    }
                }
            };
        }

        debug!(visited_len = visited.len(), "crawl finished");
        Ok(())
    }

    fn extract_links(document: &str, base_url: &Url) -> Vec<String> {
        let document = Html::parse_document(document);
        let selector = Selector::parse("a").unwrap();

        let mut links = Vec::new();
        let mut total_anchors = 0usize;
        let mut skipped_fragments = 0usize;
        let mut skipped_external = 0usize;

        for element in document.select(&selector) {
            total_anchors += 1;
            let Some(href) = element.value().attr("href") else {
                continue;
            };

            // skip links like #about since its the same url
            if href.starts_with('#') {
                skipped_fragments += 1;
                continue;
            }

            let Ok(mut url) = base_url.join(href) else {
                continue;
            };

            if !matches!(url.scheme(), "http" | "https") || url.host_str() != base_url.host_str() {
                skipped_external += 1;
                continue;
            }

            url.set_query(None);
            url.set_fragment(None);

            let link = url.to_string();
            if links.contains(&link) {
                continue;
            }

            links.push(link);
        }

        debug!(
            %base_url,
            total_anchors,
            extracted = links.len(),
            skipped_fragments,
            skipped_external,
            "extracted links from document"
        );

        links
    }
}

#[cfg(test)]
mod tests {
    use reqwest::Url;

    use super::Crawler;

    fn base_url() -> Url {
        Url::parse("https://example.com/about").unwrap()
    }

    #[test]
    fn extracts_all_links_in_document_order() {
        let document = r#"
            <html>
                <body>
                    <a href="https://example.com">First</a>
                    <a href="/about">Second</a>
                    <a href="contact.html">Third</a>
                </body>
            </html>
        "#;

        let links = Crawler::extract_links(document, &base_url());

        assert_eq!(
            links,
            vec![
                "https://example.com/",
                "https://example.com/about",
                "https://example.com/contact.html",
            ]
        );
    }

    #[test]
    fn ignores_anchors_without_href() {
        let document = r#"
            <a>Missing href</a>
            <a href="/present">Has href</a>
        "#;

        let links = Crawler::extract_links(document, &base_url());

        assert_eq!(links, vec!["https://example.com/present"]);
    }

    #[test]
    fn returns_empty_vec_when_document_has_no_links() {
        let document = "<html><body><p>No links</p></body></html>";

        let links = Crawler::extract_links(document, &base_url());

        assert!(links.is_empty());
    }

    #[test]
    fn ignores_same_document_fragment_links() {
        let document = r##"
            <a href="#section">Jump to section</a>
            <a href="/about">About</a>
        "##;

        let links = Crawler::extract_links(document, &base_url());

        assert_eq!(links, vec!["https://example.com/about"]);
    }

    #[test]
    fn ignores_duplicates() {
        let document = r#"
            <a href="/about">About</a>
            <a href="/about">About</a>
            <a href="/hello">Hello</a>
        "#;

        let links = Crawler::extract_links(document, &base_url());

        assert_eq!(
            links,
            vec!["https://example.com/about", "https://example.com/hello"]
        );
    }

    #[test]
    fn strips_query_params_and_fragments_and_deduplicates() {
        let document = r##"
            <a href="/search?q=one">One</a>
            <a href="/search?q=two#top">Two</a>
            <a href="https://example.com/search">Plain</a>
        "##;

        let links = Crawler::extract_links(document, &base_url());

        assert_eq!(links, vec!["https://example.com/search"]);
    }

    #[test]
    fn ignores_external_hosts_and_non_http_schemes() {
        let document = r#"
            <a href="https://other.com/page">External</a>
            <a href="mailto:test@example.com">Mail</a>
            <a href="/hello">Internal</a>
        "#;

        let links = Crawler::extract_links(document, &base_url());

        assert_eq!(links, vec!["https://example.com/hello"]);
    }
}
