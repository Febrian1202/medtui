//! Turns the paths on the command line into what the first screen shows.
//!
//! Runs before the terminal is taken over, so errors are ordinary text.

use std::{
    collections::HashSet,
    env, fs, io,
    path::{Path, PathBuf},
};

use anyhow::{Context, bail};

use crate::{media::MediaKind, text};

/// What the TUI opens with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Start {
    /// The folder to show, as an absolute path.
    pub(crate) folder: PathBuf,
    /// Files to mark, as absolute paths in the order they were given.
    pub(crate) marked: Vec<PathBuf>,
    /// Why paths were left out, ready for display.
    pub(crate) problems: Vec<String>,
}

/// A single folder is opened. Otherwise the supported files are marked, and
/// every other path becomes a problem.
///
/// # Errors
///
/// Fails if paths were given but none of them can be used.
pub(crate) fn resolve(paths: &[PathBuf]) -> anyhow::Result<Start> {
    if paths.is_empty() {
        let folder = env::current_dir().context("folder saat ini tidak bisa dibaca")?;
        return Ok(Start::in_folder(folder));
    }
    if let [path] = paths
        && path.is_dir()
    {
        let folder = absolute_folder(path).with_context(|| shown(path))?;
        return Ok(Start::in_folder(folder));
    }

    let mut marked = Vec::new();
    let mut seen = HashSet::new();
    let mut problems = Vec::new();
    for path in paths {
        match supported_file(path) {
            Ok(file) => {
                if seen.insert(file.clone()) {
                    marked.push(file);
                }
            }
            Err(reason) => problems.push(format!("{}: {}", shown(path), text::sanitize(&reason))),
        }
    }

    let Some(first) = marked.first() else {
        let list: String = problems
            .iter()
            .map(|problem| format!("\n  {problem}"))
            .collect();
        bail!("tidak ada file yang bisa dibuka{list}");
    };
    let folder = first
        .parent()
        .expect("a file is inside a folder")
        .to_owned();
    Ok(Start {
        folder,
        marked,
        problems,
    })
}

impl Start {
    fn in_folder(folder: PathBuf) -> Self {
        Self {
            folder,
            marked: Vec::new(),
            problems: Vec::new(),
        }
    }
}

/// A path as the user typed it, safe to print.
fn shown(path: &Path) -> String {
    text::sanitize(&path.to_string_lossy()).into_owned()
}

/// The absolute path of a file that can be marked, or why it can't.
fn supported_file(path: &Path) -> Result<PathBuf, String> {
    let metadata = fs::metadata(path).map_err(|error| reason(&error))?;
    if metadata.is_dir() {
        return Err("folder, buka terpisah".into());
    }
    if !metadata.is_file() || MediaKind::from_path(path).is_none() {
        return Err("format tidak didukung".into());
    }
    absolute_file(path).map_err(|error| reason(&error))
}

fn reason(error: &io::Error) -> String {
    match error.kind() {
        io::ErrorKind::NotFound => "tidak ditemukan".into(),
        io::ErrorKind::PermissionDenied => "tidak punya izin".into(),
        _ => error.to_string(),
    }
}

// Absolute paths have to match the folder of the browser joined with a name.
// Canonical paths on Windows start with `\\?\`, so they aren't used there.

#[cfg(not(windows))]
fn absolute_folder(path: &Path) -> io::Result<PathBuf> {
    fs::canonicalize(path)
}

/// Only the folder is resolved, so a linked file keeps its own name.
#[cfg(not(windows))]
fn absolute_file(path: &Path) -> io::Result<PathBuf> {
    let name = path.file_name().expect("a file has a name");
    let folder = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    Ok(absolute_folder(folder)?.join(name))
}

#[cfg(windows)]
fn absolute_folder(path: &Path) -> io::Result<PathBuf> {
    std::path::absolute(path)
}

