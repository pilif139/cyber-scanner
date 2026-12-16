use std::collections::BTreeMap;

use crossterm::event::{KeyCode, KeyEvent};
use ratatui::{
    buffer::Buffer,
    layout::{Alignment, Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Clear, Paragraph, Widget},
};

use crate::core::{config::Config, url::is_valid_url};
use crate::tui::event::AppEvent;

/// Focusable elements on the setup screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SetupField {
    TargetUrl,
    MaxConcurency,
    Submit,
}

impl SetupField {
    pub const INPUTS: [Self; 1] = [Self::TargetUrl];

    pub fn label(self) -> &'static str {
        match self {
            Self::TargetUrl => "Target URL",
            Self::MaxConcurency => "Max concurency",
            Self::Submit => "[ ENGAGE SCAN ]",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::TargetUrl => Self::MaxConcurency,
            Self::MaxConcurency | Self::Submit => Self::Submit,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            Self::TargetUrl | Self::MaxConcurency => Self::TargetUrl,
            Self::Submit => Self::MaxConcurency,
        }
    }
}

/// State and input handling for the setup screen.
#[derive(Debug)]
pub struct SetupForm {
    pub focus: SetupField,
    pub values: BTreeMap<SetupField, String>,
    pub status: Option<String>,
    pub confirming: bool,
    pub confirm_yes: bool,
}

impl Default for SetupForm {
    fn default() -> Self {
        Self {
            focus: SetupField::TargetUrl,
            values: BTreeMap::new(),
            status: None,
            confirming: false,
            confirm_yes: true,
        }
    }
}

impl SetupForm {
    fn target_url(&self) -> String {
        self.values
            .get(&SetupField::TargetUrl)
            .map(String::as_str)
            .unwrap_or("")
            .trim()
            .to_string()
    }

    fn max_concurency(&self) -> String {
        self.values
            .get(&SetupField::MaxConcurency)
            .map(String::as_str)
            .unwrap_or("")
            .trim()
            .to_string()
    }

    pub fn handle_key(&mut self, key: KeyEvent) -> Option<AppEvent> {
        if self.confirming {
            match key.code {
                KeyCode::Left | KeyCode::Right | KeyCode::Tab => {
                    self.confirm_yes = !self.confirm_yes;
                }
                KeyCode::Char('y' | 'Y') => {
                    self.confirming = false;
                    return Some(AppEvent::StartScan(Config::new(
                        self.target_url(),
                        self.max_concurency().parse().ok(),
                    )));
                }
                KeyCode::Char('n' | 'N') => {
                    self.confirming = false;
                }
                KeyCode::Enter => {
                    self.confirming = false;
                    if self.confirm_yes {
                        return Some(AppEvent::StartScan(Config::new(
                            self.target_url(),
                            self.max_concurency().parse().ok(),
                        )));
                    }
                }
                _ => {}
            }
            return None;
        }

        match key.code {
            KeyCode::Up => self.focus = self.focus.prev(),
            KeyCode::Down => self.focus = self.focus.next(),
            KeyCode::Enter if self.focus == SetupField::Submit => {
                return Some(AppEvent::SetupSubmit);
            }
            KeyCode::Enter => self.focus = self.focus.next(),
            KeyCode::Backspace if self.focus != SetupField::Submit => {
                if let Some(val) = self.values.get_mut(&self.focus) {
                    val.pop();
                }
            }
            KeyCode::Char(c) if self.focus != SetupField::Submit => {
                self.values.entry(self.focus).or_default().push(c);
            }
            _ => {}
        }
        None
    }

    pub fn submit(&mut self) {
        let url = self.target_url();

        if is_valid_url(&url) {
            self.status = None;
            self.confirming = true;
            self.confirm_yes = true;
        } else {
            self.status = Some("Invalid URL: expected http(s)://host[:port][/path]".to_string());
        }
    }
}

pub struct SetupWidget<'a> {
    pub form: &'a SetupForm,
}

impl Widget for SetupWidget<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let outer = Block::new()
            .title("--==_*✦*Setup✦_*^==--")
            .title_alignment(Alignment::Center);
        let inner = outer.inner(area);
        outer.render(area, buf);

        let rows = Layout::vertical([
            Constraint::Length(3),
            Constraint::Length(3),
            Constraint::Length(2),
            Constraint::Min(1),
        ])
        .split(inner);

        for (row, field) in rows.iter().zip(SetupField::INPUTS) {
            let focused = self.form.focus == field;
            let raw = self
                .form
                .values
                .get(&field)
                .map(String::as_str)
                .unwrap_or("");
            let text = if focused {
                format!("{raw}_")
            } else {
                raw.to_string()
            };
            Paragraph::new(text)
                .block(
                    Block::bordered()
                        .title(field.label())
                        .border_style(focus_style(focused)),
                )
                .render(*row, buf);
        }

        let submit_focused = self.form.focus == SetupField::Submit;
        let submit_area = Layout::horizontal([
            Constraint::Max(32),
            Constraint::Fill(1),
            Constraint::Fill(1),
        ])
        .split(rows[1])[0];

        let (submit_label, submit_border_type, submit_border_style) = if submit_focused {
            (
                "▶ [ ENGAGE SCAN ] ◀",
                BorderType::HeavyDoubleDashed,
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            )
        } else {
            (
                SetupField::Submit.label(),
                BorderType::Plain,
                focus_style(false),
            )
        };

        let submit_block = Block::bordered()
            .border_type(submit_border_type)
            .border_style(submit_border_style);

        Paragraph::new(submit_label)
            .alignment(Alignment::Center)
            .style(focus_style(submit_focused))
            .block(submit_block)
            .render(submit_area, buf);

        let status = self.form.status.as_deref().unwrap_or("");
        Paragraph::new(status)
            .style(Style::default().fg(Color::Red))
            .render(rows[2], buf);

        Paragraph::new("Up/Down: move | Enter: submit | Esc: quit")
            .style(Style::default().fg(Color::DarkGray))
            .render(rows[rows.len() - 1], buf);

        if self.form.confirming {
            let popup_area = centered_rect(55, 25, area);
            Clear.render(popup_area, buf);

            let yes_style = if self.form.confirm_yes {
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Green)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::Green)
            };
            let no_style = if !self.form.confirm_yes {
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Red)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::Red)
            };

            let text = vec![
                Line::from(
                    "Are you sure you want to scan this website for security vulnerabilities?",
                ),
                Line::from(""),
                Line::from(vec![
                    Span::styled(" [ Yes ] ", yes_style),
                    Span::raw("   "),
                    Span::styled(" [ No ] ", no_style),
                ]),
            ];

            Paragraph::new(text)
                .block(Block::bordered().title(" Confirm "))
                .alignment(Alignment::Center)
                .render(popup_area, buf);
        }
    }
}

fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let vertical = Layout::vertical([
        Constraint::Percentage((100 - percent_y) / 2),
        Constraint::Percentage(percent_y),
        Constraint::Percentage((100 - percent_y) / 2),
    ])
    .split(r);

    Layout::horizontal([
        Constraint::Percentage((100 - percent_x) / 2),
        Constraint::Percentage(percent_x),
        Constraint::Percentage((100 - percent_x) / 2),
    ])
    .split(vertical[1])[1]
}

fn focus_style(focused: bool) -> Style {
    if focused {
        Style::default()
            .fg(Color::LightCyan)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(Color::Black)
    }
}
