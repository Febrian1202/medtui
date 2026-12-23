//! Compresses a video without opening the TUI.
//!
//! Only the path of the result goes to stdout. Everything else goes to stderr,
//! with errors ignored: `eprintln!` would panic once the terminal is closed.

use std::{
    env, fs,
    io::{self, IsTerminal, Write},
    ops::ControlFlow,
    path::{Path, PathBuf},
    process::ExitCode,
    time::{Duration, Instant},
};

use anyhow::{Context, ensure};
use tokio::runtime;

use crate::{
    format,
    stop::{StopReason, StopRequests},
    video::{
        self,
        encode::encode,
        output::{PartFile, remove_stale_parts},
        probe::{Metadata, probe},
        progress::Progress,
        tools::Tools,
    },
};

const IMAGE_EXTENSIONS: &[&str] = &[
    "bmp", "gif", "ico", "jpeg", "jpg", "png", "tif", "tiff", "webp",
];

/// Compresses `file` with the Fast 1080p preset and prints the result's path.
///
/// The result is saved next to the source, or in `output_dir` if given.
///
/// Returns the exit code for the process, which isn't zero if a signal stopped
/// the job. Must be called from the main thread, because FFmpeg is killed when
/// the calling thread ends.
///
/// # Errors
///
/// Fails if `file` isn't a readable video, if FFmpeg is missing or fails, or if
/// the result can't be saved. No partial output is left behind.
pub fn compress(file: &Path, output_dir: Option<&Path>) -> anyhow::Result<ExitCode> {
    #[cfg(target_os = "macos")]
    crate::process::kill_orphans();

    let outcome = runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .context("runtime tidak bisa dimulai")?
        .block_on(convert(file, output_dir))
        .with_context(|| file.display().to_string())?;
    let result = match outcome {
        ControlFlow::Continue(result) => result,
        ControlFlow::Break(reason) => {
            let _ = writeln!(io::stderr(), "Dihentikan: {}", file.display());
            return Ok(reason.exit_code());
        }
    };

    // Written as raw bytes: the path may not be valid Unicode.
    let mut stdout = io::stdout().lock();
    stdout.write_all(result.as_os_str().as_encoded_bytes())?;
    stdout.write_all(b"\n")?;
    stdout.flush()?;
    Ok(ExitCode::SUCCESS)
}

/// Returns the path of the result, or why the job was stopped.
async fn convert(
    file: &Path,
    output_dir: Option<&Path>,
) -> anyhow::Result<ControlFlow<StopReason, PathBuf>> {
    let mut stop = StopRequests::listen().context("sinyal tidak bisa dipantau")?;
    ensure!(
        !is_image(file),
        "ini file gambar, sedangkan --preset hanya untuk video"
    );
    let source = fs::metadata(file).context("file tidak bisa dibuka")?;
    ensure!(source.is_file(), "ini bukan file");

    let tools = Tools::find(&env::var_os("PATH").unwrap_or_default())?;
    let metadata = tokio::select! {
        biased;
        reason = stop.recv() => return Ok(ControlFlow::Break(reason)),
        metadata = probe(&tools, file) => metadata?,
    };
    ensure!(metadata.has_video(), "file ini tidak punya trek video");
    if let Some(warning) = dropped_tracks(&metadata) {
        let _ = writeln!(io::stderr(), "! {warning}");
    }

    let folder = output_dir.or(file.parent()).unwrap_or(Path::new(""));
    remove_stale_parts(folder);
    let part = PartFile::new(file, folder, video::EXTENSION);
    let mut reporter = Reporter::new(metadata.duration);
    let encoded = encode(
        &tools,
        file,
        part.path(),
        &video::FAST_1080P,
        |progress| reporter.show(&progress),
        stop.recv(),
    )
    .await;
    reporter.finish();
    if let ControlFlow::Break(reason) = encoded? {
        return Ok(ControlFlow::Break(reason));
    }

    let size = fs::metadata(part.path())
        .context("FFmpeg tidak menghasilkan file")?
        .len();
    let output = part.commit().context("hasil tidak bisa disimpan")?;
    let _ = writeln!(
        io::stderr(),
        "Selesai: {} → {} ({})",
        format::size(source.len()),
        format::size(size),
        format::change(source.len(), size)
    );
    Ok(ControlFlow::Continue(output))
}

