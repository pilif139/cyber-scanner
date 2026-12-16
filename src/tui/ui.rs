use ratatui::{
    buffer::Buffer,
    layout::Rect,
    widgets::{Block, Paragraph, Widget},
};

use crate::tui::{
    app::{Screen, TuiApp},
    setup::SetupWidget,
};

impl Widget for &TuiApp {
    /// Renders the active screen widget.
    fn render(self, area: Rect, buf: &mut Buffer) {
        match &self.screen {
            Screen::Setup(form) => SetupWidget { form }.render(area, buf),
            Screen::Scan { config } => {
                Paragraph::new(format!("Scanning {}...\n\nEsc: quit", config.url))
                    .block(Block::bordered().title(" Scan "))
                    .render(area, buf);
            }
        }
    }
}
