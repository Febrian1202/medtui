//! UI state and the transitions caused by input and worker events.

use std::path::PathBuf;

use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::Size;

use crate::{browser::Browser, start::Start, worker};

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
    browser: Browser,
    /// Why paths on the command line were left out, until a mark changes.
    problems: Vec<String>,
    viewport: Size,
    should_quit: bool,
}

impl App {
    /// With files already marked, the focus starts on the settings.
    pub(crate) fn new(viewport: Size, start: Start) -> Self {
        let focus = if start.marked.is_empty() {
            Focus::File
        } else {
            Focus::Settings
        };
        Self {
            focus,
            browser: Browser::new(start.folder, start.marked),
            problems: start.problems,
            viewport,
            should_quit: false,
        }
    }

    /// The request for the folder to show first.
    pub(crate) fn open_start_folder(&mut self) -> Option<worker::Command> {
        let folder = self.browser.folder().to_owned();
        self.browser.open(folder).map(worker::Command::OpenFolder)
    }

    pub(crate) fn focus(&self) -> Focus {
        self.focus
    }

    pub(crate) fn browser(&self) -> &Browser {
        &self.browser
    }

    pub(crate) fn problems(&self) -> &[String] {
        &self.problems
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

    /// Returns what the worker has to do next, if anything.
    pub(crate) fn handle_terminal_event(&mut self, event: &Event) -> Option<worker::Command> {
        // Windows also reports key releases, which would run every action twice.
        match event {
            Event::Key(key) if key.kind == KeyEventKind::Press => self.handle_key(*key),
            _ => None,
        }
    }

    pub(crate) fn handle_worker_event(&mut self, event: worker::Event) {
        match event {
            worker::Event::FolderOpened(listing) => self.browser.folder_opened(listing),
        }
    }

    fn handle_key(&mut self, key: KeyEvent) -> Option<worker::Command> {
        match (key.code, key.modifiers) {
            (KeyCode::Char('q'), KeyModifiers::NONE)
            | (KeyCode::Char('c'), KeyModifiers::CONTROL) => self.should_quit = true,
            // The panels are hidden, so a focus change would go unnoticed.
            _ if self.is_too_small() => {}
            (KeyCode::Tab, KeyModifiers::NONE) => self.focus = self.focus.next(),
            (KeyCode::BackTab, _) => self.focus = self.focus.previous(),
            (KeyCode::Char('f'), KeyModifiers::NONE) => self.browser.cycle_filter(),
            (code, KeyModifiers::NONE) if self.focus == Focus::File => {
                return self
                    .handle_browser_key(code)
                    .map(worker::Command::OpenFolder);
            }
            _ => {}
        }
        None
    }

    /// Returns the folder to ask the worker for.
    fn handle_browser_key(&mut self, code: KeyCode) -> Option<PathBuf> {
        match code {
            KeyCode::Up | KeyCode::Char('k') => self.browser.move_up(),
            KeyCode::Down | KeyCode::Char('j') => self.browser.move_down(),
            KeyCode::Left | KeyCode::Char('h') => return self.browser.open_parent(),
            KeyCode::Right | KeyCode::Char('l') => return self.browser.open_highlighted(),
            KeyCode::Enter if self.browser.is_file_highlighted() => self.focus = Focus::Settings,
            KeyCode::Enter => return self.browser.open_highlighted(),
            KeyCode::Char(' ') if self.browser.toggle_mark() => self.problems.clear(),
            _ => {}
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::browser::{
        Filter,
        tests::{folder, listing},
    };

    const NAMES: &[&str] = &["ekspor/", "a.mp4", "b.png"];

    fn start(marked: &[&str], problems: &[&str]) -> Start {
        Start {
            folder: folder(),
            marked: marked.iter().map(|name| folder().join(name)).collect(),
            problems: problems.iter().map(|&problem| problem.into()).collect(),
        }
    }

    /// An app that has received the listing of its first folder.
    fn loaded(start: Start) -> App {
        let mut app = App::new(MIN_SIZE, start);
        app.open_start_folder();
        app.handle_worker_event(worker::Event::FolderOpened(listing(folder(), NAMES)));
        app
    }

    fn app() -> App {
        loaded(start(&[], &[]))
    }

    fn key(code: KeyCode, modifiers: KeyModifiers, kind: KeyEventKind) -> Event {
        Event::Key(KeyEvent::new_with_kind(code, modifiers, kind))
    }

    fn press(app: &mut App, code: KeyCode, modifiers: KeyModifiers) -> Option<worker::Command> {
        app.handle_terminal_event(&key(code, modifiers, KeyEventKind::Press))
    }

    fn tap(app: &mut App, code: KeyCode) -> Option<worker::Command> {
        press(app, code, KeyModifiers::NONE)
    }

    fn open(folder: PathBuf) -> Option<worker::Command> {
        Some(worker::Command::OpenFolder(folder))
    }

    #[test]
    fn the_first_request_is_for_the_start_folder() {
        let mut app = App::new(MIN_SIZE, start(&[], &[]));
        assert_eq!(app.open_start_folder(), open(folder()));
    }

    #[test]
    fn focus_starts_on_the_settings_only_with_marked_files() {
        assert_eq!(app().focus(), Focus::File);
        assert_eq!(loaded(start(&["a.mp4"], &[])).focus(), Focus::Settings);
        assert_eq!(loaded(start(&[], &["x: hilang"])).focus(), Focus::File);
    }

    #[test]
    fn tab_cycles_focus_forward_through_every_panel() {
        let mut app = app();
        let mut visited = vec![app.focus()];
        for _ in 0..3 {
            tap(&mut app, KeyCode::Tab);
            visited.push(app.focus());
        }
        assert_eq!(
            visited,
            [Focus::File, Focus::Settings, Focus::Queue, Focus::File]
        );
    }

    #[test]
    fn shift_tab_cycles_focus_backward_through_every_panel() {
        let mut app = app();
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
        let mut app = app();
        tap(&mut app, KeyCode::Char('q'));
        assert!(app.should_quit());
    }

    #[test]
    fn ctrl_c_quits() {
        let mut app = app();
        press(&mut app, KeyCode::Char('c'), KeyModifiers::CONTROL);
        assert!(app.should_quit());
    }

    #[test]
    fn plain_c_does_not_quit() {
        let mut app = app();
        tap(&mut app, KeyCode::Char('c'));
        assert!(!app.should_quit());
    }

    // Windows reports a press and a release for every key.
    #[test]
    fn press_and_release_move_focus_only_once() {
        let mut app = app();
        for kind in [KeyEventKind::Press, KeyEventKind::Release] {
            app.handle_terminal_event(&key(KeyCode::Tab, KeyModifiers::NONE, kind));
        }
        assert_eq!(app.focus(), Focus::Settings);
    }

    #[test]
    fn arrows_and_vi_keys_move_the_highlight() {
        for (up, down) in [
            (KeyCode::Up, KeyCode::Down),
            (KeyCode::Char('k'), KeyCode::Char('j')),
        ] {
            let mut app = app();
            tap(&mut app, down);
            tap(&mut app, down);
            assert_eq!(app.browser().highlighted(), 3);
            tap(&mut app, up);
            assert_eq!(app.browser().highlighted(), 2);
        }
    }

    #[test]
    fn left_and_h_ask_for_the_parent() {
        let parent = folder().parent().expect("has a parent").to_owned();
        for code in [KeyCode::Left, KeyCode::Char('h')] {
            assert_eq!(tap(&mut app(), code), open(parent.clone()));
        }
    }

    #[test]
    fn right_l_and_enter_open_the_highlighted_folder() {
        for code in [KeyCode::Right, KeyCode::Char('l'), KeyCode::Enter] {
            let mut app = app();
            assert_eq!(tap(&mut app, code), open(folder().join("ekspor")));
            assert_eq!(app.focus(), Focus::File);
        }
    }

    #[test]
    fn on_a_file_enter_moves_to_the_settings_and_right_does_nothing() {
        let mut app = app();
        tap(&mut app, KeyCode::Down);
        assert_eq!(tap(&mut app, KeyCode::Right), None);
        assert_eq!(app.focus(), Focus::File);
        assert_eq!(tap(&mut app, KeyCode::Enter), None);
        assert_eq!(app.focus(), Focus::Settings);
        assert_eq!(app.browser().marked_count(), 0);
    }

    #[test]
    fn space_marks_the_highlighted_file() {
        let mut app = app();
        tap(&mut app, KeyCode::Down);
        tap(&mut app, KeyCode::Char(' '));
        assert_eq!(app.browser().marked_count(), 1);
        assert_eq!(app.browser().highlighted(), 2);
    }

    #[test]
    fn f_changes_the_filter_from_every_panel() {
        let mut app = app();
        for expected in [Filter::Images, Filter::Videos, Filter::All] {
            tap(&mut app, KeyCode::Char('f'));
            assert_eq!(app.browser().filter(), expected);
            tap(&mut app, KeyCode::Tab);
        }
    }

    #[test]
    fn browser_keys_need_the_file_panel() {
        for tabs in [1, 2] {
            let mut app = app();
            tap(&mut app, KeyCode::Down);
            for _ in 0..tabs {
                tap(&mut app, KeyCode::Tab);
            }
            let focus = app.focus();
            for code in [
                KeyCode::Down,
                KeyCode::Char('k'),
                KeyCode::Left,
                KeyCode::Right,
                KeyCode::Enter,
                KeyCode::Char(' '),
            ] {
                assert_eq!(tap(&mut app, code), None, "{code:?}");
            }
            assert_eq!(app.browser().highlighted(), 2);
            assert_eq!(app.browser().marked_count(), 0);
            assert_eq!(app.focus(), focus);
        }
    }

    #[test]
    fn keys_with_modifiers_are_ignored() {
        let mut app = app();
        tap(&mut app, KeyCode::Down);
        for modifiers in [KeyModifiers::CONTROL, KeyModifiers::ALT] {
            for code in [
                KeyCode::Down,
                KeyCode::Char('h'),
                KeyCode::Left,
                KeyCode::Char(' '),
                KeyCode::Char('f'),
            ] {
                assert_eq!(press(&mut app, code, modifiers), None, "{code:?}");
            }
        }
        assert_eq!(app.browser().highlighted(), 2);
        assert_eq!(app.browser().marked_count(), 0);
        assert_eq!(app.browser().filter(), Filter::All);
    }

    #[test]
    fn problems_stay_until_a_mark_changes() {
        let mut app = loaded(start(&[], &["x: tidak ditemukan"]));
        // Neither moving, filtering, nor Space on a folder changes a mark.
        for code in [KeyCode::Char(' '), KeyCode::Char('f'), KeyCode::Down] {
            tap(&mut app, code);
            assert_eq!(app.problems().len(), 1);
        }
        tap(&mut app, KeyCode::Char(' '));
        assert_eq!(app.browser().marked_count(), 1);
        assert!(app.problems().is_empty());
    }

    #[test]
    fn either_dimension_below_minimum_is_too_small() {
        let sized = |width, height| App::new(Size::new(width, height), start(&[], &[]));
        assert!(sized(79, 24).is_too_small());
        assert!(sized(80, 23).is_too_small());
        assert!(!sized(80, 24).is_too_small());
    }

    #[test]
    fn hidden_panels_ignore_keys_but_q_still_quits() {
        let mut app = app();
        app.set_viewport(Size::new(60, 12));
        for code in [
            KeyCode::Tab,
            KeyCode::Down,
            KeyCode::Char(' '),
            KeyCode::Char('f'),
            KeyCode::Enter,
        ] {
            assert_eq!(tap(&mut app, code), None, "{code:?}");
        }
        assert_eq!(app.focus(), Focus::File);
        assert_eq!(app.browser().highlighted(), 1);
        assert_eq!(app.browser().filter(), Filter::All);
        tap(&mut app, KeyCode::Char('q'));
        assert!(app.should_quit());
    }

    #[test]
    fn the_listing_brings_the_header_label() {
        assert_eq!(app().browser().label(), "~/media");
    }
}