#[cfg(windows)]
fn absolute_file(path: &Path) -> io::Result<PathBuf> {
    std::path::absolute(path)
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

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

    /// The form `resolve` gives a folder.
    fn absolute(folder: &Path) -> PathBuf {
        if cfg!(windows) {
            std::path::absolute(folder).expect("is absolute")
        } else {
            fs::canonicalize(folder).expect("exists")
        }
    }

    fn resolve_in(dir: &TempDir, names: &[&str]) -> anyhow::Result<Start> {
        let paths: Vec<_> = names.iter().map(|name| dir.path().join(name)).collect();
        resolve(&paths)
    }

    fn shown(dir: &TempDir, name: &str) -> String {
        dir.path().join(name).display().to_string()
    }

    #[test]
    fn no_paths_open_the_current_folder() {
        let start = resolve(&[]).expect("there is a current folder");
        // Cargo runs unit tests from the package root.
        assert_eq!(
            start.folder,
            absolute(Path::new(env!("CARGO_MANIFEST_DIR")))
        );
        assert!(start.marked.is_empty() && start.problems.is_empty());
    }

    #[test]
    fn one_folder_is_opened() {
        let dir = folder_with(&["ekspor/"]);
        let start = resolve_in(&dir, &["ekspor"]).expect("valid");
        assert_eq!(start.folder, absolute(&dir.path().join("ekspor")));
        assert!(start.marked.is_empty() && start.problems.is_empty());
    }

    #[test]
    fn files_are_marked_once_in_order_and_their_folder_is_opened() {
        let dir = folder_with(&["x/", "x/b.mp4", "a.PNG"]);
        let start = resolve_in(&dir, &["x/b.mp4", "a.PNG", "x/../x/b.mp4"]).expect("valid");

        let folder = absolute(&dir.path().join("x"));
        assert_eq!(start.folder, folder);
        assert_eq!(
            start.marked,
            [folder.join("b.mp4"), absolute(dir.path()).join("a.PNG")]
        );
        assert!(start.problems.is_empty());
    }

    #[test]
    fn unusable_paths_are_reported_and_the_rest_is_loaded() {
        let dir = folder_with(&["ekspor/", "a.mp4", "catatan.txt"]);
        let start = resolve_in(&dir, &["hilang.mp4", "ekspor", "a.mp4", "catatan.txt"])
            .expect("one file is valid");

        assert_eq!(start.marked, [absolute(dir.path()).join("a.mp4")]);
        assert_eq!(
            start.problems,
            [
                format!("{}: tidak ditemukan", shown(&dir, "hilang.mp4")),
                format!("{}: folder, buka terpisah", shown(&dir, "ekspor")),
                format!("{}: format tidak didukung", shown(&dir, "catatan.txt")),
            ]
        );
    }

    #[test]
    fn nothing_usable_is_an_error_that_lists_every_path() {
        let dir = folder_with(&["catatan.txt"]);
        let error = resolve_in(&dir, &["hilang.mp4", "catatan.txt"]).expect_err("nothing valid");
        assert_eq!(
            format!("{error:#}"),
            format!(
                "tidak ada file yang bisa dibuka\n  {}: tidak ditemukan\n  {}: format tidak didukung",
                shown(&dir, "hilang.mp4"),
                shown(&dir, "catatan.txt"),
            )
        );
    }

    #[test]
    fn problems_cannot_carry_control_characters() {
        let dir = folder_with(&["a.mp4"]);
        let start = resolve_in(&dir, &["x\x1b[31m\n.mp4", "a.mp4"]).expect("one file is valid");
        let problem = &start.problems[0];
        assert!(!problem.chars().any(char::is_control), "{problem:?}");
        assert!(problem.contains("x\u{fffd}[31m\u{fffd}.mp4"), "{problem:?}");
    }

    #[test]
    fn a_bare_name_is_resolved_against_the_current_folder() {
        let path = absolute_file(Path::new("Cargo.toml")).expect("resolves");
        let package = absolute(Path::new(env!("CARGO_MANIFEST_DIR")));
        assert_eq!(path, package.join("Cargo.toml"));
    }

    #[cfg(unix)]
    #[test]
    fn a_linked_file_keeps_its_own_name() {
        let dir = folder_with(&["asli.mp4", "nyata/"]);
        let link = dir.path().join("nyata").join("tautan.mp4");
        std::os::unix::fs::symlink(dir.path().join("asli.mp4"), &link).expect("linked");

        let start = resolve(&[link]).expect("valid");

        let folder = absolute(&dir.path().join("nyata"));
        assert_eq!(start.marked, [folder.join("tautan.mp4")]);
        assert_eq!(start.folder, folder);
    }

    #[cfg(unix)]
    #[test]
    fn a_path_without_permission_says_so() {
        use std::os::unix::fs::PermissionsExt;

        let dir = folder_with(&["terkunci/", "terkunci/a.mp4", "b.mp4"]);
        let locked = dir.path().join("terkunci");
        let mode = |mode| fs::set_permissions(&locked, fs::Permissions::from_mode(mode));
        mode(0o000).expect("mode changes");
        let start = resolve_in(&dir, &["terkunci/a.mp4", "b.mp4"]);
        let readable = fs::metadata(locked.join("a.mp4")).is_ok();
        mode(0o755).expect("mode changes");
        // Root can read it anyway.
        if !readable {
            assert_eq!(
                start.expect("one file is valid").problems,
                [format!(
                    "{}: tidak punya izin",
                    shown(&dir, "terkunci/a.mp4")
                )]
            );
        }
    }
}
