//! Locates the FFmpeg programs.

use std::{
    env::{self, consts::EXE_SUFFIX},
    ffi::OsStr,
    path::PathBuf,
};

use anyhow::Context;

/// Paths of the FFmpeg programs to run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Tools {
    pub(crate) ffmpeg: PathBuf,
    /// Optional: FFmpeg can describe a file too, just less conveniently.
    pub(crate) ffprobe: Option<PathBuf>,
}

impl Tools {
    /// Searches the folders of a `PATH` variable.
    pub(crate) fn find(path: &OsStr) -> anyhow::Result<Self> {
        let find = |name: &str| {
            env::split_paths(path)
                .map(|folder| folder.join(format!("{name}{EXE_SUFFIX}")))
                .find(|file| file.is_file())
        };
        let ffmpeg = find("ffmpeg").context(
            "FFmpeg tidak ditemukan. Pasang FFmpeg dari https://ffmpeg.org/download.html \
             atau manajer paket sistem, lalu pastikan `ffmpeg` ada di PATH",
        )?;
        // The one next to FFmpeg is most likely from the same version.
        let sibling = ffmpeg.with_file_name(format!("ffprobe{EXE_SUFFIX}"));
        let ffprobe = Some(sibling)
            .filter(|file| file.is_file())
            .or_else(|| find("ffprobe"));
        Ok(Self { ffmpeg, ffprobe })
    }
}

#[cfg(test)]
mod tests {
    use std::{env::join_paths, fs, path::Path};

    use super::*;

    /// Creates one folder per entry, containing the named programs.
    fn folders(root: &Path, programs: &[&[&str]]) -> Vec<PathBuf> {
        let create = |(index, names): (usize, &&[&str])| {
            let folder = root.join(index.to_string());
            fs::create_dir(&folder).expect("created");
            for name in *names {
                fs::write(program(&folder, name), "").expect("written");
            }
            folder
        };
        programs.iter().enumerate().map(create).collect()
    }

    fn program(folder: &Path, name: &str) -> PathBuf {
        folder.join(format!("{name}{EXE_SUFFIX}"))
    }

    #[test]
    fn first_ffmpeg_on_the_path_wins() {
        let root = tempfile::tempdir().expect("temp dir");
        let folders = folders(root.path(), &[&[], &["ffmpeg"], &["ffmpeg"]]);
        let tools = Tools::find(&join_paths(&folders).expect("valid PATH")).expect("found");
        assert_eq!(tools.ffmpeg, program(&folders[1], "ffmpeg"));
        assert_eq!(tools.ffprobe, None);
    }

    #[test]
    fn ffprobe_next_to_ffmpeg_is_preferred() {
        let root = tempfile::tempdir().expect("temp dir");
        let folders = folders(root.path(), &[&["ffprobe"], &["ffmpeg", "ffprobe"]]);
        let tools = Tools::find(&join_paths(&folders).expect("valid PATH")).expect("found");
        assert_eq!(tools.ffprobe, Some(program(&folders[1], "ffprobe")));
    }

    #[test]
    fn ffprobe_elsewhere_on_the_path_is_the_second_choice() {
        let root = tempfile::tempdir().expect("temp dir");
        let folders = folders(root.path(), &[&["ffmpeg"], &["ffprobe"]]);
        let tools = Tools::find(&join_paths(&folders).expect("valid PATH")).expect("found");
        assert_eq!(tools.ffprobe, Some(program(&folders[1], "ffprobe")));
    }

    #[test]
    fn missing_ffmpeg_is_an_error() {
        let root = tempfile::tempdir().expect("temp dir");
        let folders = folders(root.path(), &[&["ffprobe"]]);
        let error = Tools::find(&join_paths(&folders).expect("valid PATH"));
        let error = error.expect_err("there is no ffmpeg").to_string();
        assert!(error.contains("FFmpeg tidak ditemukan"), "{error}");
    }
}
