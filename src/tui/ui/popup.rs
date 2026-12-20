use crossterm::event::{Event, KeyCode, KeyEvent};
use ratatui::{
    buffer::Buffer,
    layout::{Alignment, Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Clear, Paragraph, Widget},
};
use tui_input::{Input, backend::crossterm::EventHandler};

use crate::tui::ui::input::render_input_box;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmAction {
    Confirm,
    Cancel,
}

#[derive(Debug, Clone, Copy)]
pub struct ConfirmPopup {
    pub title: &'static str,
    pub message: &'static str,
    pub selected_yes: bool,
}

impl ConfirmPopup {
    pub fn new(title: &'static str, message: &'static str) -> Self {
        Self {
            title,
            message,
            selected_yes: true,
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent) -> Option<ConfirmAction> {
        match key.code {
            KeyCode::Left | KeyCode::Right | KeyCode::Tab => {
                self.selected_yes = !self.selected_yes;
                None
            }
            KeyCode::Char('y' | 'Y') => Some(ConfirmAction::Confirm),
            KeyCode::Char('n' | 'N') | KeyCode::Esc => Some(ConfirmAction::Cancel),
            KeyCode::Enter => Some(if self.selected_yes {
                ConfirmAction::Confirm
            } else {
                ConfirmAction::Cancel
            }),
            _ => None,
        }
    }
}

impl Widget for &ConfirmPopup {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let popup_area = centered_rect(55, 25, area);
        Clear.render(popup_area, buf);

        let text = vec![
            Line::from(self.message),
            Line::from(""),
            Line::from(vec![
                Span::styled(" [ Yes ] ", button_style(self.selected_yes, Color::Green)),
                Span::raw("   "),
                Span::styled(" [ No ] ", button_style(!self.selected_yes, Color::Red)),
            ]),
        ];

        Paragraph::new(text)
            .block(Block::bordered().title(self.title))
            .alignment(Alignment::Center)
            .render(popup_area, buf);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputAction {
    Submit(String),
    Cancel,
}

#[derive(Debug)]
pub struct InputPopup {
    pub title: &'static str,
    pub label: &'static str,
    pub input: Input,
}

impl InputPopup {
    #[allow(dead_code)]
    pub fn new(title: &'static str, label: &'static str) -> Self {
        Self {
            title,
            label,
            input: Input::default(),
        }
    }

    #[allow(dead_code)]
    pub fn handle_key(&mut self, key: KeyEvent) -> Option<InputAction> {
        match key.code {
            KeyCode::Enter => Some(InputAction::Submit(self.input.value().trim().to_string())),
            KeyCode::Esc => Some(InputAction::Cancel),
            _ => {
                self.input.handle_event(&Event::Key(key));
                None
            }
        }
    }
}

impl Widget for &InputPopup {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let inner = render_popup_frame(area, buf, 60, 25, self.title);
        let [input_row, hint_row] =
            Layout::vertical([Constraint::Length(3), Constraint::Min(1)]).areas(inner);

        render_input_box(input_row, buf, self.label, Some(&self.input), true);
        Paragraph::new("Enter: save | Esc: cancel")
            .alignment(Alignment::Center)
            .style(Style::default().fg(Color::DarkGray))
            .render(hint_row, buf);
    }
}

fn render_popup_frame(
    area: Rect,
    buf: &mut Buffer,
    percent_x: u16,
    percent_y: u16,
    title: &str,
) -> Rect {
    let popup_area = centered_rect(percent_x, percent_y, area);
    Clear.render(popup_area, buf);
    let block = Block::bordered().title(title);
    let inner = block.inner(popup_area);
    block.render(popup_area, buf);
    inner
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
