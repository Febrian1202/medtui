//! State of the File panel: the folder, its rows, the highlight, and the marks.
//! Nothing here performs I/O.

use std::{
    collections::{HashMap, HashSet},
    ffi::OsString,
    ops::Range,
    path::{Path, PathBuf},
};

use crate::{
    details::Inspected,
    inspector::Wanted,
    media::MediaKind,
    worker::{Entry, EntryKind, Listing},
};

/// Which files are shown. Folders always are.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Filter {
    #[default]
    All,
    Images,
    Videos,
}

impl Filter {
    fn next(self) -> Self {
        match self {
            Self::All => Self::Images,
            Self::Images => Self::Videos,
            Self::Videos => Self::All,
        }
    }

    fn shows(self, kind: EntryKind) -> bool {
        match kind {
            EntryKind::Folder => true,
            EntryKind::Media(media) => match self {
                Self::All => true,
                Self::Images => media == MediaKind::Image,
                Self::Videos => media == MediaKind::Video,
            },
        }
    }
}

/// One line of the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Row<'a> {
    /// `../`, first in every folder that has a parent.
    Parent,
    Entry(&'a Entry),
}

/// The browser shows one folder. Marked files are remembered across folders.
#[derive(Debug)]
pub(crate) struct Browser {
    folder: PathBuf,
    label: String,
    entries: Vec<Entry>,
    /// What was read from the files of this folder so far, by name.
    inspected: HashMap<OsString, Inspected>,
    /// Indices of the entries that pass the filter.
    visible: Vec<usize>,
    filter: Filter,
    highlighted: usize,
    /// Absolute paths.
    marked: HashSet<PathBuf>,
    /// Highlighted when the first listing arrives.
    first_marked: Option<PathBuf>,
    error: Option<String>,
    /// The folder the worker was asked for and hasn't answered yet.
    pending: Option<PathBuf>,
    /// How many listings have arrived.
    listings: u64,
}

impl Browser {
    /// Shows nothing until the listing of `folder` arrives.
    pub(crate) fn new(folder: PathBuf, marked: Vec<PathBuf>) -> Self {
        Self {
            first_marked: marked.first().cloned(),
            marked: marked.into_iter().collect(),
            folder,
            label: String::new(),
            entries: Vec::new(),
            inspected: HashMap::new(),
            visible: Vec::new(),
            filter: Filter::default(),
            highlighted: 0,
            error: None,
            pending: None,
            listings: 0,
        }
    }

    pub(crate) fn folder(&self) -> &Path {
        &self.folder
    }

    pub(crate) fn label(&self) -> &str {
        &self.label
    }

    pub(crate) fn filter(&self) -> Filter {
        self.filter
    }

    /// Why the folder couldn't be read.
    pub(crate) fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub(crate) fn has_listing(&self) -> bool {
        self.listings > 0
    }

    /// Whether there is nothing to show besides `../`.
    pub(crate) fn is_empty(&self) -> bool {
        self.visible.is_empty()
    }

    pub(crate) fn highlighted(&self) -> usize {
        self.highlighted
    }

    pub(crate) fn marked_count(&self) -> usize {
        self.marked.len()
    }

    /// The marked files of every folder, in no particular order.
    pub(crate) fn marked(&self) -> impl Iterator<Item = &Path> {
        self.marked.iter().map(PathBuf::as_path)
    }

    pub(crate) fn unmark(&mut self, file: &Path) {
        self.marked.remove(file);
    }

    /// Whether this file of the current folder is marked.
    pub(crate) fn is_marked(&self, entry: &Entry) -> bool {
        self.marked.contains(&self.folder.join(&entry.name))
    }

    /// Keeps the details of a file. Those of a folder left behind come too late.
    pub(crate) fn file_inspected(&mut self, file: &Path, inspected: Inspected) {
        if file.parent() == Some(&self.folder)
            && let Some(name) = file.file_name()
        {
            self.inspected.insert(name.to_owned(), inspected);
        }
    }

    /// The details of a file of the current folder, once they were read.
    pub(crate) fn inspected(&self, entry: &Entry) -> Option<&Inspected> {
        self.inspected.get(&entry.name)
    }

    /// The files in `rows` whose details weren't read yet, the highlighted one
    /// first.
    pub(crate) fn wanted(&self, rows: Range<usize>) -> Wanted {
        let highlighted = rows.contains(&self.highlighted).then_some(self.highlighted);
        let others = rows.filter(|&row| row != self.highlighted);
        let files = highlighted
            .into_iter()
            .chain(others)
            .filter_map(|row| match self.row(row)? {
                Row::Entry(entry) if entry.kind != EntryKind::Folder => Some(entry),
                Row::Entry(_) | Row::Parent => None,
            })
            .filter(|entry| self.inspected(entry).is_none())
            .map(|entry| self.folder.join(&entry.name))
            .collect();
        Wanted {
            listing: self.listings,
            files,
        }
    }

