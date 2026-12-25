//! Compresses videos from the TUI, in a real pseudo-terminal with the real FFmpeg.
//!
//! Unix only, for the same reason as `terminal.rs`.
#![cfg(unix)]

mod common;

use std::{
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::Duration,
};

use common::{
    FAST, clip, folder, is_encoding, long_clip, names, part_file, session::Session, small_clip,
    truncated_clip, wait_until,
};

const STOP_LIMIT: Duration = Duration::from_secs(5);
const START_LIMIT: Duration = Duration::from_secs(20);

/// A job in the TUI that takes longer than any test. Kills whatever a failed
/// test left behind.
struct Encoding {
    session: Session,
    part: PathBuf,
}

impl Encoding {
    /// Starts compressing `a.mp4`, which becomes the only file in `folder`.
    fn start(folder: &Path) -> Self {
        long_clip(folder, "a.mp4");
        let mut session = Session::medtui_in(folder, &["a.mp4"]);
        session.wait_for_all(&["┏ Pengaturan", "Mulai 1 video"]);
        session.send("\r");
        let part = part_file(folder, session.child.process_id().expect("has a PID"));
        let encoding = Self { session, part };
        wait_until("FFmpeg to start", START_LIMIT, || {
            encoding.part.exists() && is_encoding(&encoding.part)
        });
        encoding
            .session
            .wait_for_all(&["┏ Antrean", "● a.mp4", "%", "0 dari 1 selesai"]);
        encoding
    }

    fn signal(&self, signal: &str) {
        let pid = self.session.child.process_id().expect("has a PID");
        let status = Command::new("kill")
            .args(["-s", signal, &pid.to_string()])
            .status();
        assert!(status.expect("kill starts").success());
    }

    fn assert_nothing_left(&self, folder: &Path) {
        assert!(!is_encoding(&self.part), "FFmpeg still runs");
        assert_eq!(names(folder), ["a.mp4"]);
    }
}

impl Drop for Encoding {
    fn drop(&mut self) {
        let _ = self.session.child.kill();
        let _ = Command::new("pkill")
            .args(["-KILL", "-f"])
            .arg(self.part.file_name().expect("has a name"))
            .status();
    }
}

#[test]
fn a_video_from_the_command_line_is_compressed_with_one_key() {
    let dir = folder();
    let input = format!("-f lavfi -i testsrc2=s=640x360:d=1 {FAST} -crf 1");
    clip(dir.path(), "a.mp4", &input);
    let before = std::fs::read(dir.path().join("a.mp4")).expect("readable");
    let mut session = Session::medtui_in(dir.path(), &["a.mp4"]);
    session.wait_for_all(&["Mulai 1 video", "1 ditandai"]);

    session.send("\r");

    session.wait_for_all(&["┏ Antrean", "✓ a.mp4", "KB →", "−", "1 berhasil"]);
    session.wait_for("the mark to go", |screen| {
        screen.contents().contains("[ ] a.mp4")
    });
    assert_eq!(names(dir.path()), ["a.mp4", "a_converted.mp4"]);
    let after = std::fs::read(dir.path().join("a.mp4")).expect("readable");
    assert!(before == after, "the source changed");
    // Checks the file itself: FFmpeg can fail and still exit with code 0.
    let probe = Command::new("ffprobe")
        .args(["-v", "error", "-show_entries"])
        .args(["format=duration:stream=codec_name", "-of", "csv=p=0"])
        .arg(dir.path().join("a_converted.mp4"))
        .output()
        .expect("these tests need ffprobe on PATH");
    assert_eq!(
        String::from_utf8_lossy(&probe.stdout).trim(),
        "h264\n1.000000"
    );

    // Nothing is running any more, so there is nothing to confirm.
    session.send("q");
    assert!(session.wait_for_exit().success());
}

