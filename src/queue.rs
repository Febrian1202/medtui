//! State of the Queue panel: every job of this session, and the highlight.
//! Nothing here performs I/O.

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    time::Duration,
};

use crate::video::{job::Compressed, progress::Progress};

/// Tells jobs apart, also when they have the same source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct JobId(usize);

/// What is known about a job. While it runs, this is replaced as a whole, so a
/// missed update does no harm.
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct JobStatus {
    /// Where the result will go. `None` until the worker reserved a name.
    pub(crate) output: Option<PathBuf>,
    /// Length of the source, if known.
    pub(crate) duration: Option<Duration>,
    /// What the result won't have.
    pub(crate) warning: Option<String>,
    pub(crate) progress: Progress,
}

/// How a job ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Outcome {
    Compressed(Compressed),
    /// The reason, in one or more lines that are safe to display.
    Failed(Vec<String>),
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum JobState {
    /// Others come first.
    Waiting,
    Running,
    /// The worker was asked to cancel and hasn't answered yet.
    Cancelling,
    Finished(Outcome),
}

#[derive(Debug)]
pub(crate) struct Job {
    id: JobId,
    pub(crate) source: PathBuf,
    pub(crate) status: JobStatus,
    pub(crate) state: JobState,
}

impl Job {
    pub(crate) fn is_active(&self) -> bool {
        !matches!(self.state, JobState::Finished(_))
    }
}

/// How many jobs ended in each way.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Totals {
    pub(crate) compressed: usize,
    /// Compressed too, but the result needs attention.
    pub(crate) with_warning: usize,
    pub(crate) failed: usize,
    pub(crate) cancelled: usize,
}

#[derive(Debug, Default)]
pub(crate) struct Queue {
    jobs: Vec<Job>,
    highlighted: usize,
    /// The job that started last, as an index.
    last_started: Option<usize>,
}

impl Queue {
    /// Adds a waiting job for each of `sources` and highlights the first one.
    ///
    /// Returns what the worker has to be asked for.
    pub(crate) fn add(&mut self, sources: Vec<PathBuf>) -> Vec<(JobId, PathBuf)> {
        if !sources.is_empty() {
            self.highlighted = self.jobs.len();
        }
        let first = self.jobs.len();
        self.jobs
            .extend(sources.into_iter().enumerate().map(|(index, source)| Job {
                id: JobId(first + index),
                source,
                status: JobStatus::default(),
                state: JobState::Waiting,
            }));
        self.jobs[first..]
            .iter()
            .map(|job| (job.id, job.source.clone()))
            .collect()
    }

    /// The worker started a job. The highlight moves along if it was on the job
    /// before this one.
    pub(crate) fn start(&mut self, id: JobId) {
        let Some(index) = self.jobs.iter().position(|job| job.id == id) else {
            return;
        };
        if self.last_started == Some(self.highlighted) {
            self.highlighted = index;
        }
        self.last_started = Some(index);
        let state = &mut self.jobs[index].state;
        // Otherwise it was cancelled before the worker heard about that.
        if *state == JobState::Waiting {
            *state = JobState::Running;
        }
    }

    pub(crate) fn jobs(&self) -> &[Job] {
        &self.jobs
    }

    pub(crate) fn highlighted(&self) -> usize {
        self.highlighted
    }

    pub(crate) fn highlighted_job(&self) -> Option<&Job> {
        self.jobs.get(self.highlighted)
    }

    pub(crate) fn active_count(&self) -> usize {
        self.jobs.iter().filter(|job| job.is_active()).count()
    }

    pub(crate) fn waiting_count(&self) -> usize {
        let waiting = |job: &&Job| job.state == JobState::Waiting;
        self.jobs.iter().filter(waiting).count()
    }

    pub(crate) fn has_active(&self) -> bool {
        self.jobs.iter().any(Job::is_active)
    }

    /// The files of every job that is waiting or running.
    pub(crate) fn active_sources(&self) -> HashSet<&Path> {
        let active = self.jobs.iter().filter(|job| job.is_active());
        active.map(|job| job.source.as_path()).collect()
    }

