//! Reads video metadata with `ffprobe`.

use std::{path::Path, process::Stdio, time::Duration};

use anyhow::{Context, bail};
use serde::Deserialize;
use tokio::process::Command;

use super::{args::file_url, printable, tools::Tools};

/// What the app needs to know about a source before encoding it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Metadata {
    pub(crate) duration: Option<Duration>,
    /// Whether there is a real video track. Cover art doesn't count.
    pub(crate) has_video: bool,
    pub(crate) audio_tracks: usize,
    pub(crate) subtitle_tracks: usize,
}

/// Runs `ffprobe` on `source`.
pub(crate) async fn probe(tools: &Tools, source: &Path) -> anyhow::Result<Metadata> {
    let output = Command::new(&tools.ffprobe)
        .args(["-v", "error", "-print_format", "json"])
        .args(["-show_format", "-show_streams"])
        .arg(file_url(source))
        .stdin(Stdio::null())
        .kill_on_drop(true)
        .output()
        .await
        .context("ffprobe tidak bisa dijalankan")?;
    if !output.status.success() {
        let log = String::from_utf8_lossy(&output.stderr);
        bail!(
            "video tidak bisa dibaca: {}",
            printable(log.lines().last().unwrap_or("ffprobe gagal tanpa pesan"))
        );
    }
    parse(&output.stdout).context("keluaran ffprobe tidak dikenali")
}

#[derive(Deserialize)]
struct Report {
    #[serde(default)]
    streams: Vec<Stream>,
    #[serde(default)]
    format: Format,
}

#[derive(Deserialize)]
struct Stream {
    codec_type: Option<String>,
    #[serde(default)]
    disposition: Disposition,
}

#[derive(Default, Deserialize)]
struct Disposition {
    #[serde(default)]
    attached_pic: u8,
}

#[derive(Default, Deserialize)]
struct Format {
    duration: Option<String>,
}

impl Report {
    fn tracks(&self, kind: &str) -> impl Iterator<Item = &Stream> {
        self.streams
            .iter()
            .filter(move |stream| stream.codec_type.as_deref() == Some(kind))
    }
}

fn parse(json: &[u8]) -> serde_json::Result<Metadata> {
    let report: Report = serde_json::from_slice(json)?;
    let seconds = report.format.duration.as_deref();
    Ok(Metadata {
        duration: seconds
            .and_then(|seconds| seconds.parse().ok())
            .and_then(|seconds| Duration::try_from_secs_f64(seconds).ok()),
        has_video: report
            .tracks("video")
            .any(|stream| stream.disposition.attached_pic == 0),
        audio_tracks: report.tracks("audio").count(),
        subtitle_tracks: report.tracks("subtitle").count(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_tracks_and_reads_the_duration() {
        let json = br#"{
            "streams": [
                {"codec_type": "video", "disposition": {"attached_pic": 0}},
                {"codec_type": "audio"}, {"codec_type": "audio"},
                {"codec_type": "subtitle"}, {"codec_type": "data"}, {}
            ],
            "format": {"duration": "2.500000"}
        }"#;
        assert_eq!(
            parse(json).expect("valid JSON"),
            Metadata {
                duration: Some(Duration::from_millis(2500)),
                has_video: true,
                audio_tracks: 2,
                subtitle_tracks: 1,
            }
        );
    }

    #[test]
    fn cover_art_is_not_a_video_track() {
        let json = br#"{"streams": [
            {"codec_type": "audio"},
            {"codec_type": "video", "disposition": {"attached_pic": 1}}
        ], "format": {}}"#;
        let metadata = parse(json).expect("valid JSON");
        assert!(!metadata.has_video);
        assert_eq!(metadata.audio_tracks, 1);
    }

    #[test]
    fn unusable_durations_are_unknown() {
        for duration in ["N/A", "-1", "NaN", "1e300"] {
            let json = format!(r#"{{"streams": [], "format": {{"duration": "{duration}"}}}}"#);
            let metadata = parse(json.as_bytes()).expect("valid JSON");
            assert_eq!(metadata.duration, None, "{duration}");
        }
    }
}
