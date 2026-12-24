//! State of the Queue panel: every job of this session, and the highlight.
//! Nothing here performs I/O.

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use crate::video::{job::Compressed, progress::Progress};

/// Tells jobs apart, also when they have the same source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct JobId(usize);

/// What is known about a running job. Replaced as a whole, so a missed update
/// does no harm.
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct JobStatus {
    /// Where the result will go. `None` until the source was checked.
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
    /// Compressed too, but the result needs a look.
    pub(crate) with_warning: usize,
    pub(crate) failed: usize,
    pub(crate) cancelled: usize,
}

#[derive(Debug, Default)]
pub(crate) struct Queue {
    jobs: Vec<Job>,
    highlighted: usize,
}

impl Queue {
    /// Adds a running job and highlights it.
    pub(crate) fn push(&mut self, source: PathBuf) -> JobId {
        let id = JobId(self.jobs.len());
        self.highlighted = self.jobs.len();
        self.jobs.push(Job {
            id,
            source,
            status: JobStatus::default(),
            state: JobState::Running,
        });
        id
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

    pub(crate) fn has_active(&self) -> bool {
        self.jobs.iter().any(Job::is_active)
    }

    pub(crate) fn totals(&self) -> Totals {
        let mut totals = Totals::default();
        for job in &self.jobs {
            match &job.state {
                JobState::Running | JobState::Cancelling => {}
                JobState::Finished(Outcome::Compressed(done)) if done.shortened.is_some() => {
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
        self.jobs.iter_mut().find_map(cancel)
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
    if job.state != JobState::Running {
        return None;
    }
    job.state = JobState::Cancelling;
    Some(job.id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::video::job::Shortened;

    fn queue(sources: &[&str]) -> (Queue, Vec<JobId>) {
        let mut queue = Queue::default();
        let ids = sources.iter().map(|&name| queue.push(name.into()));
        let ids = ids.collect();
        (queue, ids)
    }

    #[test]
    fn a_new_job_is_highlighted_and_active() {
        let (queue, _) = queue(&["a.mp4", "b.mp4"]);
        assert_eq!(queue.highlighted(), 1);
        assert_eq!(queue.active_count(), 2);
    }

    #[test]
    fn the_highlight_stays_inside_the_list() {
        let (mut queue, _) = queue(&["a.mp4", "b.mp4"]);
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
    fn a_job_is_cancelled_only_once_and_only_while_it_runs() {
        let (mut queue, ids) = queue(&["a.mp4", "b.mp4"]);
        queue.finish(ids[1], Outcome::Failed(vec!["rusak".into()]));

        assert_eq!(queue.cancel_highlighted(), None);
        assert_eq!(queue.cancel_running(), Some(ids[0]));
        assert_eq!(queue.jobs()[0].state, JobState::Cancelling);
        assert!(queue.has_active(), "FFmpeg is still running");
        assert_eq!(queue.cancel_running(), None);
    }

    #[test]
    fn totals_count_each_way_to_end() {
        let (mut queue, ids) = queue(&["a.mp4", "b.mp4", "c.mp4", "d.mp4", "e.mp4"]);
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
        queue.finish(ids[0], Outcome::Compressed(compressed));
        queue.finish(ids[4], Outcome::Compressed(shortened));
        queue.finish(ids[1], Outcome::Failed(Vec::new()));
        queue.finish(ids[2], Outcome::Cancelled);
        let expected = Totals {
            compressed: 1,
            with_warning: 1,
            failed: 1,
            cancelled: 1,
        };
        assert_eq!(queue.totals(), expected);
    }
}
