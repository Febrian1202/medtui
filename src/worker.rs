//! Background thread that performs all I/O on behalf of the UI.
//!
//! It also receives the requests to stop medtui. The UI thread can't: a terminal
//! may hold back output for as long as it likes, and drawing blocks until then.

use std::{
    collections::VecDeque,
    env,
    ffi::OsString,
    fs, io,
    ops::ControlFlow,
    panic,
    path::{Path, PathBuf},
    pin::pin,
    sync::mpsc as sync_mpsc,
    thread,
    time::Duration,
};

use tokio::{
    runtime,
    sync::{mpsc, oneshot, watch},
    task::{JoinError, JoinHandle, JoinSet},
};

use crate::{
    details::Inspected,
    inspector::{Inspector, Wanted},
    media::MediaKind,
    queue::{JobId, JobStatus, Outcome},
    stop::{StopReason, StopRequests},
    terminal, text,
    video::{
        self,
        job::{Job, reserve_output},
        output::{OutputName, ReservedNames},
    },
};

const CHANNEL_CAPACITY: usize = 64;

/// How long the UI may take to end once medtui was asked to stop. Windows ends
/// the process five seconds after its terminal was closed.
const UI_LIMIT: Duration = Duration::from_secs(1);

/// A request from the UI to the worker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Command {
    /// List a folder, given as an absolute path.
    OpenFolder(PathBuf),
    /// Compress videos, one after another. They come after those of earlier
    /// commands.
    Compress(Vec<(JobId, PathBuf)>),
    /// Stop a job, or don't start it. Does nothing if it is already over.
    Cancel(JobId),
    /// Like [`Command::Cancel`], for every job that isn't over yet.
    CancelAll,
}

/// A result from the worker to the UI.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Event {
    /// The answer to [`Command::OpenFolder`].
    FolderOpened(Listing),
    /// The details of a file in [`Worker::wanted`].
    FileInspected(PathBuf, Inspected),
    /// The answer to [`Command::Compress`]: where each result will go, unless
    /// another program takes the name first.
    OutputsReserved(Vec<(JobId, PathBuf)>),
    /// It is the job's turn. Not sent if it is cancelled before that.
    JobStarted(JobId),
    /// Replaces what was known about a job.
    JobUpdated(JobId, JobStatus),
    /// The last event of every job.
    JobFinished(JobId, Outcome),
}

/// What the worker found in a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Listing {
    pub(crate) folder: PathBuf,
    /// The folder, shortened and made safe for display.
    pub(crate) label: String,
    /// Folders, then media files. An error is a message for the user.
    pub(crate) entries: Result<Vec<Entry>, String>,
}

/// One thing in a folder that the browser shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Entry {
    pub(crate) name: OsString,
    pub(crate) kind: EntryKind,
    /// In bytes. `None` for folders, or if it can't be read.
    pub(crate) size: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EntryKind {
    Folder,
    Media(MediaKind),
}

/// The UI's end of the worker's channels.
///
/// The channel for events closes when medtui has to stop. [`Self::stop`] then
/// tells why. Dropping the worker stops it too, so that a panic in the UI leaves
/// nothing behind either.
#[derive(Debug)]
pub(crate) struct Worker {
    pub(crate) commands: mpsc::Sender<Command>,
    /// A new value replaces the old one, so scrolling past files leaves no work
    /// behind.
    pub(crate) wanted: watch::Sender<Wanted>,
    pub(crate) events: mpsc::Receiver<Event>,
    /// Both are `None` once the thread was stopped.
    ui: Option<sync_mpsc::Sender<()>>,
    thread: Option<thread::JoinHandle<Option<StopReason>>>,
}

impl Worker {
    pub(crate) fn spawn() -> io::Result<Self> {
        Self::spawn_with(|| {
            let mut requests = StopRequests::listen()?;
            Ok(async move { requests.recv().await })
        })
    }

