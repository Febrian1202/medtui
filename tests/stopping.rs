//! Stops medtui in every way it can be stopped and checks that FFmpeg goes too.
//!
//! Needs `ffmpeg` and `ffprobe` on `PATH`, and `pgrep` on Unix.

mod common;

use std::{
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::Duration,
};

use common::{FAST, clip, folder, is_encoding, long_clip, medtui, names, part_file, wait_until};

/// FFmpeg has to be gone this soon after medtui was stopped.
const STOP_LIMIT: Duration = Duration::from_secs(5);
const START_LIMIT: Duration = Duration::from_secs(20);

/// Kills whatever a failed test left behind.
struct Encoding {
    child: Child,
    part: PathBuf,
}

impl Encoding {
    /// Starts `command` and waits until its FFmpeg writes the part file.
    fn start(mut command: Command, folder: &Path) -> Self {
        let child = command
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("medtui starts");
        let part = part_file(folder, child.id());
        let encoding = Self { child, part };
        wait_until("FFmpeg to start", START_LIMIT, || {
            encoding.part.exists() && is_encoding(&encoding.part)
        });
        encoding
    }

    #[cfg(unix)]
    fn wait_for_exit(&mut self) -> std::process::ExitStatus {
        let mut status = None;
        wait_until("medtui to exit", STOP_LIMIT, || {
            status = self.child.try_wait().expect("can be polled");
            status.is_some()
        });
        status.expect("has exited")
    }

    fn assert_ffmpeg_stops(&self) {
        wait_until("FFmpeg to stop", STOP_LIMIT, || !is_encoding(&self.part));
    }
}

impl Drop for Encoding {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        #[cfg(unix)]
        let _ = Command::new("pkill")
            .args(["-KILL", "-f"])
            .arg(self.part.file_name().expect("has a name"))
            .status();
    }
}

fn compress_a(folder: &Path) -> Command {
    medtui(folder, &["--preset", "fast-1080p", "a.mp4"])
}

/// Killed processes can't clean up, so this is up to the operating system.
/// macOS offers nothing like it.
#[cfg(any(target_os = "linux", windows))]
#[test]
fn killing_medtui_stops_ffmpeg() {
    let dir = folder();
    long_clip(dir.path(), "a.mp4");
    let mut encoding = Encoding::start(compress_a(dir.path()), dir.path());

    encoding.child.kill().expect("killed");
    encoding.child.wait().expect("exits");

    encoding.assert_ffmpeg_stops();
}

#[test]
fn next_job_removes_what_a_killed_instance_left_behind() {
    let dir = folder();
    long_clip(dir.path(), "a.mp4");
    let mut encoding = Encoding::start(compress_a(dir.path()), dir.path());
    encoding.child.kill().expect("killed");
    encoding.child.wait().expect("exits");
    if cfg!(target_os = "macos") {
        // Starting medtui again is what has to stop the old FFmpeg.
        assert!(is_encoding(&encoding.part), "FFmpeg stopped by itself");
    } else {
        encoding.assert_ffmpeg_stops();
    }
    assert!(encoding.part.exists(), "nothing to clean up");
    let input = format!("-f lavfi -i testsrc2=s=320x180:d=0.2 {FAST}");
    clip(dir.path(), "b.mp4", &input);

    let output = medtui(dir.path(), &["--preset", "fast-1080p", "b.mp4"])
        .output()
        .expect("medtui starts");

    assert!(output.status.success());
    encoding.assert_ffmpeg_stops();
    assert_eq!(names(dir.path()), ["a.mp4", "b.mp4", "b_converted.mp4"]);
}

#[test]
fn running_instances_keep_their_part_file() {
    let dir = folder();
    long_clip(dir.path(), "a.mp4");
    let input = format!("-f lavfi -i testsrc2=s=320x180:d=0.2 {FAST}");
    clip(dir.path(), "b.mp4", &input);
    let encoding = Encoding::start(compress_a(dir.path()), dir.path());

    let output = medtui(dir.path(), &["--preset", "fast-1080p", "b.mp4"])
        .output()
        .expect("medtui starts");

    assert!(output.status.success());
    assert!(encoding.part.exists(), "part file of a running job is gone");
    assert!(is_encoding(&encoding.part), "FFmpeg of a running job died");
}

#[cfg(unix)]
mod unix {
    use std::{
        fs,
        io::Read,
        os::unix::{fs::PermissionsExt, process::ExitStatusExt},
        thread,
        time::Instant,
    };

    use portable_pty::{CommandBuilder, PtySize, native_pty_system};

    use super::*;
    use crate::common::small_clip;

    fn send(signal: &str, pid: u32) {
        let status = Command::new("kill")
            .args(["-s", signal, &pid.to_string()])
            .status()
            .expect("kill starts");
        assert!(status.success());
    }

