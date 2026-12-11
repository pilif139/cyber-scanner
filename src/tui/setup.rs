use std::collections::BTreeMap;

use crossterm::event::{KeyCode, KeyEvent};
use ratatui::{
    buffer::Buffer,
    layout::{Alignment, Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    widgets::{Block, BorderType, Paragraph, Widget},
};

use crate::tui::event::AppEvent;

/// Focusable elements on the setup screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SetupField {
    TargetUrl,
    MaxDepth,
    Submit,
}

impl SetupField {
    pub const INPUTS: [Self; 2] = [Self::TargetUrl, Self::MaxDepth];

    pub fn label(self) -> &'static str {
        match self {
            Self::TargetUrl => "Target URL",
            Self::MaxDepth => "Max Depth",
            Self::Submit => "[ Submit ]",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::TargetUrl => Self::MaxDepth,
            Self::MaxDepth | Self::Submit => Self::Submit,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            Self::TargetUrl | Self::MaxDepth => Self::TargetUrl,
            Self::Submit => Self::MaxDepth,
        }
    }
}

/// State and input handling for the setup screen.
#[derive(Debug)]
pub struct SetupForm {
    pub focus: SetupField,
    pub values: BTreeMap<SetupField, String>,
    pub status: Option<String>,
}

impl Default for SetupForm {
    fn default() -> Self {
        Self {
            focus: SetupField::TargetUrl,
            values: BTreeMap::new(),
            status: None,
        }
    }
}

impl SetupForm {
    pub fn handle_key(&mut self, key: KeyEvent) -> Option<AppEvent> {
        match key.code {
            KeyCode::Up => self.focus = self.focus.prev(),
            KeyCode::Down => self.focus = self.focus.next(),
            KeyCode::Enter if self.focus == SetupField::Submit => return Some(AppEvent::Submit),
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
        let url = self
            .values
            .get(&SetupField::TargetUrl)
            .map(String::as_str)
            .unwrap_or("");
        let depth = self
            .values
            .get(&SetupField::MaxDepth)
            .map(String::as_str)
            .unwrap_or("");
        self.status = Some(format!("Submitted: {url} (depth: {depth})"));
    }
}

pub struct SetupWidget<'a> {
    pub form: &'a SetupForm,
}

impl Widget for SetupWidget<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let outer = Block::bordered()
            .title("Setup")
            .title_alignment(Alignment::Center)
            .border_type(BorderType::Rounded);
        let inner = outer.inner(area);
        outer.render(area, buf);

        let rows = Layout::vertical([
            Constraint::Length(3),
            Constraint::Length(3),
            Constraint::Length(3),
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
        Paragraph::new(SetupField::Submit.label())
            .alignment(Alignment::Center)
            .style(focus_style(submit_focused))
            .block(Block::bordered().border_style(focus_style(submit_focused)))
            .render(rows[2], buf);

        let footer = self
            .form
            .status
            .as_deref()
            .unwrap_or("Up/Down: move | Enter: submit | Esc: quit");
        Paragraph::new(footer)
            .alignment(Alignment::Center)
            .style(Style::default().fg(Color::DarkGray))
            .render(rows[3], buf);
    }
}

fn focus_style(focused: bool) -> Style {
    if focused {
        Style::default()
            .fg(Color::Yellow)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(Color::Gray)
    }
}