#[test]
fn enter_uses_the_highlighted_video_without_marks() {
    let dir = folder();
    let input = format!("-f lavfi -i testsrc2=s=320x180:d=0.2 {FAST}");
    clip(dir.path(), "a.mp4", &input);
    clip(dir.path(), "b.mp4", &input);
    let mut session = Session::medtui_in(dir.path(), &[]);
    session.wait_for_all(&["▸[ ] a.mp4"]);

    session.send("j\r");
    session.wait_for_all(&["┏ Pengaturan", "Mulai 1 video"]);
    session.send("\r");

    session.wait_for_all(&["✓ b.mp4", "1 berhasil"]);
    assert_eq!(names(dir.path()), ["a.mp4", "b.mp4", "b_converted.mp4"]);
}

#[test]
fn a_broken_video_fails_with_a_reason_and_leaves_nothing_behind() {
    let dir = folder();
    std::fs::write(dir.path().join("a.mp4"), "bukan video").expect("written");
    let mut session = Session::medtui_in(dir.path(), &["a.mp4"]);
    session.wait_for_all(&["Mulai 1 video"]);

    session.send("\r");

    session.wait_for_all(&["✗ a.mp4", "gagal: ", "1 gagal"]);
    assert_eq!(names(dir.path()), ["a.mp4"]);
}

#[test]
fn a_truncated_video_is_saved_with_a_warning() {
    let dir = folder();
    truncated_clip(dir.path(), "a.mp4", "-movflags +faststart");
    let mut session = Session::medtui_in(dir.path(), &["a.mp4"]);
    session.wait_for_all(&["Mulai 1 video"]);

    session.send("\r");

    session.wait_for_all(&[
        "! a.mp4",
        "lebih pendek",
        "1 peringatan",
        "Hasil 00:03 dari 00:10. File sumber mungkin rusak atau terpotong.",
    ]);
    assert_eq!(names(dir.path()), ["a.mp4", "a_converted.mp4"]);
}

#[test]
fn c_cancels_the_job_from_every_panel() {
    for tabs in ["", "\t", "\t\t"] {
        let dir = folder();
        let mut encoding = Encoding::start(dir.path());
        encoding.session.send(tabs);
        encoding.session.send("c");
        encoding
            .session
            .wait_for_all(&["– a.mp4", "dibatalkan", "1 dibatalkan"]);
        encoding.assert_nothing_left(dir.path());
    }
}

#[test]
fn a_batch_goes_on_after_a_broken_file_and_sums_up_the_results() {
    let dir = folder();
    small_clip(dir.path(), "a.mkv");
    small_clip(dir.path(), "a.mp4");
    std::fs::write(dir.path().join("b.mp4"), "bukan video").expect("written");
    truncated_clip(dir.path(), "c.mp4", "-movflags +faststart");
    let files = ["a.mkv", "a.mp4", "b.mp4", "c.mp4"];
    let mut session = Session::medtui_in(dir.path(), &files);
    session.wait_for_all(&["Mulai 4 video", "4 ditandai"]);

    session.send("\r");

    session.wait_for_all(&[
        "✓ a.mkv",
        "✓ a.mp4",
        "✗ b.mp4",
        "gagal: ",
        "! c.mp4",
        "lebih pendek",
        "2 berhasil  1 peringatan  1 gagal",
        // Only the broken file can be tried again.
        "1 ditandai",
    ]);
    assert_eq!(
        names(dir.path()),
        [
            "a.mkv",
            "a.mp4",
            "a_converted.mp4",
            "a_converted_1.mp4",
            "b.mp4",
            "c.mp4",
            "c_converted.mp4",
        ]
    );
}

#[test]
fn cancelling_the_running_job_goes_on_with_the_next_one() {
    let dir = folder();
    long_clip(dir.path(), "a.mp4");
    small_clip(dir.path(), "b.mp4");
    let mut session = Session::medtui_in(dir.path(), &["a.mp4", "b.mp4"]);
    session.wait_for_all(&["Mulai 2 video"]);
    session.send("\r");
    let part = part_file(dir.path(), session.child.process_id().expect("has a PID"));
    let mut encoding = Encoding { session, part };
    encoding
        .session
        .wait_for_all(&["▸● a.mp4", "%", "· b.mp4", "menunggu"]);

    encoding.session.send("c");

    encoding.session.wait_for_all(&[
        "– a.mp4",
        // The highlight moved along.
        "▸✓ b.mp4",
        "1 berhasil  1 dibatalkan",
    ]);
    assert!(!is_encoding(&encoding.part), "FFmpeg still runs");
    assert_eq!(names(dir.path()), ["a.mp4", "b.mp4", "b_converted.mp4"]);
}

