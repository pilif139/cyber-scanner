use std::collections::BTreeMap;

use crossterm::event::{Event, KeyCode, KeyEvent};
use ratatui::{
    buffer::Buffer,
    layout::{Alignment, Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Clear, Paragraph, Widget},
};
use tui_input::{Input, backend::crossterm::EventHandler};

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
    pub const INPUTS: [Self; 2] = [Self::TargetUrl, Self::MaxConcurency];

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
    pub inputs: BTreeMap<SetupField, Input>,
    pub status: Option<String>,
    pub confirming: bool,
    pub confirm_yes: bool,
}

impl Default for SetupForm {
    fn default() -> Self {
        Self {
            focus: SetupField::TargetUrl,
            inputs: BTreeMap::new(),
            status: None,
            confirming: false,
            confirm_yes: true,
        }
    }
}

impl SetupForm {
    fn field_value(&self, field: SetupField) -> String {
        self.inputs
            .get(&field)
            .map(Input::value)
            .unwrap_or("")
            .trim()
            .to_string()
    }

    fn target_url(&self) -> String {
        self.field_value(SetupField::TargetUrl)
    }

    fn max_concurency(&self) -> String {
        self.field_value(SetupField::MaxConcurency)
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
            _ if self.focus != SetupField::Submit => {
                self.inputs
                    .entry(self.focus)
                    .or_default()
                    .handle_event(&Event::Key(key));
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

impl Widget for &SetupForm {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let outer = Block::new()
            .title("--==_*✦*Setup✦_*^==--")
            .title_alignment(Alignment::Center);
        let inner = outer.inner(area);
        outer.render(area, buf);

        let mut constraints = vec![Constraint::Length(3); SetupField::INPUTS.len()];
        constraints.extend([
            Constraint::Length(3),
            Constraint::Length(2),
            Constraint::Min(1),
        ]);
        let rows = Layout::vertical(constraints).split(inner);
        let (input_rows, rest) = rows.split_at(SetupField::INPUTS.len());
        let [submit_row, status_row, footer_row] = *rest else {
            unreachable!("layout has 3 trailing rows");
        };

        for (row, field) in input_rows.iter().copied().zip(SetupField::INPUTS) {
            render_input_box(
                row,
                buf,
                field.label(),
                self.inputs.get(&field),
                self.focus == field,
            );
        }

        let submit_focused = self.focus == SetupField::Submit;
        let submit_area = Layout::horizontal([
            Constraint::Max(32),
            Constraint::Fill(1),
            Constraint::Fill(1),
        ])
        .split(submit_row)[0];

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

        let status = self.status.as_deref().unwrap_or("");
        Paragraph::new(status)
            .style(Style::default().fg(Color::Red))
            .render(status_row, buf);

        Paragraph::new("Up/Down: move | Enter: submit | Esc: quit")
            .style(Style::default().fg(Color::DarkGray))
            .render(footer_row, buf);

        if self.confirming {
            render_confirm_popup(area, buf, self.confirm_yes);
        }
    }
}

fn render_input_box(
    area: Rect,
    buf: &mut Buffer,
    label: &str,
    input: Option<&Input>,
    focused: bool,
) {
    let width = area.width.saturating_sub(2) as usize;
    let scroll = input.map(|i| i.visual_scroll(width)).unwrap_or(0);
    let value = input.map(Input::value).unwrap_or("");
    let text = if focused {
        format!("{value}_")
    } else {
        value.to_string()
    };
    Paragraph::new(text)
        .scroll((0, scroll as u16))
        .block(
            Block::bordered()
                .title(label)
                .border_style(focus_style(focused)),
        )
        .render(area, buf);
}

fn render_confirm_popup(area: Rect, buf: &mut Buffer, confirm_yes: bool) {
    let popup_area = centered_rect(55, 25, area);
    Clear.render(popup_area, buf);

    let text = vec![
        Line::from("Are you sure you want to scan this website for security vulnerabilities?"),
        Line::from(""),
        Line::from(vec![
            Span::styled(" [ Yes ] ", button_style(confirm_yes, Color::Green)),
            Span::raw("   "),
            Span::styled(" [ No ] ", button_style(!confirm_yes, Color::Red)),
        ]),
    ];

    Paragraph::new(text)
        .block(Block::bordered().title(" Confirm "))
        .alignment(Alignment::Center)
        .render(popup_area, buf);
}

fn button_style(selected: bool, color: Color) -> Style {
    if selected {
        Style::default()
            .fg(Color::Black)
            .bg(color)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(color)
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
