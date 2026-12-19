use crate::core::config::{Args, Config};
use crate::scanner::crawler::CrawlEvent;
use crate::tui::event::{AppEvent, Event, EventHandler};
use crate::tui::scan::ScanWidget;
use crate::tui::setup::SetupForm;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::DefaultTerminal;

/// Active TUI screen.
#[derive(Debug)]
pub enum Screen {
    Setup(SetupForm),
    Scan(ScanWidget),
}

impl Default for Screen {
    fn default() -> Self {
        Self::Setup(SetupForm::default())
    }
}

/// Application.
#[derive(Debug)]
pub struct TuiApp {
    /// Is the application running?
    running: bool,
    /// Current screen and its state.
    pub screen: Screen,
    /// Event handler.
    events: EventHandler,
}

impl Default for TuiApp {
    fn default() -> Self {
        Self {
            running: true,
            screen: Screen::default(),
            events: EventHandler::new(),
        }
    }
}

impl TuiApp {
    /// Constructs a new instance of [`TuiApp`].
    pub fn new(args: Args) -> Self {
        // TODO: for now we dont store config anywhere in TuiApp but as i would add more screens dependent on config we would need to change it
        // TODO: if error happens we can match specific errors and show specific error messages and also put the wrong config values into the setup form so user can correct it
        let default = Self::default();

        let screen = match Config::try_from(args) {
            Ok(config) => Screen::Scan(ScanWidget::new(config, default.events.sender())),
            Err(_) => Screen::Setup(SetupForm::default()),
        };

        Self { screen, ..default }
    }

    /// Run the application's main loop.
    pub async fn run(mut self, mut terminal: DefaultTerminal) -> color_eyre::Result<()> {
        while self.running {
            // actual widget is set inside @[src/ui.rs]
            terminal.draw(|frame| frame.render_widget(&self, frame.area()))?;

            match self.events.next().await? {
                Event::Tick => self.tick(),
                Event::Crossterm(event) => match event {
                    crossterm::event::Event::Key(key_event)
                        if key_event.kind == crossterm::event::KeyEventKind::Press =>
                    {
                        self.handle_key_events(key_event)?
                    }
                    _ => {}
                },
                Event::App(app_event) => match app_event {
                    AppEvent::SetupSubmit => self.submit_setup(),
                    AppEvent::StartScan(config) => {
                        self.screen = Screen::Scan(ScanWidget::new(config, self.events.sender()));
                    }
                    AppEvent::ScanEvent(event) => self.handle_scan(event),
                    AppEvent::ScanFinished => self.finish_scan(),
                    AppEvent::Quit => self.quit(),
                },
            }
        }

        Ok(())
    }

    /// Handles global keys and delegates screen-specific keys to the active screen.
    pub fn handle_key_events(&mut self, key_event: KeyEvent) -> color_eyre::Result<()> {
        match key_event.code {
            KeyCode::Esc => {
                self.events.send(AppEvent::Quit);
                return Ok(());
            }
            KeyCode::Char('c' | 'C') if key_event.modifiers == KeyModifiers::CONTROL => {
                self.events.send(AppEvent::Quit);
                return Ok(());
            }
            _ => {}
        }

        let app_event = match &mut self.screen {
            Screen::Setup(form) => form.handle_key(key_event),
            // Screen::Scan(scan_widget) => {}
            _ => None,
        };

        if let Some(event) = app_event {
            self.events.send(event);
        }
        Ok(())
    }

    /// Handles the tick event of the terminal.
    pub fn tick(&self) {}

    /// Set running to false to quit the application.
    pub fn quit(&mut self) {
        self.running = false;
    }

    pub fn submit_setup(&mut self) {
        match &mut self.screen {
            Screen::Setup(form) => form.submit(),
            _ => {}
        }
    }

    fn handle_scan(&mut self, event: CrawlEvent) {
        match &mut self.screen {
            Screen::Scan(scan_widget) => scan_widget.handle_events(event),
            _ => {}
        }
    }

    fn finish_scan(&mut self) {
        if let Screen::Scan(scan_widget) = &mut self.screen {
            scan_widget.mark_finished();
        }
    }
}
