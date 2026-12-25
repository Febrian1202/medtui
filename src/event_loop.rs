//! The UI loop: draws a frame, then waits for input or a worker event.

use std::{
    error::Error,
    future::ready,
    io,
    pin::{Pin, pin},
};

use anyhow::{Context, bail};
use crossterm::event::Event;
use ratatui::{Terminal, backend::Backend};
use tokio::sync::mpsc;
use tokio_stream::{Stream, StreamExt};

use crate::{
    app::App,
    start::Start,
    ui,
    worker::{Command, Worker},
};

/// How many events may share a frame. Drawing takes longer than handling a key, so
/// a frame for each would fall behind a burst. The limit keeps the screen moving.
const BURST: usize = 64;

/// Runs until the user quits.
///
/// Only draws and moves messages, never does I/O beyond the terminal itself.
///
/// # Errors
///
/// Fails if the terminal stops working or if the worker ends. Both also happen
/// when medtui is asked to stop, which only the worker knows.
pub(crate) async fn run<B>(
    terminal: &mut Terminal<B>,
    input: impl Stream<Item = io::Result<Event>>,
    worker: &mut Worker,
    start: Start,
) -> anyhow::Result<()>
where
    B: Backend,
    B::Error: Error + Send + Sync + 'static,
{
    let mut input = pin!(input);
    let mut app = App::new(terminal.size()?, start);
    send(&worker.commands, app.open_start_folder())?;

    while !app.should_quit() {
        terminal.draw(|frame| {
            app.set_viewport(frame.area().as_size());
            ui::draw(frame, &app);
        })?;
        let wanted = app.browser().wanted(ui::visible_rows(&app));
        worker.wanted.send_if_modified(|current| {
            let is_new = *current != wanted;
            *current = wanted;
            is_new
        });

        tokio::select! {
            event = input.next() => {
                handle_burst(event, input.as_mut(), &mut app, &worker.commands).await?;
            }
            event = worker.events.recv() => match event {
                Some(event) => app.handle_worker_event(event),
                None => bail!("worker berhenti tiba-tiba"),
            },
        }
    }
    Ok(())
}

/// Handles `event` and those that are already waiting behind it.
async fn handle_burst(
    event: Option<io::Result<Event>>,
    mut input: Pin<&mut impl Stream<Item = io::Result<Event>>>,
    app: &mut App,
    commands: &mpsc::Sender<Command>,
) -> anyhow::Result<()> {
    handle(event, app, commands)?;
    for _ in 1..BURST {
        if app.should_quit() {
            break;
        }
        // Nothing is read that isn't handled too, so no key is ever lost.
        tokio::select! {
            biased;
            event = input.next() => handle(event, app, commands)?,
            () = ready(()) => break,
        }
    }
    Ok(())
}

fn handle(
    event: Option<io::Result<Event>>,
    app: &mut App,
    commands: &mpsc::Sender<Command>,
) -> anyhow::Result<()> {
    let Some(event) = event else {
        bail!("input terminal tertutup");
    };
    let event = event.context("gagal membaca input")?;
    send(commands, app.handle_terminal_event(&event))
}

/// Never blocks. A key press causes one command at most, however many jobs it is
/// about, and the worker takes them much faster than anyone types.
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
    use std::task::{self, Poll};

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

    /// A key that isn't there yet when the loop first looks for it.
    struct Later {
        key: Option<KeyCode>,
        was_polled: bool,
    }

    fn later(code: KeyCode) -> Later {
        Later {
            key: Some(code),
            was_polled: false,
        }
    }

    impl Stream for Later {
        type Item = io::Result<Event>;

        fn poll_next(
            mut self: Pin<&mut Self>,
            context: &mut task::Context<'_>,
        ) -> Poll<Option<Self::Item>> {
            if self.was_polled {
                return Poll::Ready(self.key.take().map(key));
            }
            self.was_polled = true;
            context.waker().wake_by_ref();
            Poll::Pending
        }
    }

    fn start() -> Start {
        Start {
            folder: std::env::current_dir().expect("there is a current folder"),
            marked: Vec::new(),
            problems: Vec::new(),
        }
    }

    /// A worker that nobody asks to stop.
    fn worker() -> Worker {
        Worker::spawn_with(|| Ok(std::future::pending())).expect("worker thread starts")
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
        let mut worker = worker();
        let input = tokio_stream::iter([key(KeyCode::Tab)]).chain(later(KeyCode::Char('q')));

        // Input stays open after `q`, so only the quit key can end the loop.
        let result = block_on(run(
            &mut terminal,
            input.chain(pending()),
            &mut worker,
            start(),
        ));

        result.expect("loop ends normally");
        let screen = terminal.backend().to_string();
        assert!(screen.contains("┏ Pengaturan"), "{screen}");
        worker.stop();
    }

    #[test]
    fn keys_that_are_already_waiting_share_a_frame() {
        let mut terminal = terminal();
        let mut worker = worker();
        // An odd number, so the focus moves only if none of them is lost.
        let tabs = (0..301).map(|_| key(KeyCode::Tab));
        let input = tokio_stream::iter(tabs).chain(later(KeyCode::Char('q')));

        let result = block_on(run(
            &mut terminal,
            input.chain(pending()),
            &mut worker,
            start(),
        ));

        result.expect("loop ends normally");
        let screen = terminal.backend().to_string();
        assert!(screen.contains("┏ Pengaturan"), "{screen}");
        let frames = terminal.get_frame().count();
        assert!(frames < 20, "{frames} frames");
        worker.stop();
    }

    #[test]
    fn closed_input_ends_the_loop_with_an_error() {
        let mut worker = worker();
        let result = block_on(run(
            &mut terminal(),
            tokio_stream::empty(),
            &mut worker,
            start(),
        ));
        let error = result.expect_err("nobody can quit without input");
        assert!(error.to_string().contains("input"), "{error}");
        worker.stop();
    }

    #[test]
    fn dead_worker_ends_the_loop_with_an_error() {
        let mut worker = worker();
        let (closed, events) = mpsc::channel::<worker::Event>(1);
        drop(closed);
        worker.events = events;

        let result = block_on(run(&mut terminal(), pending(), &mut worker, start()));

        let error = result.expect_err("the UI is useless without its worker");
        assert!(error.to_string().contains("worker"), "{error}");
        worker.stop();
    }
}
