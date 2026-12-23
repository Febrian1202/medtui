//! UI state and the transitions caused by input and worker events.

use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::Size;

use crate::worker;

/// Smallest terminal the three-panel layout fits in.
pub(crate) const MIN_SIZE: Size = Size::new(80, 24);

/// The panel that receives keyboard input.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Focus {
    #[default]
    File,
    Settings,
    Queue,
}

impl Focus {
    fn next(self) -> Self {
        match self {
            Self::File => Self::Settings,
            Self::Settings => Self::Queue,
            Self::Queue => Self::File,
        }
    }

    fn previous(self) -> Self {
        match self {
            Self::File => Self::Queue,
            Self::Settings => Self::File,
            Self::Queue => Self::Settings,
        }
    }
}

/// Everything the UI needs to draw a frame.
#[derive(Debug)]
pub(crate) struct App {
    focus: Focus,
    folder_label: String,
    viewport: Size,
    should_quit: bool,
}

impl App {
    pub(crate) fn new(viewport: Size) -> Self {
        Self {
            focus: Focus::default(),
            folder_label: String::new(),
            viewport,
            should_quit: false,
        }
    }

    pub(crate) fn focus(&self) -> Focus {
        self.focus
    }

    pub(crate) fn folder_label(&self) -> &str {
        &self.folder_label
    }

    pub(crate) fn should_quit(&self) -> bool {
        self.should_quit
    }

    pub(crate) fn set_viewport(&mut self, viewport: Size) {
        self.viewport = viewport;
    }

    /// Whether the terminal is too small for the three-panel layout.
    pub(crate) fn is_too_small(&self) -> bool {
        self.viewport.width < MIN_SIZE.width || self.viewport.height < MIN_SIZE.height
    }

    pub(crate) fn handle_terminal_event(&mut self, event: &Event) {
        // Windows also reports key releases, which would run every action twice.
        if let Event::Key(key) = event
            && key.kind == KeyEventKind::Press
        {
            self.handle_key(*key);
        }
    }

    pub(crate) fn handle_worker_event(&mut self, event: worker::Event) {
        match event {
            worker::Event::FolderLocated(label) => self.folder_label = label,
        }
    }

    fn handle_key(&mut self, key: KeyEvent) {
        match (key.code, key.modifiers) {
            (KeyCode::Char('q'), KeyModifiers::NONE)
            | (KeyCode::Char('c'), KeyModifiers::CONTROL) => self.should_quit = true,
            // The panels are hidden, so a focus change would go unnoticed.
            _ if self.is_too_small() => {}
            (KeyCode::Tab, KeyModifiers::NONE) => self.focus = self.focus.next(),
            (KeyCode::BackTab, _) => self.focus = self.focus.previous(),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(code: KeyCode, modifiers: KeyModifiers, kind: KeyEventKind) -> Event {
        Event::Key(KeyEvent::new_with_kind(code, modifiers, kind))
    }

    fn press(app: &mut App, code: KeyCode, modifiers: KeyModifiers) {
        app.handle_terminal_event(&key(code, modifiers, KeyEventKind::Press));
    }

    #[test]
    fn tab_cycles_focus_forward_through_every_panel() {
        let mut app = App::new(MIN_SIZE);
        let mut visited = vec![app.focus()];
        for _ in 0..3 {
            press(&mut app, KeyCode::Tab, KeyModifiers::NONE);
            visited.push(app.focus());
        }
        assert_eq!(
            visited,
            [Focus::File, Focus::Settings, Focus::Queue, Focus::File]
        );
    }

    #[test]
    fn shift_tab_cycles_focus_backward_through_every_panel() {
        let mut app = App::new(MIN_SIZE);
        let mut visited = vec![app.focus()];
        for _ in 0..3 {
            press(&mut app, KeyCode::BackTab, KeyModifiers::SHIFT);
            visited.push(app.focus());
        }
        assert_eq!(
            visited,
            [Focus::File, Focus::Queue, Focus::Settings, Focus::File]
        );
    }

    #[test]
    fn q_quits() {
        let mut app = App::new(MIN_SIZE);
        press(&mut app, KeyCode::Char('q'), KeyModifiers::NONE);
        assert!(app.should_quit());
    }

    #[test]
    fn ctrl_c_quits() {
        let mut app = App::new(MIN_SIZE);
        press(&mut app, KeyCode::Char('c'), KeyModifiers::CONTROL);
        assert!(app.should_quit());
    }

    #[test]
    fn plain_c_does_not_quit() {
        let mut app = App::new(MIN_SIZE);
        press(&mut app, KeyCode::Char('c'), KeyModifiers::NONE);
        assert!(!app.should_quit());
    }

    // Windows reports a press and a release for every key.
    #[test]
    fn press_and_release_move_focus_only_once() {
        let mut app = App::new(MIN_SIZE);
        for kind in [KeyEventKind::Press, KeyEventKind::Release] {
            app.handle_terminal_event(&key(KeyCode::Tab, KeyModifiers::NONE, kind));
        }
        assert_eq!(app.focus(), Focus::Settings);
    }

    #[test]
    fn either_dimension_below_minimum_is_too_small() {
        assert!(App::new(Size::new(79, 24)).is_too_small());
        assert!(App::new(Size::new(80, 23)).is_too_small());
        assert!(!App::new(Size::new(80, 24)).is_too_small());
    }

    #[test]
    fn hidden_panels_ignore_tab_but_q_still_quits() {
        let mut app = App::new(Size::new(60, 12));
        press(&mut app, KeyCode::Tab, KeyModifiers::NONE);
        assert_eq!(app.focus(), Focus::File);
        press(&mut app, KeyCode::Char('q'), KeyModifiers::NONE);
        assert!(app.should_quit());
    }

    #[test]
    fn located_folder_becomes_the_header_label() {
        let mut app = App::new(MIN_SIZE);
        app.handle_worker_event(worker::Event::FolderLocated("~/Videos/raw".into()));
        assert_eq!(app.folder_label(), "~/Videos/raw");
    }
}
