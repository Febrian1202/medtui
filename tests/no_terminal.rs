//! medtui needs a terminal and says so instead of printing escape codes.

use std::{
    fs,
    process::{Command, Stdio},
};

#[test]
fn redirected_output_is_refused_with_a_clear_message() {
    let output = Command::new(env!("CARGO_BIN_EXE_medtui"))
        .stdin(Stdio::null())
        .output()
        .expect("medtui starts");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("terminal interaktif"), "{stderr}");
    assert!(output.stdout.is_empty(), "stdout must stay clean");
}

#[test]
fn paths_that_are_all_invalid_are_listed_and_nothing_opens() {
    let dir = tempfile::tempdir().expect("temp dir");
    fs::write(dir.path().join("catatan.txt"), "").expect("written");
    fs::create_dir(dir.path().join("ekspor")).expect("created");

    let output = Command::new(env!("CARGO_BIN_EXE_medtui"))
        .current_dir(dir.path())
        .args(["hilang.mp4", "catatan.txt", "ekspor"])
        .stdin(Stdio::null())
        .output()
        .expect("medtui starts");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert_eq!(
        stderr,
        "Gagal: tidak ada file yang bisa dibuka\n  \
         hilang.mp4: tidak ditemukan\n  \
         catatan.txt: format tidak didukung\n  \
         ekspor: folder, buka terpisah\n"
    );
    assert!(output.stdout.is_empty(), "stdout must stay clean");
}
