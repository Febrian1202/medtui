//! Compresses one video, from checking the source to naming the result.

use std::{
    env, fs,
    ops::ControlFlow,
    path::{Path, PathBuf},
    pin::pin,
    time::Duration,
};

use anyhow::{Context, ensure};

use super::{
    EXTENSION, VideoSettings,
    encode::encode,
    output::{OutputName, PartFile, ReservedNames, remove_stale_parts},
    probe::{Metadata, probe},
    progress::Progress,
    tools::Tools,
    watchdog::Limits,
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
    pub(crate) shortened: Option<Shortened>,
}

impl Compressed {
    /// Whether the result takes more space than its source.
    pub(crate) fn has_grown(&self) -> bool {
        self.output_size > self.source_size
    }

    /// Whether the user should have a look at the result.
    pub(crate) fn needs_attention(&self) -> bool {
        self.shortened.is_some() || self.has_grown()
    }
}

/// A result that ends well before its source does. FFmpeg calls it a success
/// when it reaches the end of a file that was cut off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Shortened {
    pub(crate) output: Duration,
    pub(crate) source: Duration,
}

impl Shortened {
    /// A result may lack this much of its source, and this fraction of it.
    const TOLERANCE: Duration = Duration::from_secs(1);
    const TOLERATED_FRACTION: f64 = 0.02;

    /// Compares the video tracks, or the files if a track's end is unknown.
    /// Returns `None` if there is nothing to compare either.
    fn check(source: &Metadata, output: &Metadata) -> Option<Self> {
        let (source, output) = source
            .video_end
            .zip(output.video_end)
            .or(source.duration.zip(output.duration))?;
        let missing = source.saturating_sub(output);
        let is_shortened = missing > Self::TOLERANCE
            && missing.div_duration_f64(source) > Self::TOLERATED_FRACTION;
        is_shortened.then_some(Self { output, source })
    }
}

/// Reserves a name for the result of `source`, which is saved next to it or in
/// `output_dir` if given.
pub(crate) fn reserve_output(
    names: &ReservedNames,
    source: &Path,
    output_dir: Option<&Path>,
) -> OutputName {
    let folder = output_dir.or(source.parent()).unwrap_or(Path::new(""));
    names.reserve(source, folder, EXTENSION)
}

impl Job {
    /// Checks `source`, whose result will be called `output`.
    pub(crate) async fn prepare(source: &Path, output: OutputName) -> anyhow::Result<Self> {
        let file = fs::metadata(source).context("file tidak bisa dibuka")?;
        ensure!(file.is_file(), "ini bukan file");

        let tools = Tools::find(&env::var_os("PATH").unwrap_or_default())?;
        let metadata = probe(&tools, source).await?;
        ensure!(metadata.has_video(), "file ini tidak punya trek video");

        remove_stale_parts(output.folder());
        Ok(Self {
            tools,
            source: source.to_owned(),
            source_size: file.len(),
            metadata,
            part: PartFile::new(output),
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
        let mut cancel = pin!(cancel);
        let encoded = encode(
            &self.tools,
            &self.source,
            self.part.path(),
            settings,
            &Limits::DEFAULT,
            on_progress,
            cancel.as_mut(),
        );
        if let ControlFlow::Break(reason) = encoded.await? {
            return Ok(ControlFlow::Break(reason));
        }
        let output_size = fs::metadata(self.part.path())
            .context("FFmpeg tidak menghasilkan file")?
            .len();
        // A result that can't be read back is not worth losing it over.
        let result = tokio::select! {
            biased;
            reason = cancel => return Ok(ControlFlow::Break(reason)),
            result = probe(&self.tools, self.part.path()) => result.unwrap_or_default(),
        };
        let shortened = Shortened::check(&self.metadata, &result);
        let output = self.part.commit().context("hasil tidak bisa disimpan")?;
        Ok(ControlFlow::Continue(Compressed {
            output,
            source_size: self.source_size,
            output_size,
            shortened,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn metadata(duration: Option<f64>, video_end: Option<f64>) -> Metadata {
        Metadata {
            duration: duration.map(Duration::from_secs_f64),
            video_end: video_end.map(Duration::from_secs_f64),
            ..Metadata::default()
        }
    }

    #[test]
    fn a_result_is_shortened_only_beyond_both_tolerances() {
        for (source, output, is_shortened) in [
            (10.0, 3.4, true),
            (10.0, 8.9, true),
            // Only a second, or less.
            (10.0, 9.0, false),
            (2.0, 1.5, false),
            // Only 2%, or less.
            (100.0, 98.0, false),
            (100.0, 97.9, true),
            (3600.0, 3540.0, false),
            (10.0, 12.0, false),
            (0.0, 0.0, false),
        ] {
            let shortened =
                Shortened::check(&metadata(Some(source), None), &metadata(Some(output), None));
            let expected = Shortened {
                output: Duration::from_secs_f64(output),
                source: Duration::from_secs_f64(source),
            };
            assert_eq!(
                shortened,
                is_shortened.then_some(expected),
                "{output} of {source}"
            );
        }
    }

    #[test]
    fn only_lengths_of_the_same_kind_are_compared() {
        let check = |source, output| Shortened::check(&source, &output).is_some();
        // Audio that goes on for longer than the video says nothing.
        assert!(!check(
            metadata(Some(20.0), Some(5.0)),
            metadata(Some(20.0), Some(5.0))
        ));
        assert!(check(
            metadata(Some(20.0), Some(20.0)),
            metadata(Some(20.0), Some(5.0))
        ));
        assert!(!check(
            metadata(Some(20.0), None),
            metadata(Some(20.0), Some(5.0))
        ));
        assert!(!check(metadata(None, None), metadata(Some(3.0), Some(3.0))));
    }

    #[test]
    fn only_a_result_above_the_size_of_its_source_has_grown() {
        for (source_size, output_size, has_grown) in
            [(100, 112, true), (100, 100, false), (100, 38, false)]
        {
            let compressed = Compressed {
                output: "a_converted.mp4".into(),
                source_size,
                output_size,
                shortened: None,
            };
            assert_eq!(compressed.has_grown(), has_grown, "{output_size}");
        }
    }
}
