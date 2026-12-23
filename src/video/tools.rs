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
    pub(crate) ffprobe: PathBuf,
}

impl Tools {
    /// Searches the folders of a `PATH` variable.
    pub(crate) fn find(path: &OsStr) -> anyhow::Result<Self> {
        let find = |name: &str| {
            env::split_paths(path)
                .map(|folder| folder.join(format!("{name}{EXE_SUFFIX}")))
                .find(|file| file.is_file())
        };
        Ok(Self {
            ffmpeg: find("ffmpeg").context(
                "FFmpeg tidak ditemukan. Pasang FFmpeg dari https://ffmpeg.org/download.html \
                 atau manajer paket sistem, lalu pastikan `ffmpeg` ada di PATH",
            )?,
            ffprobe: find("ffprobe").context(
                "ffprobe tidak ditemukan. Program ini biasanya terpasang bersama FFmpeg; \
                 pastikan `ffprobe` ada di PATH",
            )?,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::{env::join_paths, fs};

    use super::*;

    #[test]
    fn first_folder_on_the_path_wins() {
        let root = tempfile::tempdir().expect("temp dir");
        let folders = ["empty", "first", "second"].map(|name| root.path().join(name));
        for folder in &folders {
            fs::create_dir(folder).expect("folder");
        }
        for folder in &folders[1..] {
            for name in ["ffmpeg", "ffprobe"] {
                fs::write(folder.join(format!("{name}{EXE_SUFFIX}")), "").expect("file");
            }
        }

        let tools = Tools::find(&join_paths(&folders).expect("valid PATH")).expect("found");

        assert_eq!(tools.ffmpeg, folders[1].join(format!("ffmpeg{EXE_SUFFIX}")));
        assert_eq!(
            tools.ffprobe,
            folders[1].join(format!("ffprobe{EXE_SUFFIX}"))
        );
    }
}