    /// `listen` returns what resolves when medtui has to stop.
    pub(crate) fn spawn_with<S>(listen: impl FnOnce() -> io::Result<S>) -> io::Result<Self>
    where
        S: Future<Output = StopReason> + Send + 'static,
    {
        let (commands, command_rx) = mpsc::channel(CHANNEL_CAPACITY);
        let (event_tx, events) = mpsc::channel(CHANNEL_CAPACITY);
        let (wanted, wanted_rx) = watch::channel(Wanted::default());
        let (ui, ui_ended) = sync_mpsc::channel();
        let runtime = runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let stop = {
            let _context = runtime.enter();
            listen()?
        };
        let thread = thread::Builder::new()
            .name("medtui-worker".into())
            .spawn(move || {
                #[cfg(target_os = "macos")]
                crate::process::kill_orphans();
                let reason = runtime.block_on(serve(command_rx, wanted_rx, event_tx, stop));
                // Waiting for a slow disk to list a folder would be pointless.
                runtime.shutdown_background();
                if let Some(reason) = reason {
                    // Nothing is ever sent. FFmpeg is gone, so all that is left
                    // is to not let a blocked terminal keep medtui alive.
                    let ended = ui_ended.recv_timeout(UI_LIMIT);
                    if ended == Err(sync_mpsc::RecvTimeoutError::Timeout) {
                        terminal::exit_without_drawing(reason.code());
                    }
                }
                reason
            })?;
        Ok(Self {
            commands,
            wanted,
            events,
            ui: Some(ui),
            thread: Some(thread),
        })
    }

    /// Waits at most `limit` for the worker to end by itself.
    pub(crate) async fn ended_within(&mut self, limit: Duration) {
        let ended = async { while self.events.recv().await.is_some() {} };
        // Both outcomes are fine: whoever calls this stops the worker next.
        let _ = tokio::time::timeout(limit, ended).await;
    }

    /// Cancels every job and waits until nothing of them is left.
    ///
    /// Returns why medtui was asked to stop, if it was.
    pub(crate) fn stop(mut self) -> Option<StopReason> {
        self.shut_down()
    }

    fn shut_down(&mut self) -> Option<StopReason> {
        let thread = self.thread.take()?;
        // The worker ends when the last sender is gone.
        self.commands = mpsc::channel(1).0;
        self.events.close();
        // Tells the thread that the UI has ended.
        self.ui = None;
        // A panic in the worker was already reported by the panic hook.
        thread.join().ok().flatten()
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.shut_down();
    }
}

/// Runs until the UI closes its end of either channel, or until `stop` resolves,
/// which is then returned. Either way, no job is left when this returns.
///
/// Never waits for the UI or a disk without also listening to `stop`.
async fn serve(
    mut commands: mpsc::Receiver<Command>,
    mut wanted: watch::Receiver<Wanted>,
    events: mpsc::Sender<Event>,
    stop: impl Future<Output = StopReason>,
) -> Option<StopReason> {
    let mut stop = pin!(stop);
    let mut listings = JoinSet::new();
    let mut inspector = Inspector::default();
    let mut jobs = Jobs::default();

    let reason = loop {
        // Whatever the queue has to say comes first. Sending it listens to `stop`.
        let event = match jobs.advance(&events) {
            Some(event) => event,
            None => tokio::select! {
                biased;
                reason = &mut stop => break Some(reason),
                command = commands.recv() => match command {
                    None => break None,
                    Some(Command::OpenFolder(folder)) => {
                        listings.spawn_blocking(move || open_folder(folder));
                        continue;
                    }
                    Some(Command::Compress(sources)) => Event::OutputsReserved(jobs.add(sources)),
                    Some(Command::Cancel(id)) => {
                        jobs.cancel(id);
                        continue;
                    }
                    Some(Command::CancelAll) => {
                        jobs.cancel_all();
                        continue;
                    }
                },
                Ok(()) = wanted.changed() => {
                    let wanted = wanted.borrow_and_update().clone();
                    inspector.want(wanted);
                    continue;
                }
                Some(listing) = listings.join_next() => Event::FolderOpened(returned(listing)),
                Some((id, outcome)) = jobs.finished() => Event::JobFinished(id, outcome),
                Some((file, inspected)) = inspector.next() => {
                    Event::FileInspected(file, inspected)
                }
            },
        };
        tokio::select! {
            biased;
            reason = &mut stop => break Some(reason),
            sent = events.send(event) => if sent.is_err() {
                break None;
            },
        }
    };

    jobs.stop().await;
    reason
}

