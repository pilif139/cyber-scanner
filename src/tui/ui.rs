use ratatui::{buffer::Buffer, layout::Rect, widgets::Widget};

use crate::tui::{
    app::{App, Screen},
    setup::SetupWidget,
};

impl Widget for &App {
    /// Renders the active screen widget.
    fn render(self, area: Rect, buf: &mut Buffer) {
        match &self.screen {
            Screen::Setup(form) => SetupWidget { form }.render(area, buf),
        }
    }
}
