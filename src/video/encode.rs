//! Runs one FFmpeg encode.

use std::{collections::VecDeque, io, path::Path, process::Stdio};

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

/// How many of FFmpeg's last log lines an error message contains.
const LOG_LINES: usize = 10;

/// Encodes `source` into `part`, reporting progress along the way.
pub(crate) async fn encode(
    tools: &Tools,
    source: &Path,
    part: &Path,
    settings: &VideoSettings,
    mut on_progress: impl FnMut(Progress),
) -> anyhow::Result<()> {
    let mut child = Command::new(&tools.ffmpeg)
        .args(encode_args(source, part, settings))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .context("FFmpeg tidak bisa dijalankan")?;
    let stdout = child.stdout.take().expect("stdout is piped");
    let stderr = child.stderr.take().expect("stderr is piped");

    let mut parser = ProgressParser::default();
    let mut log = VecDeque::with_capacity(LOG_LINES);
    // Both pipes are drained at once: FFmpeg stalls as soon as one is full.
    let (progress_read, log_read, status) = tokio::join!(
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
    );

    let status = status.context("status FFmpeg tidak bisa dibaca")?;
    if !status.success() {
        let log: Vec<_> = log.into();
        bail!("FFmpeg gagal ({status}):\n{}", log.join("\n"));
    }
    progress_read
        .and(log_read)
        .context("keluaran FFmpeg tidak bisa dibaca")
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