/// The videos to compress. Only one runs at a time, because an encoder already
/// uses many cores.
#[derive(Debug, Default)]
struct Jobs {
    names: ReservedNames,
    waiting: VecDeque<WaitingJob>,
    running: Option<RunningJob>,
    /// Never started, and the UI doesn't know yet.
    cancelled: VecDeque<JobId>,
}

#[derive(Debug)]
struct WaitingJob {
    id: JobId,
    source: PathBuf,
    output: OutputName,
}

impl Jobs {
    /// Reserves a name for each result, and returns them.
    fn add(&mut self, sources: Vec<(JobId, PathBuf)>) -> Vec<(JobId, PathBuf)> {
        let first = self.waiting.len();
        self.waiting
            .extend(sources.into_iter().map(|(id, source)| WaitingJob {
                id,
                output: reserve_output(&self.names, &source, None),
                source,
            }));
        self.waiting
            .range(first..)
            .map(|job| (job.id, job.output.path()))
            .collect()
    }

    /// Starts the next job if none is running. Returns what the UI has to know
    /// about that or about a cancelled job, one at a time.
    fn advance(&mut self, events: &mpsc::Sender<Event>) -> Option<Event> {
        if let Some(id) = self.cancelled.pop_front() {
            return Some(Event::JobFinished(id, Outcome::Cancelled));
        }
        if self.running.is_some() {
            return None;
        }
        let job = self.waiting.pop_front()?;
        let id = job.id;
        self.running = Some(RunningJob::start(job, events.clone()));
        Some(Event::JobStarted(id))
    }

    fn cancel(&mut self, id: JobId) {
        if let Some(job) = self.running.as_mut().filter(|job| job.id == id) {
            job.cancel();
        } else if let Some(index) = self.waiting.iter().position(|job| job.id == id) {
            self.waiting.remove(index);
            self.cancelled.push_back(id);
        }
    }

    fn cancel_all(&mut self) {
        if let Some(job) = &mut self.running {
            job.cancel();
        }
        self.cancelled
            .extend(self.waiting.drain(..).map(|job| job.id));
    }

    /// Waits for the running job to end. Returns `None` at once if there is none.
    /// Nothing is lost if this is cancelled.
    async fn finished(&mut self) -> Option<(JobId, Outcome)> {
        let job = self.running.as_mut()?;
        let outcome = returned((&mut job.task).await);
        let id = job.id;
        self.running = None;
        Some((id, outcome))
    }

    /// Cancels everything and waits until nothing of it is left.
    async fn stop(mut self) {
        self.cancel_all();
        self.finished().await;
    }
}

/// A job in a task of its own. Tokio runs it on the worker's thread, which is
/// the one FFmpeg is tied to.
#[derive(Debug)]
struct RunningJob {
    id: JobId,
    /// Taken when the job is cancelled.
    cancel: Option<oneshot::Sender<()>>,
    task: JoinHandle<Outcome>,
}

impl RunningJob {
    fn start(job: WaitingJob, events: mpsc::Sender<Event>) -> Self {
        let (cancel, cancelled) = oneshot::channel();
        Self {
            id: job.id,
            cancel: Some(cancel),
            task: tokio::spawn(compress(job, events, cancelled)),
        }
    }

    fn cancel(&mut self) {
        // Dropping it is the signal. The job may be over already.
        self.cancel = None;
    }
}

/// The result of a task, or its panic, which ends the worker and thus the UI.
pub(crate) fn returned<T>(result: Result<T, JoinError>) -> T {
    result.unwrap_or_else(|error| match error.try_into_panic() {
        Ok(cause) => panic::resume_unwind(cause),
        Err(error) => unreachable!("tasks are never aborted: {error}"),
    })
}

