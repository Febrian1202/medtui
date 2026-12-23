//! medtui needs a terminal and says so instead of printing escape codes.

use std::process::{Command, Stdio};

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
