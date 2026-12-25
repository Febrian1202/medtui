//! Draws the application state. Nothing here performs I/O or changes state.

use std::{borrow::Cow, ops::Range, path::Path};

use ratatui::{
    Frame,
    layout::{Constraint, Flex, Layout, Margin, Rect},
    style::{Color, Modifier, Style},
    symbols,
    text::{Line, Span},
    widgets::{Block, BorderType, Clear, Paragraph, Wrap},
};

use crate::{
    app::{App, Focus, MIN_SIZE, Obstacle, Question, Selection},
    browser::{Browser, Filter, Row},
    details, format,
    media::MediaKind,
    queue::{Job, JobState, JobStatus, Outcome, Queue},
    text,
    video::{
        EXTENSION, FAST_1080P,
        job::{Compressed, Shortened},
        progress::Progress,
    },
    worker::{Entry, EntryKind},
};

/// Marks the focused panel. An ANSI color, so it follows the user's theme.
const ACCENT: Style = Style::new().fg(Color::Cyan);
/// Secondary text. Dimmed instead of gray to stay readable on light themes.
const MUTED: Style = Style::new().dim();
const STRONG: Style = Style::new().bold();
const WARNING: Style = Style::new().fg(Color::Yellow);
const SUCCESS: Style = Style::new().fg(Color::Green);
const ERROR: Style = Style::new().fg(Color::Red);

/// Stands for a value that a file doesn't have or that can't be read.
const UNKNOWN: &str = "–";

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
const ACTIVE_QUEUE_KEYS: &[KeyHint] = &[
    ("↑ ↓", "job"),
    ("c", "batal"),
    ("C", "batal semua"),
    ("L", "log"),
    ("Tab", "panel"),
    ("?", "bantuan"),
    ("q", "keluar"),
];
const QUIT_KEY: &[KeyHint] = &[("q", "keluar")];

pub(crate) fn draw(frame: &mut Frame, app: &App) {
    if app.is_too_small() {
        match app.question() {
            Some(question) => draw_compact_question(frame, question, app.queue()),
            None => draw_too_small(frame),
        }
        return;
    }

    let [header, file, settings, queue, footer] = screen_areas(frame.area(), app.focus());
    draw_header(frame, header, app);
    draw_file_panel(frame, file, app);
    draw_settings_panel(frame, settings, app);
    draw_queue_panel(frame, queue, app);

    let keys = match app.focus() {
        Focus::File => FILE_KEYS,
        Focus::Settings => SETTINGS_KEYS,
        Focus::Queue if app.queue().has_active() => ACTIVE_QUEUE_KEYS,
        Focus::Queue => QUEUE_KEYS,
    };
    let mut hints = key_hints(keys);
    hints.spans.insert(0, Span::raw(" "));
    frame.render_widget(hints, footer);

    if let Some(question) = app.question() {
        draw_dialog(frame, question, app.queue());
    }
}

/// The header, the File, Settings and Queue panels, and the footer.
fn screen_areas(area: Rect, focus: Focus) -> [Rect; 5] {
    // The focused queue takes the rows the upper panels can do without.
    let (upper, queue) = if focus == Focus::Queue {
        (Constraint::Length(7), Constraint::Fill(1))
    } else {
        (Constraint::Fill(1), Constraint::Length(7))
    };
    let [header, upper, queue, footer] = area.layout(&Layout::vertical([
        Constraint::Length(1),
        upper,
        queue,
        Constraint::Length(1),
    ]));
    let [file, settings] = upper.layout(&Layout::horizontal([Constraint::Fill(1); 2]));
    [header, file, settings, queue, footer]
}

/// The list inside the File panel, and the rows about the highlighted file if
/// there is room for them.
fn file_areas(panel: Rect) -> (Rect, Option<Rect>) {
    /// A separator and two lines.
    const DETAILS: u16 = 3;
    let inner = panel.inner(Margin::new(1, 1));
    if inner.height < 3 * DETAILS {
        return (inner, None);
    }
    let [list, details] = inner.layout(&Layout::vertical([
        Constraint::Fill(1),
        Constraint::Length(DETAILS),
    ]));
    (list, Some(details))
}

/// The rows of the File panel that are on the screen.
pub(crate) fn visible_rows(app: &App) -> Range<usize> {
    if app.is_too_small() {
        return 0..0;
    }
    let [_, file, ..] = screen_areas(app.viewport().into(), app.focus());
    let (list, _) = file_areas(file);
    listed_rows(app.browser(), list)
}

/// The rows that fit in `area`, with the highlight near the middle.
fn listed_rows(browser: &Browser, area: Rect) -> Range<usize> {
    let height = usize::from(area.height);
    let count = browser.row_count();
    let first = scroll_offset(browser.highlighted(), count, height);
    first..count.min(first + height)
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

/// A label for the right end of a border of a [`panel`].
fn right_label(mut spans: Vec<Span<'static>>, focused: bool) -> Line<'static> {
    // One piece of border stays between the label and the corner.
    let edge = if focused {
        symbols::line::THICK.horizontal
    } else {
        symbols::line::NORMAL.horizontal
    };
    spans.push(Span::raw(edge));
    Line::from(spans).right_aligned()
}

/// The first row to show so that the highlight stays near the middle.
fn scroll_offset(highlighted: usize, count: usize, height: usize) -> usize {
    highlighted
        .saturating_sub(height / 2)
        .min(count.saturating_sub(height))
}

fn highlight_style(focused: bool) -> Style {
    if focused {
        // No other colors, so the row follows any theme.
        Style::reset().bold().reversed()
    } else {
        STRONG
    }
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
        let count = format!(" {} ditandai ", browser.marked_count());
        block = block.title_bottom(right_label(vec![Span::raw(count)], focused));
    }
    frame.render_widget(block, area);
    let (list, details) = file_areas(area);
    draw_file_list(frame, list, browser, focused);
    if let Some(area) = details {
        draw_file_details(frame, area.inner(Margin::new(1, 0)), browser);
    }
}

fn draw_file_list(frame: &mut Frame, area: Rect, browser: &Browser, focused: bool) {
    let rows = listed_rows(browser, area);
    let columns = Columns::for_rows(browser, rows.clone());
    for (line, index) in area.rows().zip(rows) {
        let Some(row) = browser.row(index) else { break };
        let is_highlighted = index == browser.highlighted();
        draw_row(frame, line, browser, row, &columns, is_highlighted);
        if is_highlighted {
            frame.buffer_mut().set_style(line, highlight_style(focused));
        }
    }

    if browser.is_empty() {
        // A blank row separates the message from `../`.
        let [_, message] = area.inner(Margin::new(1, 0)).layout(&Layout::vertical([
            Constraint::Length(browser.row_count() as u16 + 1),
            Constraint::Fill(1),
        ]));
        draw_empty_message(frame, message, browser);
    }
}

/// How wide the columns after the names are, in cells.
struct Columns {
    size: usize,
    /// The duration, or the dimensions of an image.
    value: usize,
}

impl Columns {
    /// Wide enough for these rows, so that the columns line up.
    fn for_rows(browser: &Browser, rows: Range<usize>) -> Self {
        let mut columns = Self {
            size: 6,
            // Enough for most values, so the columns rarely move while they
            // arrive.
            value: match browser.filter() {
                Filter::Images => 9,
                Filter::All | Filter::Videos => 5,
            },
        };
        for row in rows.filter_map(|index| browser.row(index)) {
            if let Row::Entry(entry) = row
                && let EntryKind::Media(_) = entry.kind
            {
                columns.size = columns.size.max(text::width(&size_text(entry)));
                let value = text::width(&value_text(browser, entry));
                columns.value = columns.value.max(value);
            }
        }
        columns
    }

    /// The columns of a file, each with a space before it.
    fn text(&self, browser: &Browser, entry: &Entry) -> String {
        let (size, value) = (size_text(entry), value_text(browser, entry));
        let (size_width, value_width) = (self.size, self.value);
        format!(" {size:>size_width$} {value:>value_width$}")
    }
}

fn size_text(entry: &Entry) -> String {
    entry.size.map_or_else(|| UNKNOWN.into(), format::size)
}

/// How long a video is, or how large an image if only those are shown. Empty
/// until it was read.
fn value_text(browser: &Browser, entry: &Entry) -> String {
    let shows_images = browser.filter() == Filter::Images;
    if entry.kind == EntryKind::Media(MediaKind::Image) && !shows_images {
        return UNKNOWN.into();
    }
    let Some(inspected) = browser.inspected(entry) else {
        return String::new();
    };
    let value = inspected.as_ref().ok().and_then(|details| {
        if shows_images {
            details.dimensions().map(details::dimensions)
        } else {
            details.duration().map(format::clock)
        }
    });
    value.unwrap_or_else(|| UNKNOWN.into())
}

/// A separator and what is known about the highlighted file.
fn draw_file_details(frame: &mut Frame, area: Rect, browser: &Browser) {
    let width = usize::from(area.width);
    let [first, second] = match browser.row(browser.highlighted()) {
        Some(Row::Entry(entry)) if entry.kind != EntryKind::Folder => {
            match browser.inspected(entry) {
                None => ["Memuat…".into(), String::new()],
                Some(Ok(details)) => details.lines(width),
                Some(Err(reason)) => [(*reason).into(), String::new()],
            }
        }
        _ => Default::default(),
    };
    let lines = ["─".repeat(width), first, second].map(Line::raw).to_vec();
    frame.render_widget(Paragraph::new(lines).style(MUTED), area);
}

fn draw_row(
    frame: &mut Frame,
    area: Rect,
    browser: &Browser,
    row: Row,
    columns: &Columns,
    is_highlighted: bool,
) {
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
                EntryKind::Media(_) => {
                    let end = Span::styled(columns.text(browser, entry), MUTED);
                    let name = fit(room.saturating_sub(end.width()));
                    let columns = Rect {
                        width: area.width.saturating_sub(1),
                        ..area
                    };
                    frame.render_widget(Line::from(end).right_aligned(), columns);
                    if browser.is_marked(entry) {
                        (Span::styled("[x]", ACCENT), Span::styled(name, STRONG))
                    } else {
                        (Span::raw("[ ]"), Span::raw(name))
                    }
                }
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
    let focused = app.focus() == Focus::Settings;
    let mut block = panel(" Pengaturan ", focused);
    if let Some(count) = selection_count(&app.selection()) {
        block = block.title_top(right_label(vec![Span::raw(count)], focused));
    }
    let inner = block.inner(area).inner(Margin::new(1, 0));
    frame.render_widget(block, area);

    let mut options = option_lines();
    let [top, problems, start] = inner.layout(&Layout::vertical([
        Constraint::Length(options.len() as u16),
        Constraint::Fill(1),
        Constraint::Length(1),
    ]));
    // Without room for every option and the start line, only the main ones show.
    if usize::from(inner.height) <= options.len() {
        options.remove(1);
        options.truncate(5);
        frame.render_widget(Paragraph::new(options), inner);
        return;
    }
    frame.render_widget(Paragraph::new(options), top);
    draw_problems(frame, problems, app.problems());
    frame.render_widget(start_line(app), start);
}

/// How many videos and images `Enter` is about.
fn selection_count(selection: &Selection) -> Option<String> {
    let videos = selection.videos.len();
    let images = selection.images;
    match (videos, images) {
        (0, 0) => None,
        (_, 0) => Some(format!(" {videos} video ")),
        (0, _) => Some(format!(" {images} gambar ")),
        _ => Some(format!(" {videos} video, {images} gambar ")),
    }
}

/// The preset and what it stands for. None of it can be changed yet.
fn option_lines() -> Vec<Line<'static>> {
    let option = |label: &str, value: Vec<Span<'static>>| {
        let mut spans = vec![Span::styled(format!("{label:<14}"), MUTED)];
        spans.extend(value);
        Line::from(spans)
    };
    let plain = |label, value: String| option(label, vec![Span::raw(value)]);

    let [filled, rest] = slider(FAST_1080P.crf);
    let quality = vec![
        Span::raw(format!("CRF {}  ", FAST_1080P.crf)),
        Span::styled(filled, ACCENT),
        Span::styled(rest, MUTED),
    ];
    vec![
        plain("Preset", FAST_1080P.name.into()),
        Line::default(),
        plain("Format", EXTENSION.to_ascii_uppercase()),
        plain("Codec", "H.264".into()),
        option("Kualitas", quality),
        plain("Kecepatan", FAST_1080P.speed.into()),
        plain("Resolusi", format!("Maks {}p", FAST_1080P.max_short_side)),
        plain("Audio", format!("AAC {}k", FAST_1080P.audio_kbps)),
        plain("Simpan ke", "Folder asal".into()),
    ]
}

