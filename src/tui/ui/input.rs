use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Modifier, Style},
    widgets::{Block, Paragraph, Widget},
};
use tui_input::Input;

pub fn focus_style(focused: bool) -> Style {
    if focused {
        Style::default()
            .fg(Color::LightCyan)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(Color::Black)
    }
}

pub fn render_input_box(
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
