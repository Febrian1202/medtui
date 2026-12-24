//! Runs a program in a real pseudo-terminal, as a user would.

use std::{
    ffi::OsStr,
    io::{Read, Write},
    num::NonZeroU16,
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use portable_pty::{Child, CommandBuilder, ExitStatus, PtyPair, PtySize, native_pty_system};

const TIMEOUT: Duration = Duration::from_secs(10);

/// medtui, or another program, in a pseudo-terminal of its own.
pub struct Session {
    // Holds the slave end too, so the terminal modes outlive the child.
    /// `None` once the terminal was closed.
    pty: Option<PtyPair>,
    pub child: Box<dyn Child + Send + Sync>,
    writer: Option<Box<dyn Write + Send>>,
    /// Reads the output until it is asked to stop.
    reader: Option<JoinHandle<()>>,
    is_closing: Arc<AtomicBool>,
    screen: Arc<Mutex<vt100::Parser>>,
    initial_modes: String,
}

impl Session {
    pub fn spawn(program: &str, args: &[&str]) -> Self {
        Self::spawn_in(Path::new(env!("CARGO_MANIFEST_DIR")), program, args)
    }

    pub fn spawn_in(folder: &Path, program: &str, args: &[&str]) -> Self {
        Self::spawn_with(folder, program, args, None)
    }

    fn spawn_with(folder: &Path, program: &str, args: &[&str], path: Option<&OsStr>) -> Self {
        let pty = native_pty_system()
            .openpty(size(80, 24))
            .expect("pty opens");
        let initial_modes = modes(&pty);
        let mut command = CommandBuilder::new(program);
        command.args(args);
        command.cwd(folder);
        command.env("TERM", "xterm-256color");
        if let Some(path) = path {
            command.env("PATH", path);
        }
        let child = pty.slave.spawn_command(command).expect("program starts");
        let writer = pty.master.take_writer().expect("pty is writable");
        let mut reader = pty.master.try_clone_reader().expect("pty is readable");

        let screen = Arc::new(Mutex::new(vt100::Parser::new(cells(24), cells(80), 0)));
        let sink = Arc::clone(&screen);
        let is_closing = Arc::new(AtomicBool::new(false));
        let should_stop = Arc::clone(&is_closing);
        let reader = thread::spawn(move || {
            let mut chunk = [0; 4096];
            while let Ok(count @ 1..) = reader.read(&mut chunk)
                && !should_stop.load(Ordering::Relaxed)
            {
                sink.lock().expect("no panic").process(&chunk[..count]);
            }
        });
        Self {
            pty: Some(pty),
            child,
            writer: Some(writer),
            reader: Some(reader),
            is_closing,
            screen,
            initial_modes,
        }
    }

    pub fn medtui() -> Self {
        let session = Self::spawn(env!("CARGO_BIN_EXE_medtui"), &[]);
        session.wait_for("the first frame", |screen| {
            screen.contents().contains("┏ File")
        });
        session
    }

    /// Starts medtui in `folder` with `args`.
    pub fn medtui_in(folder: &Path, args: &[&str]) -> Self {
        Self::spawn_in(folder, env!("CARGO_BIN_EXE_medtui"), args)
    }

    /// Starts medtui in `folder`, looking for FFmpeg only in `path`.
    pub fn medtui_with_path(folder: &Path, path: &OsStr) -> Self {
        Self::spawn_with(folder, env!("CARGO_BIN_EXE_medtui"), &[], Some(path))
    }

    /// Waits until every one of `texts` is on the screen at the same time.
    pub fn wait_for_all(&self, texts: &[&str]) {
        self.wait_for(&format!("{texts:?}"), |screen| {
            let contents = screen.contents();
            texts.iter().all(|text| contents.contains(text))
        });
    }

    fn pty(&self) -> &PtyPair {
        self.pty.as_ref().expect("terminal is open")
    }

    pub fn send(&mut self, keys: &str) {
        let writer = self.writer.as_mut().expect("terminal is open");
        writer.write_all(keys.as_bytes()).expect("pty accepts");
        writer.flush().expect("pty accepts");
    }

    /// Closes the terminal's window. The program has to be printing something
    /// now and then, because only that ends the last read.
    pub fn close_terminal(&mut self) {
        self.is_closing.store(true, Ordering::Relaxed);
        if let Some(reader) = self.reader.take() {
            reader.join().expect("no panic");
        }
        // The program only notices once every handle is closed.
        self.writer = None;
        self.pty = None;
    }

    /// Makes the terminal hold back output, or release it again. Selecting text
    /// does the same in Windows' console.
    pub fn hold_output(&self, hold: bool) {
        use nix::sys::termios::{FlowArg, tcflow};

        let path = self.pty().master.tty_name().expect("has a name");
        let terminal = std::fs::File::open(path).expect("terminal opens");
        let action = if hold {
            FlowArg::TCOOFF
        } else {
            FlowArg::TCOON
        };
        tcflow(terminal, action).expect("terminal obeys");
    }

    pub fn resize(&self, columns: u16, rows: u16) {
        self.screen
            .lock()
            .expect("no panic")
            .screen_mut()
            .set_size(cells(rows), cells(columns));
        self.pty()
            .master
            .resize(size(columns, rows))
            .expect("pty resizes");
    }

    pub fn wait_for(&self, what: &str, condition: impl Fn(&vt100::Screen) -> bool) {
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

    pub fn wait_for_exit(&mut self) -> ExitStatus {
        let deadline = Instant::now() + TIMEOUT;
        loop {
            if let Some(status) = self.child.try_wait().expect("child can be polled") {
                return status;
            }
            assert!(Instant::now() < deadline, "program did not exit");
            thread::sleep(Duration::from_millis(5));
        }
    }

    pub fn assert_full_screen(&self) {
        self.wait_for("full-screen mode", |screen| {
            screen.alternate_screen() && screen.hide_cursor()
        });
        assert_ne!(modes(self.pty()), self.initial_modes, "raw mode is off");
    }

    pub fn assert_restored(&self) {
        self.wait_for("the normal screen and cursor", |screen| {
            !screen.alternate_screen() && !screen.hide_cursor()
        });
        assert_eq!(
            modes(self.pty()),
            self.initial_modes,
            "raw mode is still on"
        );
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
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