/// Where `crf` lies from 0 to 51: the part up to the knob, and the part after.
fn slider(crf: u8) -> [String; 2] {
    const STEPS: usize = 10;
    let position = (f64::from(crf) / 51.0 * STEPS as f64).round() as usize;
    let position = position.min(STEPS);
    [
        format!("{}●", "━".repeat(position)),
        "─".repeat(STEPS - position),
    ]
}

/// What `Enter` would do, or why it would do nothing.
fn start_line(app: &App) -> Line<'static> {
    let obstacle = match app.next_videos() {
        Ok(videos) => {
            let count = videos.len();
            let action = if app.queue().has_active() {
                format!("Tambah {count} video ke antrean")
            } else {
                format!("Mulai {count} video")
            };
            return Line::from(vec![
                Span::styled("Enter", ACCENT.bold()),
                Span::raw("  "),
                Span::styled(action, STRONG),
            ]);
        }
        Err(obstacle) => obstacle,
    };
    let reason = match obstacle {
        Obstacle::NothingSelected => "Sorot atau tandai satu video dulu.",
        Obstacle::ImagesSelected => "Gambar belum bisa diproses.",
        Obstacle::AlreadyQueued => "Video ini sudah ada di antrean.",
    };
    Line::styled(reason, MUTED)
}

/// Lists at the bottom of `area` why paths on the command line were left out.
fn draw_problems(frame: &mut Frame, area: Rect, problems: &[String]) {
    let max_lines = usize::from(area.height).min(5);
    if max_lines == 0 {
        return;
    }
    // The last line counts the rest if they don't all fit.
    let shown = if problems.len() > max_lines {
        max_lines - 1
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

fn draw_queue_panel(frame: &mut Frame, area: Rect, app: &App) {
    let queue = app.queue();
    let focused = app.focus() == Focus::Queue;
    let mut block = panel(" Antrean ", focused);
    if let Some(summary) = queue_summary(queue) {
        block = block.title_top(right_label(summary, focused));
    }
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let Some(job) = queue.highlighted_job() else {
        draw_empty_queue(frame, inner.inner(Margin::new(1, 0)));
        return;
    };
    let [list, details] = inner.layout(&Layout::vertical([
        Constraint::Min(1),
        Constraint::Length(4),
    ]));
    draw_job_list(frame, list, queue, focused);
    draw_job_details(frame, details.inner(Margin::new(1, 0)), job);
}

/// How far the queue is while it works, and how its jobs ended after that.
fn queue_summary(queue: &Queue) -> Option<Vec<Span<'static>>> {
    if queue.has_active() {
        let all = queue.jobs().len();
        let done = all - queue.active_count();
        let progress = format!(" {done} dari {all} selesai ");
        return Some(vec![Span::styled(progress, STRONG)]);
    }
    let totals = queue.totals();
    let mut spans = Vec::new();
    for (count, result, style) in [
        (totals.compressed, "berhasil", SUCCESS),
        (totals.with_warning, "peringatan", WARNING),
        (totals.failed, "gagal", ERROR),
        (totals.cancelled, "dibatalkan", MUTED),
    ] {
        if count > 0 {
            spans.push(Span::raw(if spans.is_empty() { " " } else { "  " }));
            spans.push(Span::styled(format!("{count} {result}"), style));
        }
    }
    if spans.is_empty() {
        return None;
    }
    spans.push(Span::raw(" "));
    Some(spans)
}

fn draw_empty_queue(frame: &mut Frame, area: Rect) {
    let lines = [
        "Antrean kosong.",
        "",
        "Hasil disimpan di folder file asal dengan akhiran _converted.",
        "File asal tidak pernah diubah.",
    ];
    let lines: Vec<_> = lines.into_iter().map(Line::raw).collect();
    frame.render_widget(Paragraph::new(lines).style(MUTED), area);
}

fn draw_job_list(frame: &mut Frame, area: Rect, queue: &Queue, focused: bool) {
    let jobs = queue.jobs();
    let offset = scroll_offset(queue.highlighted(), jobs.len(), usize::from(area.height));
    let shown = jobs.iter().enumerate().skip(offset);
    for (line, (index, job)) in area.rows().zip(shown) {
        let is_highlighted = index == queue.highlighted();
        draw_job_row(frame, line, job, is_highlighted);
        if is_highlighted {
            frame.buffer_mut().set_style(line, highlight_style(focused));
        }
    }
}

fn draw_job_row(frame: &mut Frame, area: Rect, job: &Job, is_highlighted: bool) {
    // The columns line up across rows. The last cell stays free as a margin.
    let column = |start: u16| Rect {
        x: area.x.saturating_add(start),
        width: area.width.saturating_sub(start + 1),
        ..area
    };
    let marker = if is_highlighted { "▸" } else { " " };
    let name = file_name(&job.source);
    let line = Line::from(vec![
        Span::raw(" "),
        Span::raw(marker),
        job_symbol(&job.state),
        Span::raw(" "),
        Span::raw(text::truncate(&name, 18)),
    ]);
    frame.render_widget(line, column(0));
    let format = Span::styled(EXTENSION.to_ascii_uppercase(), MUTED);
    frame.render_widget(format, column(23));
    let status = column(29);
    let line = job_status(job, usize::from(status.width));
    frame.render_widget(line, status);
}

fn job_symbol(state: &JobState) -> Span<'static> {
    match state {
        JobState::Waiting => Span::styled("·", MUTED),
        JobState::Running | JobState::Cancelling => Span::styled("●", ACCENT),
        JobState::Finished(Outcome::Compressed(done)) if done.needs_attention() => {
            Span::styled("!", WARNING)
        }
        JobState::Finished(Outcome::Compressed(_)) => Span::styled("✓", SUCCESS),
        JobState::Finished(Outcome::Failed(_)) => Span::styled("✗", ERROR),
        JobState::Finished(Outcome::Cancelled) => Span::styled("–", MUTED),
    }
}

/// The part of a job's row that says how far it is or how it ended.
fn job_status(job: &Job, width: usize) -> Line<'static> {
    match &job.state {
        JobState::Waiting => Line::styled("menunggu", MUTED),
        JobState::Running => running_status(&job.status),
        JobState::Cancelling => Line::styled("membatalkan", MUTED),
        JobState::Finished(Outcome::Compressed(done)) => Line::from(vec![
            Span::styled(format!("{:>7} →", format::size(done.source_size)), MUTED),
            Span::raw(format!(
                "{:>8}   {}",
                format::size(done.output_size),
                format::change(done.source_size, done.output_size)
            )),
            Span::styled(attention(done), WARNING),
        ]),
        JobState::Finished(Outcome::Failed(reasons)) => {
            let message = match reasons.first() {
                Some(reason) => format!("gagal: {}", reason.trim_end_matches(':')),
                None => "gagal".into(),
            };
            Line::styled(text::truncate(&message, width).into_owned(), ERROR)
        }
        JobState::Finished(Outcome::Cancelled) => Line::styled("dibatalkan", MUTED),
    }
}

