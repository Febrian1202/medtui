//! Background thread that performs all I/O on behalf of the UI.

use std::{
    env,
    ffi::OsString,
    fs, io,
    path::{Path, PathBuf},
    thread::{self, JoinHandle},
};

use tokio::{runtime, sync::mpsc};

use crate::{media::MediaKind, text};

const CHANNEL_CAPACITY: usize = 64;

/// A request from the UI to the worker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Command {
    /// List a folder, given as an absolute path.
    OpenFolder(PathBuf),
}

/// A result from the worker to the UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Event {
    /// The answer to [`Command::OpenFolder`].
    FolderOpened(Listing),
}

/// What the worker found in a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Listing {
    pub(crate) folder: PathBuf,
    /// The folder, shortened and made safe for display.
    pub(crate) label: String,
    /// Folders, then media files. An error is a message for the user.
    pub(crate) entries: Result<Vec<Entry>, String>,
}

/// One thing in a folder that the browser shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Entry {
    pub(crate) name: OsString,
    pub(crate) kind: EntryKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EntryKind {
    Folder,
    Media(MediaKind),
}

/// The UI's end of the worker's channels.
#[derive(Debug)]
pub(crate) struct Worker {
    pub(crate) commands: mpsc::Sender<Command>,
    pub(crate) events: mpsc::Receiver<Event>,
    thread: JoinHandle<()>,
}

impl Worker {
    pub(crate) fn spawn() -> io::Result<Self> {
        let (commands, command_rx) = mpsc::channel(CHANNEL_CAPACITY);
        let (event_tx, events) = mpsc::channel(CHANNEL_CAPACITY);
        let runtime = runtime::Builder::new_current_thread().build()?;
        let thread = thread::Builder::new()
            .name("medtui-worker".into())
            .spawn(move || {
                #[cfg(target_os = "macos")]
                crate::process::kill_orphans();
                runtime.block_on(serve(command_rx, event_tx));
            })?;
        Ok(Self {
            commands,
            events,
            thread,
        })
    }

    /// Closes the command channel and waits for the thread to finish.
    pub(crate) fn stop(self) {
        let Self {
            commands,
            events,
            thread,
        } = self;
        drop(commands);
        drop(events);
        // A panic in the worker was already reported by the panic hook.
        let _ = thread.join();
    }
}

/// Runs until the UI closes its end of either channel.
async fn serve(mut commands: mpsc::Receiver<Command>, events: mpsc::Sender<Event>) {
    while let Some(command) = commands.recv().await {
        let event = match command {
            Command::OpenFolder(folder) => Event::FolderOpened(open_folder(folder)),
        };
        if events.send(event).await.is_err() {
            break;
        }
    }
}

fn open_folder(folder: PathBuf) -> Listing {
    let label = folder_label(&folder, env::home_dir().as_deref());
    Listing {
        label: text::sanitize(&label).into_owned(),
        entries: list_folder(&folder).map_err(|error| folder_error(&error)),
        folder,
    }
}

fn list_folder(folder: &Path) -> io::Result<Vec<Entry>> {
    let mut entries: Vec<_> = fs::read_dir(folder)?
        // One unreadable entry must not hide the rest.
        .filter_map(|entry| browsable(&entry.ok()?))
        .collect();
    entries.sort_by_cached_key(|entry| {
        (
            entry.kind != EntryKind::Folder,
            entry.name.to_string_lossy().to_lowercase(),
            entry.name.clone(),
        )
    });
    Ok(entries)
}

/// Returns `None` for hidden names and for anything that is neither a folder
/// nor a media file.
fn browsable(entry: &fs::DirEntry) -> Option<Entry> {
    let name = entry.file_name();
    if name.as_encoded_bytes().starts_with(b".") {
        return None;
    }
    let mut file_type = entry.file_type().ok()?;
    // Only links cost a second lookup, so large folders stay fast.
    if file_type.is_symlink() {
        file_type = fs::metadata(entry.path()).ok()?.file_type();
    }
    let kind = if file_type.is_dir() {
        EntryKind::Folder
    } else if file_type.is_file() {
        EntryKind::Media(MediaKind::from_path(Path::new(&name))?)
    } else {
        return None;
    };
    Some(Entry { name, kind })
}

fn folder_error(error: &io::Error) -> String {
    match error.kind() {
        io::ErrorKind::PermissionDenied => "Tidak punya izin untuk membaca folder ini.".into(),
        io::ErrorKind::NotFound => "Folder ini sudah tidak ada.".into(),
        _ => format!("Folder ini tidak bisa dibaca: {error}"),
    }
}

