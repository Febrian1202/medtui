//! Reads the details of files, a few at a time and the wanted ones first.

use std::{
    collections::HashSet,
    env,
    path::{Path, PathBuf},
    time::Duration,
};

use tokio::task::{self, JoinSet};

use crate::{
    details::{Details, Inspected},
    media::MediaKind,
    picture::Picture,
    video::{probe::probe, tools::Tools},
    worker::returned,
};

/// Files read at the same time. Each video starts a process.
const PARALLEL: usize = 4;

/// How long one file may take, so that a stuck one can't hold up the others.
const LIMIT: Duration = Duration::from_secs(15);

const UNREADABLE: &str = "Detail file ini tidak bisa dibaca.";
const NO_FFMPEG: &str = "Detail video butuh FFmpeg.";

/// The files whose details the UI still needs.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Wanted {
    /// Changes when a folder is opened. Until then, no file is read twice.
    pub(crate) listing: u64,
    /// Most important first.
    pub(crate) files: Vec<PathBuf>,
}

/// Reads the files of the last [`Wanted`].
///
/// Dropping it stops the programs it started.
#[derive(Debug, Default)]
pub(crate) struct Inspector {
    listing: u64,
    /// The next one is last.
    waiting: Vec<PathBuf>,
    /// Every file started since the folder was opened. The UI may ask for one
    /// again while its details are still on their way.
    started: HashSet<PathBuf>,
    tasks: JoinSet<(PathBuf, Inspected)>,
}

impl Inspector {
    /// Replaces the files to read. What is being read already is finished anyway.
    ///
    /// Must be called from a thread that lives as long as the app, because the
    /// programs that read videos are tied to it.
    pub(crate) fn want(&mut self, wanted: Wanted) {
        if self.listing != wanted.listing {
            self.listing = wanted.listing;
            self.started.clear();
        }
        self.waiting = wanted.files;
        self.waiting.reverse();
        self.fill();
    }

    /// Waits for a file to be read. Returns `None` at once if there is none.
    ///
    /// Nothing is lost if this is cancelled.
    pub(crate) async fn next(&mut self) -> Option<(PathBuf, Inspected)> {
        let inspected = returned(self.tasks.join_next().await?);
        self.fill();
        Some(inspected)
    }

    fn fill(&mut self) {
        while self.tasks.len() < PARALLEL
            && let Some(file) = self.waiting.pop()
        {
            if self.started.insert(file.clone()) {
                self.tasks.spawn(async {
                    let inspected = tokio::time::timeout(LIMIT, inspect(&file)).await;
                    (file, inspected.unwrap_or(Err(UNREADABLE)))
                });
            }
        }
    }
}

async fn inspect(file: &Path) -> Inspected {
    match MediaKind::from_path(file).ok_or(UNREADABLE)? {
        MediaKind::Video => {
            let path = env::var_os("PATH").unwrap_or_default();
            let tools = Tools::find(&path).map_err(|_| NO_FFMPEG)?;
            let metadata = probe(&tools, file).await.map_err(|_| UNREADABLE)?;
            Ok(Details::Video(metadata))
        }
        MediaKind::Image => {
            let file = file.to_owned();
            let picture = task::spawn_blocking(move || Picture::read(&file)).await;
            let picture = returned(picture).map_err(|_| UNREADABLE)?;
            Ok(Details::Image(picture))
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, ops::Range};

    use super::*;

    fn block_on<F: Future>(future: F) -> F::Output {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime starts")
            .block_on(future)
    }

    /// Files that don't exist, which are quick to read.
    fn files(names: Range<usize>) -> Vec<PathBuf> {
        names
            .map(|name| format!("hilang/{name}.png").into())
            .collect()
    }

    fn wanted(listing: u64, names: Range<usize>) -> Wanted {
        Wanted {
            listing,
            files: files(names),
        }
    }

    /// Waits for every file. Returns them in order, to compare them.
    async fn all(inspector: &mut Inspector) -> Vec<PathBuf> {
        let mut read = Vec::new();
        while let Some((file, inspected)) = inspector.next().await {
            assert_eq!(inspected, Err(UNREADABLE));
            read.push(file);
        }
        read.sort();
        read
    }

    fn sorted(files: impl IntoIterator<Item = PathBuf>) -> Vec<PathBuf> {
        let mut files: Vec<_> = files.into_iter().collect();
        files.sort();
        files
    }

    #[test]
    fn every_wanted_file_is_read_once() {
        block_on(async {
            let mut inspector = Inspector::default();
            inspector.want(wanted(1, 0..20));
            // As if something else had changed on the screen.
            inspector.want(wanted(1, 0..20));
            assert_eq!(all(&mut inspector).await, sorted(files(0..20)));
            // As if the UI hadn't heard of the results yet.
            inspector.want(wanted(1, 10..21));
            assert_eq!(all(&mut inspector).await, files(20..21));
        });
    }

    #[test]
    fn files_are_read_again_once_a_folder_is_opened() {
        block_on(async {
            let mut inspector = Inspector::default();
            for listing in [1, 2] {
                inspector.want(wanted(listing, 0..3));
                assert_eq!(all(&mut inspector).await, files(0..3));
            }
        });
    }

    #[test]
    fn files_that_are_no_longer_wanted_are_skipped() {
        block_on(async {
            let mut inspector = Inspector::default();
            inspector.want(wanted(1, 0..20));
            inspector.want(wanted(1, 50..60));
            // The first ones had been started.
            let expected = files(0..PARALLEL).into_iter().chain(files(50..60));
            assert_eq!(all(&mut inspector).await, sorted(expected));
        });
    }

    #[test]
    fn nothing_to_read_is_over_at_once() {
        assert_eq!(block_on(Inspector::default().next()), None);
    }

    #[test]
    fn images_and_videos_are_told_apart() {
        let dir = tempfile::tempdir().expect("temp dir");
        for (name, frames) in [("a.mp4", "5"), ("b.png", "1")] {
            let status = std::process::Command::new("ffmpeg")
                .current_dir(dir.path())
                .args(["-nostdin", "-v", "error", "-f", "lavfi"])
                .args(["-i", "testsrc2=s=64x36:d=1", "-frames:v", frames])
                .arg(name)
                .status();
            assert!(status.expect("this test needs ffmpeg on PATH").success());
        }
        let inspect = |name| block_on(inspect(&dir.path().join(name)));
        let video = inspect("a.mp4").expect("readable");
        assert!(matches!(video, Details::Video(_)), "{video:?}");
        assert_eq!(video.dimensions(), Some((64, 36)));
        let image = inspect("b.png").expect("readable");
        assert!(matches!(image, Details::Image(_)), "{image:?}");
        assert_eq!(image.dimensions(), Some((64, 36)));

        fs::write(dir.path().join("rusak.mp4"), "bukan video").expect("written");
        assert_eq!(inspect("rusak.mp4"), Err(UNREADABLE));
    }
}
