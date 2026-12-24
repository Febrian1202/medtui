//! Ownership of the terminal's modes: raw mode, alternate screen, and cursor.

use std::{
    io,
    mem::ManuallyDrop,
    panic, process,
    sync::atomic::{AtomicBool, Ordering},
};

use crossterm::{
    cursor, execute,
    terminal::{self, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{DefaultTerminal, Terminal, backend::CrosstermBackend};

/// Whether the terminal still has to be restored. Leaving the alternate screen
/// twice would move the cursor back over a panic message, so restoring must
/// happen exactly once, no matter which thread gets there first.
static ACTIVE: AtomicBool = AtomicBool::new(false);

/// Puts the terminal in full-screen mode and restores it when dropped.
#[derive(Debug)]
pub struct TerminalSession {
    /// Never dropped. Ratatui would show the cursor again, which [`restore`]
    /// already does, and panic if the terminal is gone. The panic can't be
    /// reported either, so medtui would abort without stopping FFmpeg.
    terminal: ManuallyDrop<DefaultTerminal>,
}

impl TerminalSession {
    /// Switches the terminal to raw mode and the alternate screen.
    ///
    /// Also installs a panic hook that restores the terminal before the panic
    /// is reported, so install other hooks first.
    ///
    /// # Errors
    ///
    /// Fails if the terminal rejects a mode change. Modes that were already
    /// changed are restored.
    pub fn start() -> io::Result<Self> {
        let previous_hook = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            restore();
            previous_hook(info);
        }));

        ACTIVE.store(true, Ordering::SeqCst);
        enter().inspect_err(|_| restore())
    }

    /// The terminal to draw on.
    pub fn terminal(&mut self) -> &mut DefaultTerminal {
        &mut self.terminal
    }
}

impl Drop for TerminalSession {
    fn drop(&mut self) {
        restore();
    }
}

fn enter() -> io::Result<TerminalSession> {
    terminal::enable_raw_mode()?;
    execute!(io::stdout(), EnterAlternateScreen)?;
    let terminal = Terminal::new(CrosstermBackend::new(io::stdout()))?;
    Ok(TerminalSession {
        terminal: ManuallyDrop::new(terminal),
    })
}

/// Ends the process while another thread is stuck writing to the terminal.
///
/// Leaving the alternate screen is a write too, so that has to be skipped.
pub(crate) fn exit_without_drawing(code: u8) -> ! {
    // On Windows, the console may block this as well, and it is closing anyway.
    #[cfg(unix)]
    let _ = terminal::disable_raw_mode();
    process::exit(code.into());
}

/// Undoes every mode change. Does nothing if that already happened.
fn restore() {
    if !ACTIVE.swap(false, Ordering::SeqCst) {
        return;
    }
    // Each step is tried even if the other fails. Nobody is left to handle an
    // error here: the program is exiting or already panicking.
    let _ = terminal::disable_raw_mode();
    let _ = execute!(io::stdout(), LeaveAlternateScreen, cursor::Show);
}