#[test]
fn cancelling_everything_asks_first_and_leaves_nothing_behind() {
    let dir = folder();
    long_clip(dir.path(), "a.mp4");
    for name in ["b.mp4", "c.mp4"] {
        small_clip(dir.path(), name);
    }
    let mut session = Session::medtui_in(dir.path(), &["a.mp4", "b.mp4", "c.mp4"]);
    session.wait_for_all(&["Mulai 3 video"]);
    session.send("\r");
    let part = part_file(dir.path(), session.child.process_id().expect("has a PID"));
    let mut encoding = Encoding { session, part };
    encoding
        .session
        .wait_for_all(&["● a.mp4", "%", "· b.mp4", "· c.mp4", "menunggu"]);

    encoding.session.send("C");
    encoding.session.wait_for_all(&[
        "Batalkan semua?",
        "1 video sedang diproses dan 2 masih menunggu.",
    ]);
    encoding.session.send("y");

    encoding
        .session
        .wait_for_all(&["– a.mp4", "– b.mp4", "– c.mp4", "3 dibatalkan"]);
    assert!(!is_encoding(&encoding.part), "FFmpeg still runs");
    assert_eq!(names(dir.path()), ["a.mp4", "b.mp4", "c.mp4"]);
}

#[test]
fn quitting_during_a_job_asks_first() {
    let dir = folder();
    let mut encoding = Encoding::start(dir.path());
    let dialog = ["Keluar sekarang?", "n  Lanjutkan proses", "y  Batalkan"];

    // Raw mode turns Ctrl+C into a key, so it means the same as `q`.
    for (open, close) in [("q", "n"), ("\x03", "\x1b")] {
        encoding.session.send(open);
        encoding.session.wait_for_all(&dialog);
        encoding.session.send(close);
        encoding.session.wait_for("the dialog to close", |screen| {
            !screen.contents().contains("Keluar sekarang?")
        });
        assert!(is_encoding(&encoding.part), "FFmpeg stopped");
    }

    encoding.session.send("q");
    encoding.session.wait_for_all(&dialog);
    encoding.session.send("y");

    assert!(encoding.session.wait_for_exit().success());
    encoding.assert_nothing_left(dir.path());
    encoding.session.assert_restored();
}

#[test]
fn signals_stop_the_job_and_restore_the_terminal() {
    for (signal, code) in [("HUP", 129), ("TERM", 143)] {
        let dir = folder();
        let mut encoding = Encoding::start(dir.path());

        encoding.signal(signal);

        assert_eq!(encoding.session.wait_for_exit().exit_code(), code);
        encoding.assert_nothing_left(dir.path());
        encoding.session.assert_restored();
    }
}

/// The UI thread is stuck in a write then, so it can't be the one that stops
/// FFmpeg.
#[test]
fn a_terminal_that_holds_back_output_does_not_delay_stopping() {
    let dir = folder();
    let mut encoding = Encoding::start(dir.path());
    encoding.session.hold_output(true);
    // FFmpeg reports progress twice a second.
    thread::sleep(Duration::from_millis(1500));

    encoding.signal("TERM");

    wait_until("the part file to go", STOP_LIMIT, || {
        names(dir.path()) == ["a.mp4"]
    });
    encoding.assert_nothing_left(dir.path());
    if cfg!(target_os = "macos") {
        // A process there can't finish exiting before its output is read.
        encoding.session.hold_output(false);
    }
    assert_eq!(encoding.session.wait_for_exit().exit_code(), 143);
}

#[test]
fn closing_the_terminal_stops_the_job() {
    let dir = folder();
    let mut encoding = Encoding::start(dir.path());

    encoding.session.close_terminal();

    assert_eq!(encoding.session.wait_for_exit().exit_code(), 129);
    encoding.assert_nothing_left(dir.path());
}
