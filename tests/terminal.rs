//! Runs medtui in a real pseudo-terminal and checks what it leaves behind.
//!
//! Unix only: Windows' ConPTY rewrites the output and has no termios, so it
//! can't show whether the modes were restored.
#![cfg(unix)]

use std::{
    fs,
    io::{Read, Write},
    num::NonZeroU16,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

use portable_pty::{Child, CommandBuilder, ExitStatus, PtyPair, PtySize, native_pty_system};
use tempfile::TempDir;

const TIMEOUT: Duration = Duration::from_secs(10);

struct Session {
    // Holds the slave end too, so the terminal modes outlive the child.
    pty: PtyPair,
    child: Box<dyn Child + Send + Sync>,
    writer: Box<dyn Write + Send>,
    screen: Arc<Mutex<vt100::Parser>>,
    initial_modes: String,
}

impl Session {
    fn spawn(program: &str, args: &[&str]) -> Self {
        Self::spawn_in(Path::new(env!("CARGO_MANIFEST_DIR")), program, args)
    }

    fn spawn_in(folder: &Path, program: &str, args: &[&str]) -> Self {
        let pty = native_pty_system()
            .openpty(size(80, 24))
            .expect("pty opens");
        let initial_modes = modes(&pty);
        let mut command = CommandBuilder::new(program);
        command.args(args);
        command.cwd(folder);
        command.env("TERM", "xterm-256color");
        let child = pty.slave.spawn_command(command).expect("program starts");
        let writer = pty.master.take_writer().expect("pty is writable");
        let mut reader = pty.master.try_clone_reader().expect("pty is readable");

        let screen = Arc::new(Mutex::new(vt100::Parser::new(cells(24), cells(80), 0)));
        let sink = Arc::clone(&screen);
        thread::spawn(move || {
            let mut chunk = [0; 4096];
            while let Ok(count @ 1..) = reader.read(&mut chunk) {
                sink.lock().expect("no panic").process(&chunk[..count]);
            }
        });
        Self {
            pty,
            child,
            writer,
            screen,
            initial_modes,
        }
    }

    fn medtui() -> Self {
        let session = Self::spawn(env!("CARGO_BIN_EXE_medtui"), &[]);
        session.wait_for("the first frame", |screen| {
            screen.contents().contains("┏ File")
        });
        session
    }

    /// Starts medtui in `folder` with `args`.
    fn medtui_in(folder: &Path, args: &[&str]) -> Self {
        Self::spawn_in(folder, env!("CARGO_BIN_EXE_medtui"), args)
    }

    /// Waits until every one of `texts` is on the screen at the same time.
    fn wait_for_all(&self, texts: &[&str]) {
        self.wait_for(&format!("{texts:?}"), |screen| {
            let contents = screen.contents();
            texts.iter().all(|text| contents.contains(text))
        });
    }

    fn send(&mut self, keys: &str) {
        self.writer.write_all(keys.as_bytes()).expect("pty accepts");
        self.writer.flush().expect("pty accepts");
    }

    fn resize(&self, columns: u16, rows: u16) {
        self.screen
            .lock()
            .expect("no panic")
            .screen_mut()
            .set_size(cells(rows), cells(columns));
        self.pty
            .master
            .resize(size(columns, rows))
            .expect("pty resizes");
    }

    fn wait_for(&self, what: &str, condition: impl Fn(&vt100::Screen) -> bool) {
        let deadline = Instant::now() + TIMEOUT;
        loop {
            {
                let parser = self.screen.lock().expect("no panic");
                if condition(parser.screen()) {
                    return;
                }
                assert!(
                    Instant::now() < deadline,
                    "timed out waiting for {what}:\n{}",
                    parser.screen().contents()
                );
            }
            thread::sleep(Duration::from_millis(5));
        }
    }

    fn wait_for_exit(&mut self) -> ExitStatus {
        let deadline = Instant::now() + TIMEOUT;
        loop {
            if let Some(status) = self.child.try_wait().expect("child can be polled") {
                return status;
            }
            assert!(Instant::now() < deadline, "program did not exit");
            thread::sleep(Duration::from_millis(5));
        }
    }

    fn assert_full_screen(&self) {
        self.wait_for("full-screen mode", |screen| {
            screen.alternate_screen() && screen.hide_cursor()
        });
        assert_ne!(modes(&self.pty), self.initial_modes, "raw mode is off");
    }

    fn assert_restored(&self) {
        self.wait_for("the normal screen and cursor", |screen| {
            !screen.alternate_screen() && !screen.hide_cursor()
        });
        assert_eq!(modes(&self.pty), self.initial_modes, "raw mode is still on");
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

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

fn cells(count: u16) -> NonZeroU16 {
    NonZeroU16::new(count).expect("screen is not empty")
}

fn size(columns: u16, rows: u16) -> PtySize {
    PtySize {
        rows,
        cols: columns,
        pixel_width: 0,
        pixel_height: 0,
    }
}

fn modes(pty: &PtyPair) -> String {
    let termios = pty.master.get_termios().expect("pty has termios");
    format!(
        "{:?} {:?} {:?}",
        termios.input_flags, termios.output_flags, termios.local_flags
    )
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
