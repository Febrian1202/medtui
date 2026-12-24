//! Parses the `key=value` blocks written by `ffmpeg -progress`.

use std::time::Duration;

/// How far an encode has come. Fields stay empty until FFmpeg reports a number.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub(crate) struct Progress {
    /// Length of the output written so far.
    pub(crate) out_time: Option<Duration>,
    /// Bytes written so far.
    pub(crate) out_size: Option<u64>,
    /// Encoding speed relative to playback.
    pub(crate) speed: Option<f64>,
    /// Everything is encoded. What remains is to move the index to the start of
    /// the file, which takes a while for a large one.
    pub(crate) is_finishing: bool,
}

impl Progress {
    /// Completed fraction from 0 to 1.
    pub(crate) fn fraction(&self, total: Duration) -> Option<f64> {
        let done = self.out_time?;
        (!total.is_zero()).then(|| done.div_duration_f64(total).min(1.0))
    }

    /// Estimated time until the encode is done.
    pub(crate) fn remaining(&self, total: Duration) -> Option<Duration> {
        let left = total.saturating_sub(self.out_time?);
        Duration::try_from_secs_f64(left.as_secs_f64() / self.speed?).ok()
    }
}

/// Collects lines into [`Progress`] snapshots.
#[derive(Debug, Default)]
pub(super) struct ProgressParser {
    current: Progress,
}

impl ProgressParser {
    /// Says that FFmpeg reached the last step, which only its log tells.
    pub(super) fn finishing(&mut self) -> Progress {
        self.current.is_finishing = true;
        self.current
    }

    /// Takes one line and returns a snapshot when it completes a block.
    pub(super) fn push_line(&mut self, line: &str) -> Option<Progress> {
        let (key, value) = line.split_once('=')?;
        let value = value.trim();
        // FFmpeg writes `N/A` until it knows a value. Anything that isn't a
        // usable number leaves the previous one in place.
        match key.trim() {
            "out_time_us" => {
                if let Ok(micros) = value.parse() {
                    self.current.out_time = Some(Duration::from_micros(micros));
                }
            }
            "total_size" => {
                if let Ok(bytes) = value.parse() {
                    self.current.out_size = Some(bytes);
                }
            }
            "speed" => {
                if let Some(speed) = value.strip_suffix('x').and_then(|x| x.parse().ok()) {
                    self.current.speed = Some(speed);
                }
            }
            "progress" => return Some(self.current),
            _ => {}
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Vec<Progress> {
        let mut parser = ProgressParser::default();
        text.lines()
            .filter_map(|line| parser.push_line(line))
            .collect()
    }

    fn at(seconds: u64, speed: f64) -> Progress {
        Progress {
            out_time: Some(Duration::from_secs(seconds)),
            out_size: None,
            speed: Some(speed),
            is_finishing: false,
        }
    }

    #[test]
    fn finishing_lasts_until_the_end() {
        let mut parser = ProgressParser::default();
        parser.push_line("out_time_us=1000000");
        parser.push_line("speed=2x");
        let finishing = Progress {
            is_finishing: true,
            ..at(1, 2.0)
        };
        assert_eq!(parser.finishing(), finishing);
        assert_eq!(parser.push_line("progress=end"), Some(finishing));
    }

    #[test]
    fn each_block_becomes_one_snapshot() {
        let text = "frame=25\nbitrate= 765.1kbits/s\nout_time_us=1000000\nout_time=00:00:01.000000\n\
                    speed=20.8x\nprogress=continue\nout_time_us=2000000\nspeed=   2x\nprogress=end\n";
        assert_eq!(parse(text), [at(1, 20.8), at(2, 2.0)]);
    }

    #[test]
    fn not_available_is_ignored_until_a_number_arrives() {
        let text = "out_time_us=N/A\nspeed=N/A\nprogress=continue\n\
                    out_time_us=1000000\nspeed=2x\nprogress=continue\n\
                    out_time_us=N/A\nspeed=N/A\nprogress=continue\n";
        assert_eq!(parse(text), [Progress::default(), at(1, 2.0), at(1, 2.0)]);
    }

    #[test]
    fn output_size_is_kept_until_the_next_number() {
        let text = "total_size=N/A\nprogress=continue\ntotal_size=87989\nprogress=continue\n\
                    total_size=N/A\nprogress=end\n";
        let sizes: Vec<_> = parse(text).iter().map(|block| block.out_size).collect();
        assert_eq!(sizes, [None, Some(87_989), Some(87_989)]);
    }

    #[test]
    fn negative_times_and_garbage_are_ignored() {
        let text = "out_time_us=-9223372036854775807\nno separator\nspeed=x\nprogress=continue\n";
        assert_eq!(parse(text), [Progress::default()]);
    }

    #[test]
    fn fraction_is_capped_at_one() {
        assert_eq!(at(5, 1.0).fraction(Duration::from_secs(20)), Some(0.25));
        assert_eq!(at(21, 1.0).fraction(Duration::from_secs(20)), Some(1.0));
        assert_eq!(at(1, 1.0).fraction(Duration::ZERO), None);
        assert_eq!(Progress::default().fraction(Duration::from_secs(20)), None);
    }

    #[test]
    fn remaining_time_follows_the_speed() {
        let total = Duration::from_secs(20);
        assert_eq!(at(10, 2.0).remaining(total), Some(Duration::from_secs(5)));
        assert_eq!(at(21, 2.0).remaining(total), Some(Duration::ZERO));
        assert_eq!(at(10, 0.0).remaining(total), None);
        // Too slow to express as a duration.
        assert_eq!(at(10, 1e-300).remaining(total), None);
    }
}