/// Why the user should look at a result. There is room for one reason, and a
/// larger size can be seen anyway.
fn attention(done: &Compressed) -> &'static str {
    if done.shortened.is_some() {
        "  lebih pendek"
    } else if done.has_grown() {
        "  lebih besar"
    } else {
        ""
    }
}

fn running_status(status: &JobStatus) -> Line<'static> {
    let progress = status.progress;
    let Some(out_time) = progress.out_time else {
        return Line::styled("menyiapkan", MUTED);
    };
    if progress.is_finishing {
        // FFmpeg doesn't say how far it is with this.
        return Line::styled("menyelesaikan file", MUTED);
    }
    let speed = progress.speed.map(format::speed);
    let known = status
        .duration
        .and_then(|total| Some((progress.fraction(total)?, total)));
    let Some((fraction, total)) = known else {
        let processed = format!("{} diproses", format::clock(out_time));
        let size = progress.out_size.map(format::size);
        return Line::raw(join([Some(processed), size, speed], "  "));
    };

    const BAR: usize = 20;
    let filled = (fraction * BAR as f64) as usize;
    let percent = format!("{}%", (fraction * 100.0) as u8);
    let left = progress
        .remaining(total)
        .map(|left| format!("sisa {}", format::clock(left)));
    Line::from(vec![
        Span::styled("━".repeat(filled), ACCENT),
        Span::styled("─".repeat(BAR - filled), MUTED),
        Span::styled(format!("{percent:>5}"), STRONG),
        Span::raw("  "),
        Span::styled(join([speed, left], "  "), MUTED),
    ])
}

/// The known parts, with `separator` between them.
fn join(parts: impl IntoIterator<Item = Option<String>>, separator: &str) -> String {
    let known: Vec<_> = parts.into_iter().flatten().collect();
    known.join(separator)
}

/// The name of a file, safe to draw.
fn file_name(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    text::sanitize(&name).into_owned()
}

/// A separator, the job's files, and two rows of notes.
fn draw_job_details(frame: &mut Frame, area: Rect, job: &Job) {
    let [separator, names, notes] = area.layout(&Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(2),
    ]));
    let width = usize::from(area.width);
    frame.render_widget(Line::styled("─".repeat(width), MUTED), separator);
    frame.render_widget(job_files(job, width), names);
    frame.render_widget(job_notes(job, width), notes);
}

/// `<source> → <output>`, or only the source if there is no output to name.
fn job_files(job: &Job, width: usize) -> Line<'static> {
    let source = file_name(&job.source);
    let output = match &job.state {
        JobState::Waiting | JobState::Running | JobState::Cancelling => {
            job.status.output.as_deref()
        }
        JobState::Finished(Outcome::Compressed(done)) => Some(done.output.as_path()),
        JobState::Finished(Outcome::Failed(_) | Outcome::Cancelled) => None,
    };
    let Some(output) = output.map(file_name) else {
        return Line::raw(text::truncate(&source, width).into_owned());
    };

    const ARROW: &str = " → ";
    let room = width.saturating_sub(text::width(ARROW));
    // A name may use what the other one leaves, and always half.
    let source_room = room.saturating_sub(text::width(&output)).max(room / 2);
    let source = text::truncate(&source, source_room).into_owned();
    let output_room = room.saturating_sub(text::width(&source));
    let output = text::truncate(&output, output_room).into_owned();
    Line::from(vec![
        Span::raw(source),
        Span::styled(ARROW, MUTED),
        Span::raw(output),
    ])
}

/// The settings and progress of a job, its warning, or why it ended early.
fn job_notes(job: &Job, width: usize) -> Paragraph<'static> {
    let fit = |line: &str| text::truncate(line, width).into_owned();
    let preset = format!(
        "{} · CRF {} · AAC {}k",
        FAST_1080P.name, FAST_1080P.crf, FAST_1080P.audio_kbps
    );
    let warning = job
        .status
        .warning
        .as_ref()
        .map(|warning| Line::styled(fit(&format!("! {warning}")), WARNING));
    let lines = match &job.state {
        JobState::Waiting | JobState::Running | JobState::Cancelling => {
            let progress = job.status.progress;
            let position = progress.out_time.map(|out_time| {
                let done = format::clock(out_time);
                match job.status.duration {
                    Some(total) => format!("{done} dari {}", format::clock(total)),
                    None => format!("{done} diproses"),
                }
            });
            let written = progress
                .out_size
                .map(|size| format!("{} ditulis", format::size(size)));
            let summary = join([Some(preset), position, written], " · ");
            let mut lines = vec![Line::styled(summary, MUTED)];
            lines.extend(warning);
            lines
        }
        JobState::Finished(Outcome::Compressed(done)) if done.needs_attention() => {
            let change = format::change(done.source_size, done.output_size);
            let (message, grown) = match done.shortened {
                Some(Shortened { output, source }) => {
                    let message = format!(
                        "! Hasil {} dari {}. File sumber mungkin rusak atau terpotong.",
                        format::clock(output),
                        format::clock(source)
                    );
                    let grown = done.has_grown().then(|| format!("Lebih besar ({change})."));
                    (message, grown)
                }
                None => {
                    let message = format!("! Hasil lebih besar dari file asal ({change}).");
                    (message, None)
                }
            };
            let fate = Some("Hasil tetap disimpan.".to_owned());
            let fate = join([fate, grown, job.status.warning.clone()], " ");
            vec![
                Line::styled(fit(&message), WARNING),
                Line::styled(fit(&fate), MUTED),
            ]
        }
        JobState::Finished(Outcome::Compressed(_)) => {
            let mut lines = vec![Line::styled(preset, MUTED)];
            lines.extend(warning);
            lines
        }
        JobState::Finished(Outcome::Failed(reasons)) => {
            let reasons: Vec<_> = reasons.iter().filter(|line| !line.is_empty()).collect();
            // A single long reason gets both rows.
            if let [reason] = reasons[..] {
                return Paragraph::new(reason.clone()).wrap(Wrap { trim: true });
            }
            let last = &reasons[reasons.len().saturating_sub(2)..];
            last.iter().map(|line| Line::raw(fit(line))).collect()
        }
        JobState::Finished(Outcome::Cancelled) => {
            let message = if job.status.progress == Progress::default() {
                "Dibatalkan sebelum diproses."
            } else {
                "Dibatalkan. File sementara sudah dihapus."
            };
            vec![Line::styled(message, MUTED)]
        }
    };
    Paragraph::new(lines)
}

fn title(question: Question) -> &'static str {
    match question {
        Question::Quit => "Keluar sekarang?",
        Question::CancelAll => "Batalkan semua?",
    }
}

/// Asks over the dimmed panels whether to cancel every active job.
fn draw_dialog(frame: &mut Frame, question: Question, queue: &Queue) {
    let screen = frame.area();
    let dim = Style::new().add_modifier(Modifier::DIM);
    frame.buffer_mut().set_style(screen, dim);

    let (width, height) = (58, 11);
    let area = Rect {
        x: screen.x + screen.width.saturating_sub(width) / 2,
        y: screen.y + screen.height.saturating_sub(height).div_ceil(2),
        width,
        height,
    }
    .intersection(screen);
    // A wide character left of the dialog would cover its border.
    if area.x > screen.x {
        for y in area.top()..area.bottom() {
            let cell = &mut frame.buffer_mut()[(area.x - 1, y)];
            if text::width(cell.symbol()) > 1 {
                cell.set_symbol(" ");
            }
        }
    }

    let block = Block::bordered()
        .border_type(BorderType::Thick)
        .border_style(ACCENT)
        .title(Span::styled(
            format!(" {} ", title(question)),
            ACCENT.bold(),
        ));
    let inner = block.inner(area).inner(Margin::new(2, 0));
    frame.render_widget(Clear, area);
    frame.render_widget(block, area);

    let totals = queue.totals();
    let finished = totals.compressed + totals.with_warning;
    let kept = if finished > 0 {
        let kept = format!("{finished} hasil yang sudah selesai tetap disimpan.");
        Line::styled(kept, MUTED)
    } else {
        Line::default()
    };
    let subject = match queue.active_count() {
        0 | 1 => "Proses",
        2 => "Keduanya",
        _ => "Semuanya",
    };
    let yes = match question {
        Question::Quit => "Batalkan, lalu keluar",
        Question::CancelAll => "Batalkan semua",
    };
    let lines = vec![
        Line::default(),
        Line::raw(active_jobs(queue)),
        Line::raw(format!(
            "{subject} dibatalkan dan file sementaranya dihapus."
        )),
        Line::default(),
        kept,
        Line::default(),
        Line::default(),
        Line::from(vec![
            Span::styled("n", ACCENT.bold()),
            Span::raw("  "),
            Span::styled("Lanjutkan proses", STRONG),
            Span::raw("      "),
            Span::styled("y", ERROR.bold()),
            Span::raw("  "),
            Span::styled(yes, ERROR),
        ]),
    ];
    frame.render_widget(Paragraph::new(lines), inner);
}

