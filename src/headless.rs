//! Compresses a video without opening the TUI.
//!
//! Only the path of the result goes to stdout. Everything else goes to stderr,
//! through [`Messages`], so that a terminal can't keep FFmpeg from being stopped.

use std::{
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
    media::MediaKind,
    messages::Messages,
    stop::{StopReason, StopRequests},
    video::{
        self,
        job::{Job, Shortened},
        progress::Progress,
    },
};

/// How long the last message may take once medtui was asked to stop. Windows
/// ends the process five seconds after its terminal was closed.
const LAST_MESSAGE_LIMIT: Duration = Duration::from_secs(1);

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

    let runtime = runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .context("runtime tidak bisa dimulai")?;
    let messages = Messages::to_stderr().context("thread pesan tidak bisa dimulai")?;
    let result = runtime.block_on(convert(file, output_dir, &messages));
    // Whatever still waits for a slow disk no longer matters.
    runtime.shutdown_background();
    let result = match result {
        Ok(ControlFlow::Continue(result)) => result,
        Ok(ControlFlow::Break(reason)) => {
            // FFmpeg and the part file are gone, so only this message is at stake.
            messages.offer(format!("Dihentikan: {}\n", file.display()));
            messages.finish_within(LAST_MESSAGE_LIMIT);
            return Ok(reason.exit_code());
        }
        Err(error) => {
            // The caller prints the error, which has to come last.
            messages.finish();
            return Err(error.context(file.display().to_string()));
        }
    };
    messages.finish();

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
    messages: &Messages,
) -> anyhow::Result<ControlFlow<StopReason, PathBuf>> {
    let mut stop = StopRequests::listen().context("sinyal tidak bisa dipantau")?;
    ensure!(
        !is_image(file),
        "ini file gambar, sedangkan --preset hanya untuk video"
    );
    let job = tokio::select! {
        biased;
        reason = stop.recv() => return Ok(ControlFlow::Break(reason)),
        job = Job::prepare(file, output_dir) => job?,
    };
    if let Some(warning) = job.dropped_tracks() {
        messages.offer(format!("! {warning}\n"));
    }

    let mut reporter = Reporter::new(messages, job.duration());
    let compressed = job
        .run(
            &video::FAST_1080P,
            |progress| reporter.show(&progress),
            stop.recv(),
        )
        .await;
    let clear_line: String = reporter.clear_line().into();
    let result = match compressed {
        Ok(ControlFlow::Continue(result)) => result,
        Ok(ControlFlow::Break(reason)) => {
            messages.offer(clear_line);
            return Ok(ControlFlow::Break(reason));
        }
        Err(error) => {
            messages.offer(clear_line);
            return Err(error);
        }
    };
    let mut message = format!(
        "{clear_line}Selesai: {} → {} ({})\n",
        format::size(result.source_size),
        format::size(result.output_size),
        format::change(result.source_size, result.output_size)
    );
    if let Some(Shortened { output, source }) = result.shortened {
        message += &format!(
            "! lebih pendek ({} dari {}), sumber mungkin rusak\n",
            format::clock(output),
            format::clock(source)
        );
    }
    messages.send(message);
    Ok(ControlFlow::Continue(result.output))
}

fn is_image(file: &Path) -> bool {
    MediaKind::from_path(file) == Some(MediaKind::Image)
}

/// Prints progress to stderr. A terminal gets one updating line. Logs get a line
/// per 10%, or one every [`LOG_INTERVAL`] if the duration is unknown.
struct Reporter<'a> {
    messages: &'a Messages,
    total: Option<Duration>,
    is_terminal: bool,
    next_step: u8,
    last_logged: Option<Instant>,
}

/// Returns to the start of the line and erases it.
const CLEAR_LINE: &str = "\r\x1b[2K";

const LOG_INTERVAL: Duration = Duration::from_secs(10);

impl<'a> Reporter<'a> {
    fn new(messages: &'a Messages, total: Option<Duration>) -> Self {
        Self {
            messages,
            total,
            is_terminal: io::stderr().is_terminal(),
            next_step: 0,
            last_logged: None,
        }
    }

    fn show(&mut self, progress: &Progress) {
        if self.is_terminal {
            let line = progress_line(progress, self.total);
            self.messages.offer(format!("{CLEAR_LINE}{line}"));
            return;
        }
        // A log keeps every line, so how far it came says more than the last step.
        let progress = &Progress {
            is_finishing: false,
            ..*progress
        };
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
            let line = progress_line(progress, self.total);
            self.messages.offer(format!("{line}\n"));
            self.last_logged = Some(Instant::now());
        }
    }

    /// Erases the progress, if it is on a line of its own.
    fn clear_line(&self) -> &'static str {
        if self.is_terminal { CLEAR_LINE } else { "" }
    }
}

fn progress_line(progress: &Progress, total: Option<Duration>) -> String {
    if progress.is_finishing {
        return "menyelesaikan file".into();
    }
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
            is_finishing: false,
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
            is_finishing: false,
        };
        assert_eq!(
            progress_line(&progress, None),
            "00:52 diproses  12 MB  2,0×"
        );
        assert_eq!(progress_line(&Progress::default(), None), "menyiapkan");
    }

    #[test]
    fn the_last_step_has_no_percentage() {
        let progress = Progress {
            out_time: Some(Duration::from_secs(99)),
            is_finishing: true,
            ..Progress::default()
        };
        let total = Some(Duration::from_secs(100));
        assert_eq!(progress_line(&progress, total), "menyelesaikan file");
    }
}