    pub(crate) fn totals(&self) -> Totals {
        let mut totals = Totals::default();
        for job in &self.jobs {
            match &job.state {
                JobState::Waiting | JobState::Running | JobState::Cancelling => {}
                JobState::Finished(Outcome::Compressed(done)) if done.needs_attention() => {
                    totals.with_warning += 1;
                }
                JobState::Finished(Outcome::Compressed(_)) => totals.compressed += 1,
                JobState::Finished(Outcome::Failed(_)) => totals.failed += 1,
                JobState::Finished(Outcome::Cancelled) => totals.cancelled += 1,
            }
        }
        totals
    }

    pub(crate) fn move_up(&mut self) {
        self.highlighted = self.highlighted.saturating_sub(1);
    }

    pub(crate) fn move_down(&mut self) {
        let last = self.jobs.len().saturating_sub(1);
        self.highlighted = (self.highlighted + 1).min(last);
    }

    /// Returns the highlighted job to ask the worker to cancel, unless that
    /// already happened or the job is over.
    pub(crate) fn cancel_highlighted(&mut self) -> Option<JobId> {
        cancel(self.jobs.get_mut(self.highlighted)?)
    }

    /// Like [`Self::cancel_highlighted`], for the job that is running.
    pub(crate) fn cancel_running(&mut self) -> Option<JobId> {
        let running = |job: &&mut Job| job.state == JobState::Running;
        cancel(self.jobs.iter_mut().find(running)?)
    }

    /// Marks every active job as being cancelled.
    pub(crate) fn cancel_all(&mut self) {
        for job in &mut self.jobs {
            cancel(job);
        }
    }

    pub(crate) fn set_output(&mut self, id: JobId, output: PathBuf) {
        if let Some(job) = self.job_mut(id) {
            job.status.output = Some(output);
        }
    }

    pub(crate) fn update(&mut self, id: JobId, status: JobStatus) {
        if let Some(job) = self.job_mut(id) {
            job.status = status;
        }
    }

    /// Returns the source of the job that ended.
    pub(crate) fn finish(&mut self, id: JobId, outcome: Outcome) -> Option<&Path> {
        let job = self.job_mut(id)?;
        job.state = JobState::Finished(outcome);
        Some(&job.source)
    }

    fn job_mut(&mut self, id: JobId) -> Option<&mut Job> {
        self.jobs.iter_mut().find(|job| job.id == id)
    }
}

