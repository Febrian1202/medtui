//! Draws the application state. Nothing here performs I/O or changes state.

use ratatui::{
    Frame,
    layout::{Constraint, Flex, Layout, Rect},
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Paragraph, Wrap},
};

use crate::app::{App, Focus, MIN_SIZE};

/// Marks the focused panel. An ANSI color, so it follows the user's theme.
const ACCENT: Style = Style::new().fg(Color::Cyan);
/// Secondary text. Dimmed instead of gray to stay readable on light themes.
const MUTED: Style = Style::new().dim();
const STRONG: Style = Style::new().bold();
const WARNING: Style = Style::new().fg(Color::Yellow);

/// A key and what it does.
type KeyHint = (&'static str, &'static str);

const FILE_KEYS: &[KeyHint] = &[
    ("Space", "tandai"),
    ("Enter", "lanjut"),
    ("f", "filter"),
    ("Tab", "panel"),
    ("?", "bantuan"),
    ("q", "keluar"),
];
const SETTINGS_KEYS: &[KeyHint] = &[
    ("↑ ↓", "opsi"),
    ("← →", "ubah"),
    ("Enter", "mulai"),
    ("Tab", "panel"),
    ("?", "bantuan"),
    ("q", "keluar"),
];
const QUEUE_KEYS: &[KeyHint] = &[
    ("↑ ↓", "job"),
    ("L", "log"),
    ("Tab", "panel"),
    ("?", "bantuan"),
    ("q", "keluar"),
];
const QUIT_KEY: &[KeyHint] = &[("q", "keluar")];

pub(crate) fn draw(frame: &mut Frame, app: &App) {
    if app.is_too_small() {
        draw_too_small(frame);
        return;
    }

    let [header, upper, queue, footer] = frame.area().layout(&Layout::vertical([
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(7),
        Constraint::Length(1),
    ]));
    let [file, settings] = upper.layout(&Layout::horizontal([Constraint::Fill(1); 2]));

    draw_header(frame, header, app);
    draw_panel(frame, file, " File ", app.focus() == Focus::File);
    draw_panel(
        frame,
        settings,
        " Pengaturan ",
        app.focus() == Focus::Settings,
    );
    draw_panel(frame, queue, " Antrean ", app.focus() == Focus::Queue);

    let keys = match app.focus() {
        Focus::File => FILE_KEYS,
        Focus::Settings => SETTINGS_KEYS,
        Focus::Queue => QUEUE_KEYS,
    };
    let mut hints = key_hints(keys);
    hints.spans.insert(0, Span::raw(" "));
    frame.render_widget(hints, footer);
}

fn draw_header(frame: &mut Frame, area: Rect, app: &App) {
    let line = Line::from(vec![
        Span::raw(" "),
        Span::styled("medtui", STRONG),
        Span::raw("  "),
        Span::styled(app.folder_label(), MUTED),
    ]);
    frame.render_widget(line, area);
}

fn draw_panel(frame: &mut Frame, area: Rect, title: &'static str, focused: bool) {
    let (border_type, border_style, title_style) = if focused {
        (BorderType::Thick, ACCENT, ACCENT.bold())
    } else {
        (BorderType::Rounded, MUTED, STRONG)
    };
    let block = Block::bordered()
        .border_type(border_type)
        .border_style(border_style)
        .title(Span::styled(title, title_style));
    frame.render_widget(block, area);
}

fn draw_too_small(frame: &mut Frame) {
    let area = frame.area();
    let title = Line::styled("Terminal terlalu kecil", WARNING.bold());
    let sizes = Line::raw(format!(
        "Sekarang {}×{}, butuh minimal {}×{}.",
        area.width, area.height, MIN_SIZE.width, MIN_SIZE.height
    ));
    let jobs = Line::styled("Proses yang berjalan tetap lanjut.", MUTED);
    let quit = key_hints(QUIT_KEY);

    // Drop the least important lines first so the quit key stays visible.
    let lines = match area.height {
        0..=3 => vec![sizes, quit],
        4..=5 => vec![title, sizes, jobs, quit],
        _ => vec![title, Line::default(), sizes, jobs, Line::default(), quit],
    };
    let message = Paragraph::new(lines).centered().wrap(Wrap { trim: true });
    // On narrow terminals the text wraps and needs every row there is.
    let height = if area.width < 40 { area.height } else { 6 };
    let [centered] = area.layout(&Layout::vertical([Constraint::Max(height)]).flex(Flex::Center));
    frame.render_widget(message, centered);
}

fn key_hints(keys: &[KeyHint]) -> Line<'static> {
    let mut spans = Vec::with_capacity(keys.len() * 4);
    for (index, &(key, action)) in keys.iter().enumerate() {
        if index > 0 {
            spans.push(Span::raw("  "));
        }
        spans.push(Span::styled(key, STRONG));
        spans.push(Span::raw(" "));
        spans.push(Span::styled(action, MUTED));
    }
    Line::from(spans)
}

#[cfg(test)]
mod tests {
    use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
    use ratatui::{Terminal, backend::TestBackend, layout::Size, style::Modifier};

