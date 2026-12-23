//! The UI loop: draws a frame, then waits for input or a worker event.

use std::{error::Error, io, pin::pin};

use anyhow::{Context, bail};
use crossterm::event::Event;
use ratatui::{Terminal, backend::Backend};
use tokio_stream::{Stream, StreamExt};

use crate::{
    app::App,
    ui,
    worker::{Command, Worker},
};

/// Runs until the user quits. Only draws and moves messages, never does I/O
/// beyond the terminal itself.
pub(crate) async fn run<B>(
    terminal: &mut Terminal<B>,
    input: impl Stream<Item = io::Result<Event>>,
    worker: &mut Worker,
) -> anyhow::Result<()>
where
    B: Backend,
    B::Error: Error + Send + Sync + 'static,
{
    let mut input = pin!(input);
    let mut app = App::new(terminal.size()?);
    worker
        .commands
        .try_send(Command::LocateFolder)
        .context("worker tidak menerima perintah")?;

    while !app.should_quit() {
        terminal.draw(|frame| {
            app.set_viewport(frame.area().as_size());
            ui::draw(frame, &app);
        })?;

        tokio::select! {
            event = input.next() => match event {
                Some(event) => app.handle_terminal_event(&event.context("gagal membaca input")?),
                None => bail!("input terminal tertutup"),
            },
            event = worker.events.recv() => match event {
                Some(event) => app.handle_worker_event(event),
                None => bail!("worker berhenti tiba-tiba"),
            },
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use ratatui::backend::TestBackend;
    use tokio::sync::mpsc;
    use tokio_stream::pending;

    use super::*;
    use crate::worker;

    fn terminal() -> Terminal<TestBackend> {
        Terminal::new(TestBackend::new(80, 24)).expect("infallible")
    }

    fn key(code: KeyCode) -> io::Result<Event> {
        Ok(Event::Key(KeyEvent::new(code, KeyModifiers::NONE)))
    }

    fn block_on<F: Future>(future: F) -> F::Output {
        tokio::runtime::Builder::new_current_thread()
            .build()
            .expect("runtime starts")
            .block_on(future)
    }

    #[test]
    fn redraws_after_input_and_stops_on_quit() {
        let mut terminal = terminal();
        let mut worker = Worker::spawn().expect("worker thread starts");
        let input = tokio_stream::iter([key(KeyCode::Tab), key(KeyCode::Char('q'))]);

        // Input stays open after `q`, so only the quit key can end the loop.
        let result = block_on(run(&mut terminal, input.chain(pending()), &mut worker));

        result.expect("loop ends normally");
        let screen = terminal.backend().to_string();
        assert!(screen.contains("┏ Pengaturan"), "{screen}");
        worker.stop();
    }

    #[test]
    fn closed_input_ends_the_loop_with_an_error() {
        let mut worker = Worker::spawn().expect("worker thread starts");
        let result = block_on(run(&mut terminal(), tokio_stream::empty(), &mut worker));
        let error = result.expect_err("nobody can quit without input");
        assert!(error.to_string().contains("input"), "{error}");
        worker.stop();
    }

    #[test]
    fn dead_worker_ends_the_loop_with_an_error() {
        let mut worker = Worker::spawn().expect("worker thread starts");
        let (closed, events) = mpsc::channel::<worker::Event>(1);
        drop(closed);
        worker.events = events;

        let result = block_on(run(&mut terminal(), pending(), &mut worker));

        let error = result.expect_err("the UI is useless without its worker");
        assert!(error.to_string().contains("worker"), "{error}");
        worker.stop();
    }
}