/// Shortens the home directory to `~`.
fn folder_label(path: &Path, home: Option<&Path>) -> String {
    let inside_home = home
        .filter(|home| !home.as_os_str().is_empty())
        .and_then(|home| path.strip_prefix(home).ok());
    match inside_home {
        Some(rest) if rest.as_os_str().is_empty() => "~".into(),
        Some(rest) => Path::new("~").join(rest).display().to_string(),
        None => path.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    const VIDEO: EntryKind = EntryKind::Media(MediaKind::Video);
    const IMAGE: EntryKind = EntryKind::Media(MediaKind::Image);

    fn folder_with(names: &[&str]) -> TempDir {
        let dir = tempfile::tempdir().expect("temp dir");
        for name in names {
            let path = dir.path().join(name);
            if name.ends_with('/') {
                fs::create_dir_all(path).expect("folder is created");
            } else {
                fs::write(path, "").expect("file is written");
            }
        }
        dir
    }

    fn listed(folder: &Path) -> Vec<(String, EntryKind)> {
        let entries = open_folder(folder.to_owned()).entries.expect("readable");
        entries
            .into_iter()
            .map(|entry| (entry.name.to_string_lossy().into_owned(), entry.kind))
            .collect()
    }

    fn names(expected: &[(&str, EntryKind)]) -> Vec<(String, EntryKind)> {
        expected
            .iter()
            .map(|&(name, kind)| (name.to_owned(), kind))
            .collect()
    }

    #[test]
    fn worker_answers_over_the_event_channel() {
        let dir = folder_with(&["a.mp4"]);
        let mut worker = Worker::spawn().expect("worker thread starts");
        worker
            .commands
            .blocking_send(Command::OpenFolder(dir.path().to_owned()))
            .expect("worker accepts commands");
        let Some(Event::FolderOpened(listing)) = worker.events.blocking_recv() else {
            panic!("worker stopped without answering");
        };
        assert_eq!(listing.folder, dir.path());
        let name = dir.path().file_name().expect("has a name");
        assert!(listing.label.ends_with(&*name.to_string_lossy()));
        assert_eq!(listing.entries.map(|entries| entries.len()), Ok(1));
        worker.stop();
    }

    #[test]
    fn folders_come_first_and_each_group_is_sorted_ignoring_case() {
        let dir = folder_with(&["b/", "C/", "d.mp4", "B.png", "a.mkv"]);
        assert_eq!(
            listed(dir.path()),
            names(&[
                ("b", EntryKind::Folder),
                ("C", EntryKind::Folder),
                ("a.mkv", VIDEO),
                ("B.png", IMAGE),
                ("d.mp4", VIDEO),
            ])
        );
    }

    #[test]
    fn hidden_and_unsupported_entries_are_left_out() {
        let dir = folder_with(&[
            ".git/",
            ".rahasia.mp4",
            "catatan.txt",
            "lagu.mp3",
            "tanpa_ekstensi",
        ]);
        assert_eq!(listed(dir.path()), []);
    }

    // Other systems can't hold both names.
    #[cfg(target_os = "linux")]
    #[test]
    fn names_that_differ_only_in_case_have_a_fixed_order() {
        let dir = folder_with(&["a.mp4", "A.mp4"]);
        assert_eq!(
            listed(dir.path()),
            names(&[("A.mp4", VIDEO), ("a.mp4", VIDEO)])
        );
    }

    #[cfg(unix)]
    #[test]
    fn links_are_followed_and_broken_ones_left_out() {
        use std::os::unix::fs::symlink;

        let target = folder_with(&["folder/", "video.mp4"]);
        let dir = folder_with(&[]);
        let link = |to: &str, name: &str| {
            symlink(target.path().join(to), dir.path().join(name)).expect("linked");
        };
        link("folder", "ke_folder");
        link("video.mp4", "ke_video.mp4");
        link("video.mp4", "ke_video.txt");
        link("hilang.mp4", "putus.mp4");

        assert_eq!(
            listed(dir.path()),
            names(&[("ke_folder", EntryKind::Folder), ("ke_video.mp4", VIDEO)])
        );
    }

    #[test]
    fn a_missing_folder_is_reported() {
        let dir = folder_with(&[]);
        let listing = open_folder(dir.path().join("hilang"));
        assert_eq!(listing.entries, Err("Folder ini sudah tidak ada.".into()));
        assert!(listing.label.ends_with("hilang"), "{}", listing.label);
    }

    #[test]
    fn errors_are_explained() {
        let denied = io::Error::from(io::ErrorKind::PermissionDenied);
        assert_eq!(
            folder_error(&denied),
            "Tidak punya izin untuk membaca folder ini."
        );
        let other = io::Error::other("rusak");
        assert_eq!(folder_error(&other), "Folder ini tidak bisa dibaca: rusak");
    }

    #[cfg(unix)]
    #[test]
    fn the_label_cannot_carry_control_characters() {
        let dir = folder_with(&["a\nb/"]);
        let listing = open_folder(dir.path().join("a\nb"));
        assert!(listing.label.ends_with("a\u{fffd}b"), "{}", listing.label);
    }

    #[test]
    fn home_is_shortened_to_a_tilde() {
        let home = Path::new("base").join("ana");
        let inside = home.join("Videos").join("raw");
        let expected = Path::new("~").join("Videos").join("raw");
        assert_eq!(
            folder_label(&inside, Some(&home)),
            expected.display().to_string()
        );
        assert_eq!(folder_label(&home, Some(&home)), "~");
    }

    #[test]
    fn folder_outside_home_is_shown_in_full() {
        let home = Path::new("base").join("ana");
        let sibling = Path::new("base").join("anabel");
        assert_eq!(
            folder_label(&sibling, Some(&home)),
            sibling.display().to_string()
        );
        assert_eq!(folder_label(&sibling, None), sibling.display().to_string());
    }
}
