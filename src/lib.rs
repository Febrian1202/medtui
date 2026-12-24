//! Terminal UI for compressing videos and converting images locally.

mod app;
mod browser;
mod event_loop;
mod format;
pub mod headless;
mod media;
mod messages;
mod process;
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
};

use anyhow::{Context, ensure};
use crossterm::event::EventStream;
use tokio::runtime;

use crate::{
    stop::{StopReason, StopRequests},
    terminal::TerminalSession,
    worker::Worker,
};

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
        .enable_io()
        .build()
        .context("gagal menyiapkan UI loop")?;
    let mut worker = Worker::spawn().context("gagal menjalankan worker")?;
    let mut session = TerminalSession::start().context("gagal menyiapkan terminal")?;

    let result = runtime.block_on(async {
        let mut stop = StopRequests::listen().context("gagal memantau sinyal")?;
        event_loop::run(
            session.terminal(),
            EventStream::new(),
            &mut worker,
            stop.recv(),
            start,
        )
        .await
    });

    // Restore first, so the shell is usable even if the worker stops slowly.
    drop(session);
    worker.stop();
    Ok(result?.map_or(ExitCode::SUCCESS, StopReason::exit_code))
}
