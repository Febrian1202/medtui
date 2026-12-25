//! Runs medtui in a real pseudo-terminal and checks what it leaves behind.
//!
//! Unix only: Windows' ConPTY rewrites the output and has no termios, so it
//! can't show whether the modes were restored.
#![cfg(unix)]

mod common;

use std::{
    fs,
    os::unix::fs::PermissionsExt,
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    time::Duration,
};

use common::session::Session;
use tempfile::TempDir;

/// A folder with empty files. Names ending in `/` become folders.
fn folder_with(names: &[&str]) -> TempDir {
    let dir = tempfile::tempdir().expect("temp dir");
    for name in names {
        let path = dir.path().join(name);
        if name.ends_with('/') {
            fs::create_dir_all(path).expect("folder is created");
        } else {
            fs::write(path, "").expect("file is written");
        }
    }
    dir
}

/// Takes every permission away from a folder until dropped.
struct Locked(PathBuf);

impl Locked {
    fn new(folder: PathBuf) -> Self {
        fs::set_permissions(&folder, fs::Permissions::from_mode(0o000)).expect("mode changes");
        Self(folder)
    }
}

impl Drop for Locked {
    fn drop(&mut self) {
        // Without this the temporary folder can't be removed.
        let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755));
    }
}

#[test]
fn q_quits_and_restores_the_terminal() {
    let mut session = Session::medtui();
    session.assert_full_screen();
    session.send("q");
    assert!(session.wait_for_exit().success());
    session.assert_restored();
}

#[test]
fn ctrl_c_quits_and_restores_the_terminal() {
    let mut session = Session::medtui();
    session.assert_full_screen();
    session.send("\x03");
    assert!(session.wait_for_exit().success());
    session.assert_restored();
}

#[test]
fn termination_request_restores_the_terminal() {
    let mut session = Session::medtui();
    session.assert_full_screen();
    let pid = session.child.process_id().expect("has a PID").to_string();
    let kill = std::process::Command::new("kill").arg(pid).status();
    assert!(kill.expect("kill starts").success());
    assert_eq!(session.wait_for_exit().exit_code(), 143);
    session.assert_restored();
}

#[test]
fn tab_and_shift_tab_move_the_focus() {
    let mut session = Session::medtui();
    session.send("\t");
    session.wait_for("focus on Pengaturan", |screen| {
        screen.contents().contains("┏ Pengaturan")
    });
    session.send("\x1b[Z\x1b[Z");
    session.wait_for("focus on Antrean", |screen| {
        screen.contents().contains("┏ Antrean")
    });
}

#[test]
fn header_shows_the_folder_reported_by_the_worker() {
    let session = Session::medtui();
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .file_name()
        .expect("package root has a name")
        .to_string_lossy();
    session.wait_for("the folder name", |screen| {
        let contents = screen.contents();
        let header = contents.lines().next().unwrap_or_default();
        header.starts_with(" medtui  ") && header.contains(&*folder)
    });
}

#[test]
fn panels_return_after_the_window_is_enlarged_again() {
    let mut session = Session::medtui();
    session.send("\t");
    // Tab is ignored while the window is too small, so let it land first.
    session.wait_for("focus on Pengaturan", |screen| {
        screen.contents().contains("┏ Pengaturan")
    });
    session.resize(60, 12);
    session.wait_for("the resize message", |screen| {
        screen.contents().contains("Sekarang 60×12")
    });
    session.resize(80, 24);
    session.wait_for("the panels, with focus kept", |screen| {
        screen.contents().contains("┏ Pengaturan")
    });
}

#[test]
fn q_quits_while_the_window_is_too_small() {
    let mut session = Session::medtui();
    session.resize(60, 12);
    session.wait_for("the resize message", |screen| {
        screen.contents().contains("Sekarang 60×12")
    });
    session.send("q");
    assert!(session.wait_for_exit().success());
    session.assert_restored();
}

#[test]
fn panic_restores_the_terminal_and_stays_readable() {
    let test_binary = std::env::current_exe().expect("test binary has a path");
    let mut session = Session::spawn(
        test_binary.to_str().expect("path is UTF-8"),
        &["--ignored", "--exact", "panicking_child", "--nocapture"],
    );
    session.wait_for("the child's frame", |screen| {
        screen.contents().contains("siap panik")
    });
    session.assert_full_screen();

    session.send("x");

    assert!(!session.wait_for_exit().success());
    session.assert_restored();
    session.wait_for("the panic message", |screen| {
        screen.contents().contains("panik yang disengaja")
    });
}

#[test]
#[ignore = "started inside a pty by panic_restores_the_terminal_and_stays_readable"]
fn panicking_child() {
    let mut session = medtui::terminal::TerminalSession::start().expect("runs in a pty");
    session
        .terminal()
        .draw(|frame| frame.render_widget("siap panik", frame.area()))
        .expect("pty accepts output");
    crossterm::event::read().expect("pty delivers a key");
    panic!("panik yang disengaja");
}

#[test]
fn folder_argument_opens_that_folder() {
    let dir = folder_with(&["dalam/", "a.mp4", "b.png", "catatan.txt", ".rahasia.mp4"]);
    let path = dir.path().to_str().expect("path is UTF-8");
    let session = Session::medtui_in(Path::new(env!("CARGO_MANIFEST_DIR")), &[path]);

    session.wait_for_all(&["┏ File", "▸    dalam/", "[ ] a.mp4", "[ ] b.png"]);
    let name = dir
        .path()
        .file_name()
        .expect("has a name")
        .to_string_lossy();
    session.wait_for("the folder in the header", |screen| {
        let contents = screen.contents();
        let header = contents.lines().next().unwrap_or_default();
        header.trim_end().ends_with(&*name)
    });
    session.wait_for("hidden and unsupported files to stay out", |screen| {
        let contents = screen.contents();
        !contents.contains("catatan") && !contents.contains("rahasia")
    });
}

