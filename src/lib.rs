//! Terminal UI for compressing videos and converting images locally.

mod app;
mod event_loop;
mod format;
pub mod headless;
pub mod terminal;
mod ui;
mod video;
mod worker;

use std::io::{self, IsTerminal};

use anyhow::{Context, ensure};
use crossterm::event::EventStream;
use tokio::runtime;

use crate::{terminal::TerminalSession, worker::Worker};

/// Opens the TUI and runs it until the user quits.
///
/// # Errors
///
/// Fails if there is no interactive terminal, if the terminal stops accepting
/// input or output, or if the worker thread dies.
pub fn run() -> anyhow::Result<()> {
    ensure!(
        io::stdout().is_terminal(),
        "medtui butuh terminal interaktif, tetapi outputnya dialihkan"
    );
    let runtime = runtime::Builder::new_current_thread()
        .build()
        .context("gagal menyiapkan UI loop")?;
    let mut worker = Worker::spawn().context("gagal menjalankan worker")?;
    let mut session = TerminalSession::start().context("gagal menyiapkan terminal")?;

    let result = runtime.block_on(event_loop::run(
        session.terminal(),
        EventStream::new(),
        &mut worker,
    ));

    // Restore first, so the shell is usable even if the worker stops slowly.
    drop(session);
    worker.stop();
    result
}
