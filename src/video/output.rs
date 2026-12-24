//! Names the output and keeps unfinished files apart from finished ones.

use std::{
    ffi::OsString,
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    process,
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

/// The temporary file of one job. Deleted when dropped, unless committed.
#[derive(Debug)]
pub(crate) struct PartFile {
    path: PathBuf,
    folder: PathBuf,
    stem: OsString,
    extension: &'static str,
    number: u32,
}

impl PartFile {
    /// Picks the first free output name for `source` in `folder`.
    ///
    /// Nothing is created yet: FFmpeg writes the temporary file itself.
    pub(crate) fn new(source: &Path, folder: &Path, extension: &'static str) -> Self {
        let mut part = Self {
            path: PathBuf::new(),
            folder: folder.into(),
            stem: source.file_stem().unwrap_or_default().into(),
            extension,
            number: 0,
        };
        // Unlike `exists`, this also notices broken symlinks.
        while fs::symlink_metadata(part.output()).is_ok() {
            part.number += 1;
        }
        let mut path = part.output().into_os_string();
        path.push(format!(".medtui-{}.part", process::id()));
        part.path = path.into();
        part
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
                    return match fs::rename(&self.path, &output) {
                        Ok(()) => Ok(output),
                        Err(error) => {
                            // Only our own empty placeholder is removed.
                            let _ = fs::remove_file(&output);
                            Err(error)
                        }
                    };
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => self.number += 1,
                Err(error) => return Err(error),
            }
        }
    }

    /// The final name, as far as is known before [`Self::commit`].
    pub(crate) fn output(&self) -> PathBuf {
        let mut name = self.stem.clone();
        name.push("_converted");
        if self.number > 0 {
            name.push(format!("_{}", self.number));
        }
        name.push(".");
        name.push(self.extension);
        self.folder.join(name)
    }
}

impl Drop for PartFile {
    fn drop(&mut self) {
        // Already gone after a commit, or if FFmpeg never created it.
        let _ = fs::remove_file(&self.path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let part = PartFile::new(Path::new("in/liburan.4k.mkv"), folder.path(), "mp4");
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

    #[test]
    fn our_own_part_file_names_us_as_the_owner() {
        let part = PartFile::new(Path::new("a.medtui-1.part"), Path::new(""), "mp4");
        let name = part.path().to_string_lossy();
        assert_eq!(part_owner(&name), Some(process::id()));
    }

    #[test]
    fn commit_renames_the_part_file() {
        let folder = tempfile::tempdir().expect("temp dir");
        let part = PartFile::new(Path::new("a.mov"), folder.path(), "mp4");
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
        let part = PartFile::new(Path::new("a.mov"), folder.path(), "mp4");
        let name = part.path().file_name().expect("has a name");
        assert!(name.to_string_lossy().starts_with("a_converted_2.mp4."));
    }

    #[test]
    fn name_taken_while_encoding_is_not_overwritten() {
        let folder = tempfile::tempdir().expect("temp dir");
        let part = PartFile::new(Path::new("a.mov"), folder.path(), "mp4");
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
        let part = PartFile::new(Path::new("a.mov"), folder.path(), "mp4");
        part.commit().expect_err("there is no part file to rename");
        assert!(names(folder.path()).is_empty());
    }

    #[test]
    fn dropped_part_file_is_deleted() {
        let folder = tempfile::tempdir().expect("temp dir");
        let part = PartFile::new(Path::new("a.mov"), folder.path(), "mp4");
        fs::write(part.path(), "half a video").expect("written");
        drop(part);
        assert!(names(folder.path()).is_empty());
    }
}
