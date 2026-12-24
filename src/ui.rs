//! Draws the application state. Nothing here performs I/O or changes state.

use std::borrow::Cow;

use ratatui::{
    Frame,
    layout::{Constraint, Flex, Layout, Margin, Rect},
    style::{Color, Style},
    symbols,
    text::{Line, Span},
    widgets::{Block, BorderType, Paragraph, Wrap},
};

use crate::{
    app::{App, Focus, MIN_SIZE},
    browser::{Browser, Filter, Row},
    text,
    worker::EntryKind,
};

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
    draw_file_panel(frame, file, app);
    draw_settings_panel(frame, settings, app);
    let queue_panel = panel(" Antrean ", app.focus() == Focus::Queue);
    frame.render_widget(queue_panel, queue);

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
    // The text before the label, and a margin on the right.
    let room = usize::from(area.width).saturating_sub(10);
    let line = Line::from(vec![
        Span::raw(" "),
        Span::styled("medtui", STRONG),
        Span::raw("  "),
        Span::styled(text::truncate_start(app.browser().label(), room), MUTED),
    ]);
    frame.render_widget(line, area);
}

fn panel(title: &'static str, focused: bool) -> Block<'static> {
    let (border_type, border_style, title_style) = if focused {
        (BorderType::Thick, ACCENT, ACCENT.bold())
    } else {
        (BorderType::Rounded, MUTED, STRONG)
    };
    Block::bordered()
        .border_type(border_type)
        .border_style(border_style)
        .title(Span::styled(title, title_style))
}

fn draw_file_panel(frame: &mut Frame, area: Rect, app: &App) {
    let browser = app.browser();
    let focused = app.focus() == Focus::File;
    let filter = match browser.filter() {
        Filter::All => "semua",
        Filter::Images => "gambar",
        Filter::Videos => "video",
    };
    let mut block = panel(" File ", focused).title_bottom(format!(" Filter: {filter} "));
    if browser.marked_count() > 0 {
        // One piece of border stays between the count and the corner.
        let edge = if focused {
            symbols::line::THICK.horizontal
        } else {
            symbols::line::NORMAL.horizontal
        };
        let count = format!(" {} ditandai ", browser.marked_count());
        let count = Line::from(vec![Span::raw(count), Span::raw(edge)]);
        block = block.title_bottom(count.right_aligned());
    }
    let inner = block.inner(area);
    frame.render_widget(block, area);
    draw_file_list(frame, inner, browser, focused);
}

/// Draws the rows around the highlight, keeping it near the middle.
fn draw_file_list(frame: &mut Frame, area: Rect, browser: &Browser, focused: bool) {
    let height = usize::from(area.height);
    let count = browser.row_count();
    let offset = browser
        .highlighted()
        .saturating_sub(height / 2)
        .min(count.saturating_sub(height));
    for (line, index) in area.rows().zip(offset..count) {
        let Some(row) = browser.row(index) else { break };
        let is_highlighted = index == browser.highlighted();
        draw_row(frame, line, browser, row, is_highlighted);
        if is_highlighted {
            let style = if focused {
                // No other colors, so the row follows any theme.
                Style::reset().bold().reversed()
            } else {
                STRONG
            };
            frame.buffer_mut().set_style(line, style);
        }
    }

    if browser.is_empty() {
        // A blank row separates the message from `../`.
        let [_, message] = area.inner(Margin::new(1, 0)).layout(&Layout::vertical([
            Constraint::Length(count as u16 + 1),
            Constraint::Fill(1),
        ]));
        draw_empty_message(frame, message, browser);
    }
}

fn draw_row(frame: &mut Frame, area: Rect, browser: &Browser, row: Row, is_highlighted: bool) {
    // What is left after the margins, the marker, and the check box.
    let room = usize::from(area.width).saturating_sub(7);
    let no_box = Span::raw("   ");
    let (check_box, name) = match row {
        Row::Parent => (no_box, Span::styled("../", ACCENT)),
        Row::Entry(entry) => {
            let name = entry.name.to_string_lossy();
            let name = text::sanitize(&name);
            let fit = |room| text::truncate(&name, room).into_owned();
            match entry.kind {
                EntryKind::Folder => {
                    let name = format!("{}/", fit(room.saturating_sub(1)));
                    (no_box, Span::styled(name, ACCENT))
                }
                EntryKind::Media(_) if browser.is_marked(entry) => {
                    (Span::styled("[x]", ACCENT), Span::styled(fit(room), STRONG))
                }
                EntryKind::Media(_) => (Span::raw("[ ]"), Span::raw(fit(room))),
            }
        }
    };
    let marker = if is_highlighted { "▸" } else { " " };
    let line = Line::from(vec![
        Span::raw(" "),
        Span::raw(marker),
        check_box,
        Span::raw(" "),
        name,
    ]);
    frame.render_widget(line, area);
}

/// Explains why there is nothing but `../` in the list.
fn draw_empty_message(frame: &mut Frame, area: Rect, browser: &Browser) {
    let (message, style) = match browser.error() {
        Some(error) => (Cow::from(format!("! {error}")), WARNING),
        None if !browser.has_listing() => ("Memuat…".into(), MUTED),
        None => {
            let message = match browser.filter() {
                Filter::All => "Tidak ada gambar atau video di sini.",
                Filter::Images => "Tidak ada gambar di sini.",
                Filter::Videos => "Tidak ada video di sini.",
            };
            (message.into(), MUTED)
        }
    };
    let message = Paragraph::new(message)
        .style(style)
        .wrap(Wrap { trim: true });
    frame.render_widget(message, area);
}

fn draw_settings_panel(frame: &mut Frame, area: Rect, app: &App) {
    let block = panel(" Pengaturan ", app.focus() == Focus::Settings);
    let inner = block.inner(area).inner(Margin::new(1, 0));
    frame.render_widget(block, area);
    draw_problems(frame, inner, app.problems());
}

/// Lists at the bottom of `area` why paths on the command line were left out.
fn draw_problems(frame: &mut Frame, area: Rect, problems: &[String]) {
    const MAX_LINES: usize = 5;
    // The last line counts the rest if they don't all fit.
    let shown = if problems.len() > MAX_LINES {
        MAX_LINES - 1
    } else {
        problems.len()
    };
    let room = usize::from(area.width).saturating_sub(2);
    let mut lines: Vec<_> = problems[..shown]
        .iter()
        .map(|problem| Line::raw(format!("! {}", fit_problem(problem, room))))
        .collect();
    let hidden = problems.len() - shown;
    if hidden > 0 {
        lines.push(Line::raw(format!("! dan {hidden} path lain dilewati")));
    }
    let [_, bottom] = area.layout(&Layout::vertical([
        Constraint::Fill(1),
        Constraint::Length(lines.len() as u16),
    ]));
    frame.render_widget(Paragraph::new(lines).style(WARNING), bottom);
}

/// Shortens the path in `<path>: <reason>` first, so the reason stays readable.
fn fit_problem(problem: &str, width: usize) -> String {
    /// Enough to tell paths apart.
    const MIN_PATH: usize = 11;
    let shortened = match problem.rsplit_once(": ") {
        Some((path, reason)) if text::width(problem) > width => {
            let room = width.saturating_sub(text::width(reason) + 2).max(MIN_PATH);
            Cow::from(format!("{}: {reason}", text::truncate_start(path, room)))
        }
        _ => Cow::from(problem),
    };
    text::truncate(&shortened, width).into_owned()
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
    use ratatui::{Terminal, backend::TestBackend, buffer::Buffer, layout::Size, style::Modifier};

    use super::*;
    use crate::{
        browser::tests::{folder, listing},
        start::Start,
        worker,
    };

    const SIZE: Size = Size::new(80, 24);

    /// The files of the wireframe.
    const NAMES: &[&str] = &[
        "ekspor/",
        "animasi.gif",
        "demo_produk.mp4",
        "foto_tim.jpg",
        "liburan_4k.mkv",
        "logo_brand.png",
        "rekaman_lama.avi",
        "wawancara.mov",
    ];

    /// An app that asked for its first folder and has no answer yet.
    fn waiting(size: Size, marked: &[&str], problems: &[String]) -> App {
        let start = Start {
            folder: folder(),
            marked: marked.iter().map(|name| folder().join(name)).collect(),
            problems: problems.to_vec(),
        };
        let mut app = App::new(size, start);
        app.open_start_folder();
        app
    }

    fn answer(app: &mut App, mut listing: worker::Listing) {
        listing.label = "~/Videos/raw".into();
        app.handle_worker_event(worker::Event::FolderOpened(listing));
    }

    fn showing(names: &[&str]) -> App {
        let mut app = waiting(SIZE, &[], &[]);
        answer(&mut app, listing(folder(), names));
        app
    }

    fn app(size: Size) -> App {
        let mut app = waiting(size, &[], &[]);
        answer(&mut app, listing(folder(), NAMES));
        app
    }

    fn press(app: &mut App, code: KeyCode) {
        app.handle_terminal_event(&Event::Key(KeyEvent::new(code, KeyModifiers::NONE)));
    }

    fn press_tab(app: &mut App) {
        press(app, KeyCode::Tab);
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

    fn screen(app: &App) -> Vec<String> {
        lines(&render(app, SIZE))
    }

    /// What is inside the borders of the File panel, without trailing spaces.
    fn file_panel(app: &App) -> Vec<String> {
        inside(&render(app, SIZE), 1..39)
    }

    fn settings_panel(app: &App) -> Vec<String> {
        inside(&render(app, SIZE), 41..79)
    }

    fn inside(backend: &TestBackend, columns: std::ops::Range<u16>) -> Vec<String> {
        let buffer: &Buffer = backend.buffer();
        (2..15)
            .map(|y| {
                let row: String = columns.clone().map(|x| buffer[(x, y)].symbol()).collect();
                row.trim_end().to_owned()
            })
            .collect()
    }

    #[test]
    fn first_screen_matches_the_wireframe() {
        let mut app = waiting(SIZE, &["liburan_4k.mkv", "demo_produk.mp4"], &[]);
        answer(&mut app, listing(folder(), NAMES));
        // Marked files moved the focus to the settings.
        press(&mut app, KeyCode::BackTab);

        let mut expected = vec![format!("{:<80}", " medtui  ~/Videos/raw")];
        expected.push(format!(
            "┏ File {}┓╭ Pengaturan {}╮",
            "━".repeat(32),
            "─".repeat(26)
        ));
        let files = [
            "      ../",
            "      ekspor/",
            "  [ ] animasi.gif",
            "  [x] demo_produk.mp4",
            "  [ ] foto_tim.jpg",
            " ▸[x] liburan_4k.mkv",
            "  [ ] logo_brand.png",
            "  [ ] rekaman_lama.avi",
            "  [ ] wawancara.mov",
            "",
            "",
            "",
            "",
        ];
        expected.extend(files.map(|row| format!("┃{row:<38}┃│{}│", " ".repeat(38))));
        expected.push(format!(
            "┗ Filter: semua {} 2 ditandai ━┛╰{}╯",
            "━".repeat(10),
            "─".repeat(38)
        ));
        expected.push(format!("╭ Antrean {}╮", "─".repeat(69)));
        expected.extend(vec![format!("│{}│", " ".repeat(78)); 5]);
        expected.push(format!("╰{}╯", "─".repeat(78)));
        expected.push(format!(
            "{:<80}",
            " Space tandai  Enter lanjut  f filter  Tab panel  ? bantuan  q keluar"
        ));
        assert_eq!(screen(&app), expected);
    }

    #[test]
    fn folders_and_marked_files_are_told_apart() {
        let mut app = app(SIZE);
        // Onto the first file, mark it, and move off it.
        for code in [KeyCode::Down, KeyCode::Char(' '), KeyCode::Down] {
            press(&mut app, code);
        }
        let backend = render(&app, SIZE);
        let buffer = backend.buffer();
        // `../` and the folder.
        for y in [2, 3] {
            assert_eq!(buffer[(7, y)].fg, Color::Cyan);
        }
        // The marked file has a colored box and a bold name.
        assert_eq!(buffer[(3, 4)].symbol(), "[");
        assert_eq!(buffer[(3, 4)].fg, Color::Cyan);
        assert!(buffer[(7, 4)].modifier.contains(Modifier::BOLD));
        assert_eq!(buffer[(7, 4)].fg, Color::Reset);
        // An unmarked, unhighlighted file is plain.
        assert_eq!(buffer[(7, 6)].fg, Color::Reset);
        assert!(buffer[(7, 6)].modifier.is_empty());
    }

    #[test]
    fn the_highlighted_row_is_reversed_only_while_the_file_panel_has_focus() {
        // Both rows have colors to lose: a folder, and a marked file whose wide
        // characters hide the cells after them.
        for names in [NAMES, &["日本.mp4"]] {
            let mut app = showing(names);
            press(&mut app, KeyCode::Char(' '));
            // The row after `../`.
            let y = 3;
            let backend = render(&app, SIZE);
            let buffer = backend.buffer();
            for x in 1..39 {
                // The cell behind a wide character is never sent to the terminal.
                if text::width(buffer[(x - 1, y)].symbol()) == 2 {
                    continue;
                }
                let cell = &buffer[(x, y)];
                assert!(
                    cell.modifier.contains(Modifier::REVERSED | Modifier::BOLD),
                    "{x}"
                );
                assert_eq!((cell.fg, cell.bg), (Color::Reset, Color::Reset), "{x}");
            }
            for x in [0, 39] {
                assert!(!buffer[(x, y)].modifier.contains(Modifier::REVERSED));
            }

            press_tab(&mut app);
            let backend = render(&app, SIZE);
            let buffer = backend.buffer();
            assert!(buffer[(7, y)].modifier.contains(Modifier::BOLD));
            assert!(!buffer[(7, y)].modifier.contains(Modifier::REVERSED));
        }
    }

    #[test]
    fn the_list_scrolls_to_keep_the_highlight_near_the_middle() {
        let names: Vec<_> = (0..100).map(|index| format!("f{index:02}.mp4")).collect();
        let names: Vec<_> = names.iter().map(String::as_str).collect();
        let mut app = showing(&names);
        let ends = |app: &App| {
            let panel = file_panel(app);
            (panel[0].trim().to_owned(), panel[12].trim().to_owned())
        };
        let expected = |first: &str, last: &str| (first.to_owned(), last.to_owned());

        assert_eq!(ends(&app), expected("../", "[ ] f11.mp4"));
        for _ in 0..50 {
            press(&mut app, KeyCode::Down);
        }
        // f50 is in the middle of the 13 rows.
        assert_eq!(file_panel(&app)[6], " ▸[ ] f50.mp4");
        assert_eq!(ends(&app), expected("[ ] f44.mp4", "[ ] f56.mp4"));
        for _ in 0..100 {
            press(&mut app, KeyCode::Down);
        }
        assert_eq!(ends(&app), expected("[ ] f87.mp4", "▸[ ] f99.mp4"));
    }

    #[test]
    fn awkward_names_stay_inside_the_panel() {
        let long = "sebuah_nama_file_yang_sangat_panjang_sekali.mp4";
        let long_folder = "sebuah_nama_folder_yang_sangat_panjang_sekali/";
        let cjk = "日本語の動画日本語の動画日本語の動画日本語の動画.mp4";
        let emoji = "👨‍👩‍👧👨‍👩‍👧👨‍👩‍👧👨‍👩‍👧👨‍👩‍👧👨‍👩‍👧👨‍👩‍👧👨‍👩‍👧👨‍👩‍👧👨‍👩‍👧👨‍👩‍👧👨‍👩‍👧👨‍👩‍👧👨‍👩‍👧👨‍👩‍👧👨‍👩‍👧👨‍👩‍👧.png";
        let combining = "e\u{301}".repeat(60) + ".gif";
        let control = "a\x1b[31mb\nc\u{202e}d.mp4";
        let mut app = showing(&[long_folder, control, &combining, long, cjk, emoji]);
        for code in [KeyCode::Down, KeyCode::Char(' ')] {
            press(&mut app, code);
        }

        let backend = render(&app, SIZE);
        let buffer = backend.buffer();
        for y in 2..15 {
            for (x, border) in [(0, "┃"), (39, "┃"), (40, "│"), (79, "│")] {
                assert_eq!(buffer[(x, y)].symbol(), border, "column {x} of row {y}");
            }
            // The right margin is never written over.
            assert_eq!(buffer[(38, y)].symbol(), " ", "row {y}");
        }
        let panel = file_panel(&app);
        assert_eq!(panel[1], "      sebuah_nama_folder_yang_sanga…/");
        assert_eq!(panel[2], " ▸[x] a\u{fffd}[31mb\u{fffd}c\u{fffd}d.mp4");
        assert!(panel[3].ends_with("….gif"), "{}", panel[3]);
        assert_eq!(panel[4], "  [ ] sebuah_nama_file_yang_sang….mp4");
        assert!(panel[5].ends_with("….mp4"), "{}", panel[5]);
        assert!(panel[6].ends_with("….png"), "{}", panel[6]);
        assert_eq!(buffer[(10, 4)].fg, Color::Reset);
    }

    #[test]
    fn the_bottom_border_shows_the_filter_and_how_many_are_marked() {
        let mut app = app(SIZE);
        let border = |app: &App| screen(app)[15].chars().take(40).collect::<String>();
        let filled = |start: &str, end: &str, line: &str| {
            let gap = 40 - start.chars().count() - end.chars().count();
            format!("{start}{}{end}", line.repeat(gap))
        };

        assert_eq!(border(&app), filled("┗ Filter: semua ", "┛", "━"));
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Char(' '));
        press(&mut app, KeyCode::Char('f'));
        assert_eq!(
            border(&app),
            filled("┗ Filter: gambar ", " 1 ditandai ━┛", "━")
        );
        press(&mut app, KeyCode::Char('f'));
        press_tab(&mut app);
        assert_eq!(
            border(&app),
            filled("╰ Filter: video ", " 1 ditandai ─╯", "─")
        );
    }

    #[test]
    fn a_folder_still_being_read_says_so() {
        let app = waiting(SIZE, &[], &[]);
        assert_eq!(file_panel(&app)[..3], [" ▸    ../", "", " Memuat…"]);
    }

    #[test]
    fn a_folder_with_nothing_to_show_says_so_for_each_filter() {
        let mut app = showing(&[]);
        for message in [
            " Tidak ada gambar atau video di sini.",
            " Tidak ada gambar di sini.",
            " Tidak ada video di sini.",
        ] {
            assert_eq!(file_panel(&app)[..3], [" ▸    ../", "", message]);
            press(&mut app, KeyCode::Char('f'));
        }
        assert!(
            render(&app, SIZE).buffer()[(2, 4)]
                .modifier
                .contains(Modifier::DIM)
        );
    }

    #[test]
    fn folders_count_as_something_to_show() {
        let mut app = showing(&["ekspor/", "a.mp4"]);
        press(&mut app, KeyCode::Char('f'));
        assert_eq!(file_panel(&app)[..3], ["      ../", " ▸    ekspor/", ""]);
        assert!(!screen(&app).join("\n").contains("Tidak ada"));
    }

    #[test]
    fn an_unreadable_folder_shows_why_as_a_warning() {
        let mut app = waiting(SIZE, &[], &[]);
        let mut unreadable = listing(folder(), &[]);
        unreadable.entries = Err("Tidak punya izin untuk membaca folder ini.".into());
        answer(&mut app, unreadable);

        assert_eq!(
            file_panel(&app)[..4],
            [
                " ▸    ../",
                "",
                " ! Tidak punya izin untuk membaca",
                " folder ini.",
            ]
        );
        assert_eq!(render(&app, SIZE).buffer()[(2, 4)].fg, Color::Yellow);
    }

    #[test]
    fn a_long_folder_label_loses_its_start() {
        let mut app = waiting(SIZE, &[], &[]);
        let mut long = listing(folder(), &[]);
        long.label = format!("~/{}akhir", "panjang/".repeat(20));
        app.handle_worker_event(worker::Event::FolderOpened(long));

        let header = &screen(&app)[0];
        assert!(header.starts_with(" medtui  …"), "{header}");
        assert!(header.ends_with("panjang/akhir "), "{header}");
    }

    #[test]
    fn problems_from_the_command_line_are_at_the_bottom_of_the_settings() {
        let problems = ["hilang.mp4: tidak ditemukan".to_owned()];
        let mut app = waiting(SIZE, &["a.mp4"], &problems);
        answer(&mut app, listing(folder(), &["a.mp4"]));

        let panel = settings_panel(&app);
        assert_eq!(panel[12], " ! hilang.mp4: tidak ditemukan");
        assert!(panel[..12].iter().all(String::is_empty), "{panel:?}");
        assert_eq!(render(&app, SIZE).buffer()[(42, 14)].fg, Color::Yellow);
    }

    #[test]
    fn at_most_five_lines_of_problems_are_shown() {
        let problems: Vec<_> = (1..=8).map(|n| format!("x{n}: tidak ditemukan")).collect();
        let five = settings_panel(&waiting(SIZE, &[], &problems[..5]));
        assert_eq!(five[8], " ! x1: tidak ditemukan");
        assert_eq!(five[12], " ! x5: tidak ditemukan");

        let eight = settings_panel(&waiting(SIZE, &[], &problems));
        assert_eq!(eight[7], "");
        assert_eq!(eight[8], " ! x1: tidak ditemukan");
        assert_eq!(eight[11], " ! x4: tidak ditemukan");
        assert_eq!(eight[12], " ! dan 4 path lain dilewati");
    }

    #[test]
    fn long_problems_keep_the_reason_readable() {
        let problems = [
            "/home/ana/Videos/liburan/hilang.mp4: tidak ditemukan".to_owned(),
            "/home/ana/ekspor lama: folder, buka terpisah".to_owned(),
            "a.mp4: Too many levels of symbolic links (os error 40)".to_owned(),
        ];
        let app = waiting(SIZE, &[], &problems);
        let panel = settings_panel(&app);
        assert_eq!(panel[10], " ! …buran/hilang.mp4: tidak ditemukan");
        assert_eq!(panel[11], " ! …kspor lama: folder, buka terpisah");
        assert_eq!(panel[12], " ! a.mp4: Too many levels of symboli…");
        for line in screen(&app) {
            assert_eq!(line.chars().count(), 80, "{line}");
        }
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