fn cancel(job: &mut Job) -> Option<JobId> {
    if !matches!(job.state, JobState::Waiting | JobState::Running) {
        return None;
    }
    job.state = JobState::Cancelling;
    Some(job.id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::video::job::Shortened;

    /// Every job still waits.
    fn queue(sources: &[&str]) -> (Queue, Vec<JobId>) {
        let mut queue = Queue::default();
        let ids = add(&mut queue, sources);
        (queue, ids)
    }

    fn add(queue: &mut Queue, sources: &[&str]) -> Vec<JobId> {
        let jobs = queue.add(sources.iter().map(Into::into).collect());
        jobs.into_iter().map(|(id, _)| id).collect()
    }

    fn states(queue: &Queue) -> Vec<&JobState> {
        queue.jobs().iter().map(|job| &job.state).collect()
    }

    #[test]
    fn new_jobs_wait_and_the_first_of_them_is_highlighted() {
        let (mut queue, _) = queue(&["a.mp4", "b.mp4"]);
        assert_eq!(states(&queue), [&JobState::Waiting; 2]);
        assert_eq!(queue.highlighted(), 0);
        add(&mut queue, &["c.mp4", "d.mp4"]);
        assert_eq!(queue.highlighted(), 2);
        assert_eq!(queue.active_count(), 4);
        assert_eq!(queue.waiting_count(), 4);
    }

    #[test]
    fn the_highlight_stays_inside_the_list() {
        let (mut queue, _) = queue(&["a.mp4", "b.mp4"]);
        queue.move_down();
        queue.move_down();
        assert_eq!(queue.highlighted(), 1);
        queue.move_up();
        queue.move_up();
        assert_eq!(queue.highlighted(), 0);

        let mut empty = Queue::default();
        empty.move_down();
        assert_eq!(empty.highlighted(), 0);
    }

    #[test]
    fn the_highlight_follows_the_running_job_until_it_is_moved_away() {
        let (mut queue, ids) = queue(&["a.mp4", "b.mp4", "c.mp4", "d.mp4"]);
        for (index, &id) in ids[..2].iter().enumerate() {
            queue.start(id);
            assert_eq!(queue.highlighted(), index);
            queue.finish(id, Outcome::Cancelled);
        }
        queue.move_up();
        queue.start(ids[2]);
        assert_eq!(queue.highlighted(), 0);
        // Back on the running job, so it is followed again.
        queue.move_down();
        queue.move_down();
        queue.finish(ids[2], Outcome::Cancelled);
        queue.start(ids[3]);
        assert_eq!(queue.highlighted(), 3);
    }

    #[test]
    fn updates_and_outcomes_reach_the_job_they_belong_to() {
        let (mut queue, ids) = queue(&["a.mp4", "a.mp4"]);
        let status = JobStatus {
            duration: Some(Duration::from_secs(3)),
            ..JobStatus::default()
        };
        queue.update(ids[1], status.clone());
        let source = queue.finish(ids[0], Outcome::Cancelled);

        assert_eq!(source, Some(Path::new("a.mp4")));
        assert_eq!(queue.jobs()[0].status, JobStatus::default());
        assert_eq!(queue.jobs()[1].status, status);
        assert!(!queue.jobs()[0].is_active());
        assert!(queue.jobs()[1].is_active());
    }

    #[test]
    fn a_job_is_cancelled_only_once_and_only_while_it_is_active() {
        let (mut queue, ids) = queue(&["a.mp4", "b.mp4", "c.mp4"]);
        queue.start(ids[1]);
        queue.finish(ids[0], Outcome::Failed(vec!["rusak".into()]));
        queue.move_up();

        assert_eq!(queue.cancel_highlighted(), None);
        // Never the one that waits, even if there is nothing else to cancel.
        assert_eq!(queue.cancel_running(), Some(ids[1]));
        assert_eq!(queue.cancel_running(), None);
        queue.move_down();
        queue.move_down();
        assert_eq!(queue.cancel_highlighted(), Some(ids[2]));
        assert_eq!(queue.cancel_highlighted(), None);
        assert!(queue.has_active(), "FFmpeg is still running");
    }

    #[test]
    fn cancelling_everything_leaves_finished_jobs_alone() {
        let (mut queue, ids) = queue(&["a.mp4", "b.mp4", "c.mp4"]);
        queue.finish(ids[0], Outcome::Cancelled);
        queue.start(ids[1]);
        queue.cancel_all();
        let finished = JobState::Finished(Outcome::Cancelled);
        let expected = [&finished, &JobState::Cancelling, &JobState::Cancelling];
        assert_eq!(states(&queue), expected);
        // The worker may have started it before it heard about that.
        queue.start(ids[2]);
        assert_eq!(states(&queue), expected);
    }

    #[test]
    fn finished_jobs_have_no_active_source() {
        let (mut queue, ids) = queue(&["a.mp4", "b.mp4", "c.mp4"]);
        queue.finish(ids[0], Outcome::Cancelled);
        queue.start(ids[1]);
        let expected = ["b.mp4", "c.mp4"].map(Path::new);
        assert_eq!(queue.active_sources(), HashSet::from(expected));
    }

    #[test]
    fn totals_count_each_way_to_end() {
        let (mut queue, ids) = queue(&["a.mp4", "b.mp4", "c.mp4", "d.mp4", "e.mp4", "f.mp4"]);
        let compressed = Compressed {
            output: "a_converted.mp4".into(),
            source_size: 2,
            output_size: 1,
            shortened: None,
        };
        let shortened = Compressed {
            shortened: Some(Shortened {
                output: Duration::from_secs(1),
                source: Duration::from_secs(9),
            }),
            ..compressed.clone()
        };
        let grown = Compressed {
            output_size: 3,
            ..compressed.clone()
        };
        queue.finish(ids[0], Outcome::Compressed(compressed));
        queue.finish(ids[4], Outcome::Compressed(shortened));
        queue.finish(ids[5], Outcome::Compressed(grown));
        queue.finish(ids[1], Outcome::Failed(Vec::new()));
        queue.finish(ids[2], Outcome::Cancelled);
        let expected = Totals {
            compressed: 1,
            with_warning: 2,
            failed: 1,
            cancelled: 1,
        };
        assert_eq!(queue.totals(), expected);
    }
}
