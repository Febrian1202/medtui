//! Helpers for tests that run the real medtui and FFmpeg.
#![allow(dead_code, reason = "every test binary uses only some of them")]

#[cfg(unix)]
pub mod session;

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use tempfile::TempDir;

/// Options that encode a source clip as fast as possible.
pub const FAST: &str = "-c:v libx264 -preset ultrafast";

pub fn folder() -> TempDir {
    tempfile::tempdir().expect("temp dir")
}

/// Generates a clip in `folder`. `args` are FFmpeg's inputs and options.
pub fn clip(folder: &Path, name: &str, args: &str) {
    let output = Command::new("ffmpeg")
        .current_dir(folder)
        .args(["-nostdin", "-v", "error"])
        .args(args.split_whitespace())
        .arg(format!("file:{name}"))
        .output()
        .expect("these tests need ffmpeg on PATH");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

pub fn medtui(folder: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_medtui"));
    command.current_dir(folder).args(args).stdin(Stdio::null());
    command
}

pub fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(folder)
        .expect("folder is readable")
        .map(|entry| {
            let entry = entry.expect("entry is readable");
            entry.file_name().to_string_lossy().into_owned()
        })
        .collect();
    names.sort();
    names
}

/// Creates a second of video that gets smaller when it is compressed.
pub fn small_clip(folder: &Path, name: &str) {
    let input = format!("-f lavfi -i testsrc2=s=640x360:d=1 {FAST} -crf 1");
    clip(folder, name, &input);
}

/// Creates a source that takes far longer to encode than any test runs. The
/// picture doesn't move, which keeps an hour of video small.
pub fn long_clip(folder: &Path, name: &str) {
    let input = format!("-f lavfi -i smptebars=s=1920x1080:d=10 {FAST}");
    clip(folder, "short.mp4", &input);
    clip(folder, name, "-stream_loop 359 -i short.mp4 -c copy");
    fs::remove_file(folder.join("short.mp4")).expect("removed");
}

/// Creates a ten second video with sound in `folder` and cuts off the end of the
/// file. An MP4 can only be read if `args` put its index first.
pub fn truncated_clip(folder: &Path, name: &str, args: &str) {
    let input =
        format!("-f lavfi -i testsrc2=s=640x360:d=10 -f lavfi -i sine=d=10 {FAST} -c:a aac {args}");
    clip(folder, name, &input);
    let mut bytes = fs::read(folder.join(name)).expect("readable");
    bytes.truncate(bytes.len() * 35 / 100);
    fs::write(folder.join(name), bytes).expect("written");
}

pub fn wait_until(what: &str, limit: Duration, mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + limit;
    while !condition() {
        assert!(Instant::now() < deadline, "timed out waiting: {what}");
        thread::sleep(Duration::from_millis(10));
    }
}

/// The part file medtui with this PID writes for `a.*`.
pub fn part_file(folder: &Path, pid: u32) -> PathBuf {
    folder.join(format!("a_converted.mp4.medtui-{pid}.part"))
}

/// Whether any process still works on `part`. Its name is unique, because it
/// contains medtui's PID.
#[cfg(unix)]
pub fn is_encoding(part: &Path) -> bool {
    let output = Command::new("pgrep")
        .arg("-f")
        .arg(part.file_name().expect("has a name"))
        .output()
        .expect("these tests need pgrep");
    output.status.success()
}

/// Whether any process still has `part` open.
#[cfg(windows)]
pub fn is_encoding(part: &Path) -> bool {
    use std::os::windows::fs::OpenOptionsExt;

    let exclusive = fs::OpenOptions::new().write(true).share_mode(0).open(part);
    exclusive.is_err_and(|error| error.kind() != std::io::ErrorKind::NotFound)
}
