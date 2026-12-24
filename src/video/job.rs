//! Compresses one video, from checking the source to naming the result.

use std::{
    env, fs,
    ops::ControlFlow,
    path::{Path, PathBuf},
    time::Duration,
};

use anyhow::{Context, ensure};

use super::{
    EXTENSION, VideoSettings,
    encode::encode,
    output::{PartFile, remove_stale_parts},
    probe::{Metadata, probe},
    progress::Progress,
    tools::Tools,
};

/// A source that was checked and is ready to be compressed.
///
/// Dropping it deletes the unfinished output.
#[derive(Debug)]
pub(crate) struct Job {
    tools: Tools,
    source: PathBuf,
    source_size: u64,
    metadata: Metadata,
    part: PartFile,
}

/// A finished compression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Compressed {
    pub(crate) output: PathBuf,
    pub(crate) source_size: u64,
    pub(crate) output_size: u64,
}

impl Job {
    /// Checks `source` and picks a name for the result, which is saved next to
    /// it or in `output_dir` if given.
    pub(crate) async fn prepare(source: &Path, output_dir: Option<&Path>) -> anyhow::Result<Self> {
        let file = fs::metadata(source).context("file tidak bisa dibuka")?;
        ensure!(file.is_file(), "ini bukan file");

        let tools = Tools::find(&env::var_os("PATH").unwrap_or_default())?;
        let metadata = probe(&tools, source).await?;
        ensure!(metadata.has_video(), "file ini tidak punya trek video");

        let folder = output_dir.or(source.parent()).unwrap_or(Path::new(""));
        remove_stale_parts(folder);
        Ok(Self {
            tools,
            source: source.to_owned(),
            source_size: file.len(),
            metadata,
            part: PartFile::new(source, folder, EXTENSION),
        })
    }

    /// Length of the source, if known.
    pub(crate) fn duration(&self) -> Option<Duration> {
        self.metadata.duration
    }

    /// Where the result goes, unless someone else takes the name first.
    pub(crate) fn output(&self) -> PathBuf {
        self.part.output()
    }

    /// Says which tracks the result won't have. Only the first audio track is
    /// kept, and subtitles aren't supported yet.
    pub(crate) fn dropped_tracks(&self) -> Option<String> {
        let audio = self.metadata.audio_tracks().saturating_sub(1);
        let dropped: Vec<_> = [
            (audio, "trek audio"),
            (self.metadata.subtitle_tracks(), "subtitle"),
        ]
        .iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, kind)| format!("{count} {kind}"))
        .collect();
        (!dropped.is_empty()).then(|| format!("Dibuang: {}", dropped.join(", ")))
    }

    /// Runs FFmpeg and gives the result its name.
    ///
    /// If `cancel` resolves first, its value is returned. By then FFmpeg is gone
    /// and so is the unfinished output.
    ///
    /// Must be called from a thread that lives as long as the app, see
    /// [`encode`].
    pub(crate) async fn run<C>(
        self,
        settings: &VideoSettings,
        on_progress: impl FnMut(Progress),
        cancel: impl Future<Output = C>,
    ) -> anyhow::Result<ControlFlow<C, Compressed>> {
        let encoded = encode(
            &self.tools,
            &self.source,
            self.part.path(),
            settings,
            on_progress,
            cancel,
        );
        if let ControlFlow::Break(reason) = encoded.await? {
            return Ok(ControlFlow::Break(reason));
        }
        let output_size = fs::metadata(self.part.path())
            .context("FFmpeg tidak menghasilkan file")?
            .len();
        let output = self.part.commit().context("hasil tidak bisa disimpan")?;
        Ok(ControlFlow::Continue(Compressed {
            output,
            source_size: self.source_size,
            output_size,
        }))
    }
}
