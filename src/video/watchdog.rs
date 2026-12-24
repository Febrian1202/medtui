//! Notices an FFmpeg that will never end by itself.
//!
//! FFmpeg keeps reporting progress while its input is stuck, and stops reporting
//! while it moves the index of a finished MP4. So neither the reports alone nor
//! their absence mean anything: it is stuck if the output gets no longer *and*
//! the file it writes stays the same.

use std::{
    fs::File,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, AtomicU64, Ordering},
    time::{Duration, SystemTime},
};

use tokio::{
    task,
    time::{MissedTickBehavior, interval},
};

/// How long to put up with an FFmpeg that seems stuck.
#[derive(Debug, Clone, Copy)]
pub(super) struct Limits {
    /// Without any progress.
    pub(super) stalled: Duration,
    /// After an error that should have ended it.
    pub(super) after_error: Duration,
    /// Time between two looks, which is also how precise the limits are.
    pub(super) check_every: Duration,
}

impl Limits {
    pub(super) const DEFAULT: Self = Self {
        stalled: Duration::from_secs(120),
        after_error: Duration::from_secs(10),
        check_every: Duration::from_secs(1),
    };
}

/// What FFmpeg said about its work so far.
#[derive(Debug, Default)]
pub(super) struct Activity {
    /// Length of the output, in microseconds.
    out_time: AtomicU64,
    has_failed: AtomicBool,
}

impl Activity {
    /// Only a longer output counts as progress.
    pub(super) fn reached(&self, out_time: Duration) {
        let micros = u64::try_from(out_time.as_micros()).unwrap_or(u64::MAX);
        self.out_time.fetch_max(micros, Ordering::Relaxed);
    }

    /// FFmpeg reported an error that it can't recover from.
    pub(super) fn failed(&self) {
        self.has_failed.store(true, Ordering::Relaxed);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stuck {
    Stalled,
    AfterError,
}

/// Resolves once the FFmpeg that writes `part` is stuck.
pub(super) async fn stuck(activity: &Activity, part: &Path, limits: &Limits) -> Stuck {
    let mut looks = interval(limits.check_every);
    looks.set_missed_tick_behavior(MissedTickBehavior::Delay);
    // The first one is immediate.
    looks.tick().await;
    let mut before = (0, None);
    // Adds up the time between looks instead of reading a clock, which may have
    // gone on while the computer slept.
    let mut without_progress = Duration::ZERO;
    let mut since_error = Duration::ZERO;
    loop {
        looks.tick().await;
        if activity.has_failed.load(Ordering::Relaxed) {
            since_error += limits.check_every;
            if since_error >= limits.after_error {
                return Stuck::AfterError;
            }
        }
        let now = (
            activity.out_time.load(Ordering::Relaxed),
            FileState::read(part.to_owned()).await,
        );
        if now != before {
            before = now;
            without_progress = Duration::ZERO;
            continue;
        }
        without_progress += limits.check_every;
        if without_progress >= limits.stalled {
            return Stuck::Stalled;
        }
    }
}

/// What changes when a file is written to. Rewriting it in place keeps the size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FileState {
    size: u64,
    modified: Option<SystemTime>,
}

impl FileState {
    /// Returns `None` if the file can't be read, for example because it doesn't
    /// exist yet. Runs on another thread, because a disk may take its time.
    async fn read(file: PathBuf) -> Option<Self> {
        let read = move || {
            // Opened, because Windows only keeps the metadata of open files up
            // to date for those who have them open too.
            let metadata = File::open(file).ok()?.metadata().ok()?;
            Some(Self {
                size: metadata.len(),
                modified: metadata.modified().ok(),
            })
        };
        // Only fails if it panics or if the runtime shuts down.
        task::spawn_blocking(read).await.ok().flatten()
    }
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeSet, env, fs, io::Write, process, time::Instant};

    use tempfile::TempDir;
    use tokio::time::{sleep, timeout};

    use super::*;

    const LIMITS: Limits = Limits {
        stalled: Duration::from_millis(400),
        after_error: Duration::from_millis(200),
        check_every: Duration::from_millis(20),
    };
    /// More than twice as long as any limit.
    const LONG: Duration = Duration::from_secs(1);

    fn block_on<F: Future>(future: F) -> F::Output {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime starts")
            .block_on(future)
    }

    fn part(content: &str) -> (TempDir, PathBuf) {
        let dir = tempfile::tempdir().expect("temp dir");
        let part = dir.path().join("a.part");
        fs::write(&part, content).expect("written");
        (dir, part)
    }

