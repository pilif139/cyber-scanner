use std::time::{Duration, Instant};

use crate::{
    core::config::Config,
    scanner::crawler::{CrawlEvent, Crawler},
    tui::event::{AppEvent, Event, EventSender},
};
use ratatui::{
    buffer::Buffer,
    layout::{Alignment, Constraint, Layout, Rect},
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Block, List, ListItem, Paragraph, Widget},
};
use tokio::sync::mpsc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UrlStatus {
    Ok,
    RateLimited { retry_until: Option<Instant> },
    Error,
}

#[derive(Debug, Clone)]
struct ScanEntry {
    url: String,
    status: UrlStatus,
}

#[derive(Debug)]
pub struct ScanWidget {
    scanned_links: Vec<ScanEntry>,
    finished: bool,
}

impl ScanWidget {
    pub fn new(config: Config, event_sender: EventSender) -> Self {
        let (crawler_tx, mut crawler_rx) = mpsc::channel(1024);

        let crawler = Crawler::new(config, crawler_tx);
        tokio::spawn(async move {
            let _ = crawler.crawl().await;
        });

        tokio::spawn(async move {
            while let Some(crawl_event) = crawler_rx.recv().await {
                if event_sender
                    .send(Event::App(AppEvent::ScanEvent(crawl_event)))
                    .is_err()
                {
                    return;
                }
            }
            let _ = event_sender.send(Event::App(AppEvent::ScanFinished));
        });

        Self {
            scanned_links: Vec::with_capacity(10),
            finished: false,
        }
    }

    pub fn mark_finished(&mut self) {
        self.finished = true;
    }

    pub fn handle_events(&mut self, event: CrawlEvent) {
        match event {
            CrawlEvent::UrlVisited(link) => self.upsert_status(link, UrlStatus::Ok),
            CrawlEvent::RateLimited(url, retry_after) => {
                let retry_until = retry_after
                    .filter(|&secs| secs > 0)
                    .map(|secs| Instant::now() + Duration::from_secs(secs as u64));
                self.upsert_status(url, UrlStatus::RateLimited { retry_until });
            }
            CrawlEvent::Error(url) => self.upsert_status(url, UrlStatus::Error),
        }
    }

    /// updates item status if its already in scanned_links or pushes it if its new
    fn upsert_status(&mut self, url: String, status: UrlStatus) {
        if let Some(entry) = self.scanned_links.iter_mut().find(|e| e.url == url) {
            entry.status = status;
        } else {
            self.scanned_links.push(ScanEntry { url, status });
        }
    }

    fn render_at(&self, area: Rect, buf: &mut Buffer, now: Instant) {
        let outer = Block::new()
            .title("--==_*✦*Scan✦_*^==--")
            .title_alignment(Alignment::Center);
        let inner = outer.inner(area);
        outer.render(area, buf);

        let [list_row, footer_row] =
            Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(inner);

        let list_block = Block::bordered().title(format!(" URLs ({}) ", self.scanned_links.len()));

        if self.scanned_links.is_empty() {
            let placeholder = if self.finished {
                "SCAN ENDED"
            } else {
                "Scanning..."
            };
            Paragraph::new(placeholder)
                .style(Style::default().fg(Color::DarkGray))
                .block(list_block)
                .render(list_row, buf);
        } else {
            let visible_rows = list_block.inner(list_row).height as usize;
            let start = self.scanned_links.len().saturating_sub(visible_rows);
            let items: Vec<ListItem<'_>> = self.scanned_links[start..]
                .iter()
                .map(|entry| {
                    ListItem::new(Line::from(vec![
                        Span::raw(entry.url.as_str()),
                        Span::raw("  "),
                        status_span(&entry.status, now),
                    ]))
                })
                .collect();

            List::new(items).block(list_block).render(list_row, buf);
        }

        let footer = if self.finished {
            Line::from(vec![
                Span::styled("SCAN ENDED", Style::default().fg(Color::Green)),
                Span::styled(" | Esc: quit", Style::default().fg(Color::DarkGray)),
            ])
        } else {
            Line::from(Span::styled(
                "Esc: quit",
                Style::default().fg(Color::DarkGray),
            ))
        };
        Paragraph::new(footer).render(footer_row, buf);
    }
}

