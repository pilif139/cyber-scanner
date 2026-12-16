use std::{
    collections::{HashSet, VecDeque},
    time::Duration,
};

use scraper::{Html, Selector};
use tokio::{task::JoinSet, time::Instant, time::sleep_until};

use crate::core::config::Config;

pub enum CrawlOutcome {
    RateLimited(String),
    Timeout(usize),
    Ok(Vec<String>),
}

struct Crawler {
    config: Config,
}

impl Crawler {
    async fn crawl(&self) -> color_eyre::Result<()> {
        let client = reqwest::Client::new();
        let mut visited = HashSet::new();
        let mut queue = VecDeque::new();
        let mut join_set = JoinSet::new();

        visited.insert(self.config.url.clone());
        queue.push_back(self.config.url.clone());

        let mut rps = 5.0;
        let min_rps: f64 = 0.5;
        let max_rps: f64 = 50.0;
        let mut next_spawn = Instant::now();

        while !queue.is_empty() || !join_set.is_empty() {
            let can_spawn = !queue.is_empty() && join_set.len() < self.config.max_concurency;
            if can_spawn && Instant::now() > next_spawn {
                let url = queue.pop_front().unwrap();
                next_spawn = Instant::now() + Duration::from_secs_f64(1.0 / rps);

                let client_clone = client.clone();
                join_set.spawn(async move {
                    let resp = client_clone.get(&url).send().await?;

                    let status_code_429 = resp.status() == reqwest::StatusCode::TOO_MANY_REQUESTS;
                    if status_code_429 {
                        return Ok::<_, color_eyre::Report>(CrawlOutcome::RateLimited(url));
                    }

                    let retry_after = resp
                        .headers()
                        .get("retry-after")
                        .and_then(|v| v.to_str().ok())
                        .map(|v| v.parse::<usize>().ok());
                    let retry_after = retry_after.unwrap_or(Some(0));

                    if let Some(retry_after) = retry_after
                        && retry_after > 0
                    {
                        return Ok::<_, color_eyre::Report>(CrawlOutcome::Timeout(retry_after));
                    }

                    let body = resp.text().await?;
                    Ok::<_, color_eyre::Report>(CrawlOutcome::Ok(Crawler::extract_links(&body)))
                });
                continue;
            }

            tokio::select! {
                _ = sleep_until(next_spawn), if can_spawn => {}
                Some(res) = join_set.join_next(), if !join_set.is_empty() => {
                    if let Ok(Ok(outcome)) = res {
                        match outcome {
                            CrawlOutcome::Ok(links) => {
                                rps = (rps + 0.25).min(max_rps);
                                for link in links{
                                    if visited.insert(link.clone()){
                                        queue.push_back(link);
                                    }
                                }
                            }
                            CrawlOutcome::RateLimited(_) => todo!(),
                            CrawlOutcome::Timeout(_) => todo!(),
                        }
                    }
                }
            };
        }

        Ok(())
    }

    fn extract_links(document: &str) -> Vec<String> {
        let document = Html::parse_document(document);
        let selector = Selector::parse("a").unwrap();

        let mut links = Vec::new();

        for element in document.select(&selector) {
            let href = element.value().attr("href");
            if let Some(href) = href {
                // skip links like #about since its the same url
                if href.starts_with("#") {
                    continue;
                }

                let link = href.to_owned();
                if links.contains(&link) {
                    continue;
                }

                links.push(link);
            }
        }

        links
    }
}

#[cfg(test)]
mod tests {
    use super::Crawler;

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

        let links = Crawler::extract_links(document);

        assert_eq!(
            links,
            vec!["https://example.com", "/about", "contact.html",]
        );
    }

    #[test]
    fn ignores_anchors_without_href() {
        let document = r#"
            <a>Missing href</a>
            <a href="/present">Has href</a>
        "#;

        let links = Crawler::extract_links(document);

        assert_eq!(links, vec!["/present"]);
    }

    #[test]
    fn returns_empty_vec_when_document_has_no_links() {
        let document = "<html><body><p>No links</p></body></html>";

        let links = Crawler::extract_links(document);

        assert!(links.is_empty());
    }

    #[test]
    fn ignores_same_document_fragment_links() {
        let document = r##"
            <a href="#section">Jump to section</a>
            <a href="/about">About</a>
        "##;

        let links = Crawler::extract_links(document);

        assert_eq!(links, vec!["/about"]);
    }

    #[test]
    fn ignores_duplicates() {
        let document = r#"
            <a href="/about">About</a>
            <a href="/about">About</a>
            <a href="/hello">Hello</a>
        "#;

        let links = Crawler::extract_links(document);

        assert_eq!(links, vec!["/about", "/hello"])
    }
}
