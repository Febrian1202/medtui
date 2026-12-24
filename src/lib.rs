//! Terminal UI for compressing videos and converting images locally.

mod app;
mod browser;
mod details;
mod event_loop;
mod format;
pub mod headless;
mod inspector;
mod media;
mod messages;
mod picture;
mod process;
mod queue;
mod start;
mod stop;
pub mod terminal;
mod text;
mod ui;
mod video;
mod worker;

use std::{
    io::{self, IsTerminal},
    path::PathBuf,
    process::ExitCode,
    time::Duration,
};

use anyhow::{Context, ensure};
use crossterm::event::EventStream;
use tokio::runtime;

use crate::{terminal::TerminalSession, worker::Worker};

/// How long the worker may take to notice why the terminal broke.
const CAUSE_LIMIT: Duration = Duration::from_millis(500);

/// Opens the TUI and runs it until the user quits or the system asks it to stop.
///
/// One folder in `paths` is opened. Files are marked instead. Without paths the
/// current folder is shown.
///
/// Returns the exit code for the process.
///
/// # Errors
///
/// Fails if none of the `paths` can be used, if there is no interactive
/// terminal, if the terminal stops accepting input or output, or if the worker
/// thread dies.
pub fn run(paths: &[PathBuf]) -> anyhow::Result<ExitCode> {
    // Its errors are printed before the terminal is taken over.
    let start = start::resolve(paths)?;
    ensure!(
        io::stdout().is_terminal(),
        "medtui butuh terminal interaktif, tetapi outputnya dialihkan"
    );
    let runtime = runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .context("gagal menyiapkan UI loop")?;
    let mut worker = Worker::spawn().context("gagal menjalankan worker")?;
    let mut session = TerminalSession::start().context("gagal menyiapkan terminal")?;

    let result = runtime.block_on(async {
        let result =
            event_loop::run(session.terminal(), EventStream::new(), &mut worker, start).await;
        if result.is_err() {
            // A closing terminal breaks the UI, perhaps before the worker hears
            // about it. Once told to stop, it would never learn the cause.
            worker.ended_within(CAUSE_LIMIT).await;
        }
        result
    });

    // Restore first, so the shell is usable even if the worker stops slowly.
    drop(session);
    match (worker.stop(), result) {
        (Some(reason), _) => Ok(reason.exit_code()),
        (None, result) => result.map(|()| ExitCode::SUCCESS),
    }
}