    pub(crate) fn row_count(&self) -> usize {
        self.parent_rows() + self.visible.len()
    }

    pub(crate) fn row(&self, index: usize) -> Option<Row<'_>> {
        match index.checked_sub(self.parent_rows()) {
            None => Some(Row::Parent),
            Some(index) => {
                let &entry = self.visible.get(index)?;
                Some(Row::Entry(&self.entries[entry]))
            }
        }
    }

    pub(crate) fn is_file_highlighted(&self) -> bool {
        self.highlighted_file().is_some()
    }

    pub(crate) fn move_up(&mut self) {
        self.highlighted = self.highlighted.saturating_sub(1);
    }

    pub(crate) fn move_down(&mut self) {
        let last = self.row_count().saturating_sub(1);
        self.highlighted = (self.highlighted + 1).min(last);
    }

    /// Returns the folder to ask the worker for, unless a request is pending.
    pub(crate) fn open(&mut self, folder: PathBuf) -> Option<PathBuf> {
        if self.pending.is_some() {
            return None;
        }
        self.pending = Some(folder.clone());
        Some(folder)
    }

    /// Like [`Self::open`], for the folder above this one.
    pub(crate) fn open_parent(&mut self) -> Option<PathBuf> {
        let parent = self.folder.parent()?.to_owned();
        self.open(parent)
    }

    /// Like [`Self::open`], for the highlighted folder or `../`.
    pub(crate) fn open_highlighted(&mut self) -> Option<PathBuf> {
        match self.row(self.highlighted)? {
            Row::Parent => self.open_parent(),
            Row::Entry(entry) => match entry.kind {
                EntryKind::Folder => {
                    let folder = self.folder.join(&entry.name);
                    self.open(folder)
                }
                EntryKind::Media(_) => None,
            },
        }
    }

    /// Marks or unmarks the highlighted file. Returns whether there was one.
    pub(crate) fn toggle_mark(&mut self) -> bool {
        let Some(file) = self.highlighted_file() else {
            return false;
        };
        if !self.marked.remove(&file) {
            self.marked.insert(file);
        }
        true
    }

    pub(crate) fn cycle_filter(&mut self) {
        let entry = self
            .highlighted
            .checked_sub(self.parent_rows())
            .and_then(|index| self.visible.get(index))
            .copied();
        self.filter = self.filter.next();
        self.apply_filter();
        let same_row = entry.and_then(|entry| {
            let index = self.visible.iter().position(|&visible| visible == entry)?;
            Some(self.parent_rows() + index)
        });
        let nearest = self.highlighted.min(self.row_count().saturating_sub(1));
        self.highlighted = same_row.unwrap_or(nearest);
    }

    /// Shows the answer to the pending request. Other answers are ignored.
    pub(crate) fn folder_opened(&mut self, listing: Listing) {
        if self.pending.as_ref() != Some(&listing.folder) {
            return;
        }
        self.pending = None;
        // The first listing highlights a marked file. Going up highlights the
        // folder that was left.
        let wanted = if self.has_listing() {
            (self.folder.parent() == Some(&listing.folder)).then(|| self.folder.clone())
        } else {
            self.first_marked.take()
        };
        self.listings += 1;
        self.folder = listing.folder;
        self.label = listing.label;
        (self.entries, self.error) = match listing.entries {
            Ok(entries) => (entries, None),
            Err(error) => (Vec::new(), Some(error)),
        };
        // The files may have changed since.
        self.inspected.clear();
        self.apply_filter();

        let first = self.parent_rows().min(self.row_count().saturating_sub(1));
        self.highlighted = wanted.and_then(|path| self.row_of(&path)).unwrap_or(first);
    }

    /// One if `../` is shown.
    fn parent_rows(&self) -> usize {
        usize::from(self.folder.parent().is_some())
    }

    fn apply_filter(&mut self) {
        self.visible = (0..self.entries.len())
            .filter(|&index| self.filter.shows(self.entries[index].kind))
            .collect();
    }

    fn row_of(&self, path: &Path) -> Option<usize> {
        if path.parent() != Some(&self.folder) {
            return None;
        }
        let name = path.file_name()?;
        let index = self
            .visible
            .iter()
            .position(|&entry| self.entries[entry].name == name)?;
        Some(self.parent_rows() + index)
    }

    pub(crate) fn highlighted_file(&self) -> Option<PathBuf> {
        match self.row(self.highlighted)? {
            Row::Parent => None,
            Row::Entry(entry) => match entry.kind {
                EntryKind::Folder => None,
                EntryKind::Media(_) => Some(self.folder.join(&entry.name)),
            },
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// An absolute folder that has a parent.
    pub(crate) fn folder() -> PathBuf {
        root().join("media")
    }

    fn root() -> PathBuf {
        PathBuf::from(if cfg!(windows) { "C:\\" } else { "/" })
    }

    /// The answer for `folder`. Names ending in `/` are folders.
    pub(crate) fn listing(folder: PathBuf, names: &[&str]) -> Listing {
        let entries = names.iter().map(|name| match name.strip_suffix('/') {
            Some(name) => Entry {
                name: name.into(),
                kind: EntryKind::Folder,
                size: None,
            },
            None => Entry {
                name: (*name).into(),
                kind: EntryKind::Media(
                    MediaKind::from_path(Path::new(name)).expect("test files are media"),
                ),
                size: Some(1_400_000),
            },
        });
        Listing {
            label: "~/media".into(),
            entries: Ok(entries.collect()),
            folder,
        }
    }

    const NAMES: &[&str] = &["ekspor/", "a.mp4", "b.png", "c.mkv"];

    fn start(marked: &[&str]) -> Browser {
        let marked = marked.iter().map(|name| folder().join(name)).collect();
        let mut browser = Browser::new(folder(), marked);
        assert_eq!(browser.open(folder()), Some(folder()));
        browser.folder_opened(listing(folder(), NAMES));
        browser
    }

    fn answer(browser: &mut Browser, request: Option<PathBuf>, names: &[&str]) {
        let requested = request.expect("a folder was requested");
        browser.folder_opened(listing(requested, names));
    }

    fn name(browser: &Browser, row: Row<'_>) -> String {
        let marked = |entry| if browser.is_marked(entry) { "*" } else { "" };
        match row {
            Row::Parent => "../".into(),
            Row::Entry(entry) => {
                let name = entry.name.to_string_lossy();
                match entry.kind {
                    EntryKind::Folder => format!("{name}/"),
                    EntryKind::Media(_) => format!("{name}{}", marked(entry)),
                }
            }
        }
    }

    /// Every row, with `*` after marked files.
    fn rows(browser: &Browser) -> Vec<String> {
        (0..browser.row_count())
            .map(|index| name(browser, browser.row(index).expect("row exists")))
            .collect()
    }

    fn current(browser: &Browser) -> String {
        let row = browser.row(browser.highlighted()).expect("a row");
        name(browser, row)
    }

    fn move_to(browser: &mut Browser, target: &str) {
        for _ in 0..browser.row_count() {
            browser.move_up();
        }
        while current(browser).trim_end_matches('*') != target {
            let before = browser.highlighted();
            browser.move_down();
            assert_ne!(browser.highlighted(), before, "no row {target}");
        }
    }

    #[test]
    fn only_unread_files_in_the_given_rows_are_wanted() {
        let mut browser = start(&[]);
        let wanted = |browser: &Browser, rows| -> Vec<_> {
            let files = browser.wanted(rows).files.into_iter();
            files
                .map(|file| {
                    let name = file.strip_prefix(folder()).expect("in the folder");
                    name.to_string_lossy().into_owned()
                })
                .collect()
        };
        assert_eq!(wanted(&browser, 0..5), ["a.mp4", "b.png", "c.mkv"]);
        assert_eq!(wanted(&browser, 0..3), ["a.mp4"]);
        move_to(&mut browser, "c.mkv");
        assert_eq!(wanted(&browser, 0..5), ["c.mkv", "a.mp4", "b.png"]);
        assert_eq!(wanted(&browser, 0..3), ["a.mp4"]);

        // A file that can't be read is not tried again either.
        browser.file_inspected(&folder().join("a.mp4"), Err("rusak"));
        assert_eq!(wanted(&browser, 0..5), ["c.mkv", "b.png"]);
        browser.cycle_filter();
        assert_eq!(wanted(&browser, 0..3), ["b.png"]);
    }

    #[test]
    fn details_never_outlive_their_folder() {
        let mut browser = start(&[]);
        let entry = |browser: &Browser| match browser.row(2) {
            Some(Row::Entry(entry)) => entry.clone(),
            row => panic!("unexpected {row:?}"),
        };
        browser.file_inspected(&folder().join("a.mp4"), Err("lama"));
        assert_eq!(browser.inspected(&entry(&browser)), Some(&Err("lama")));

        move_to(&mut browser, "ekspor/");
        let request = browser.open_highlighted();
        answer(&mut browser, request, &["x/", "a.mp4"]);
        assert_eq!(browser.inspected(&entry(&browser)), None);
        // An answer that was still on its way when the folder changed.
        browser.file_inspected(&folder().join("a.mp4"), Err("terlambat"));
        assert_eq!(browser.inspected(&entry(&browser)), None);
        browser.file_inspected(&folder().join("ekspor").join("a.mp4"), Err("baru"));
        assert_eq!(browser.inspected(&entry(&browser)), Some(&Err("baru")));
    }

    #[test]
    fn nothing_is_shown_until_the_listing_arrives() {
        let mut browser = Browser::new(folder(), Vec::new());
        assert!(!browser.has_listing() && browser.is_empty());
        assert_eq!(rows(&browser), ["../"]);
        browser.open(folder());
        browser.folder_opened(listing(folder(), NAMES));
        assert!(browser.has_listing() && !browser.is_empty());
    }

    #[test]
    fn the_parent_comes_first_and_the_row_after_it_is_highlighted() {
        let browser = start(&[]);
        assert_eq!(
            rows(&browser),
            ["../", "ekspor/", "a.mp4", "b.png", "c.mkv"]
        );
        assert_eq!(current(&browser), "ekspor/");
        assert_eq!(browser.row(5), None);
    }

    #[test]
    fn a_folder_without_a_parent_has_no_parent_row() {
        let mut browser = Browser::new(root(), Vec::new());
        browser.open(root());
        browser.folder_opened(listing(root(), &["a.mp4"]));
        assert_eq!(rows(&browser), ["a.mp4"]);
        assert_eq!(current(&browser), "a.mp4");
        assert_eq!(browser.open_parent(), None);
        assert_eq!(browser.open_highlighted(), None);
    }

    #[test]
    fn moving_stops_at_both_ends() {
        let mut browser = start(&[]);
        browser.move_up();
        browser.move_up();
        assert_eq!(current(&browser), "../");
        for _ in 0..20 {
            browser.move_down();
        }
        assert_eq!(current(&browser), "c.mkv");
    }

    #[test]
    fn folders_and_the_parent_row_can_be_opened_but_files_cannot() {
        let mut browser = start(&[]);
        assert!(!browser.is_file_highlighted());
        assert_eq!(browser.open_highlighted(), Some(folder().join("ekspor")));
        let mut browser = start(&[]);
        move_to(&mut browser, "a.mp4");
        assert!(browser.is_file_highlighted());
        assert_eq!(browser.open_highlighted(), None);
        move_to(&mut browser, "../");
        assert_eq!(browser.open_highlighted(), Some(root()));
    }

    #[test]
    fn returning_to_the_parent_highlights_the_folder_left() {
        let names: &[&str] = &["satu/", "dua/", "a.mp4"];
        let mut browser = Browser::new(folder(), Vec::new());
        browser.open(folder());
        browser.folder_opened(listing(folder(), names));
        move_to(&mut browser, "dua/");

        let request = browser.open_highlighted();
        answer(&mut browser, request, &["b.png", "c.png"]);
        assert_eq!(browser.folder(), folder().join("dua"));
        assert_eq!(current(&browser), "b.png");

        let request = browser.open_parent();
        answer(&mut browser, request, names);
        assert_eq!(current(&browser), "dua/");
    }

    #[test]
    fn a_folder_with_nothing_keeps_the_highlight_on_the_parent_row() {
        let mut browser = start(&[]);
        let request = browser.open_highlighted();
        answer(&mut browser, request, &[]);
        assert_eq!(current(&browser), "../");
        assert!(browser.is_empty());
    }

    #[test]
    fn only_one_folder_request_is_pending_and_other_answers_are_ignored() {
        let mut browser = start(&[]);
        assert_eq!(browser.open_highlighted(), Some(folder().join("ekspor")));
        assert_eq!(browser.open_highlighted(), None);
        assert_eq!(browser.open_parent(), None);

        // The old listing still works meanwhile.
        browser.move_down();
        assert!(browser.toggle_mark());
        browser.folder_opened(listing(root(), &["x.mp4"]));
        assert_eq!(browser.folder(), folder());
        assert_eq!(current(&browser), "a.mp4*");

        browser.folder_opened(listing(folder().join("ekspor"), &["y.mp4"]));
        assert_eq!(rows(&browser), ["../", "y.mp4"]);
        // A second answer for the same folder was not asked for.
        browser.folder_opened(listing(folder().join("ekspor"), &["z.mp4"]));
        assert_eq!(rows(&browser), ["../", "y.mp4"]);
        assert_eq!(browser.open_parent(), Some(folder()));
    }

    #[test]
    fn only_files_can_be_marked_and_the_highlight_stays() {
        let mut browser = start(&[]);
        assert!(!browser.toggle_mark());
        move_to(&mut browser, "../");
        assert!(!browser.toggle_mark());
        assert_eq!(browser.marked_count(), 0);

        move_to(&mut browser, "b.png");
        assert!(browser.toggle_mark());
        assert_eq!(current(&browser), "b.png*");
        assert_eq!(browser.marked_count(), 1);
        assert!(browser.toggle_mark());
        assert_eq!(current(&browser), "b.png");
        assert_eq!(browser.marked_count(), 0);
    }

    #[test]
    fn marks_are_kept_across_folders() {
        let mut browser = start(&[]);
        move_to(&mut browser, "a.mp4");
        browser.toggle_mark();
        move_to(&mut browser, "ekspor/");

        let request = browser.open_highlighted();
        answer(&mut browser, request, &["a.mp4"]);
        // Same name, other folder.
        assert_eq!(rows(&browser), ["../", "a.mp4"]);
        browser.toggle_mark();
        assert_eq!(browser.marked_count(), 2);

        let request = browser.open_parent();
        answer(&mut browser, request, NAMES);
        assert_eq!(rows(&browser)[2], "a.mp4*");
        assert_eq!(browser.marked_count(), 2);
    }

    #[test]
    fn files_given_at_the_start_are_marked_and_the_first_is_highlighted() {
        let browser = start(&["b.png", "a.mp4"]);
        assert_eq!(
            rows(&browser),
            ["../", "ekspor/", "a.mp4*", "b.png*", "c.mkv"]
        );
        assert_eq!(current(&browser), "b.png*");
        assert_eq!(browser.marked_count(), 2);
    }

    #[test]
    fn the_filter_hides_files_but_neither_folders_nor_marks() {
        let mut browser = start(&["a.mp4", "b.png"]);
        browser.cycle_filter();
        assert_eq!(browser.filter(), Filter::Images);
        assert_eq!(rows(&browser), ["../", "ekspor/", "b.png*"]);
        assert_eq!(browser.marked_count(), 2);
        browser.cycle_filter();
        assert_eq!(browser.filter(), Filter::Videos);
        assert_eq!(rows(&browser), ["../", "ekspor/", "a.mp4*", "c.mkv"]);
        browser.cycle_filter();
        assert_eq!(browser.filter(), Filter::All);
        assert_eq!(
            rows(&browser),
            ["../", "ekspor/", "a.mp4*", "b.png*", "c.mkv"]
        );
    }

    #[test]
    fn the_highlight_follows_its_entry_or_moves_to_the_nearest_row() {
        let mut browser = start(&[]);
        move_to(&mut browser, "b.png");
        browser.cycle_filter();
        assert_eq!(current(&browser), "b.png");
        // Gone: the same row is kept.
        browser.cycle_filter();
        assert_eq!(current(&browser), "a.mp4");

        move_to(&mut browser, "c.mkv");
        browser.cycle_filter();
        browser.cycle_filter();
        // Gone, and the list got shorter.
        assert_eq!(current(&browser), "b.png");

        move_to(&mut browser, "../");
        browser.cycle_filter();
        assert_eq!(current(&browser), "../");
    }

    #[test]
    fn a_filter_set_earlier_applies_to_the_next_folder() {
        let mut browser = start(&[]);
        browser.cycle_filter();
        let request = browser.open_highlighted();
        answer(&mut browser, request, &["x.mp4", "y.png"]);
        assert_eq!(rows(&browser), ["../", "y.png"]);
    }

    #[test]
    fn an_unreadable_folder_becomes_the_current_folder_and_shows_why() {
        let mut browser = start(&["a.mp4"]);
        move_to(&mut browser, "ekspor/");
        let folder_left = browser.open_highlighted().expect("requested");
        browser.folder_opened(Listing {
            folder: folder_left.clone(),
            label: "~/media/ekspor".into(),
            entries: Err("Tidak bisa.".into()),
        });

        assert_eq!(browser.folder(), folder_left);
        assert_eq!(browser.label(), "~/media/ekspor");
        assert_eq!(rows(&browser), ["../"]);
        assert_eq!(current(&browser), "../");
        assert_eq!(browser.error(), Some("Tidak bisa."));
        assert_eq!(browser.marked_count(), 1);

        let request = browser.open_highlighted();
        answer(&mut browser, request, NAMES);
        assert_eq!(browser.error(), None);
        assert_eq!(current(&browser), "ekspor/");
    }
}