impl Widget for &ScanWidget {
    fn render(self, area: Rect, buf: &mut Buffer) {
        self.render_at(area, buf, Instant::now());
    }
}

fn status_span(status: &UrlStatus, now: Instant) -> Span<'static> {
    match status {
        UrlStatus::Ok => Span::styled("[OK]", Style::default().fg(Color::Green)),
        UrlStatus::RateLimited { retry_until: None } => {
            Span::styled("[RATE LIMITED]", Style::default().fg(Color::Yellow))
        }
        UrlStatus::RateLimited {
            retry_until: Some(deadline),
        } => {
            let remaining = deadline.saturating_duration_since(now);
            let text = if remaining.is_zero() {
                "[RATE LIMITED - retrying...]".to_string()
            } else {
                format!("[RATE LIMITED - retry in {}]", format_duration(remaining))
            };
            Span::styled(text, Style::default().fg(Color::Yellow))
        }
        UrlStatus::Error => Span::styled("[ERROR]", Style::default().fg(Color::Red)),
    }
}

fn format_duration(duration: Duration) -> String {
    let secs = duration.as_secs_f64().ceil() as u64;
    if secs >= 60 {
        format!("{}m {:02}s", secs / 60, secs % 60)
    } else {
        format!("{secs}s")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_widget() -> ScanWidget {
        ScanWidget {
            scanned_links: Vec::new(),
            finished: false,
        }
    }

    fn buffer_text(buf: &Buffer) -> String {
        let mut lines = Vec::new();
        for y in 0..buf.area.height {
            let line: String = (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect();
            lines.push(line);
        }
        lines.join("\n")
    }

    fn find_cell<'a>(buf: &'a Buffer, needle: &str) -> Option<&'a ratatui::buffer::Cell> {
        let chars: Vec<char> = needle.chars().collect();
        for y in 0..buf.area.height {
            let row: String = (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect();
            if let Some(byte_idx) = row.find(needle) {
                let col = row[..byte_idx].chars().count() as u16;
                if chars.len() <= row.len() {
                    return Some(&buf[(col, y)]);
                }
            }
        }
        None
    }

    #[test]
    fn renders_scanning_placeholder_when_empty() {
        let widget = empty_widget();
        let area = Rect::new(0, 0, 60, 8);
        let mut buf = Buffer::empty(area);

        widget.render_at(area, &mut buf, Instant::now());

        let text = buffer_text(&buf);
        assert!(text.contains("URLs (0)"));
        assert!(text.contains("Scanning..."));
    }

    #[test]
    fn renders_ok_status_in_green() {
        let mut widget = empty_widget();
        widget.handle_events(CrawlEvent::UrlVisited("https://example.com/ok".into()));

        let area = Rect::new(0, 0, 60, 8);
        let mut buf = Buffer::empty(area);
        widget.render_at(area, &mut buf, Instant::now());

        let text = buffer_text(&buf);
        assert!(text.contains("https://example.com/ok"));
        assert!(text.contains("[OK]"));
        assert_eq!(find_cell(&buf, "[OK]").unwrap().fg, Color::Green);
    }

    #[test]
    fn renders_rate_limited_without_retry_after() {
        let mut widget = empty_widget();
        widget.handle_events(CrawlEvent::RateLimited(
            "https://example.com/slow".into(),
            None,
        ));

        let area = Rect::new(0, 0, 60, 8);
        let mut buf = Buffer::empty(area);
        widget.render_at(area, &mut buf, Instant::now());

        let text = buffer_text(&buf);
        assert!(text.contains("https://example.com/slow"));
        assert!(text.contains("[RATE LIMITED]"));
        assert_eq!(find_cell(&buf, "[RATE LIMITED]").unwrap().fg, Color::Yellow);
    }

    #[test]
    fn renders_rate_limited_countdown_and_retrying() {
        let now = Instant::now();
        let mut widget = empty_widget();
        widget.upsert_status(
            "https://example.com/wait".into(),
            UrlStatus::RateLimited {
                retry_until: Some(now + Duration::from_secs(5)),
            },
        );

        let area = Rect::new(0, 0, 70, 8);
        let mut buf = Buffer::empty(area);
        widget.render_at(area, &mut buf, now);
        assert!(buffer_text(&buf).contains("[RATE LIMITED - retry in 5s]"));

        let mut buf = Buffer::empty(area);
        widget.render_at(area, &mut buf, now + Duration::from_millis(2100));
        assert!(buffer_text(&buf).contains("[RATE LIMITED - retry in 3s]"));

        let mut buf = Buffer::empty(area);
        widget.render_at(area, &mut buf, now + Duration::from_secs(5));
        assert!(buffer_text(&buf).contains("[RATE LIMITED - retrying...]"));
        assert_eq!(
            find_cell(&buf, "[RATE LIMITED - retrying...]").unwrap().fg,
            Color::Yellow
        );
    }

    #[test]
    fn updates_existing_url_status_in_place() {
        let mut widget = empty_widget();
        let url = "https://example.com/page".to_string();
        widget.handle_events(CrawlEvent::UrlVisited(url.clone()));
        widget.handle_events(CrawlEvent::RateLimited(url.clone(), Some(10)));

        assert_eq!(widget.scanned_links.len(), 1);
        assert_eq!(widget.scanned_links[0].url, url);
        assert!(matches!(
            widget.scanned_links[0].status,
            UrlStatus::RateLimited {
                retry_until: Some(_)
            }
        ));
    }

    #[test]
    fn renders_error_status_in_red() {
        let mut widget = empty_widget();
        widget.handle_events(CrawlEvent::Error("https://example.com/bad".into()));

        let area = Rect::new(0, 0, 60, 8);
        let mut buf = Buffer::empty(area);
        widget.render_at(area, &mut buf, Instant::now());

        assert!(buffer_text(&buf).contains("[ERROR]"));
        assert_eq!(find_cell(&buf, "[ERROR]").unwrap().fg, Color::Red);
    }

    #[test]
    fn formats_durations() {
        assert_eq!(format_duration(Duration::from_millis(100)), "1s");
        assert_eq!(format_duration(Duration::from_secs(5)), "5s");
        assert_eq!(format_duration(Duration::from_secs(60)), "1m 00s");
        assert_eq!(format_duration(Duration::from_secs(125)), "2m 05s");
    }

    #[test]
    fn shows_most_recent_urls_when_list_overflows() {
        let mut widget = empty_widget();
        for i in 0..5 {
            widget.handle_events(CrawlEvent::UrlVisited(format!("https://example.com/{i}")));
        }

        // height 6 => 1 outer title + 2 list borders + 2 visible list rows + 1 footer
        let area = Rect::new(0, 0, 60, 6);
        let mut buf = Buffer::empty(area);
        widget.render_at(area, &mut buf, Instant::now());

        let text = buffer_text(&buf);
        assert!(text.contains("URLs (5)"));
        assert!(!text.contains("https://example.com/0"));
        assert!(text.contains("https://example.com/3"));
        assert!(text.contains("https://example.com/4"));
    }

    #[test]
    fn renders_scan_ended_when_finished() {
        let mut widget = empty_widget();
        widget.mark_finished();

        let area = Rect::new(0, 0, 60, 8);
        let mut buf = Buffer::empty(area);
        widget.render_at(area, &mut buf, Instant::now());

        let text = buffer_text(&buf);
        assert!(text.contains("SCAN ENDED"));
    }
}