fn active_jobs(queue: &Queue) -> String {
    let waiting = queue.waiting_count();
    match (queue.active_count() - waiting, waiting) {
        (running, 0) => format!("{running} video sedang diproses."),
        (0, _) => format!("{waiting} video masih menunggu."),
        (running, _) => format!("{running} video sedang diproses dan {waiting} masih menunggu."),
    }
}

/// The question for terminals too small for the dialog.
fn draw_compact_question(frame: &mut Frame, question: Question, queue: &Queue) {
    let area = frame.area();
    let title = Line::styled(title(question), ACCENT.bold());
    let jobs = Line::raw(active_jobs(queue));
    let yes = match question {
        Question::Quit => " batalkan, lalu keluar",
        Question::CancelAll => " batalkan semua",
    };
    let answers = Line::from(vec![
        Span::styled("n", ACCENT.bold()),
        Span::styled(" lanjutkan  ", MUTED),
        Span::styled("y", ERROR.bold()),
        Span::styled(yes, MUTED),
    ]);

    // Drop the least important lines first so the answers stay visible.
    let lines = match area.height {
        0..=1 => vec![answers],
        2 => vec![title, answers],
        3..=4 => vec![title, jobs, answers],
        _ => vec![title, Line::default(), jobs, Line::default(), answers],
    };
    draw_centered(frame, lines, 5);
}

