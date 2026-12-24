//! Requests from outside to stop: `Ctrl+C`, a closing terminal, or a shutdown.

use std::{io, process::ExitCode};

/// Why medtui has to stop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StopReason {
    /// `Ctrl+C`, unless raw mode turns it into a key press.
    Interrupt,
    /// The terminal was closed.
    Hangup,
    /// Another program, or the system shutting down, asked medtui to exit.
    Terminate,
}

impl StopReason {
    /// 128 plus the number of the Unix signal, as shells do.
    pub(crate) fn code(self) -> u8 {
        match self {
            Self::Interrupt => 130,
            Self::Hangup => 129,
            Self::Terminate => 143,
        }
    }

    pub(crate) fn exit_code(self) -> ExitCode {
        ExitCode::from(self.code())
    }
}

/// Receives stop requests instead of letting them end the process at once.
#[derive(Debug)]
pub(crate) struct StopRequests(platform::Listeners);

impl StopRequests {
    /// Starts listening. Must be called inside a Tokio runtime with I/O enabled.
    ///
    /// From here on, medtui only stops if someone acts on [`Self::recv`].
    pub(crate) fn listen() -> io::Result<Self> {
        platform::Listeners::new().map(Self)
    }

    /// Waits for the next request. No request is lost if this is cancelled.
    pub(crate) async fn recv(&mut self) -> StopReason {
        self.0.recv().await
    }
}

#[cfg(unix)]
mod platform {
    use std::{future, io, mem::MaybeUninit, ptr};

    use nix::libc;
    use tokio::signal::unix::{Signal, SignalKind, signal};

    use super::StopReason;

    #[derive(Debug)]
    pub(super) struct Listeners {
        interrupt: Option<Signal>,
        hangup: Option<Signal>,
        terminate: Option<Signal>,
    }

    impl Listeners {
        pub(super) fn new() -> io::Result<Self> {
            Ok(Self {
                interrupt: listen(SignalKind::interrupt())?,
                hangup: listen(SignalKind::hangup())?,
                terminate: listen(SignalKind::terminate())?,
            })
        }

        pub(super) async fn recv(&mut self) -> StopReason {
            tokio::select! {
                () = next(&mut self.interrupt) => StopReason::Interrupt,
                () = next(&mut self.hangup) => StopReason::Hangup,
                () = next(&mut self.terminate) => StopReason::Terminate,
            }
        }
    }

    /// Returns `None` if whoever started medtui wants the signal to be ignored.
    /// `nohup` relies on that to keep a job running without its terminal.
    fn listen(kind: SignalKind) -> io::Result<Option<Signal>> {
        if is_ignored(kind)? {
            return Ok(None);
        }
        signal(kind).map(Some)
    }

    #[expect(unsafe_code, reason = "there is no safe way to only query a signal")]
    fn is_ignored(kind: SignalKind) -> io::Result<bool> {
        let mut action = MaybeUninit::<libc::sigaction>::uninit();
        // SAFETY: a null `act` changes nothing, and `oldact` points to writable
        // memory of the right type.
        let result =
            unsafe { libc::sigaction(kind.as_raw_value(), ptr::null(), action.as_mut_ptr()) };
        if result != 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: `sigaction` succeeded, so it filled in the struct.
        let action = unsafe { action.assume_init() };
        Ok(action.sa_sigaction == libc::SIG_IGN)
    }

    async fn next(signal: &mut Option<Signal>) {
        if let Some(signal) = signal
            && signal.recv().await.is_some()
        {
            return;
        }
        future::pending().await
    }
}

#[cfg(windows)]
mod platform {
    use std::io;

    use tokio::signal::windows::{
        CtrlBreak, CtrlC, CtrlClose, CtrlLogoff, CtrlShutdown, ctrl_break, ctrl_c, ctrl_close,
        ctrl_logoff, ctrl_shutdown,
    };

    use super::StopReason;

    /// Windows ends the process about five seconds after the last three.
    #[derive(Debug)]
    pub(super) struct Listeners {
        c: CtrlC,
        break_key: CtrlBreak,
        close: CtrlClose,
        logoff: CtrlLogoff,
        shutdown: CtrlShutdown,
    }

    impl Listeners {
        pub(super) fn new() -> io::Result<Self> {
            Ok(Self {
                c: ctrl_c()?,
                break_key: ctrl_break()?,
                close: ctrl_close()?,
                logoff: ctrl_logoff()?,
                shutdown: ctrl_shutdown()?,
            })
        }

        pub(super) async fn recv(&mut self) -> StopReason {
            tokio::select! {
                _ = self.c.recv() => StopReason::Interrupt,
                _ = self.break_key.recv() => StopReason::Interrupt,
                _ = self.close.recv() => StopReason::Hangup,
                _ = self.logoff.recv() => StopReason::Terminate,
                _ = self.shutdown.recv() => StopReason::Terminate,
            }
        }
    }
}
