//! The UI loop: draws a frame, then waits for input or a worker event.

use std::{error::Error, io, pin::pin};

use anyhow::{Context, bail};
use crossterm::event::Event;
use ratatui::{Terminal, backend::Backend};
use tokio::sync::mpsc;
use tokio_stream::{Stream, StreamExt};

use crate::{
    app::App,
    start::Start,
    stop::StopReason,
    ui,
    worker::{Command, Worker},
};

/// Runs until the user quits, or until `stop` resolves, which is then returned.
///
/// Only draws and moves messages, never does I/O beyond the terminal itself.
pub(crate) async fn run<B>(
    terminal: &mut Terminal<B>,
    input: impl Stream<Item = io::Result<Event>>,
    worker: &mut Worker,
    stop: impl Future<Output = StopReason>,
    start: Start,
) -> anyhow::Result<Option<StopReason>>
where
    B: Backend,
    B::Error: Error + Send + Sync + 'static,
{
    let mut input = pin!(input);
    let mut stop = pin!(stop);
    let mut app = App::new(terminal.size()?, start);
    send(&worker.commands, app.open_start_folder())?;

    while !app.should_quit() {
        terminal.draw(|frame| {
            app.set_viewport(frame.area().as_size());
            ui::draw(frame, &app);
        })?;

        tokio::select! {
            // A closing terminal also breaks the input, so look for the cause first.
            biased;
            reason = &mut stop => return Ok(Some(reason)),
            event = input.next() => match event {
                Some(event) => {
                    let event = event.context("gagal membaca input")?;
                    send(&worker.commands, app.handle_terminal_event(&event))?;
                }
                None => bail!("input terminal tertutup"),
            },
            event = worker.events.recv() => match event {
                Some(event) => app.handle_worker_event(event),
                None => bail!("worker berhenti tiba-tiba"),
            },
        }
    }
    Ok(None)
}

/// Never blocks. The app has one request pending at most, so there is room.
fn send(commands: &mpsc::Sender<Command>, command: Option<Command>) -> anyhow::Result<()> {
    if let Some(command) = command {
        commands
            .try_send(command)
            .context("worker tidak menerima perintah")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use ratatui::backend::TestBackend;
    use tokio_stream::pending;

    use super::*;
    use crate::worker;

    fn terminal() -> Terminal<TestBackend> {
        Terminal::new(TestBackend::new(80, 24)).expect("infallible")
    }

    fn key(code: KeyCode) -> io::Result<Event> {
        Ok(Event::Key(KeyEvent::new(code, KeyModifiers::NONE)))
    }

    fn start() -> Start {
        Start {
            folder: std::env::current_dir().expect("there is a current folder"),
            marked: Vec::new(),
            problems: Vec::new(),
        }
    }

    fn never() -> impl Future<Output = StopReason> {
        std::future::pending()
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
        let result = block_on(run(
            &mut terminal,
            input.chain(pending()),
            &mut worker,
            never(),
            start(),
        ));

        assert_eq!(result.expect("loop ends normally"), None);
        let screen = terminal.backend().to_string();
        assert!(screen.contains("┏ Pengaturan"), "{screen}");
        worker.stop();
    }

    #[test]
    fn stop_request_wins_over_the_input_it_breaks() {
        let mut worker = Worker::spawn().expect("worker thread starts");
        let stop = std::future::ready(StopReason::Hangup);

        let result = block_on(run(
            &mut terminal(),
            tokio_stream::empty(),
            &mut worker,
            stop,
            start(),
        ));

        let reason = result.expect("stopping is not an error");
        assert_eq!(reason, Some(StopReason::Hangup));
        worker.stop();
    }

    #[test]
    fn closed_input_ends_the_loop_with_an_error() {
        let mut worker = Worker::spawn().expect("worker thread starts");
        let result = block_on(run(
            &mut terminal(),
            tokio_stream::empty(),
            &mut worker,
            never(),
            start(),
        ));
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

        let result = block_on(run(
            &mut terminal(),
            pending(),
            &mut worker,
            never(),
            start(),
        ));

        let error = result.expect_err("the UI is useless without its worker");
        assert!(error.to_string().contains("worker"), "{error}");
        worker.stop();
    }
}
