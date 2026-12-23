use std::time::Duration;

use cyber_scanner::{
    core::config::Config,
    scanner::crawler::{
        CrawlEvent::{UrlDiscovered, UrlVisited},
        Crawler,
    },
};
use reqwest::StatusCode;
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::TcpListener,
    sync::mpsc,
    task::JoinHandle,
    time::timeout,
};

async fn fixture_server() -> (String, JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();

    let server = tokio::spawn(async move {
        let mut requested_paths = Vec::new();

        for _ in 0..2 {
            let (stream, _) = listener.accept().await.unwrap();
            let mut reader = BufReader::new(stream);
            let mut request_line = String::new();
            reader.read_line(&mut request_line).await.unwrap();
            let path = request_line.split_whitespace().nth(1).unwrap().to_owned();

            let body = if path == "/" {
                format!(r#"<a href="http://{address}/child">child</a>"#)
            } else {
                "<p>leaf</p>".to_owned()
            };
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            reader
                .get_mut()
                .write_all(response.as_bytes())
                .await
                .unwrap();
            requested_paths.push(path);
        }

        requested_paths
    });

    (format!("http://{address}/"), server)
}

#[tokio::test]
async fn crawl_fetches_the_seed_and_its_discovered_link() {
    let (start_url, server) = fixture_server().await;
    let (sender, mut receiver) = mpsc::channel(1024);
    let crawler = Crawler::new(Config::new(&start_url, Some(1)).unwrap(), sender);

    timeout(Duration::from_secs(3), crawler.crawl())
        .await
        .expect("crawl timed out")
        .expect("crawl failed");

    let requested_paths = timeout(Duration::from_secs(3), server)
        .await
        .expect("fixture server timed out")
        .expect("fixture server task failed");

    let expected_paths = vec!["/", "/child"];
    for path in &requested_paths {
        assert!(expected_paths.contains(&path.as_str()))
    }

    let mut events = Vec::new();
    while let Ok(event) = receiver.try_recv() {
        events.push(event);
    }
    let mut events = events.iter();
    assert!(matches!(
        events.next().unwrap(),
        UrlVisited(_, StatusCode::OK)
    ));
    assert!(matches!(events.next().unwrap(), UrlDiscovered(_)));
    assert!(matches!(
        events.next().unwrap(),
        UrlVisited(_, StatusCode::OK)
    ));
}
