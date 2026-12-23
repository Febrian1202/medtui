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
};
use crate::process::tied_to_app;

/// How many of FFmpeg's last log lines an error message contains.
const LOG_LINES: usize = 10;

/// Encodes `source` into `part`, reporting progress along the way.
///
/// If `cancel` resolves first, FFmpeg is killed and its value is returned as the
/// reason. By then FFmpeg is gone, so `part` can be deleted.
///
/// Must be called from a thread that lives as long as the app, see
/// [`tied_to_app`].
pub(crate) async fn encode<C>(
    tools: &Tools,
    source: &Path,
    part: &Path,
    settings: &VideoSettings,
    mut on_progress: impl FnMut(Progress),
    cancel: impl Future<Output = C>,
) -> anyhow::Result<ControlFlow<C>> {
    let mut command = Command::new(&tools.ffmpeg);
    command
        .args(encode_args(source, part, settings))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = tied_to_app(command)
        .spawn()
        .context("FFmpeg tidak bisa dijalankan")?;
    let stdout = child.stdout().take().expect("stdout is piped");
    let stderr = child.stderr().take().expect("stderr is piped");

    let mut parser = ProgressParser::default();
    let mut log = VecDeque::with_capacity(LOG_LINES);
    // Both pipes are drained at once: FFmpeg stalls as soon as one is full.
    let run = async {
        tokio::join!(
            for_each_line(stdout, |line| {
                if let Some(progress) = parser.push_line(line) {
                    on_progress(progress);
                }
            }),
            for_each_line(stderr, |line| {
                if log.len() == LOG_LINES {
                    log.pop_front();
                }
                log.push_back(printable(line));
            }),
            child.wait(),
        )
    };
    let finished = tokio::select! {
        biased;
        reason = cancel => ControlFlow::Break(reason),
        results = run => ControlFlow::Continue(results),
    };
    let (progress_read, log_read, status) = match finished {
        ControlFlow::Continue(results) => results,
        ControlFlow::Break(reason) => {
            // Only fails if FFmpeg has just ended by itself.
            let _ = child.start_kill();
            child.wait().await.context("FFmpeg tidak bisa dihentikan")?;
            return Ok(ControlFlow::Break(reason));
        }
    };

    let status = status.context("status FFmpeg tidak bisa dibaca")?;
    if !status.success() {
        let log: Vec<_> = log.into();
        bail!("FFmpeg gagal ({status}):\n{}", log.join("\n"));
    }
    progress_read
        .and(log_read)
        .context("keluaran FFmpeg tidak bisa dibaca")?;
    Ok(ControlFlow::Continue(()))
}

/// Calls `handle` for every line. Invalid UTF-8, for example from file names or
/// tags, is replaced instead of ending the loop.
async fn for_each_line(
    reader: impl AsyncRead + Unpin,
    mut handle: impl FnMut(&str),
) -> io::Result<()> {
    let mut lines = BufReader::new(reader).split(b'\n');
    while let Some(line) = lines.next_segment().await? {
        handle(String::from_utf8_lossy(&line).trim_end());
    }
    Ok(())
}
