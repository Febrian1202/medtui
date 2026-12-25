//! Runs one FFmpeg encode.

use std::{collections::VecDeque, io, ops::ControlFlow, path::Path, process::Stdio};

use anyhow::{Context, bail};
use tokio::{
    io::{AsyncBufReadExt, AsyncRead, BufReader},
    process::Command,
};

use super::{
    VideoSettings,
    args::encode_args,
    printable,
    progress::{Progress, ProgressParser},
    tools::Tools,
    watchdog::{Activity, Limits, Stuck, stuck},
};
use crate::process::tied_to_app;

/// How many of FFmpeg's last log lines an error message contains.
const LOG_LINES: usize = 10;

/// Encodes `source` into `part`, reporting progress along the way.
///
/// If `cancel` resolves first, FFmpeg is killed and its value is returned as the
/// reason. An FFmpeg that is stuck for longer than `limits` allow is killed too,
/// which is an error. Either way FFmpeg is gone by then, so `part` can be deleted.
///
/// Must be called from a thread that lives as long as the app, see
/// [`tied_to_app`].
pub(crate) async fn encode<C>(
    tools: &Tools,
    source: &Path,
    part: &Path,
    settings: &VideoSettings,
    limits: &Limits,
    on_progress: impl FnMut(Progress),
    cancel: impl Future<Output = C>,
) -> anyhow::Result<ControlFlow<C>> {
    let mut command = Command::new(&tools.ffmpeg);
    command
        .args(encode_args(source, part, settings))
        // Colors would hide the lines to look for in the log.
        .env("AV_LOG_FORCE_NOCOLOR", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = tied_to_app(command)
        .spawn()
        .context("FFmpeg tidak bisa dijalankan")?;
    let stdout = child.stdout().take().expect("stdout is piped");
    let stderr = child.stderr().take().expect("stderr is piped");

    let activity = Activity::default();
    let mut report = Report {
        parser: ProgressParser::default(),
        log: VecDeque::with_capacity(LOG_LINES),
        activity: &activity,
        on_progress,
    };
    let run = async {
        tokio::join!(
            for_each_line(stdout, stderr, |pipe, line| report.add(pipe, line)),
            child.wait(),
        )
    };
    let finished = tokio::select! {
        biased;
        reason = cancel => ControlFlow::Break(Interruption::Cancelled(reason)),
        results = run => ControlFlow::Continue(results),
        reason = stuck(&activity, part, limits) => {
            ControlFlow::Break(Interruption::Stuck(reason))
        }
    };
    let (read, status) = match finished {
        ControlFlow::Continue(results) => results,
        ControlFlow::Break(interruption) => {
            // Only fails if FFmpeg has just ended by itself.
            let _ = child.start_kill();
            child.wait().await.context("FFmpeg tidak bisa dihentikan")?;
            match interruption {
                Interruption::Cancelled(reason) => return Ok(ControlFlow::Break(reason)),
                Interruption::Stuck(Stuck::Stalled) => {
                    bail!(
                        "macet selama {} detik, jadi dihentikan",
                        limits.stalled.as_secs()
                    )
                }
                Interruption::Stuck(Stuck::AfterError) => {
                    bail!("FFmpeg gagal dan harus dihentikan:\n{}", report.log())
                }
            }
        }
    };

    let status = status.context("status FFmpeg tidak bisa dibaca")?;
    if !status.success() {
        bail!("FFmpeg gagal ({status}):\n{}", report.log());
    }
    read.context("keluaran FFmpeg tidak bisa dibaca")?;
    Ok(ControlFlow::Continue(()))
}

/// Why FFmpeg was killed.
enum Interruption<C> {
    Cancelled(C),
    Stuck(Stuck),
}

/// The pipe that a line came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pipe {
    /// What `-progress` writes.
    Progress,
    Log,
}

/// Makes sense of what FFmpeg prints.
struct Report<'a, F> {
    parser: ProgressParser,
    /// The last lines, safe to display.
    log: VecDeque<String>,
    activity: &'a Activity,
    on_progress: F,
}