fn is_image(file: &Path) -> bool {
    file.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            IMAGE_EXTENSIONS
                .iter()
                .any(|image| extension.eq_ignore_ascii_case(image))
        })
}

/// Only the first audio track is kept, and subtitles aren't supported yet.
fn dropped_tracks(metadata: &Metadata) -> Option<String> {
    let audio = metadata.audio_tracks().saturating_sub(1);
    let dropped: Vec<_> = [
        (audio, "trek audio"),
        (metadata.subtitle_tracks(), "subtitle"),
    ]
    .iter()
    .filter(|(count, _)| *count > 0)
    .map(|(count, kind)| format!("{count} {kind}"))
    .collect();
    (!dropped.is_empty()).then(|| format!("Dibuang: {}", dropped.join(", ")))
}

/// Prints progress to stderr. A terminal gets one updating line. Logs get a line
/// per 10%, or one every [`LOG_INTERVAL`] if the duration is unknown.
struct Reporter {
    total: Option<Duration>,
    is_terminal: bool,
    next_step: u8,
    last_logged: Option<Instant>,
}

const LOG_INTERVAL: Duration = Duration::from_secs(10);

impl Reporter {
    fn new(total: Option<Duration>) -> Self {
        Self {
            total,
            is_terminal: io::stderr().is_terminal(),
            next_step: 0,
            last_logged: None,
        }
    }

    fn show(&mut self, progress: &Progress) {
        let line = progress_line(progress, self.total);
        if self.is_terminal {
            // Return to the start of the line and erase it.
            let _ = write!(io::stderr(), "\r\x1b[2K{line}");
            return;
        }
        if progress.out_time.is_none() {
            return;
        }
        let is_due = match self.total.and_then(|total| progress.fraction(total)) {
            Some(fraction) => {
                let step = (fraction * 10.0) as u8;
                let is_due = step >= self.next_step;
                self.next_step = self.next_step.max(step + 1);
                is_due
            }
            None => self
                .last_logged
                .is_none_or(|logged| logged.elapsed() >= LOG_INTERVAL),
        };
        if is_due {
            let _ = writeln!(io::stderr(), "{line}");
            self.last_logged = Some(Instant::now());
        }
    }

    fn finish(&self) {
        if self.is_terminal {
            let _ = write!(io::stderr(), "\r\x1b[2K");
        }
    }
}

fn progress_line(progress: &Progress, total: Option<Duration>) -> String {
    let mut fields = Vec::new();
    if let Some(fraction) = total.and_then(|total| progress.fraction(total)) {
        fields.push(format!("{:.0}%", (fraction * 100.0).floor()));
    } else if let Some(out_time) = progress.out_time {
        fields.push(format!("{} diproses", format::clock(out_time)));
        fields.extend(progress.out_size.map(format::size));
    } else {
        return "menyiapkan".into();
    }
    if let Some(speed) = progress.speed {
        fields.push(format::speed(speed));
    }
    if let Some(remaining) = total.and_then(|total| progress.remaining(total)) {
        fields.push(format!("sisa {}", format::clock(remaining)));
    }
    fields.join("  ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_shows_percentage_speed_and_remaining_time() {
        let progress = Progress {
            out_time: Some(Duration::from_secs(52)),
            out_size: Some(12_000_000),
            speed: Some(2.0),
        };
        assert_eq!(
            progress_line(&progress, Some(Duration::from_secs(100))),
            "52%  2,0×  sisa 00:24"
        );
    }

    #[test]
    fn progress_without_a_duration_shows_the_processed_time_and_size() {
        let progress = Progress {
            out_time: Some(Duration::from_secs(52)),
            out_size: Some(12_000_000),
            speed: Some(2.0),
        };
        assert_eq!(
            progress_line(&progress, None),
            "00:52 diproses  12 MB  2,0×"
        );
        assert_eq!(progress_line(&Progress::default(), None), "menyiapkan");
    }
}
