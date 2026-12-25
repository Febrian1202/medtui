//! Runs a program in a real pseudo-terminal, as a user would.

use std::{
    ffi::OsStr,
    io::{Read, Write},
    num::NonZeroU16,
    path::Path,
    process::Command,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
        mpsc,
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
    /// Keys for the thread that writes them, because a write waits as long as the
    /// program doesn't read. `None` once the terminal was closed.
    keys: Option<mpsc::Sender<Vec<u8>>>,
    writer: Option<JoinHandle<()>>,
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
        let mut writer = pty.master.take_writer().expect("pty is writable");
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
                lock(&sink).process(&chunk[..count]);
            }
        });
        let (keys, sent) = mpsc::channel::<Vec<u8>>();
        let writer = thread::spawn(move || {
            for keys in sent {
                writer.write_all(&keys).expect("pty accepts");
                writer.flush().expect("pty accepts");
            }
        });
        Self {
            pty: Some(pty),
            child,
            keys: Some(keys),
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
        let sender = self.keys.as_ref().expect("terminal is open");
        sender.send(keys.into()).expect("pty accepts");
    }

    /// Closes the terminal's window. The program has to be printing something
    /// now and then, because only that ends the last read.
    pub fn close_terminal(&mut self) {
        self.is_closing.store(true, Ordering::Relaxed);
        if let Some(reader) = self.reader.take() {
            reader.join().expect("no panic");
        }
        // The program only notices once every handle is closed.
        self.keys = None;
        if let Some(writer) = self.writer.take() {
            writer.join().expect("no panic");
        }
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
        lock(&self.screen)
            .screen_mut()
            .set_size(cells(rows), cells(columns));
        self.pty()
            .master
            .resize(size(columns, rows))
            .expect("pty resizes");
    }

    pub fn wait_for(&self, what: &str, condition: impl Fn(&vt100::Screen) -> bool) {
        self.wait_within(TIMEOUT, what, condition);
    }

    pub fn wait_within(
        &self,
        limit: Duration,
        what: &str,
        condition: impl Fn(&vt100::Screen) -> bool,
    ) {
        let deadline = Instant::now() + limit;
        while !condition(lock(&self.screen).screen()) {
            if Instant::now() >= deadline {
                let state = self.program_state();
                let contents = lock(&self.screen).screen().contents();
                panic!("timed out waiting for {what}:\n{contents}\n{state}");
            }
            thread::sleep(Duration::from_millis(5));
        }
    }

    /// What the program is doing, to explain why a wait timed out.
    fn program_state(&self) -> String {
        let Some(pid) = self.child.process_id().map(|pid| pid.to_string()) else {
            return "no PID".into();
        };
        let output = |program: &str, args: &[&str]| match Command::new(program).args(args).output()
        {
            Ok(output) => String::from_utf8_lossy(&output.stdout).into_owned(),
            Err(error) => format!("{program}: {error}"),
        };
        let mut state = output("ps", &["-o", "pid,stat,time,command", "-p", &pid]);
        if cfg!(target_os = "macos") {
            // The stack of every thread.
            state += &output("sample", &[&pid, "1", "-mayDie", "-file", "/dev/stdout"]);
        }
        state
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
        // Not `wait`, which may take forever: macOS doesn't let a program end
        // before its output was read.
        let deadline = Instant::now() + TIMEOUT;
        while matches!(self.child.try_wait(), Ok(None)) {
            if Instant::now() >= deadline {
                eprintln!("program was killed but did not end");
                break;
            }
            thread::sleep(Duration::from_millis(5));
        }
    }
}

/// Also works after a panic in another thread, so that one failure doesn't
/// cause a second one that hides it.
fn lock(screen: &Mutex<vt100::Parser>) -> MutexGuard<'_, vt100::Parser> {
    screen.lock().unwrap_or_else(PoisonError::into_inner)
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
