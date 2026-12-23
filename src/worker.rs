//! Background thread that performs all I/O on behalf of the UI.

use std::{
    env, io,
    path::Path,
    thread::{self, JoinHandle},
};

use tokio::{runtime, sync::mpsc};

const CHANNEL_CAPACITY: usize = 64;

/// A request from the UI to the worker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Command {
    /// Look up the working directory.
    LocateFolder,
}

/// A result from the worker to the UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Event {
    /// The working directory, shortened for display.
    FolderLocated(String),
}

/// The UI's end of the worker's channels.
#[derive(Debug)]
pub(crate) struct Worker {
    pub(crate) commands: mpsc::Sender<Command>,
    pub(crate) events: mpsc::Receiver<Event>,
    thread: JoinHandle<()>,
}

impl Worker {
    pub(crate) fn spawn() -> io::Result<Self> {
        let (commands, command_rx) = mpsc::channel(CHANNEL_CAPACITY);
        let (event_tx, events) = mpsc::channel(CHANNEL_CAPACITY);
        let runtime = runtime::Builder::new_current_thread().build()?;
        let thread = thread::Builder::new()
            .name("medtui-worker".into())
            .spawn(move || {
                #[cfg(target_os = "macos")]
                crate::process::kill_orphans();
                runtime.block_on(serve(command_rx, event_tx));
            })?;
        Ok(Self {
            commands,
            events,
            thread,
        })
    }

    /// Closes the command channel and waits for the thread to finish.
    pub(crate) fn stop(self) {
        let Self {
            commands,
            events,
            thread,
        } = self;
        drop(commands);
        drop(events);
        // A panic in the worker was already reported by the panic hook.
        let _ = thread.join();
    }
}

/// Runs until the UI closes its end of either channel.
async fn serve(mut commands: mpsc::Receiver<Command>, events: mpsc::Sender<Event>) {
    while let Some(command) = commands.recv().await {
        let event = match command {
            Command::LocateFolder => Event::FolderLocated(locate_folder()),
        };
        if events.send(event).await.is_err() {
            break;
        }
    }
}

fn locate_folder() -> String {
    match env::current_dir() {
        Ok(path) => folder_label(&path, env::home_dir().as_deref()),
        Err(_) => "folder tidak terbaca".into(),
    }
}

/// Shortens the home directory to `~`.
fn folder_label(path: &Path, home: Option<&Path>) -> String {
    let inside_home = home
        .filter(|home| !home.as_os_str().is_empty())
        .and_then(|home| path.strip_prefix(home).ok());
    match inside_home {
        Some(rest) if rest.as_os_str().is_empty() => "~".into(),
        Some(rest) => Path::new("~").join(rest).display().to_string(),
        None => path.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worker_answers_over_the_event_channel() {
        let mut worker = Worker::spawn().expect("worker thread starts");
        worker
            .commands
            .blocking_send(Command::LocateFolder)
            .expect("worker accepts commands");
        let Some(Event::FolderLocated(label)) = worker.events.blocking_recv() else {
            panic!("worker stopped without answering");
        };
        // Cargo runs unit tests from the package root.
        let package = Path::new(env!("CARGO_MANIFEST_DIR"));
        let name = package.file_name().expect("package root has a name");
        assert!(label.ends_with(&*name.to_string_lossy()), "{label}");
        worker.stop();
    }

    #[test]
    fn home_is_shortened_to_a_tilde() {
        let home = Path::new("base").join("ana");
        let inside = home.join("Videos").join("raw");
        let expected = Path::new("~").join("Videos").join("raw");
        assert_eq!(
            folder_label(&inside, Some(&home)),
            expected.display().to_string()
        );
        assert_eq!(folder_label(&home, Some(&home)), "~");
    }

    #[test]
    fn folder_outside_home_is_shown_in_full() {
        let home = Path::new("base").join("ana");
        let sibling = Path::new("base").join("anabel");
        assert_eq!(
            folder_label(&sibling, Some(&home)),
            sibling.display().to_string()
        );
        assert_eq!(folder_label(&sibling, None), sibling.display().to_string());
    }
}