/// Draws a message of up to `rows` lines in the middle of a terminal too small
/// for the panels.
fn draw_centered(frame: &mut Frame, lines: Vec<Line<'_>>, rows: u16) {
    let area = frame.area();
    // On narrow terminals the text wraps and needs every row there is.
    let height = if area.width < 40 { area.height } else { rows };
    let message = Paragraph::new(lines).centered().wrap(Wrap { trim: true });
    let [centered] = area.layout(&Layout::vertical([Constraint::Max(height)]).flex(Flex::Center));
    frame.render_widget(message, centered);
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
    draw_centered(frame, lines, 6);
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
    use std::time::Duration;

    use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
    use ratatui::{Terminal, backend::TestBackend, buffer::Buffer, layout::Size, style::Modifier};

    use super::*;
    use crate::{
        browser::tests::{folder, listing},
        details::{Details, Inspected},
        picture::Picture,
        queue::{JobId, JobStatus, Outcome},
        start::Start,
        video::{
            job::{Compressed, Shortened},
            probe::{Metadata, Stream},
            progress::Progress,
        },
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

    /// The list in the File panel, without the columns after the names.
    fn listed_names(app: &App) -> Vec<String> {
        inside(&render(app, SIZE), 1..25)[..10].to_vec()
    }

    fn inspect(app: &mut App, name: &str, inspected: Inspected) {
        let file = folder().join(name);
        app.handle_worker_event(worker::Event::FileInspected(file, inspected));
    }

    fn video(seconds: u64, streams: Vec<Stream>) -> Inspected {
        Ok(Details::Video(Metadata {
            duration: Some(Duration::from_secs(seconds)),
            streams,
            ..Metadata::default()
        }))
    }

    fn image(size: (u32, u32)) -> Inspected {
        Ok(Details::Image(Picture {
            size,
            format: "PNG",
            has_alpha: Some(true),
            profile: None,
            bits_per_channel: 8,
        }))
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
        let mut listing = listing(folder(), NAMES);
        let sizes = [
            0,
            1_400_000,
            85_000_000,
            3_800_000,
            412_000_000,
            2_100_000,
            230_000_000,
            1_200_000_000,
        ];
        for (entry, size) in listing.entries.iter_mut().flatten().zip(sizes) {
            entry.size = Some(size);
        }
        answer(&mut app, listing);
        let codec = |name: &str| Some(name.to_owned());
        let audio = Stream::Audio {
            codec: codec("ac3"),
            layout: Some("5.1(side)".into()),
        };
        let subtitle = Stream::Subtitle {
            codec: codec("hdmv_pgs_subtitle"),
        };
        let picture = Stream::Video {
            codec: codec("hevc"),
            pixel_format: Some("yuv420p10le".into()),
            size: Some((3840, 2160)),
            centi_fps: Some(2400),
            is_hdr: true,
        };
        let streams = vec![picture, audio.clone(), audio, subtitle];
        inspect(&mut app, "demo_produk.mp4", video(200, Vec::new()));
        inspect(&mut app, "liburan_4k.mkv", video(724, streams));
        inspect(&mut app, "rekaman_lama.avi", video(587, Vec::new()));
        inspect(&mut app, "wawancara.mov", video(2891, Vec::new()));
        // Marked files moved the focus to the settings.
        press(&mut app, KeyCode::BackTab);

        let mut expected = vec![format!("{:<80}", " medtui  ~/Videos/raw")];
        expected.push(format!(
            "┏ File {}┓╭ Pengaturan {} 2 video ─╮",
            "━".repeat(32),
            "─".repeat(16)
        ));
        let files = [
            "      ../",
            "      ekspor/",
            "  [ ] animasi.gif        1,4 MB     –",
            "  [x] demo_produk.mp4     85 MB 03:20",
            "  [ ] foto_tim.jpg       3,8 MB     –",
            " ▸[x] liburan_4k.mkv     412 MB 12:04",
            "  [ ] logo_brand.png     2,1 MB     –",
            "  [ ] rekaman_lama.avi   230 MB 09:47",
            "  [ ] wawancara.mov      1,2 GB 48:11",
            "",
            " ────────────────────────────────────",
            " 3840×2160 · HEVC 10-bit HDR · 24 fps",
            " AC-3 5.1 +1 trek · 1 subtitle PGS",
        ];
        let settings = [
            "Preset        Fast 1080p",
            "",
            "Format        MP4",
            "Codec         H.264",
            "Kualitas      CRF 22  ━━━━●──────",
            "Kecepatan     veryfast",
            "Resolusi      Maks 1080p",
            "Audio         AAC 160k",
            "Simpan ke     Folder asal",
            "",
            "",
            "",
            "Enter  Mulai 2 video",
        ];
        let rows = files.iter().zip(settings);
        expected.extend(rows.map(|(file, option)| format!("┃{file:<38}┃│ {option:<36} │")));
        expected.push(format!(
            "┗ Filter: semua {} 2 ditandai ━┛╰{}╯",
            "━".repeat(10),
            "─".repeat(38)
        ));
        expected.push(format!("╭ Antrean {}╮", "─".repeat(69)));
        let queue = [
            "Antrean kosong.",
            "",
            "Hasil disimpan di folder file asal dengan akhiran _converted.",
            "File asal tidak pernah diubah.",
            "",
        ];
        expected.extend(queue.map(|row| format!("│ {row:<76} │")));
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
            let panel = listed_names(app);
            (panel[0].trim().to_owned(), panel[9].trim().to_owned())
        };
        let expected = |first: &str, last: &str| (first.to_owned(), last.to_owned());

        assert_eq!(ends(&app), expected("../", "[ ] f08.mp4"));
        for _ in 0..50 {
            press(&mut app, KeyCode::Down);
        }
        // f50 is in the middle of the 10 rows.
        assert_eq!(listed_names(&app)[5], " ▸[ ] f50.mp4");
        assert_eq!(ends(&app), expected("[ ] f45.mp4", "[ ] f54.mp4"));
        assert_eq!(visible_rows(&app), 46..56);
        for _ in 0..100 {
            press(&mut app, KeyCode::Down);
        }
        assert_eq!(ends(&app), expected("[ ] f90.mp4", "▸[ ] f99.mp4"));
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
        assert_eq!(file_panel(&app)[1], "      sebuah_nama_folder_yang_sanga…/");
        let panel = listed_names(&app);
        assert_eq!(panel[2], " ▸[x] a\u{fffd}[31mb\u{fffd}c\u{fffd}d.mp4");
        assert!(panel[3].ends_with("….gif"), "{}", panel[3]);
        assert_eq!(panel[4], "  [ ] sebuah_nama_f….mp4");
        assert!(panel[5].ends_with("….mp4"), "{}", panel[5]);
        assert!(panel[6].ends_with("….png"), "{}", panel[6]);
        assert_eq!(buffer[(10, 4)].fg, Color::Reset);
    }

    #[test]
    fn details_follow_the_highlight_and_say_when_there_are_none() {
        let mut app = showing(&["ekspor/", "a.mp4", "b.mp4", "c.png", "d.mp4"]);
        let details = |app: &App| {
            let panel = file_panel(app);
            [11, 12].map(|row| panel[row].trim().to_owned())
        };
        assert_eq!(details(&app), ["", ""], "a folder has no details");

        press(&mut app, KeyCode::Down);
        assert_eq!(details(&app), ["Memuat…", ""]);
        // Of another file, asked for earlier.
        inspect(&mut app, "b.mp4", Err("Tidak terbaca."));
        assert_eq!(details(&app), ["Memuat…", ""]);
        inspect(&mut app, "a.mp4", video(61, Vec::new()));
        assert_eq!(details(&app), ["Tanpa trek video", "Tanpa audio"]);

        press(&mut app, KeyCode::Down);
        assert_eq!(details(&app), ["Tidak terbaca.", ""]);
        press(&mut app, KeyCode::Down);
        inspect(&mut app, "c.png", image((20, 10)));
        assert_eq!(details(&app), ["20×10 · PNG · transparan", "sRGB · 8-bit"]);

        // Not read, unreadable, and an image among videos.
        assert_eq!(
            file_panel(&app)[2..6],
            [
                "  [ ] a.mp4              1,4 MB 01:01",
                "  [ ] b.mp4              1,4 MB     –",
                " ▸[ ] c.png              1,4 MB     –",
                "  [ ] d.mp4              1,4 MB",
            ]
        );
    }

    #[test]
    fn the_image_filter_shows_dimensions_instead_of_durations() {
        let mut app = showing(&["animasi.gif", "b.mp4", "foto_tim.jpg", "logo_brand.png"]);
        inspect(&mut app, "animasi.gif", image((480, 270)));
        inspect(&mut app, "foto_tim.jpg", image((6000, 4000)));
        inspect(&mut app, "logo_brand.png", Err("Tidak terbaca."));
        press(&mut app, KeyCode::Char('f'));
        assert_eq!(
            file_panel(&app)[1..4],
            [
                " ▸[ ] animasi.gif    1,4 MB   480×270",
                "  [ ] foto_tim.jpg   1,4 MB 6000×4000",
                "  [ ] logo_brand.png 1,4 MB         –",
            ]
        );
    }

    #[test]
    fn a_long_video_widens_the_column_of_every_row() {
        let mut app = showing(&["a.mp4", "b.mp4"]);
        inspect(&mut app, "a.mp4", video(3_745, Vec::new()));
        inspect(&mut app, "b.mp4", video(5, Vec::new()));
        assert_eq!(
            file_panel(&app)[1..3],
            [
                " ▸[ ] a.mp4            1,4 MB 1:02:25",
                "  [ ] b.mp4            1,4 MB   00:05",
            ]
        );
    }

    #[test]
    fn only_rows_on_the_screen_count_as_visible() {
        let names: Vec<_> = (0..100).map(|index| format!("f{index:02}.mp4")).collect();
        let names: Vec<_> = names.iter().map(String::as_str).collect();
        let mut app = showing(&names);
        assert_eq!(visible_rows(&app), 0..10);
        app.set_viewport(Size::new(80, 34));
        assert_eq!(visible_rows(&app), 0..20);
        app.set_viewport(SIZE);
        press_tab(&mut app);
        press_tab(&mut app);
        // The focused queue leaves no room for the details.
        assert_eq!(visible_rows(&app), 0..5);
        app.set_viewport(Size::new(79, 24));
        assert_eq!(visible_rows(&app), 0..0);
        assert_eq!(visible_rows(&showing(&[])), 0..1);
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
    fn problems_from_the_command_line_are_above_the_start_line() {
        let problems = ["hilang.mp4: tidak ditemukan".to_owned()];
        let mut app = waiting(SIZE, &["a.mp4"], &problems);
        answer(&mut app, listing(folder(), &["a.mp4"]));

        let panel = settings_panel(&app);
        assert_eq!(panel[11], " ! hilang.mp4: tidak ditemukan");
        assert_eq!(panel[12], " Enter  Mulai 1 video");
        assert!(panel[9..11].iter().all(String::is_empty), "{panel:?}");
        assert_eq!(render(&app, SIZE).buffer()[(42, 13)].fg, Color::Yellow);
    }

    #[test]
    fn problems_use_only_the_rows_between_the_options_and_the_start_line() {
        let problems: Vec<_> = (1..=8).map(|n| format!("x{n}: tidak ditemukan")).collect();
        let three = settings_panel(&waiting(SIZE, &[], &problems[..3]));
        assert_eq!(three[9], " ! x1: tidak ditemukan");
        assert_eq!(three[11], " ! x3: tidak ditemukan");

        let five = settings_panel(&waiting(SIZE, &[], &problems[..5]));
        assert_eq!(five[8], " Simpan ke     Folder asal");
        assert_eq!(five[9], " ! x1: tidak ditemukan");
        assert_eq!(five[10], " ! x2: tidak ditemukan");
        assert_eq!(five[11], " ! dan 3 path lain dilewati");
        assert_eq!(five[12], " Sorot atau tandai satu video dulu.");
    }

    #[test]
    fn taller_terminals_show_at_most_five_lines_of_problems() {
        let size = Size::new(80, 32);
        let problems: Vec<_> = (1..=8).map(|n| format!("x{n}: tidak ditemukan")).collect();
        // The start line is the last of the 21 rows inside the panel.
        let panel = |problems| {
            let backend = render(&waiting(size, &[], problems), size);
            rows(&backend, 41..79, 2..23)
        };

        let five = panel(&problems[..5]);
        assert_eq!(five[15], " ! x1: tidak ditemukan");
        assert_eq!(five[19], " ! x5: tidak ditemukan");

        let eight = panel(&problems);
        assert_eq!(eight[14], "");
        assert_eq!(eight[15], " ! x1: tidak ditemukan");
        assert_eq!(eight[18], " ! x4: tidak ditemukan");
        assert_eq!(eight[19], " ! dan 4 path lain dilewati");
        assert_eq!(eight[20], " Sorot atau tandai satu video dulu.");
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
        assert_eq!(panel[9], " ! …buran/hilang.mp4: tidak ditemukan");
        assert_eq!(panel[10], " ! …kspor lama: folder, buka terpisah");
        assert_eq!(panel[11], " ! a.mp4: Too many levels of symboli…");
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
        assert!(screen[8].starts_with("┏ Antrean ━"), "{}", screen[8]);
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

    /// The given cells of each row, without trailing spaces.
    fn rows(
        backend: &TestBackend,
        columns: std::ops::Range<u16>,
        rows: std::ops::Range<u16>,
    ) -> Vec<String> {
        let buffer = backend.buffer();
        rows.map(|y| {
            let row: String = columns.clone().map(|x| buffer[(x, y)].symbol()).collect();
            row.trim_end().to_owned()
        })
        .collect()
    }

    /// Inside the Queue panel while it has the focus.
    fn large_queue(app: &App) -> Vec<String> {
        rows(&render(app, SIZE), 1..79, 9..22)
    }

    /// Inside the Queue panel while another panel has the focus.
    fn small_queue(app: &App) -> Vec<String> {
        rows(&render(app, SIZE), 1..79, 17..22)
    }

    /// Presses `Enter` in the settings and lets the worker start the first job.
    fn start_all(app: &mut App) -> Vec<JobId> {
        let enter = Event::Key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        let ids: Vec<_> = match app.handle_terminal_event(&enter) {
            Some(worker::Command::Compress(jobs)) => jobs.into_iter().map(|(id, _)| id).collect(),
            command => panic!("no job was started: {command:?}"),
        };
        app.handle_worker_event(worker::Event::JobStarted(ids[0]));
        ids
    }

    /// Starts the highlighted video from the File panel, which focuses the queue.
    fn start_job(app: &mut App) -> JobId {
        press(app, KeyCode::Enter);
        start_all(app)[0]
    }

    /// An app compressing every one of `names`. Only the first job is running.
    fn compressing_all(names: &[&str]) -> (App, Vec<JobId>) {
        let mut app = waiting(SIZE, names, &[]);
        answer(&mut app, listing(folder(), names));
        let ids = start_all(&mut app);
        (app, ids)
    }

    /// An app compressing `name`, which is the only file of its folder.
    fn compressing(name: &str) -> (App, JobId) {
        let mut app = showing(&[name]);
        press(&mut app, KeyCode::Down);
        let id = start_job(&mut app);
        (app, id)
    }

    fn update(app: &mut App, id: JobId, status: JobStatus) {
        app.handle_worker_event(worker::Event::JobUpdated(id, status));
    }

    fn finish(app: &mut App, id: JobId, outcome: Outcome) {
        app.handle_worker_event(worker::Event::JobFinished(id, outcome));
    }

    fn compressed(output: &str) -> Outcome {
        Outcome::Compressed(Compressed {
            output: folder().join(output),
            source_size: 85_000_000,
            output_size: 31_000_000,
            shortened: None,
        })
    }

    fn failed(reasons: &[&str]) -> Outcome {
        Outcome::Failed(reasons.iter().map(|&reason| reason.to_owned()).collect())
    }

    /// A job that is 52% done, as in the wireframe.
    fn halfway() -> JobStatus {
        JobStatus {
            output: Some(folder().join("liburan_4k_converted.mp4")),
            duration: Some(Duration::from_secs(730)),
            warning: Some("Dibuang: 1 trek audio, 1 subtitle".into()),
            progress: Progress {
                out_time: Some(Duration::from_secs(381)),
                out_size: Some(61_000_000),
                speed: Some(2.4),
                is_finishing: false,
            },
        }
    }

    const PRESET: &str = " Fast 1080p · CRF 22 · AAC 160k";

    #[test]
    fn a_focused_queue_shows_only_the_main_settings() {
        let mut app = app(SIZE);
        press(&mut app, KeyCode::BackTab);
        let backend = render(&app, SIZE);
        assert_eq!(
            rows(&backend, 41..79, 2..7),
            [
                " Preset        Fast 1080p",
                " Format        MP4",
                " Codec         H.264",
                " Kualitas      CRF 22  ━━━━●──────",
                " Kecepatan     veryfast",
            ]
        );
        assert!(lines(&backend)[7].ends_with('╯'));
    }

    #[test]
    fn the_slider_colors_only_the_filled_part() {
        let backend = render(&app(SIZE), SIZE);
        let buffer = backend.buffer();
        // `━━━━●──────` starts 8 cells into the value.
        assert_eq!(buffer[(64, 6)].symbol(), "━");
        assert_eq!(buffer[(68, 6)].symbol(), "●");
        assert_eq!(buffer[(68, 6)].fg, Color::Cyan);
        assert_eq!(buffer[(69, 6)].symbol(), "─");
        assert_eq!(buffer[(69, 6)].fg, Color::Reset);
        assert!(buffer[(69, 6)].modifier.contains(Modifier::DIM));
    }

    #[test]
    fn the_start_line_says_what_enter_would_do() {
        let mut app = showing(&["a.gif", "b.mp4", "c.mp4"]);
        let start = |app: &App| settings_panel(app)[12].clone();
        press(&mut app, KeyCode::Up);
        // `../` is highlighted.
        assert_eq!(start(&app), " Sorot atau tandai satu video dulu.");
        press(&mut app, KeyCode::Down);
        assert_eq!(start(&app), " Gambar belum bisa diproses.");
        press(&mut app, KeyCode::Down);
        assert_eq!(start(&app), " Enter  Mulai 1 video");
        let backend = render(&app, SIZE);
        let buffer = backend.buffer();
        assert_eq!(buffer[(42, 14)].fg, Color::Cyan);
        assert!(buffer[(42, 14)].modifier.contains(Modifier::BOLD));
        assert!(buffer[(49, 14)].modifier.contains(Modifier::BOLD));

        for code in [KeyCode::Char(' '), KeyCode::Down, KeyCode::Char(' ')] {
            press(&mut app, code);
        }
        assert_eq!(start(&app), " Enter  Mulai 2 video");
    }

    #[test]
    fn the_start_line_offers_only_videos_that_are_not_queued_yet() {
        let mut app = showing(&["a.mp4", "b.mp4"]);
        let start = |app: &App| settings_panel(app)[12].clone();
        press(&mut app, KeyCode::Char(' '));
        start_job(&mut app);
        press_tab(&mut app);
        press_tab(&mut app);
        assert_eq!(start(&app), " Video ini sudah ada di antrean.");
        assert!(
            render(&app, SIZE).buffer()[(42, 14)]
                .modifier
                .contains(Modifier::DIM)
        );
        press(&mut app, KeyCode::BackTab);
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Char(' '));
        assert_eq!(start(&app), " Enter  Tambah 1 video ke antrean");
    }

    #[test]
    fn the_settings_border_counts_the_selection() {
        let border = |app: &App| {
            let backend = render(app, SIZE);
            rows(&backend, 40..80, 1..2).remove(0)
        };
        let filled = |end: &str| {
            let start = "╭ Pengaturan ";
            let gap = 40 - start.chars().count() - end.chars().count();
            format!("{start}{}{end}", "─".repeat(gap))
        };
        let mut app = showing(&["a.gif", "b.mp4"]);
        press(&mut app, KeyCode::Up);
        assert_eq!(border(&app), filled("╮"));
        press(&mut app, KeyCode::Down);
        assert_eq!(border(&app), filled(" 1 gambar ─╮"));
        press(&mut app, KeyCode::Char(' '));
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Char(' '));
        assert_eq!(border(&app), filled(" 1 video, 1 gambar ─╮"));
    }

    #[test]
    fn a_focused_queue_grows_and_the_file_panel_keeps_its_selection() {
        let mut app = app(SIZE);
        for _ in 0..4 {
            press(&mut app, KeyCode::Down);
        }
        press(&mut app, KeyCode::Char(' '));
        press(&mut app, KeyCode::BackTab);

        let screen = screen(&app);
        assert!(screen[7].starts_with('╰'), "{}", screen[7]);
        assert!(screen[8].starts_with("┏ Antrean ━"), "{}", screen[8]);
        assert!(screen[22].starts_with('┗'), "{}", screen[22]);
        assert_eq!(
            rows(&render(&app, SIZE), 1..25, 2..7),
            [
                "  [ ] demo_produk.mp4",
                "  [ ] foto_tim.jpg",
                " ▸[x] liburan_4k.mkv",
                "  [ ] logo_brand.png",
                "  [ ] rekaman_lama.avi",
            ]
        );
    }

    #[test]
    fn a_running_job_shows_its_progress_and_details() {
        let (mut app, id) = compressing("liburan_4k.mkv");
        update(&mut app, id, halfway());

        let queue = large_queue(&app);
        assert_eq!(
            queue[0],
            " ▸● liburan_4k.mkv     MP4   ━━━━━━━━━━──────────  52%  2,4×  sisa 02:25"
        );
        assert!(queue[1..9].iter().all(String::is_empty), "{queue:?}");
        assert_eq!(queue[9], format!(" {}", "─".repeat(76)));
        assert_eq!(queue[10], " liburan_4k.mkv → liburan_4k_converted.mp4");
        assert_eq!(
            queue[11],
            format!("{PRESET} · 06:21 dari 12:10 · 61 MB ditulis")
        );
        assert_eq!(queue[12], " ! Dibuang: 1 trek audio, 1 subtitle");

        let backend = render(&app, SIZE);
        let buffer = backend.buffer();
        assert_eq!(buffer[(3, 9)].symbol(), "●");
        // The highlighted row loses its colors.
        assert!(buffer[(30, 9)].modifier.contains(Modifier::REVERSED));
        assert_eq!(buffer[(2, 21)].fg, Color::Yellow);
    }

    #[test]
    fn an_unfocused_row_keeps_its_colors() {
        let (mut app, id) = compressing("liburan_4k.mkv");
        update(&mut app, id, halfway());
        press_tab(&mut app);

        let backend = render(&app, SIZE);
        let buffer = backend.buffer();
        assert_eq!(buffer[(3, 17)].fg, Color::Cyan);
        assert_eq!(buffer[(30, 17)].fg, Color::Cyan);
        assert_eq!(buffer[(40, 17)].fg, Color::Reset);
        assert!(buffer[(40, 17)].modifier.contains(Modifier::DIM));
        assert!(buffer[(5, 17)].modifier.contains(Modifier::BOLD));
        assert!(!buffer[(5, 17)].modifier.contains(Modifier::REVERSED));
    }

    #[test]
    fn a_job_is_preparing_until_its_position_is_known() {
        let (mut app, id) = compressing("a.mp4");
        let preparing = " ▸● a.mp4              MP4   menyiapkan";
        assert_eq!(large_queue(&app)[0], preparing);
        assert_eq!(large_queue(&app)[10..], [" a.mp4", PRESET, ""]);

        let mut status = halfway();
        status.progress = Progress::default();
        update(&mut app, id, status);
        assert_eq!(large_queue(&app)[0], preparing);
        assert_eq!(large_queue(&app)[11], PRESET);
    }

    #[test]
    fn waiting_jobs_say_so_and_where_their_result_goes() {
        let (mut app, ids) = compressing_all(&["liburan_4k.mkv", "a.mov", "a.mp4"]);
        app.handle_worker_event(worker::Event::OutputsReserved(vec![
            (ids[0], folder().join("a_converted.mp4")),
            (ids[1], folder().join("a_converted_1.mp4")),
        ]));
        press(&mut app, KeyCode::Down);

        let queue = large_queue(&app);
        assert_eq!(
            queue[..4],
            [
                "  ● a.mov              MP4   menyiapkan",
                " ▸· a.mp4              MP4   menunggu",
                "  · liburan_4k.mkv     MP4   menunggu",
                "",
            ]
        );
        assert_eq!(queue[10..], [" a.mp4 → a_converted_1.mp4", PRESET, ""]);
        assert!(screen(&app)[8].ends_with("━ 0 dari 3 selesai ━┓"));
        let backend = render(&app, SIZE);
        let waiting = &backend.buffer()[(30, 11)];
        assert!(waiting.modifier.contains(Modifier::DIM));
    }

    #[test]
    fn an_unknown_duration_shows_how_much_was_processed() {
        let (mut app, id) = compressing("a.mp4");
        let mut status = halfway();
        status.duration = None;
        status.progress = Progress {
            out_time: Some(Duration::from_secs(52)),
            out_size: Some(12_000_000),
            speed: Some(2.0),
            is_finishing: false,
        };
        update(&mut app, id, status.clone());
        assert_eq!(
            large_queue(&app)[0],
            " ▸● a.mp4              MP4   00:52 diproses  12 MB  2,0×"
        );
        assert_eq!(
            large_queue(&app)[11],
            format!("{PRESET} · 00:52 diproses · 12 MB ditulis")
        );

        status.progress.out_size = None;
        status.progress.speed = None;
        update(&mut app, id, status);
        assert_eq!(
            large_queue(&app)[0],
            " ▸● a.mp4              MP4   00:52 diproses"
        );
    }

    #[test]
    fn unknown_speed_leaves_out_speed_and_time_left() {
        let (mut app, id) = compressing("a.mp4");
        let mut status = halfway();
        status.progress.speed = None;
        status.progress.out_time = Some(Duration::from_secs(730));
        update(&mut app, id, status);
        assert_eq!(
            large_queue(&app)[0],
            format!(" ▸● a.mp4              MP4   {} 100%", "━".repeat(20))
        );
    }

    #[test]
    fn a_job_being_cancelled_says_so() {
        let (mut app, id) = compressing("a.mp4");
        update(&mut app, id, halfway());
        press(&mut app, KeyCode::Char('c'));
        assert_eq!(
            large_queue(&app)[0],
            " ▸● a.mp4              MP4   membatalkan"
        );
        assert_eq!(large_queue(&app)[10], " a.mp4 → liburan_4k_converted.mp4");
    }

    #[test]
    fn a_finished_job_shows_both_sizes_and_the_change() {
        let (mut app, id) = compressing("liburan_4k.mkv");
        update(&mut app, id, halfway());
        // Another medtui took the planned name first.
        finish(&mut app, id, compressed("liburan_4k_converted_1.mp4"));

        let queue = large_queue(&app);
        assert_eq!(
            queue[0],
            " ▸✓ liburan_4k.mkv     MP4     85 MB →   31 MB   −64%"
        );
        assert_eq!(
            queue[10..],
            [
                " liburan_4k.mkv → liburan_4k_converted_1.mp4",
                PRESET,
                " ! Dibuang: 1 trek audio, 1 subtitle",
            ]
        );
        press_tab(&mut app);
        assert_eq!(render(&app, SIZE).buffer()[(3, 17)].fg, Color::Green);
    }

    /// Like [`compressed`], but only the first 03:24 of 09:47.
    fn shortened(output: &str) -> Outcome {
        let Outcome::Compressed(mut done) = compressed(output) else {
            unreachable!("it was just made");
        };
        done.shortened = Some(Shortened {
            output: Duration::from_secs(204),
            source: Duration::from_secs(587),
        });
        Outcome::Compressed(done)
    }

    #[test]
    fn a_shortened_result_is_a_warning_instead_of_a_success() {
        let (mut app, id) = compressing("rekaman_lama.avi");
        finish(&mut app, id, shortened("rekaman_lama_converted.mp4"));

        let queue = large_queue(&app);
        assert_eq!(
            queue[0],
            " ▸! rekaman_lama.avi   MP4     85 MB →   31 MB   −64%  lebih pendek"
        );
        assert_eq!(
            queue[10..],
            [
                " rekaman_lama.avi → rekaman_lama_converted.mp4",
                " ! Hasil 03:24 dari 09:47. File sumber mungkin rusak atau terpotong.",
                " Hasil tetap disimpan.",
            ]
        );
        assert!(screen(&app)[8].ends_with("━ 1 peringatan ━┓"));
        press_tab(&mut app);
        let backend = render(&app, SIZE);
        let buffer = backend.buffer();
        assert_eq!(buffer[(3, 17)].fg, Color::Yellow);
        assert_eq!(buffer[(56, 17)].fg, Color::Yellow);
    }

    #[test]
    fn a_shortened_result_still_says_which_tracks_it_lacks() {
        let (mut app, id) = compressing("a.mkv");
        update(&mut app, id, halfway());
        finish(&mut app, id, shortened("a_converted.mp4"));
        assert_eq!(
            large_queue(&app)[12],
            " Hasil tetap disimpan. Dibuang: 1 trek audio, 1 subtitle"
        );
    }

    /// Like [`compressed`], but 12% larger than its source.
    fn grown(output: &str) -> Compressed {
        Compressed {
            output: folder().join(output),
            source_size: 50_000_000,
            output_size: 56_000_000,
            shortened: None,
        }
    }

    #[test]
    fn a_result_larger_than_its_source_is_a_warning() {
        let (mut app, id) = compressing("a.mp4");
        finish(&mut app, id, Outcome::Compressed(grown("a_converted.mp4")));

        let queue = large_queue(&app);
        assert_eq!(
            queue[0],
            " ▸! a.mp4              MP4     50 MB →   56 MB   +12%  lebih besar"
        );
        assert_eq!(
            queue[10..],
            [
                " a.mp4 → a_converted.mp4",
                " ! Hasil lebih besar dari file asal (+12%).",
                " Hasil tetap disimpan.",
            ]
        );
        assert!(screen(&app)[8].ends_with("━ 1 peringatan ━┓"));
    }

    #[test]
    fn a_result_both_shortened_and_larger_mentions_both() {
        let (mut app, id) = compressing("a.mp4");
        update(&mut app, id, halfway());
        let result = Compressed {
            shortened: Some(Shortened {
                output: Duration::from_secs(204),
                source: Duration::from_secs(587),
            }),
            ..grown("a_converted.mp4")
        };
        finish(&mut app, id, Outcome::Compressed(result));
        let queue = large_queue(&app);
        assert!(queue[0].ends_with("+12%  lebih pendek"), "{}", queue[0]);
        assert_eq!(
            queue[11..],
            [
                " ! Hasil 03:24 dari 09:47. File sumber mungkin rusak atau terpotong.",
                " Hasil tetap disimpan. Lebih besar (+12%). Dibuang: 1 trek audio, 1 subtitle",
            ]
        );
    }

    #[test]
    fn a_job_that_only_moves_the_index_is_finishing() {
        let (mut app, id) = compressing("a.mp4");
        let mut status = halfway();
        status.progress.is_finishing = true;
        update(&mut app, id, status);
        assert_eq!(
            large_queue(&app)[0],
            " ▸● a.mp4              MP4   menyelesaikan file"
        );
    }

    #[test]
    fn a_failure_with_one_reason_wraps_it_over_two_rows() {
        let (mut app, id) = compressing("a.mp4");
        let reason = "file ini tidak punya trek video, jadi tidak ada yang bisa \
                      dikompres menjadi berkas video baru";
        update(&mut app, id, halfway());
        finish(&mut app, id, failed(&[reason]));

        let queue = large_queue(&app);
        assert_eq!(
            queue[0],
            " ▸✗ a.mp4              MP4   gagal: file ini tidak punya trek video, jadi ti…"
        );
        assert_eq!(
            queue[10..],
            [
                " a.mp4",
                " file ini tidak punya trek video, jadi tidak ada yang bisa dikompres menjadi",
                " berkas video baru",
            ]
        );
        press_tab(&mut app);
        assert_eq!(render(&app, SIZE).buffer()[(30, 17)].fg, Color::Red);
    }

    #[test]
    fn a_failure_with_several_lines_ends_with_the_last_two() {
        let (mut app, id) = compressing("a.mp4");
        let reasons = ["FFmpeg gagal:", "satu", "dua", "", "tiga", ""];
        finish(&mut app, id, failed(&reasons));

        let queue = large_queue(&app);
        assert_eq!(queue[0], " ▸✗ a.mp4              MP4   gagal: FFmpeg gagal");
        assert_eq!(queue[10..], [" a.mp4", " dua", " tiga"]);
    }

    #[test]
    fn a_failure_without_a_reason_still_says_it_failed() {
        let (mut app, id) = compressing("a.mp4");
        finish(&mut app, id, failed(&[]));
        assert_eq!(large_queue(&app)[0], " ▸✗ a.mp4              MP4   gagal");
        assert_eq!(large_queue(&app)[11..], ["", ""]);
    }

    #[test]
    fn a_cancelled_job_says_the_temporary_file_is_gone() {
        let (mut app, id) = compressing("a.mp4");
        update(&mut app, id, halfway());
        finish(&mut app, id, Outcome::Cancelled);

        let queue = large_queue(&app);
        assert_eq!(queue[0], " ▸– a.mp4              MP4   dibatalkan");
        assert_eq!(
            queue[10..],
            [" a.mp4", " Dibatalkan. File sementara sudah dihapus.", ""]
        );
    }

    #[test]
    fn a_job_cancelled_while_it_waited_had_no_temporary_file() {
        let (mut app, ids) = compressing_all(&["a.mp4", "b.mp4"]);
        finish(&mut app, ids[1], Outcome::Cancelled);
        press(&mut app, KeyCode::Down);
        assert_eq!(
            large_queue(&app)[10..],
            [" b.mp4", " Dibatalkan sebelum diproses.", ""]
        );
    }

    #[test]
    fn the_queue_border_counts_finished_jobs_and_then_each_result() {
        let border = |app: &App| screen(app)[8].clone();
        let filled = |end: &str| {
            let start = "┏ Antrean ";
            let gap = 80 - start.chars().count() - end.chars().count();
            format!("{start}{}{end}", "━".repeat(gap))
        };
        let mut app = showing(&["a.mp4"]);
        press(&mut app, KeyCode::BackTab);
        assert_eq!(border(&app), filled("┓"));
        press_tab(&mut app);
        press(&mut app, KeyCode::Down);

        let first = start_job(&mut app);
        assert_eq!(border(&app), filled(" 0 dari 1 selesai ━┓"));
        finish(&mut app, first, compressed("a_converted.mp4"));
        assert_eq!(border(&app), filled(" 1 berhasil ━┓"));

        press_tab(&mut app);
        let second = start_job(&mut app);
        assert_eq!(border(&app), filled(" 1 dari 2 selesai ━┓"));
        finish(&mut app, second, failed(&["rusak"]));
        press_tab(&mut app);
        let third = start_job(&mut app);
        finish(&mut app, third, Outcome::Cancelled);
        assert_eq!(
            border(&app),
            filled(" 1 berhasil  1 gagal  1 dibatalkan ━┓")
        );

        let backend = render(&app, SIZE);
        let buffer = backend.buffer();
        let column = |label: &str| {
            let border = border(&app);
            let start = border.find(label).expect("shown");
            border[..start].chars().count() as u16
        };
        assert_eq!(buffer[(column("1 berhasil"), 8)].fg, Color::Green);
        assert_eq!(buffer[(column("1 gagal"), 8)].fg, Color::Red);
    }

    /// An app with one failed job for each of `count` files.
    fn with_jobs(count: usize) -> App {
        let names: Vec<_> = (1..=count).map(|n| format!("f{n:02}.mp4")).collect();
        let names: Vec<_> = names.iter().map(String::as_str).collect();
        let mut app = showing(&names);
        for index in 0..count {
            // The first file is highlighted from the start.
            if index > 0 {
                press(&mut app, KeyCode::Down);
            }
            let id = start_job(&mut app);
            finish(&mut app, id, Outcome::Cancelled);
            press_tab(&mut app);
        }
        app
    }

    #[test]
    fn a_small_queue_shows_the_highlighted_job() {
        let mut app = with_jobs(3);
        press(&mut app, KeyCode::BackTab);
        press(&mut app, KeyCode::Up);
        press_tab(&mut app);

        assert_eq!(
            small_queue(&app),
            [
                " ▸– f02.mp4            MP4   dibatalkan".to_owned(),
                format!(" {}", "─".repeat(76)),
                " f02.mp4".to_owned(),
                " Dibatalkan sebelum diproses.".to_owned(),
                String::new(),
            ]
        );
    }

    #[test]
    fn a_long_queue_scrolls_to_keep_the_highlight_visible() {
        let mut app = with_jobs(12);
        press(&mut app, KeyCode::BackTab);
        let names = |app: &App| {
            let queue = large_queue(app);
            let name = |row: &String| row.chars().skip(1).take(10).collect::<String>();
            (name(&queue[0]), name(&queue[8]))
        };
        let expected = |first: &str, last: &str| (first.to_owned(), last.to_owned());

        assert_eq!(names(&app), expected(" – f04.mp4", "▸– f12.mp4"));
        for _ in 0..20 {
            press(&mut app, KeyCode::Up);
        }
        assert_eq!(names(&app), expected("▸– f01.mp4", " – f09.mp4"));
    }

    #[test]
    fn the_cancel_key_is_listed_while_a_job_is_active() {
        let (mut app, id) = compressing("a.mp4");
        assert_eq!(
            screen(&app)[23].trim_end(),
            " ↑ ↓ job  c batal  C batal semua  L log  Tab panel  ? bantuan  q keluar"
        );
        finish(&mut app, id, Outcome::Cancelled);
        assert_eq!(
            screen(&app)[23].trim_end(),
            " ↑ ↓ job  L log  Tab panel  ? bantuan  q keluar"
        );
    }

    /// The expected lines of the dialog, given what is inside its borders.
    fn dialog(title: &str, content: [&str; 9]) -> Vec<String> {
        let gap = 55 - title.chars().count();
        let mut lines = vec![format!("┏ {title} {}┓", "━".repeat(gap - 1))];
        lines.extend(content.map(|row| format!("┃{row:<56}┃")));
        lines.push(format!("┗{}┛", "━".repeat(56)));
        lines
    }

    #[test]
    fn quitting_with_a_running_job_asks_first() {
        let (mut app, id) = compressing("a.mp4");
        update(&mut app, id, halfway());
        press(&mut app, KeyCode::Char('q'));

        let backend = render(&app, SIZE);
        assert_eq!(
            rows(&backend, 11..69, 7..18),
            dialog(
                "Keluar sekarang?",
                [
                    "",
                    "  1 video sedang diproses.",
                    "  Proses dibatalkan dan file sementaranya dihapus.",
                    "",
                    "",
                    "",
                    "",
                    "  n  Lanjutkan proses      y  Batalkan, lalu keluar",
                    "",
                ]
            )
        );
        let buffer = backend.buffer();
        assert_eq!(buffer[(11, 7)].fg, Color::Cyan);
        assert_eq!(buffer[(14, 15)].fg, Color::Cyan);
        assert_eq!(buffer[(39, 15)].fg, Color::Red);
        assert_eq!(buffer[(42, 15)].fg, Color::Red);
        for (x, y) in [(13, 7), (14, 9), (17, 15), (39, 15)] {
            assert!(!buffer[(x, y)].modifier.contains(Modifier::DIM), "{x},{y}");
        }
        // Everything behind the dialog is dimmed.
        for (x, y) in [(1, 0), (0, 1), (2, 9), (10, 7), (69, 17), (1, 23)] {
            assert!(buffer[(x, y)].modifier.contains(Modifier::DIM), "{x},{y}");
        }
        // The footer still shows the keys of the panel behind.
        assert!(lines(&backend)[23].starts_with(" ↑ ↓ job  c batal"));

        press(&mut app, KeyCode::Char('n'));
        assert!(!screen(&app).join("\n").contains("Keluar sekarang?"));
    }

    #[test]
    fn the_dialogs_count_running_and_waiting_jobs() {
        let text = |names: &[&str], key| {
            let (mut app, _) = compressing_all(names);
            press(&mut app, KeyCode::Char(key));
            rows(&render(&app, SIZE), 11..69, 7..18)
        };
        assert_eq!(
            text(&["a.mp4", "b.mp4"], 'q')[2..4],
            [
                format!(
                    "┃{:<56}┃",
                    "  1 video sedang diproses dan 1 masih menunggu."
                ),
                format!(
                    "┃{:<56}┃",
                    "  Keduanya dibatalkan dan file sementaranya dihapus."
                ),
            ]
        );
        assert_eq!(
            text(&["a.mp4", "b.mp4", "c.mp4"], 'C'),
            dialog(
                "Batalkan semua?",
                [
                    "",
                    "  1 video sedang diproses dan 2 masih menunggu.",
                    "  Semuanya dibatalkan dan file sementaranya dihapus.",
                    "",
                    "",
                    "",
                    "",
                    "  n  Lanjutkan proses      y  Batalkan semua",
                    "",
                ]
            )
        );
    }

    #[test]
    fn the_dialog_says_that_finished_results_are_kept() {
        let (mut app, id) = compressing("a.mp4");
        finish(&mut app, id, compressed("a_converted.mp4"));
        press_tab(&mut app);
        start_job(&mut app);
        press(&mut app, KeyCode::Char('q'));

        let backend = render(&app, SIZE);
        assert_eq!(
            rows(&backend, 11..69, 12..13),
            ["┃  1 hasil yang sudah selesai tetap disimpan.            ┃"]
        );
        assert!(backend.buffer()[(14, 12)].modifier.contains(Modifier::DIM));
    }

    #[test]
    fn a_wide_character_beside_the_dialog_does_not_hide_its_border() {
        let names: Vec<_> = (0..12)
            .map(|n| format!("{}{}.mp4", "a".repeat(n % 2), "日".repeat(12)))
            .collect();
        let names: Vec<_> = names.iter().map(String::as_str).collect();
        let mut app = showing(&names);
        press(&mut app, KeyCode::Down);
        start_job(&mut app);
        press(&mut app, KeyCode::BackTab);
        press(&mut app, KeyCode::BackTab);
        press(&mut app, KeyCode::Char('q'));

        let backend = render(&app, SIZE);
        let buffer = backend.buffer();
        for y in 7..18 {
            assert!(text::width(buffer[(10, y)].symbol()) <= 1, "row {y}");
        }
    }

    #[test]
    fn a_small_terminal_asks_in_fewer_words() {
        let (mut app, _) = compressing("a.mp4");
        press(&mut app, KeyCode::Char('q'));
        for size in [Size::new(60, 12), Size::new(60, 4)] {
            app.set_viewport(size);
            let screen = lines(&render(&app, size));
            let shown: Vec<_> = screen
                .iter()
                .map(|line| line.trim())
                .filter(|line| !line.is_empty())
                .collect();
            assert_eq!(
                shown,
                [
                    "Keluar sekarang?",
                    "1 video sedang diproses.",
                    "n lanjutkan  y batalkan, lalu keluar",
                ]
            );
        }
        for height in 1..4 {
            let size = Size::new(60, height);
            app.set_viewport(size);
            let screen = lines(&render(&app, size)).join("\n");
            assert!(screen.contains("y batalkan, lalu keluar"), "{screen}");
        }
    }

    #[test]
    fn a_small_terminal_also_asks_about_cancelling_everything() {
        let (mut app, _) = compressing_all(&["a.mp4", "b.mp4"]);
        press(&mut app, KeyCode::Char('C'));
        let size = Size::new(60, 12);
        app.set_viewport(size);
        let screen = lines(&render(&app, size)).join("\n");
        for expected in [
            "Batalkan semua?",
            "1 video sedang diproses dan 1 masih menunggu.",
            "n lanjutkan  y batalkan semua",
        ] {
            assert!(screen.contains(expected), "{screen}");
        }
    }

    #[test]
    fn awkward_names_stay_inside_the_queue() {
        let long = "sebuah_nama_file_yang_sangat_panjang_sekali_dan_tidak_habis_habisnya.mp4";
        let cjk = "日本語の動画日本語の動画日本語の動画日本語の動画日本語の動画日本語の動画.mp4";
        let control = "a\x1b[31mb\nc\u{202e}d.mp4";
        for name in [long, cjk, control] {
            let (mut app, id) = compressing(name);
            let mut status = halfway();
            status.output = Some(folder().join(format!("x_{name}")));
            status.warning = Some("peringatan ".repeat(20));
            update(&mut app, id, status);

            let check = |app: &App| {
                let backend = render(app, SIZE);
                let buffer = backend.buffer();
                for y in 9..22 {
                    assert_eq!(buffer[(0, y)].symbol(), "┃", "row {y}");
                    assert_eq!(buffer[(79, y)].symbol(), "┃", "row {y}");
                    assert_eq!(buffer[(78, y)].symbol(), " ", "row {y}");
                }
                assert_eq!(buffer[(23, 9)].symbol(), " ");
                assert_eq!(buffer[(24, 9)].symbol(), "M");
            };
            check(&app);
            let names = &large_queue(&app)[10];
            assert!(names.contains(" → "), "{names}");
            assert!(!names.chars().any(char::is_control), "{names}");
            assert!(!names.contains('\u{202e}'), "{names}");

            finish(&mut app, id, failed(&[&"panjang".repeat(40)]));
            check(&app);
        }
    }

    #[test]
    fn tiny_terminals_with_jobs_and_the_dialog_do_not_panic() {
        let (mut app, id) = compressing("a.mp4");
        update(&mut app, id, halfway());
        press(&mut app, KeyCode::Char('q'));
        for size in [Size::new(1, 1), Size::new(3, 2), Size::new(0, 0)] {
            // Also before the app hears about the new size.
            render(&app, size);
            app.set_viewport(size);
            render(&app, size);
            app.set_viewport(SIZE);
        }
    }
}
