//! Helpers for tests that run the real medtui and FFmpeg.

use std::{
    fs,
    path::Path,
    process::{Command, Stdio},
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