impl<F: FnMut(Progress)> Report<'_, F> {
    fn add(&mut self, pipe: Pipe, line: &str) {
        let progress = match pipe {
            Pipe::Progress => self.parser.push_line(line),
            Pipe::Log => {
                if is_fatal(line) {
                    self.activity.failed();
                }
                if self.log.len() == LOG_LINES {
                    self.log.pop_front();
                }
                self.log.push_back(printable(line));
                is_moving_index(line).then(|| self.parser.finishing())
            }
        };
        if let Some(progress) = progress {
            if let Some(out_time) = progress.out_time {
                self.activity.reached(out_time);
            }
            (self.on_progress)(progress);
        }
    }

    fn log(&self) -> String {
        let lines: Vec<_> = self.log.iter().map(String::as_str).collect();
        lines.join("\n")
    }
}

/// Whether FFmpeg gives up after this line of its log.
///
/// Tags of the source are logged too, but always after a name and a colon.
fn is_fatal(line: &str) -> bool {
    // Since FFmpeg 7, for example `[vf#0:0 @ 0x55] Terminating thread with …`.
    let is_dead_thread =
        line.starts_with('[') && line.contains("] Terminating thread with return code ");
    is_dead_thread || line == "Conversion failed!"
}

/// Whether FFmpeg says that it rewrites the finished file for `+faststart`.
fn is_moving_index(line: &str) -> bool {
    line.starts_with('[') && line.contains("] Starting second pass: ")
}