#[test]
fn file_arguments_are_marked_and_focus_moves_to_the_settings() {
    let dir = folder_with(&["a.mp4", "b.png", "c.mkv"]);
    let mut session = Session::medtui_in(dir.path(), &["a.mp4", "b.png", "missing.mp4"]);

    session.wait_for_all(&[
        "┏ Pengaturan",
        "▸[x] a.mp4",
        "[x] b.png",
        "[ ] c.mkv",
        "2 ditandai",
        "! missing.mp4: tidak ditemukan",
    ]);

    // Changing a mark dismisses the problem.
    session.send("\x1b[Z ");
    session.wait_for_all(&["┏ File", "▸[ ] a.mp4", "1 ditandai"]);
    session.wait_for("the problem to be dismissed", |screen| {
        !screen.contents().contains("missing.mp4")
    });
}

#[test]
fn keys_browse_mark_and_filter() {
    let dir = folder_with(&["dalam/", "dalam/c.mp4", "a.mp4", "b.png"]);
    let mut session = Session::medtui_in(dir.path(), &[]);
    session.wait_for_all(&["▸    dalam/"]);

    // Each step waits, because a folder request is ignored while one is pending.
    let steps: &[(&str, &[&str])] = &[
        ("j", &["▸[ ] a.mp4"]),
        ("\x1b[B", &["▸[ ] b.png"]),
        ("\x1b[A", &["▸[ ] a.mp4"]),
        ("k", &["▸    dalam/"]),
        ("\x1b[C", &["▸[ ] c.mp4"]),
        (" ", &["▸[x] c.mp4", "1 ditandai"]),
        ("\x1b[D", &["▸    dalam/", "[ ] a.mp4", "1 ditandai"]),
        ("l", &["▸[x] c.mp4"]),
        ("h", &["▸    dalam/", "[ ] a.mp4"]),
        ("\r", &["▸[x] c.mp4"]),
        ("h", &["▸    dalam/", "[ ] a.mp4"]),
        ("jj ", &["▸[x] b.png", "2 ditandai"]),
    ];
    for &(keys, expected) in steps {
        session.send(keys);
        session.wait_for_all(expected);
    }

    session.send("f");
    session.wait_for("only images", |screen| {
        let contents = screen.contents();
        contents.contains("Filter: gambar")
            && contents.contains("▸[x] b.png")
            && !contents.contains("a.mp4")
    });
    session.send("f");
    session.wait_for("only videos, with every mark kept", |screen| {
        let contents = screen.contents();
        contents.contains("Filter: video")
            && contents.contains("▸[ ] a.mp4")
            && contents.contains("2 ditandai")
            && !contents.contains("b.png")
    });
    session.send("f");
    session.wait_for_all(&["Filter: semua", "▸[ ] a.mp4", "[x] b.png"]);

    session.send("\r");
    session.wait_for_all(&["┏ Pengaturan", "[ ] a.mp4", "2 ditandai"]);
}

#[test]
fn unreadable_folder_shows_a_message_and_medtui_keeps_working() {
    let dir = folder_with(&["terkunci/", "a.mp4"]);
    let locked = dir.path().join("terkunci");
    let _lock = Locked::new(locked.clone());
    // Root can read it anyway, so there is nothing to see.
    if fs::read_dir(&locked).is_ok() {
        return;
    }

    let mut session = Session::medtui_in(dir.path(), &[]);
    session.wait_for_all(&["▸    terkunci/"]);
    session.send("l");
    session.wait_for_all(&["! Tidak punya izin untuk membaca", "▸    ../"]);
    session.send("f");
    session.wait_for_all(&["Filter: gambar"]);
    session.send("h");
    session.wait_for_all(&["▸    terkunci/"]);
    session.send("q");
    assert!(session.wait_for_exit().success());
    session.assert_restored();
}

#[test]
fn every_key_press_counts_in_a_folder_of_1000_files() {
    let names: Vec<_> = (0..1000).map(|index| format!("f{index:04}.mp4")).collect();
    let names: Vec<_> = names.iter().map(String::as_str).collect();
    let dir = folder_with(&names);
    let mut session = Session::medtui_in(dir.path(), &[]);
    session.wait_for_all(&["▸[ ] f0000.mp4"]);

    // Single-byte keys, so a burst can't split an escape sequence.
    session.send(&"j".repeat(700));
    session.wait_for_all(&["▸[ ] f0700.mp4"]);
    session.send(&"k".repeat(100));
    session.wait_for_all(&["▸[ ] f0600.mp4"]);
    session.send(&"j".repeat(1000));
    session.wait_for_all(&["▸[ ] f0999.mp4"]);
}

// The next two are about `Session` itself. A test that can't fail in time
// blocks CI until the job is cancelled, and then nobody sees the reason.

#[test]
fn output_is_still_read_after_a_wait_timed_out() {
    let mut session = Session::spawn("sh", &["-c", "read x; echo lanjut; sleep 100"]);
    let waiting = AssertUnwindSafe(|| {
        session.wait_within(Duration::from_millis(100), "nothing", |_| false);
    });
    assert!(catch_unwind(waiting).is_err());

    session.send("\n");
    session.wait_for_all(&["lanjut"]);
}

#[test]
fn keys_that_nobody_reads_do_not_block_the_test() {
    let mut session = Session::spawn("sh", &["-c", "stty raw -echo; echo siap; sleep 100"]);
    session.wait_for_all(&["siap"]);
    session.send(&"j".repeat(1_000_000));
}