    use super::*;
    use crate::worker;

    fn app(size: Size) -> App {
        let mut app = App::new(size);
        app.handle_worker_event(worker::Event::FolderLocated("~/Videos/raw".into()));
        app
    }

    fn press_tab(app: &mut App) {
        app.handle_terminal_event(&Event::Key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE)));
    }

    fn render(app: &App, size: Size) -> TestBackend {
        let mut terminal =
            Terminal::new(TestBackend::new(size.width, size.height)).expect("infallible");
        terminal.draw(|frame| draw(frame, app)).expect("infallible");
        terminal.backend().clone()
    }

    fn lines(backend: &TestBackend) -> Vec<String> {
        let buffer = backend.buffer();
        buffer
            .content()
            .chunks(usize::from(buffer.area.width))
            .map(|row| row.iter().map(|cell| cell.symbol()).collect())
            .collect()
    }

    const SIZE: Size = Size::new(80, 24);

    #[test]
    fn first_screen_matches_the_wireframe() {
        let screen = lines(&render(&app(SIZE), SIZE));

        let mut expected = vec![format!("{:<80}", " medtui  ~/Videos/raw")];
        expected.push(format!(
            "┏ File {}┓╭ Pengaturan {}╮",
            "━".repeat(32),
            "─".repeat(26)
        ));
        expected.extend(vec![format!("┃{0}┃│{0}│", " ".repeat(38)); 13]);
        expected.push(format!("┗{}┛╰{}╯", "━".repeat(38), "─".repeat(38)));
        expected.push(format!("╭ Antrean {}╮", "─".repeat(69)));
        expected.extend(vec![format!("│{}│", " ".repeat(78)); 5]);
        expected.push(format!("╰{}╯", "─".repeat(78)));
        expected.push(format!(
            "{:<80}",
            " Space tandai  Enter lanjut  f filter  Tab panel  ? bantuan  q keluar"
        ));
        assert_eq!(screen, expected);
    }

    #[test]
    fn thick_border_and_key_hints_follow_the_focus() {
        let mut app = app(SIZE);
        press_tab(&mut app);
        let screen = lines(&render(&app, SIZE));
        assert!(screen[1].starts_with("╭ File ─"), "{}", screen[1]);
        assert!(screen[1].contains("┏ Pengaturan ━"), "{}", screen[1]);
        assert_eq!(
            screen[23].trim_end(),
            " ↑ ↓ opsi  ← → ubah  Enter mulai  Tab panel  ? bantuan  q keluar"
        );

        press_tab(&mut app);
        let screen = lines(&render(&app, SIZE));
        assert!(screen[1].contains("╭ Pengaturan ─"), "{}", screen[1]);
        assert!(screen[16].starts_with("┏ Antrean ━"), "{}", screen[16]);
        // Cancel keys stay hidden while no job is running.
        assert_eq!(
            screen[23].trim_end(),
            " ↑ ↓ job  L log  Tab panel  ? bantuan  q keluar"
        );
    }

    #[test]
    fn only_the_focused_panel_uses_the_accent_color() {
        let backend = render(&app(SIZE), SIZE);
        let buffer = backend.buffer();
        assert_eq!(buffer[(0, 1)].fg, Color::Cyan);
        assert_eq!(buffer[(40, 1)].fg, Color::Reset);
        assert!(buffer[(40, 1)].modifier.contains(Modifier::DIM));
    }

    #[test]
    fn larger_terminals_give_the_extra_rows_to_the_upper_panels() {
        let size = Size::new(121, 32);
        let screen = lines(&render(&app(size), size));
        assert!(screen[24].starts_with("╭ Antrean ─"), "{}", screen[24]);
        assert!(screen[30].starts_with('╰') && screen[30].ends_with('╯'));
        assert!(screen[31].starts_with(" Space tandai"));
    }

    #[test]
    fn small_terminal_shows_the_resize_message() {
        let size = Size::new(60, 12);
        let screen = lines(&render(&app(size), size));
        let text: Vec<_> = screen.iter().map(|line| line.trim()).collect();
        assert_eq!(
            text,
            [
                "",
                "",
                "",
                "Terminal terlalu kecil",
                "",
                "Sekarang 60×12, butuh minimal 80×24.",
                "Proses yang berjalan tetap lanjut.",
                "",
                "q keluar",
                "",
                "",
                "",
            ]
        );
        assert!(screen[5].starts_with(&format!("{}S", " ".repeat(12))));
    }

    #[test]
    fn resize_message_keeps_the_quit_key_visible_on_short_terminals() {
        let size = Size::new(60, 4);
        let screen = lines(&render(&app(size), size)).join("\n");
        assert!(screen.contains("butuh minimal 80×24"), "{screen}");
        assert!(screen.contains("q keluar"), "{screen}");
    }

    #[test]
    fn tiny_terminals_do_not_panic() {
        for size in [Size::new(1, 1), Size::new(3, 2), Size::new(0, 0)] {
            render(&app(size), size);
        }
    }
}