/// Calls `handle` for every line. Invalid UTF-8, for example from file names or
/// tags, is replaced instead of ending the loop.
///
/// Both pipes are drained at once: FFmpeg stalls as soon as one is full.
async fn for_each_line(
    progress: impl AsyncRead + Unpin,
    log: impl AsyncRead + Unpin,
    mut handle: impl FnMut(Pipe, &str),
) -> io::Result<()> {
    let mut progress = BufReader::new(progress).split(b'\n');
    let mut log = BufReader::new(log).split(b'\n');
    let (mut is_progress_open, mut is_log_open) = (true, true);
    let mut result = Ok(());
    while is_progress_open || is_log_open {
        let (pipe, line) = tokio::select! {
            line = progress.next_segment(), if is_progress_open => (Pipe::Progress, line),
            line = log.next_segment(), if is_log_open => (Pipe::Log, line),
        };
        match line {
            Ok(Some(line)) => handle(pipe, String::from_utf8_lossy(&line).trim_end()),
            end => {
                // The other pipe still has to be drained.
                result = result.and(end.map(drop));
                match pipe {
                    Pipe::Progress => is_progress_open = false,
                    Pipe::Log => is_log_open = false,
                }
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use std::{env, process};
    #[cfg(unix)]
    use std::{fs, time::Duration};

    use super::*;
    use crate::video::FAST_1080P;

    fn run(
        tools: &Tools,
        source: &Path,
        limits: &Limits,
    ) -> (anyhow::Result<ControlFlow<()>>, Vec<Progress>) {
        let mut reports = Vec::new();
        let part = source.with_extension("part");
        let result = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime starts")
            .block_on(encode(
                tools,
                source,
                &part,
                &FAST_1080P,
                limits,
                |progress| reports.push(progress),
                std::future::pending(),
            ));
        (result, reports)
    }

    fn tools() -> Tools {
        Tools::find(&env::var_os("PATH").expect("PATH is set")).expect("ffmpeg is on PATH")
    }

    /// Creates a video with sound in `folder`.
    fn clip(folder: &Path, name: &str, seconds: u32) {
        let status = process::Command::new("ffmpeg")
            .current_dir(folder)
            .args(["-nostdin", "-v", "error", "-f", "lavfi", "-i"])
            .arg(format!("testsrc2=s=1280x720:d={seconds}"))
            .args(["-f", "lavfi", "-i", &format!("sine=d={seconds}")])
            .args(["-c:v", "libx264", "-preset", "ultrafast", "-c:a", "aac"])
            .arg(name)
            .status();
        assert!(status.expect("ffmpeg starts").success());
    }

    #[test]
    fn moving_the_index_is_the_last_step() {
        let dir = tempfile::tempdir().expect("temp dir");
        clip(dir.path(), "a.mkv", 1);
        let (result, reports) = run(&tools(), &dir.path().join("a.mkv"), &Limits::DEFAULT);
        assert!(result.is_ok(), "{result:?}");
        assert!(reports.last().is_some_and(|last| last.is_finishing));
    }

    /// FFmpeg reads from a pipe that stays open but runs dry, like a file on a
    /// network drive that is gone.
    #[cfg(unix)]
    #[test]
    fn a_stalled_input_ends_the_encode_although_reports_keep_coming() {
        use std::{io::Write, sync::mpsc, thread};

        let dir = tempfile::tempdir().expect("temp dir");
        clip(dir.path(), "whole.mkv", 10);
        let video = fs::read(dir.path().join("whole.mkv")).expect("readable");
        let source = dir.path().join("a.mkv");
        let status = process::Command::new("mkfifo").arg(&source).status();
        assert!(status.expect("mkfifo starts").success());
        let (over, is_over) = mpsc::channel::<()>();
        let pipe = source.clone();
        // Never joined: if FFmpeg ends before it opens the pipe, this thread waits
        // forever, and the test has to fail instead.
        thread::spawn(move || {
            let mut pipe = fs::File::create(pipe).expect("opens");
            pipe.write_all(&video[..video.len() / 2]).expect("written");
            // Resolves when the test drops the other end.
            let _ = is_over.recv();
        });
        let limits = Limits {
            stalled: Duration::from_secs(3),
            ..Limits::DEFAULT
        };

        let (result, reports) = run(&tools(), &source, &limits);

        drop(over);
        let error = result.expect_err("it never got the whole video");
        assert_eq!(error.to_string(), "macet selama 3 detik, jadi dihentikan");
        let last = reports.last().expect("reported").out_time;
        assert!(last > Some(Duration::from_secs(1)), "{last:?}");
        let repeated = reports.iter().filter(|report| report.out_time == last);
        assert!(repeated.count() >= 4, "{reports:?}");
    }

    /// The real FFmpeg can't be made to do this on demand, so this is a script.
    #[cfg(unix)]
    #[test]
    fn an_ffmpeg_that_fails_but_does_not_end_is_killed() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().expect("temp dir");
        let script = "#!/bin/sh\n\
                      echo $$ > pid\n\
                      echo '[out#0/mp4 @ 0x1] Error writing: No space left on device' >&2\n\
                      echo '[mux#0 @ 0x1] Terminating thread with return code -28 (x)' >&2\n\
                      while :; do echo out_time_us=$((n += 1)); echo progress=continue; sleep 0.05\n\
                      done\n";
        let ffmpeg = dir.path().join("ffmpeg");
        let script = script.replace("pid", &dir.path().join("pid").display().to_string());
        fs::write(&ffmpeg, script).expect("written");
        fs::set_permissions(&ffmpeg, fs::Permissions::from_mode(0o755)).expect("executable");
        let tools = Tools {
            ffmpeg,
            ffprobe: None,
        };
        let limits = Limits {
            after_error: Duration::from_secs(1),
            ..Limits::DEFAULT
        };

        let (result, _) = run(&tools, &dir.path().join("a.mkv"), &limits);

        let error = result.expect_err("it failed").to_string();
        assert!(
            error.starts_with("FFmpeg gagal dan harus dihentikan:\n[out#0/mp4"),
            "{error}"
        );
        let pid = fs::read_to_string(dir.path().join("pid")).expect("it ran");
        let pid = pid.trim().parse().expect("a number");
        assert!(!crate::process::is_running(pid), "it still runs");
    }

    #[test]
    fn only_ffmpegs_own_lines_are_fatal() {
        for line in [
            "[vf#0:0 @ 0x55be] Terminating thread with return code -28 (No space left on device)",
            "Conversion failed!",
        ] {
            assert!(is_fatal(line), "{line}");
        }
        for line in [
            "[h264 @ 0x55be] error while decoding MB 31 4",
            "[in#0/mov @ 0x55be] corrupt input packet in stream 0",
            "    title           : Conversion failed!",
            "    title           : [a] Terminating thread with return code -1",
        ] {
            assert!(!is_fatal(line), "{line}");
        }
    }
}