    /// Creates a folder with a script named `ffmpeg`, for use as `PATH`. The
    /// script can run the real one as `$FFMPEG`.
    fn path_with_ffmpeg_script(script: &str) -> tempfile::TempDir {
        let path = std::env::var_os("PATH").expect("PATH is set");
        let real = std::env::split_paths(&path)
            .map(|folder| folder.join("ffmpeg"))
            .find(|file| file.is_file())
            .expect("ffmpeg is on PATH");
        let dir = folder();
        let file = dir.path().join("ffmpeg");
        let script = format!("#!/bin/sh\nFFMPEG='{}'\n{script}\n", real.display());
        fs::write(&file, script).expect("written");
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).expect("executable");
        dir
    }

    #[test]
    fn a_signal_stops_the_whole_batch() {
        let dir = folder();
        long_clip(dir.path(), "a.mp4");
        small_clip(dir.path(), "b.mp4");
        let files = ["--preset", "fast-1080p", "a.mp4", "b.mp4"];
        let mut encoding = Encoding::start(medtui(dir.path(), &files), dir.path());

        send("INT", encoding.child.id());

        assert_eq!(encoding.wait_for_exit().code(), Some(130));
        assert_eq!(names(dir.path()), ["a.mp4", "b.mp4"]);
    }

    #[test]
    fn signals_stop_ffmpeg_and_remove_the_part_file() {
        let dir = folder();
        long_clip(dir.path(), "a.mp4");
        for (signal, code) in [("INT", 130), ("HUP", 129), ("TERM", 143)] {
            let mut encoding = Encoding::start(compress_a(dir.path()), dir.path());

            send(signal, encoding.child.id());

            let status = encoding.wait_for_exit();
            assert_eq!(status.code(), Some(code), "{signal}: {status}");
            // Nothing may be left the moment medtui is gone.
            assert!(!is_encoding(&encoding.part), "{signal}: FFmpeg still runs");
            assert_eq!(names(dir.path()), ["a.mp4"], "{signal}");
        }
    }

    #[test]
    fn stopping_also_stops_an_ffmpeg_behind_a_launcher() {
        let dir = folder();
        long_clip(dir.path(), "a.mp4");
        // Not `exec`: the real FFmpeg becomes a grandchild of medtui.
        let path = path_with_ffmpeg_script("\"$FFMPEG\" \"$@\"\nexit $?");
        let mut command = compress_a(dir.path());
        command.env("PATH", path.path());
        let mut encoding = Encoding::start(command, dir.path());

        send("INT", encoding.child.id());

        assert_eq!(encoding.wait_for_exit().code(), Some(130));
        assert!(!is_encoding(&encoding.part), "FFmpeg still runs");
        assert_eq!(names(dir.path()), ["a.mp4"]);
    }

    #[test]
    fn nohup_keeps_encoding_after_a_hangup() {
        let dir = folder();
        long_clip(dir.path(), "a.mp4");
        let mut command = Command::new("nohup");
        command
            .current_dir(dir.path())
            .arg(env!("CARGO_BIN_EXE_medtui"))
            .args(["--preset", "fast-1080p", "a.mp4"])
            .stdin(Stdio::null());
        let mut encoding = Encoding::start(command, dir.path());

        send("HUP", encoding.child.id());

        thread::sleep(Duration::from_secs(1));
        assert!(encoding.child.try_wait().expect("can be polled").is_none());
        assert!(is_encoding(&encoding.part));
        encoding.child.kill().expect("killed");
        let status = encoding.child.wait().expect("exits");
        assert_eq!(status.signal(), Some(9));
    }

    /// Runs medtui in a terminal, as a user would.
    struct Terminal {
        pty: portable_pty::PtyPair,
        child: Box<dyn portable_pty::Child + Send + Sync>,
        part: PathBuf,
    }

    impl Terminal {
        fn start(folder: &Path) -> Self {
            let pty = native_pty_system()
                .openpty(PtySize::default())
                .expect("pty opens");
            let mut command = CommandBuilder::new(env!("CARGO_BIN_EXE_medtui"));
            command.args(["--preset", "fast-1080p", "a.mp4"]);
            command.cwd(folder);
            let child = pty.slave.spawn_command(command).expect("medtui starts");
            let part = part_file(folder, child.process_id().expect("has a PID"));
            wait_until("FFmpeg to start", START_LIMIT, || {
                part.exists() && is_encoding(&part)
            });
            Self { pty, child, part }
        }

        fn wait_for_exit(child: &mut dyn portable_pty::Child) -> portable_pty::ExitStatus {
            let mut status = None;
            wait_until("medtui to exit", STOP_LIMIT, || {
                status = child.try_wait().expect("can be polled");
                status.is_some()
            });
            status.expect("has exited")
        }
    }

    #[test]
    fn ctrl_c_in_a_terminal_exits_with_130() {
        let dir = folder();
        long_clip(dir.path(), "a.mp4");
        let mut terminal = Terminal::start(dir.path());

        // Like a real terminal, read what is printed: on macOS, a process can't
        // finish exiting before that.
        let mut screen = terminal.pty.master.try_clone_reader().expect("readable");
        thread::spawn(move || std::io::copy(&mut screen, &mut std::io::sink()));

        let mut keyboard = terminal.pty.master.take_writer().expect("pty is writable");
        std::io::Write::write_all(&mut keyboard, b"\x03").expect("pty accepts");

        let status = Terminal::wait_for_exit(&mut *terminal.child);
        assert_eq!(status.exit_code(), 130, "{status}");
        assert!(!is_encoding(&terminal.part), "FFmpeg still runs");
        assert_eq!(names(dir.path()), ["a.mp4"]);
    }

    /// `Ctrl+S` makes a terminal hold back output, as selecting text does in
    /// Windows' console. Writing progress then blocks.
    #[test]
    fn a_terminal_that_holds_back_output_does_not_delay_stopping() {
        let dir = folder();
        long_clip(dir.path(), "a.mp4");
        let mut terminal = Terminal::start(dir.path());
        let mut screen = terminal.pty.master.try_clone_reader().expect("readable");
        thread::spawn(move || std::io::copy(&mut screen, &mut std::io::sink()));
        let mut keyboard = terminal.pty.master.take_writer().expect("pty is writable");
        let mut press = |key| std::io::Write::write_all(&mut keyboard, key).expect("pty accepts");
        press(b"\x13");
        // FFmpeg reports progress twice a second.
        thread::sleep(Duration::from_millis(1500));

        send("TERM", terminal.child.process_id().expect("has a PID"));

        wait_until("the part file to go", STOP_LIMIT, || {
            names(dir.path()) == ["a.mp4"]
        });
        assert!(!is_encoding(&terminal.part), "FFmpeg still runs");
        if cfg!(target_os = "macos") {
            // A process there can't finish exiting before its output is read.
            press(b"\x11");
        }
        let status = Terminal::wait_for_exit(&mut *terminal.child);
        assert_eq!(status.exit_code(), 143, "{status}");
    }

    #[test]
    fn closing_the_terminal_stops_ffmpeg_and_removes_the_part_file() {
        let dir = folder();
        long_clip(dir.path(), "a.mp4");
        let Terminal {
            pty,
            mut child,
            part,
        } = Terminal::start(dir.path());

        drop(pty);

        wait_until("FFmpeg to stop", STOP_LIMIT, || !is_encoding(&part));
        let status = Terminal::wait_for_exit(&mut *child);
        assert_eq!(status.exit_code(), 129, "{status}");
        assert_eq!(names(dir.path()), ["a.mp4"]);
    }

    /// `PR_SET_PDEATHSIG` fires when the spawning thread ends, and Tokio retires
    /// idle threads. Reading at playback speed makes the encode take 65 seconds.
    #[test]
    #[ignore = "takes 65 seconds"]
    fn encoding_for_more_than_a_minute_is_not_interrupted() {
        let dir = folder();
        clip(
            dir.path(),
            "a.mp4",
            &format!("-f lavfi -i testsrc2=s=320x180:d=65 {FAST}"),
        );
        let path = path_with_ffmpeg_script("exec \"$FFMPEG\" -re \"$@\"");
        let started = Instant::now();

        let output = compress_a(dir.path())
            .env("PATH", path.path())
            .output()
            .expect("medtui starts");

        assert!(output.status.success(), "{output:?}");
        assert!(started.elapsed() > Duration::from_secs(60), "too fast");
        assert_eq!(names(dir.path()), ["a.mp4", "a_converted.mp4"]);
    }

    /// A paused FFmpeg neither reports progress nor writes, just as if the disk
    /// it reads from never answered.
    #[test]
    #[ignore = "takes two minutes"]
    fn an_encode_without_progress_fails_after_two_minutes() {
        let dir = folder();
        long_clip(dir.path(), "a.mp4");
        let child = compress_a(dir.path())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .expect("medtui starts");
        let part = part_file(dir.path(), child.id());
        let mut encoding = Encoding { child, part };
        wait_until("FFmpeg to write", START_LIMIT, || {
            std::fs::metadata(&encoding.part).is_ok_and(|part| part.len() > 0)
        });
        let paused = Command::new("pkill")
            .args(["-STOP", "-f"])
            .arg(encoding.part.file_name().expect("has a name"))
            .status();
        assert!(paused.expect("pkill starts").success());
        let started = Instant::now();

        let mut stderr = String::new();
        let mut pipe = encoding.child.stderr.take().expect("stderr is piped");
        pipe.read_to_string(&mut stderr).expect("readable");

        assert_eq!(encoding.wait_for_exit().code(), Some(1));
        assert!(stderr.contains("macet selama 120 detik"), "{stderr}");
        let seconds = started.elapsed().as_secs();
        assert!((118..130).contains(&seconds), "{seconds}");
        encoding.assert_ffmpeg_stops();
        assert_eq!(names(dir.path()), ["a.mp4"]);
    }
}
