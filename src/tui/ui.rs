pub mod input;
pub mod popup;

use ratatui::{buffer::Buffer, layout::Rect, widgets::Widget};

use crate::tui::app::{Screen, TuiApp};

impl Widget for &TuiApp {
    /// Renders the active screen widget.
    fn render(self, area: Rect, buf: &mut Buffer) {
        match &self.screen {
            Screen::Setup(form) => form.render(area, buf),
            Screen::Scan(scan_widget) => scan_widget.render(area, buf),
        }
    }
}