    /// Repeats `step` for [`LONG`] and returns the verdict, if there is one.
    fn verdict_during(
        activity: &Activity,
        part: &Path,
        mut step: impl FnMut(u32),
    ) -> Option<Stuck> {
        let steps = async {
            let mut count = 0;
            loop {
                count += 1;
                step(count);
                sleep(Duration::from_millis(50)).await;
            }
        };
        let verdict = async {
            tokio::select! {
                stuck = stuck(activity, part, &LIMITS) => stuck,
                () = steps => unreachable!("the steps never end"),
            }
        };
        block_on(async { timeout(LONG, verdict).await.ok() })
    }

    #[test]
    fn it_is_stuck_without_any_change() {
        let (_dir, part) = part("video");
        let activity = Activity::default();
        activity.reached(Duration::from_secs(3));
        let started = Instant::now();
        let same = |_| activity.reached(Duration::from_secs(3));
        assert_eq!(verdict_during(&activity, &part, same), Some(Stuck::Stalled));
        assert!(started.elapsed() >= LIMITS.stalled);
    }

    #[test]
    fn it_is_stuck_without_a_file_too() {
        let missing = Path::new("hilang.part");
        let verdict = verdict_during(&Activity::default(), missing, |_| ());
        assert_eq!(verdict, Some(Stuck::Stalled));
    }

    #[test]
    fn a_longer_output_is_progress() {
        let (_dir, part) = part("video");
        let activity = Activity::default();
        let longer = |count: u32| activity.reached(Duration::from_millis(count.into()));
        assert_eq!(verdict_during(&activity, &part, longer), None);
    }

    #[test]
    fn a_growing_file_is_progress() {
        let (_dir, part) = part("video");
        let grow = |_| {
            let mut file = File::options().append(true).open(&part).expect("opens");
            file.write_all(b"more").expect("written");
        };
        assert_eq!(verdict_during(&Activity::default(), &part, grow), None);
    }

    #[test]
    fn a_file_that_is_rewritten_in_place_is_progress() {
        let (_dir, part) = part("video");
        let rewrite = |_| {
            let mut file = File::options().write(true).open(&part).expect("opens");
            file.write_all(b"VIDEO").expect("written");
        };
        assert_eq!(verdict_during(&Activity::default(), &part, rewrite), None);
    }

    #[test]
    fn an_error_shortens_the_wait_even_if_there_is_progress() {
        let (_dir, part) = part("video");
        let activity = Activity::default();
        activity.failed();
        let started = Instant::now();
        let longer = |count: u32| activity.reached(Duration::from_millis(count.into()));
        assert_eq!(
            verdict_during(&activity, &part, longer),
            Some(Stuck::AfterError)
        );
        assert!(started.elapsed() >= LIMITS.after_error);
    }

    /// The metadata of a file that another process has open may lag behind,
    /// above all on Windows. So this looks at a real FFmpeg, in both phases: while
    /// the file grows, and while the index is moved, which rewrites it in place.
    #[test]
    fn writes_of_a_running_ffmpeg_show_up_right_away() {
        // On disk, because `/tmp` may be in memory.
        let target = Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
        fs::create_dir_all(&target).expect("created");
        let dir = tempfile::tempdir_in(target).expect("temp dir");
        let ffmpeg = |args: &str| {
            let mut command = process::Command::new("ffmpeg");
            command
                .current_dir(dir.path())
                .args(["-nostdin", "-hide_banner"])
                .args(args.split_whitespace())
                .stdin(process::Stdio::null());
            command
        };
        let short = "-v error -f lavfi -i testsrc2=s=1280x720:d=5 -c:v libx264 \
                     -preset ultrafast -crf 1 a.mp4";
        let status = ffmpeg(short).status();
        assert!(status.expect("this test needs ffmpeg on PATH").success());
        let log = dir.path().join("log.txt");
        let part = dir.path().join("a.part");
        // Several hundred megabytes, so that both phases last for a while.
        let copy = "-stream_loop 39 -i a.mp4 -c copy -movflags +faststart -f mp4 a.part";
        let mut child = ffmpeg(copy)
            .stderr(File::create(&log).expect("created"))
            .spawn()
            .expect("ffmpeg starts");

        // Sizes while the file grows, and times while it is rewritten.
        let mut sizes = BTreeSet::new();
        let mut times = BTreeSet::new();
        let status = block_on(async {
            loop {
                let is_moving =
                    fs::read_to_string(&log).is_ok_and(|log| log.contains("Starting second pass"));
                if let Some(state) = FileState::read(part.clone()).await {
                    if is_moving {
                        times.extend(state.modified);
                    } else {
                        sizes.insert(state.size);
                    }
                }
                if let Some(status) = child.try_wait().expect("can be polled") {
                    break status;
                }
                sleep(Duration::from_millis(1)).await;
            }
        });

        println!("{} sizes, {} times", sizes.len(), times.len());
        assert!(status.success());
        assert!(sizes.len() >= 5, "sizes lag behind: {sizes:?}");
        assert!(times.len() >= 5, "times lag behind: {times:?}");
    }
}