/// Runs one job. `cancelled` resolves to stop it.
async fn compress(
    WaitingJob { id, source, output }: WaitingJob,
    events: mpsc::Sender<Event>,
    mut cancelled: oneshot::Receiver<()>,
) -> Outcome {
    let job = tokio::select! {
        biased;
        _ = &mut cancelled => return Outcome::Cancelled,
        job = Job::prepare(&source, output) => job,
    };
    let job = match job {
        Ok(job) => job,
        Err(error) => return failure(&error),
    };

    let mut status = JobStatus {
        output: Some(job.output()),
        duration: job.duration(),
        warning: job.dropped_tracks(),
        ..JobStatus::default()
    };
    // Never waits for the UI. If it is too busy, the next update replaces this
    // one anyway.
    let _ = events.try_send(Event::JobUpdated(id, status.clone()));
    let result = job.run(
        &video::FAST_1080P,
        |progress| {
            status.progress = progress;
            let _ = events.try_send(Event::JobUpdated(id, status.clone()));
        },
        cancelled,
    );
    match result.await {
        Ok(ControlFlow::Continue(compressed)) => Outcome::Compressed(compressed),
        Ok(ControlFlow::Break(_)) => Outcome::Cancelled,
        Err(error) => failure(&error),
    }
}

fn failure(error: &anyhow::Error) -> Outcome {
    let lines = format!("{error:#}")
        .lines()
        .map(|line| text::sanitize(line.trim_end()).into_owned())
        .collect();
    Outcome::Failed(lines)
}

fn open_folder(folder: PathBuf) -> Listing {
    let label = folder_label(&folder, env::home_dir().as_deref());
    Listing {
        label: text::sanitize(&label).into_owned(),
        entries: list_folder(&folder).map_err(|error| folder_error(&error)),
        folder,
    }
}

fn list_folder(folder: &Path) -> io::Result<Vec<Entry>> {
    let mut entries: Vec<_> = fs::read_dir(folder)?
        // One unreadable entry must not hide the rest.
        .filter_map(|entry| browsable(&entry.ok()?))
        .collect();
    entries.sort_by_cached_key(|entry| {
        (
            entry.kind != EntryKind::Folder,
            entry.name.to_string_lossy().to_lowercase(),
            entry.name.clone(),
        )
    });
    Ok(entries)
}

/// Returns `None` for hidden names and for anything that is neither a folder
/// nor a media file.
fn browsable(entry: &fs::DirEntry) -> Option<Entry> {
    let name = entry.file_name();
    if name.as_encoded_bytes().starts_with(b".") {
        return None;
    }
    let mut file_type = entry.file_type().ok()?;
    let mut target = None;
    if file_type.is_symlink() {
        let metadata = fs::metadata(entry.path()).ok()?;
        file_type = metadata.file_type();
        target = Some(metadata);
    }
    let (kind, size) = if file_type.is_dir() {
        (EntryKind::Folder, None)
    } else if file_type.is_file() {
        let kind = EntryKind::Media(MediaKind::from_path(Path::new(&name))?);
        let metadata = target.or_else(|| entry.metadata().ok());
        (kind, metadata.map(|metadata| metadata.len()))
    } else {
        return None;
    };
    Some(Entry { name, kind, size })
}

