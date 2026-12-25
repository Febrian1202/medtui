//! Names the output and keeps unfinished files apart from finished ones.

use std::{
    collections::HashSet,
    ffi::OsString,
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    process,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use crate::process::is_running;

/// Deletes part files in `folder` whose medtui is no longer running.
///
/// Failures are ignored: a leftover is a nuisance, not a reason to refuse a job.
pub(crate) fn remove_stale_parts(folder: &Path) {
    // An empty path means the working directory, but can't be listed.
    let folder = if folder.as_os_str().is_empty() {
        Path::new(".")
    } else {
        folder
    };
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let owner = part_owner(&entry.file_name().to_string_lossy());
        if owner.is_some_and(|owner| !is_running(owner)) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// The process ID of the medtui that writes the part file `name`, or `None` if
/// this isn't the name of a part file.
pub(crate) fn part_owner(name: &str) -> Option<u32> {
    let (_, owner) = name.strip_suffix(".part")?.rsplit_once(".medtui-")?;
    let is_number = owner.bytes().all(|byte| byte.is_ascii_digit());
    is_number.then(|| owner.parse().ok())?
}

/// The output names that jobs of this medtui are going to use, so that no two
/// jobs get the same one.
#[derive(Debug, Default, Clone)]
pub(crate) struct ReservedNames(Arc<Mutex<HashSet<String>>>);

impl ReservedNames {
    /// Reserves the first free output name for `source` in `folder`, until the
    /// returned value is dropped. Nothing is created in the folder.
    pub(crate) fn reserve(
        &self,
        source: &Path,
        folder: &Path,
        extension: &'static str,
    ) -> OutputName {
        let mut name = OutputName {
            reserved: self.clone(),
            folder: folder.into(),
            stem: source.file_stem().unwrap_or_default().into(),
            extension,
            number: 0,
        };
        name.reserve_free_number();
        name
    }

    fn lock(&self) -> MutexGuard<'_, HashSet<String>> {
        // A set of names can't be left half changed by a panic.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The reserved name of one job's output.
#[derive(Debug)]
pub(crate) struct OutputName {
    reserved: ReservedNames,
    folder: PathBuf,
    stem: OsString,
    extension: &'static str,
    number: u32,
}

impl OutputName {
    pub(crate) fn folder(&self) -> &Path {
        &self.folder
    }

    pub(crate) fn path(&self) -> PathBuf {
        let mut name = self.stem.clone();
        name.push("_converted");
        if self.number > 0 {
            name.push(format!("_{}", self.number));
        }
        name.push(".");
        name.push(self.extension);
        self.folder.join(name)
    }

    /// Gives up the name, which someone else took, for the next free one.
    fn advance(&mut self) {
        self.release();
        self.number += 1;
        self.reserve_free_number();
    }

    fn reserve_free_number(&mut self) {
        // Unlike `exists`, this also notices broken symlinks.
        while fs::symlink_metadata(self.path()).is_ok() || !self.reserved.lock().insert(self.key())
        {
            self.number += 1;
        }
    }

    fn release(&self) {
        self.reserved.lock().remove(&self.key());
    }

    /// The same for names that some file systems can't tell apart.
    fn key(&self) -> String {
        self.path().to_string_lossy().to_lowercase()
    }
}

impl Drop for OutputName {
    fn drop(&mut self) {
        self.release();
    }
}

/// The temporary file of one job. Deleted when dropped, unless committed.
#[derive(Debug)]
pub(crate) struct PartFile {
    path: PathBuf,
    name: OutputName,
}

impl PartFile {
    /// Nothing is created yet: FFmpeg writes the temporary file itself.
    pub(crate) fn new(name: OutputName) -> Self {
        let mut path = name.path().into_os_string();
        path.push(format!(".medtui-{}.part", process::id()));
        Self {
            path: path.into(),
            name,
        }
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    /// Gives the finished file its final name without replacing anything.
    pub(crate) fn commit(mut self) -> io::Result<PathBuf> {
        loop {
            let output = self.output();
            // Renaming replaces existing files, so claim the name first. This
            // fails if someone else took it while the job was running.
            match File::create_new(&output) {
                Ok(_) => {
                    return match once_closed(|| fs::rename(&self.path, &output)) {
                        Ok(()) => Ok(output),
                        Err(error) => {
                            // Only our own empty placeholder is removed.
                            let _ = fs::remove_file(&output);
                            Err(error)
                        }
                    };
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => self.name.advance(),
                Err(error) => return Err(error),
            }
        }
    }

    /// The final name, as far as is known before [`Self::commit`].
    pub(crate) fn output(&self) -> PathBuf {
        self.name.path()
    }
}

impl Drop for PartFile {
    fn drop(&mut self) {
        // Already gone after a commit, or if FFmpeg never created it.
        let _ = once_closed(|| fs::remove_file(&self.path));
    }
}

/// Runs `change`, which deletes or renames a file that a child process used.
///
/// Windows refuses that as long as anyone has the file open. A process that was
/// started by a launcher may be counted as ended a moment before its files are
/// closed, and virus scanners look into new files too. So this tries again for a
/// while, but not for long: Windows kills medtui about five seconds after its
/// window was closed.
#[cfg(windows)]
fn once_closed(change: impl Fn() -> io::Result<()>) -> io::Result<()> {
    use std::{
        thread,
        time::{Duration, Instant},
    };

    use windows::Win32::Foundation::ERROR_SHARING_VIOLATION;

    const LIMIT: Duration = Duration::from_secs(2);
    const PAUSE: Duration = Duration::from_millis(20);

    let is_open = |error: &io::Error| {
        error.raw_os_error().map(i32::cast_unsigned) == Some(ERROR_SHARING_VIOLATION.0)
    };
    let deadline = Instant::now() + LIMIT;
    loop {
        match change() {
            Err(error) if is_open(&error) && Instant::now() < deadline => thread::sleep(PAUSE),
            result => return result,
        }
    }
}

/// Runs `change`. Open files don't get in the way here.
#[cfg(unix)]
fn once_closed(change: impl Fn() -> io::Result<()>) -> io::Result<()> {
    change()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A part file for a job that has the names to itself.
    fn part(source: &Path, folder: &Path) -> PartFile {
        PartFile::new(ReservedNames::default().reserve(source, folder, "mp4"))
    }

    fn names(folder: &Path) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(folder)
            .expect("folder is readable")
            .map(|entry| {
                let entry = entry.expect("entry is readable");
                entry.file_name().to_string_lossy().into_owned()
            })
            .collect();
        names.sort();
        names
    }

    #[test]
    fn part_name_contains_the_output_name_and_our_pid() {
        let folder = tempfile::tempdir().expect("temp dir");
        let part = part(Path::new("in/liburan.4k.mkv"), folder.path());
        let expected = format!(
            "liburan.4k_converted.mp4.medtui-{}.part",
            std::process::id()
        );
        assert_eq!(part.path(), folder.path().join(expected));
    }

    #[test]
    fn only_part_files_without_a_running_owner_are_removed() {
        let folder = tempfile::tempdir().expect("temp dir");
        let running = process::id();
        let kept = [
            format!("a_converted.mp4.medtui-{running}.part"),
            "a_converted.mp4".into(),
            "b_converted.mp4.medtui-.part".into(),
            "b_converted.mp4.medtui-+1.part".into(),
            "b_converted.mp4.medtui-4294967295.part.mp4".into(),
            "unduhan.zip.part".into(),
        ];
        // No system hands out the highest number.
        let stale = "Ünï code_converted.mp4.medtui-4294967295.part";
        for name in kept.iter().map(String::as_str).chain([stale]) {
            fs::write(folder.path().join(name), "video").expect("written");
        }

        remove_stale_parts(folder.path());

        let mut kept = kept.to_vec();
        kept.sort();
        assert_eq!(names(folder.path()), kept);
    }

    /// Opens `path` like FFmpeg does, which keeps others from deleting or renaming
    /// it, and closes it a moment later.
    #[cfg(windows)]
    fn hold_for_a_moment(path: &Path) -> std::thread::JoinHandle<()> {
        use std::os::windows::fs::OpenOptionsExt;

        const FILE_SHARE_READ: u32 = 1;
        let mut options = File::options();
        options.write(true).create(true).truncate(true);
        let file = options.share_mode(FILE_SHARE_READ).open(path);
        let file = file.expect("opens");
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(300));
            drop(file);
        })
    }

    #[cfg(windows)]
    #[test]
    fn a_part_file_that_is_still_open_is_deleted_once_it_is_closed() {
        let folder = tempfile::tempdir().expect("temp dir");
        let part = part(Path::new("a.mkv"), folder.path());
        let holder = hold_for_a_moment(part.path());

        drop(part);

        assert!(names(folder.path()).is_empty(), "the part file is left");
        holder.join().expect("no panic");
    }

    #[cfg(windows)]
    #[test]
    fn a_result_that_is_still_open_gets_its_name_once_it_is_closed() {
        let folder = tempfile::tempdir().expect("temp dir");
        let part = part(Path::new("a.mkv"), folder.path());
        let holder = hold_for_a_moment(part.path());

        let output = part.commit().expect("renamed");

        assert_eq!(output, folder.path().join("a_converted.mp4"));
        assert_eq!(names(folder.path()), ["a_converted.mp4"]);
        holder.join().expect("no panic");
    }

    #[test]
    fn our_own_part_file_names_us_as_the_owner() {
        let part = part(Path::new("a.medtui-1.part"), Path::new(""));
        let name = part.path().to_string_lossy();
        assert_eq!(part_owner(&name), Some(process::id()));
    }

    #[test]
    fn commit_renames_the_part_file() {
        let folder = tempfile::tempdir().expect("temp dir");
        let part = part(Path::new("a.mov"), folder.path());
        fs::write(part.path(), "video").expect("written");

        let output = part.commit().expect("renamed");

        assert_eq!(output, folder.path().join("a_converted.mp4"));
        assert_eq!(names(folder.path()), ["a_converted.mp4"]);
        assert_eq!(fs::read(output).expect("readable"), b"video");
    }

    #[test]
    fn taken_names_get_a_number() {
        let folder = tempfile::tempdir().expect("temp dir");
        fs::write(folder.path().join("a_converted.mp4"), "user").expect("written");
        fs::create_dir(folder.path().join("a_converted_1.mp4")).expect("created");
        let part = part(Path::new("a.mov"), folder.path());
        let name = part.path().file_name().expect("has a name");
        assert!(name.to_string_lossy().starts_with("a_converted_2.mp4."));
    }

    #[test]
    fn name_taken_while_encoding_is_not_overwritten() {
        let folder = tempfile::tempdir().expect("temp dir");
        let part = part(Path::new("a.mov"), folder.path());
        fs::write(part.path(), "video").expect("written");
        fs::write(folder.path().join("a_converted.mp4"), "user").expect("written");

        let output = part.commit().expect("renamed");

        assert_eq!(output, folder.path().join("a_converted_1.mp4"));
        assert_eq!(
            fs::read(folder.path().join("a_converted.mp4")).expect("readable"),
            b"user"
        );
    }

    #[test]
    fn failed_commit_leaves_no_empty_output() {
        let folder = tempfile::tempdir().expect("temp dir");
        let part = part(Path::new("a.mov"), folder.path());
        part.commit().expect_err("there is no part file to rename");
        assert!(names(folder.path()).is_empty());
    }

    #[test]
    fn dropped_part_file_is_deleted() {
        let folder = tempfile::tempdir().expect("temp dir");
        let part = part(Path::new("a.mov"), folder.path());
        fs::write(part.path(), "half a video").expect("written");
        drop(part);
        assert!(names(folder.path()).is_empty());
    }

    #[test]
    fn sources_with_the_same_stem_reserve_different_names() {
        let folder = tempfile::tempdir().expect("temp dir");
        let names = ReservedNames::default();
        let reserve = |source: &str| names.reserve(Path::new(source), folder.path(), "mp4");

        let first = reserve("a.mov");
        let second = reserve("a.avi");

        assert_eq!(first.path(), folder.path().join("a_converted.mp4"));
        assert_eq!(second.path(), folder.path().join("a_converted_1.mp4"));
        drop(first);
        let third = reserve("a.mkv");
        assert_eq!(third.path(), folder.path().join("a_converted.mp4"));
    }

    // Windows and macOS treat them as the same file, and so may a USB drive on
    // Linux.
    #[test]
    fn names_that_differ_only_in_case_are_not_both_reserved() {
        let folder = tempfile::tempdir().expect("temp dir");
        let names = ReservedNames::default();
        let _first = names.reserve(Path::new("a.mov"), folder.path(), "mp4");
        let second = names.reserve(Path::new("A.mov"), folder.path(), "mp4");
        assert_eq!(second.path(), folder.path().join("A_converted_1.mp4"));
    }

    #[test]
    fn a_job_that_loses_its_name_does_not_take_a_reserved_one() {
        let folder = tempfile::tempdir().expect("temp dir");
        let names = ReservedNames::default();
        let part = PartFile::new(names.reserve(Path::new("a.mov"), folder.path(), "mp4"));
        let _waiting = names.reserve(Path::new("a.avi"), folder.path(), "mp4");
        fs::write(part.path(), "video").expect("written");
        fs::write(folder.path().join("a_converted.mp4"), "user").expect("written");

        let output = part.commit().expect("renamed");

        assert_eq!(output, folder.path().join("a_converted_2.mp4"));
    }
}