fn folder_error(error: &io::Error) -> String {
    match error.kind() {
        io::ErrorKind::PermissionDenied => "Tidak punya izin untuk membaca folder ini.".into(),
        io::ErrorKind::NotFound => "Folder ini sudah tidak ada.".into(),
        _ => format!("Folder ini tidak bisa dibaca: {error}"),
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
    use tempfile::TempDir;

    use super::*;
    use crate::queue::Queue;

    const VIDEO: EntryKind = EntryKind::Media(MediaKind::Video);
    const IMAGE: EntryKind = EntryKind::Media(MediaKind::Image);

    fn folder_with(names: &[&str]) -> TempDir {
        let dir = tempfile::tempdir().expect("temp dir");
        for name in names {
            let path = dir.path().join(name);
            if name.ends_with('/') {
                fs::create_dir_all(path).expect("folder is created");
            } else {
                fs::write(path, "").expect("file is written");
            }
        }
        dir
    }

    fn listed(folder: &Path) -> Vec<(String, EntryKind)> {
        let entries = open_folder(folder.to_owned()).entries.expect("readable");
        entries
            .into_iter()
            .map(|entry| (entry.name.to_string_lossy().into_owned(), entry.kind))
            .collect()
    }

    fn names(expected: &[(&str, EntryKind)]) -> Vec<(String, EntryKind)> {
        expected
            .iter()
            .map(|&(name, kind)| (name.to_owned(), kind))
            .collect()
    }

    /// A worker that nobody asks to stop.
    fn worker() -> Worker {
        Worker::spawn_with(|| Ok(std::future::pending())).expect("worker thread starts")
    }

    fn job_id() -> JobId {
        Queue::default().add(vec![PathBuf::new()])[0].0
    }

    #[test]
    fn a_failing_job_ends_with_the_reason() {
        let dir = folder_with(&[]);
        let mut worker = worker();
        let id = job_id();
        let source = dir.path().join("hilang.mp4");
        worker
            .commands
            .blocking_send(Command::Compress(vec![(id, source)]))
            .expect("worker accepts commands");

        let events: Vec<_> = (0..3)
            .map_while(|_| worker.events.blocking_recv())
            .collect();

        let [
            Event::OutputsReserved(outputs),
            Event::JobStarted(started),
            Event::JobFinished(finished, Outcome::Failed(reason)),
        ] = &events[..]
        else {
            panic!("unexpected {events:?}");
        };
        assert_eq!(outputs[..], [(id, dir.path().join("hilang_converted.mp4"))]);
        assert_eq!((*started, *finished), (id, id));
        assert!(
            reason[0].starts_with("file tidak bisa dibuka"),
            "{reason:?}"
        );
        assert_eq!(worker.stop(), None);
    }

    /// Runs FFmpeg in `folder` to create a file for a test.
    fn ffmpeg(folder: &Path, args: &str) {
        let status = std::process::Command::new("ffmpeg")
            .current_dir(folder)
            .args(["-nostdin", "-v", "error"])
            .args(args.split_whitespace())
            .status();
        assert!(status.expect("this test needs ffmpeg on PATH").success());
    }

    fn names_in(folder: &Path) -> Vec<String> {
        listed(folder).into_iter().map(|(name, _)| name).collect()
    }

    /// Asks `worker` to compress `names`, and returns their jobs.
    fn compress_all(worker: &Worker, folder: &Path, names: &[&str]) -> Vec<JobId> {
        let sources = names.iter().map(|name| folder.join(name)).collect();
        let jobs = Queue::default().add(sources);
        let ids = jobs.iter().map(|&(id, _)| id).collect();
        let command = Command::Compress(jobs);
        worker.commands.blocking_send(command).expect("accepted");
        ids
    }

    /// The outcome of each job, in the order they end. Asserts that no job
    /// starts before the one ahead of it is over.
    fn outcomes(worker: &mut Worker, count: usize) -> Vec<(JobId, Outcome)> {
        let mut outcomes = Vec::new();
        let mut running = None;
        while outcomes.len() < count {
            match worker.events.blocking_recv().expect("worker runs") {
                Event::JobStarted(id) => assert_eq!(running.replace(id), None),
                Event::JobFinished(id, outcome) => {
                    if running == Some(id) {
                        running = None;
                    }
                    outcomes.push((id, outcome));
                }
                _ => {}
            }
        }
        outcomes
    }

    #[test]
    fn a_broken_file_does_not_stop_the_ones_after_it() {
        let dir = folder_with(&["b.mp4"]);
        let clip = "-f lavfi -i testsrc2=s=320x180:d=0.2 -c:v libx264 -preset ultrafast";
        ffmpeg(dir.path(), &format!("{clip} a.mp4"));
        ffmpeg(dir.path(), &format!("{clip} c.mp4"));
        let mut worker = worker();
        let ids = compress_all(&worker, dir.path(), &["a.mp4", "b.mp4", "c.mp4"]);

        let outcomes = outcomes(&mut worker, 3);

        let order: Vec<_> = outcomes.iter().map(|&(id, _)| id).collect();
        assert_eq!(order, ids);
        let [
            (_, Outcome::Compressed(_)),
            (_, Outcome::Failed(_)),
            (_, Outcome::Compressed(_)),
        ] = &outcomes[..]
        else {
            panic!("unexpected {outcomes:?}");
        };
        assert_eq!(
            names_in(dir.path()),
            [
                "a.mp4",
                "a_converted.mp4",
                "b.mp4",
                "c.mp4",
                "c_converted.mp4"
            ]
        );
        worker.stop();
    }

    #[test]
    fn names_are_reserved_for_the_whole_batch_at_once() {
        let dir = folder_with(&["a.mov", "a.avi"]);
        let mut worker = worker();
        let ids = compress_all(&worker, dir.path(), &["a.avi", "a.mov"]);
        let event = worker.events.blocking_recv();
        let expected = vec![
            (ids[0], dir.path().join("a_converted.mp4")),
            (ids[1], dir.path().join("a_converted_1.mp4")),
        ];
        assert_eq!(event, Some(Event::OutputsReserved(expected)));
        worker.stop();
    }

    /// Creates an hour of video, made by repeating ten seconds.
    fn long_clip(folder: &Path, name: &str) {
        ffmpeg(
            folder,
            "-f lavfi -i smptebars=s=1920x1080:d=10 -c:v libx264 -preset ultrafast short.mp4",
        );
        ffmpeg(
            folder,
            &format!("-stream_loop 359 -i short.mp4 -c copy {name}"),
        );
        fs::remove_file(folder.join("short.mp4")).expect("removed");
    }

    /// Waits until FFmpeg has written something.
    fn wait_for_output(worker: &mut Worker) {
        while let Some(event) = worker.events.blocking_recv() {
            match event {
                Event::JobUpdated(_, status) if status.progress.out_size > Some(0) => return,
                Event::OutputsReserved(_) | Event::JobStarted(_) | Event::JobUpdated(..) => {}
                _ => panic!("unexpected {event:?}"),
            }
        }
    }

    #[test]
    fn dropping_the_worker_stops_its_job() {
        let dir = folder_with(&[]);
        long_clip(dir.path(), "a.mp4");
        let mut worker = worker();
        compress_all(&worker, dir.path(), &["a.mp4", "a.mp4"]);
        wait_for_output(&mut worker);
        let count = || fs::read_dir(dir.path()).expect("readable").count();
        assert_eq!(count(), 2, "there is no part file");

        drop(worker);

        assert_eq!(count(), 1, "the part file is still there");
    }

    #[test]
    fn waiting_jobs_can_be_cancelled_one_by_one_or_with_all_others() {
        let dir = folder_with(&["b.mp4", "c.mp4", "d.mp4"]);
        long_clip(dir.path(), "a.mp4");
        let mut worker = worker();
        let ids = compress_all(&worker, dir.path(), &["a.mp4", "b.mp4", "c.mp4", "d.mp4"]);
        wait_for_output(&mut worker);
        let send = |worker: &Worker, command| {
            worker.commands.blocking_send(command).expect("accepted");
        };

        send(&worker, Command::Cancel(ids[2]));
        assert_eq!(outcomes(&mut worker, 1), [(ids[2], Outcome::Cancelled)]);
        assert!(!worker.commands.is_closed());

        send(&worker, Command::CancelAll);
        let mut rest = outcomes(&mut worker, 3);
        rest.sort_by_key(|(id, _)| ids.iter().position(|other| other == id));
        let cancelled = |id| (id, Outcome::Cancelled);
        assert_eq!(rest, [ids[0], ids[1], ids[3]].map(cancelled));
        assert_eq!(fs::read_dir(dir.path()).expect("readable").count(), 4);
        worker.stop();
    }

    #[test]
    fn cancelling_a_job_that_is_over_does_nothing() {
        let mut worker = worker();
        for command in [
            Command::Cancel(job_id()),
            Command::OpenFolder(PathBuf::from("hilang")),
        ] {
            worker.commands.blocking_send(command).expect("accepted");
        }
        let event = worker.events.blocking_recv();
        assert!(matches!(event, Some(Event::FolderOpened(_))), "{event:?}");
        worker.stop();
    }

    #[test]
    fn a_stop_request_ends_the_worker_even_if_nobody_reads_its_events() {
        let dir = folder_with(&[]);
        let (request, requested) = oneshot::channel();
        let worker = Worker::spawn_with(|| Ok(async { requested.await.expect("the test asks") }))
            .expect("worker thread starts");
        // More answers than fit in the channel.
        for _ in 0..CHANNEL_CAPACITY * 2 {
            let command = Command::OpenFolder(dir.path().to_owned());
            worker.commands.blocking_send(command).expect("accepted");
        }

        request.send(StopReason::Hangup).expect("worker listens");

        // Would hang here if the worker still waited for room in the channel.
        while !worker.commands.is_closed() {
            thread::yield_now();
        }
        assert_eq!(worker.stop(), Some(StopReason::Hangup));
    }

    #[test]
    fn failures_cannot_carry_control_characters() {
        let error = anyhow::anyhow!("a\x1b[31m").context("FFmpeg gagal:\nbaris\tdua");
        let expected = ["FFmpeg gagal:", "baris\u{fffd}dua: a\u{fffd}[31m"];
        assert_eq!(
            failure(&error),
            Outcome::Failed(expected.map(Into::into).into())
        );
    }

    #[test]
    fn worker_answers_over_the_event_channel() {
        let dir = folder_with(&["a.mp4"]);
        let mut worker = worker();
        worker
            .commands
            .blocking_send(Command::OpenFolder(dir.path().to_owned()))
            .expect("worker accepts commands");
        let Some(Event::FolderOpened(listing)) = worker.events.blocking_recv() else {
            panic!("worker stopped without answering");
        };
        assert_eq!(listing.folder, dir.path());
        let name = dir.path().file_name().expect("has a name");
        assert!(listing.label.ends_with(&*name.to_string_lossy()));
        assert_eq!(listing.entries.map(|entries| entries.len()), Ok(1));
        worker.stop();
    }

    #[test]
    fn folders_come_first_and_each_group_is_sorted_ignoring_case() {
        let dir = folder_with(&["b/", "C/", "d.mp4", "B.png", "a.mkv"]);
        assert_eq!(
            listed(dir.path()),
            names(&[
                ("b", EntryKind::Folder),
                ("C", EntryKind::Folder),
                ("a.mkv", VIDEO),
                ("B.png", IMAGE),
                ("d.mp4", VIDEO),
            ])
        );
    }

    #[test]
    fn hidden_and_unsupported_entries_are_left_out() {
        let dir = folder_with(&[
            ".git/",
            ".rahasia.mp4",
            "catatan.txt",
            "lagu.mp3",
            "tanpa_ekstensi",
        ]);
        assert_eq!(listed(dir.path()), []);
    }

    // Other systems can't hold both names.
    #[cfg(target_os = "linux")]
    #[test]
    fn names_that_differ_only_in_case_have_a_fixed_order() {
        let dir = folder_with(&["a.mp4", "A.mp4"]);
        assert_eq!(
            listed(dir.path()),
            names(&[("A.mp4", VIDEO), ("a.mp4", VIDEO)])
        );
    }

    #[cfg(unix)]
    #[test]
    fn links_are_followed_and_broken_ones_left_out() {
        use std::os::unix::fs::symlink;

        let target = folder_with(&["folder/", "video.mp4"]);
        let dir = folder_with(&[]);
        let link = |to: &str, name: &str| {
            symlink(target.path().join(to), dir.path().join(name)).expect("linked");
        };
        link("folder", "ke_folder");
        link("video.mp4", "ke_video.mp4");
        link("video.mp4", "ke_video.txt");
        link("hilang.mp4", "putus.mp4");

        assert_eq!(
            listed(dir.path()),
            names(&[("ke_folder", EntryKind::Folder), ("ke_video.mp4", VIDEO)])
        );
    }

    #[test]
    fn a_missing_folder_is_reported() {
        let dir = folder_with(&[]);
        let listing = open_folder(dir.path().join("hilang"));
        assert_eq!(listing.entries, Err("Folder ini sudah tidak ada.".into()));
        assert!(listing.label.ends_with("hilang"), "{}", listing.label);
    }

    #[test]
    fn errors_are_explained() {
        let denied = io::Error::from(io::ErrorKind::PermissionDenied);
        assert_eq!(
            folder_error(&denied),
            "Tidak punya izin untuk membaca folder ini."
        );
        let other = io::Error::other("rusak");
        assert_eq!(folder_error(&other), "Folder ini tidak bisa dibaca: rusak");
    }

    #[cfg(unix)]
    #[test]
    fn the_label_cannot_carry_control_characters() {
        let dir = folder_with(&["a\nb/"]);
        let listing = open_folder(dir.path().join("a\nb"));
        assert!(listing.label.ends_with("a\u{fffd}b"), "{}", listing.label);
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
