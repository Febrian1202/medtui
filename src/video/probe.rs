//! Reads video metadata with `ffprobe`, or from FFmpeg's log without it.

use std::{collections::BTreeMap, path::Path, time::Duration};

use anyhow::{Context, bail};
use serde::Deserialize;
use tokio::process::Command;

use super::{
    args::file_url,
    log::{parse_duration, parse_log},
    printable,
    tools::Tools,
};
use crate::process::output;

/// What the app knows about a source before encoding it.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Metadata {
    pub(crate) duration: Option<Duration>,
    /// When the video track ends, counted from the start of the file. Only
    /// `ffprobe` tells.
    pub(crate) video_end: Option<Duration>,
    /// Streams in the order of their index in the file.
    pub(crate) streams: Vec<Stream>,
}

/// One stream. Properties are `None` if FFmpeg doesn't know them either.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Stream {
    Video {
        codec: Option<String>,
        pixel_format: Option<String>,
        /// Width and height as shown, after any rotation.
        size: Option<(u32, u32)>,
        /// Average frames per second, times 100. That is all FFmpeg's log tells.
        centi_fps: Option<u32>,
        is_hdr: bool,
    },
    /// A picture attached to the file. Not a video track.
    CoverArt,
    Audio {
        codec: Option<String>,
        layout: Option<String>,
    },
    Subtitle {
        codec: Option<String>,
    },
    /// Data, attachments, and anything else that is never encoded.
    Other,
}

/// The transfer functions of HDR10 and HLG.
pub(super) fn is_hdr_transfer(name: &str) -> bool {
    matches!(name, "smpte2084" | "arib-std-b67")
}

/// Turns a stored size into the one players show.
pub(super) fn rotated((width, height): (u32, u32), degrees: f64) -> (u32, u32) {
    // Phones only store quarter turns, in either direction.
    if (degrees.abs() % 180.0 - 90.0).abs() < 45.0 {
        (height, width)
    } else {
        (width, height)
    }
}

impl Metadata {
    pub(crate) fn has_video(&self) -> bool {
        self.streams
            .iter()
            .any(|stream| matches!(stream, Stream::Video { .. }))
    }

    pub(crate) fn audio_tracks(&self) -> usize {
        self.streams
            .iter()
            .filter(|stream| matches!(stream, Stream::Audio { .. }))
            .count()
    }

    pub(crate) fn subtitle_tracks(&self) -> usize {
        self.streams
            .iter()
            .filter(|stream| matches!(stream, Stream::Subtitle { .. }))
            .count()
    }
}

/// Reads the metadata of `source`.
///
/// Prefers `ffprobe`, whose output is made for programs. If it is missing or
/// fails for any reason, FFmpeg gets to try, and its error is the one reported.
pub(crate) async fn probe(tools: &Tools, source: &Path) -> anyhow::Result<Metadata> {
    if let Some(ffprobe) = &tools.ffprobe
        && let Ok(metadata) = probe_with_ffprobe(ffprobe, source).await
    {
        return Ok(metadata);
    }
    probe_with_ffmpeg(&tools.ffmpeg, source).await
}

async fn probe_with_ffprobe(ffprobe: &Path, source: &Path) -> anyhow::Result<Metadata> {
    let mut command = Command::new(ffprobe);
    command
        .args(["-v", "error", "-print_format", "json"])
        .args(["-show_format", "-show_streams"])
        .arg(file_url(source));
    let output = output(command)
        .await
        .context("ffprobe tidak bisa dijalankan")?;
    if !output.status.success() {
        bail!("video tidak bisa dibaca: {}", last_line(&output.stderr));
    }
    parse_json(&output.stdout).context("keluaran ffprobe tidak dikenali")
}

async fn probe_with_ffmpeg(ffmpeg: &Path, source: &Path) -> anyhow::Result<Metadata> {
    let mut command = Command::new(ffmpeg);
    command
        .args(["-nostdin", "-hide_banner", "-i"])
        .arg(file_url(source))
        // The parser can't read a log with colors.
        .env("AV_LOG_FORCE_NOCOLOR", "1");
    let output = output(command)
        .await
        .context("FFmpeg tidak bisa dijalankan")?;
    // The exit code says nothing: without an output file it is always 1.
    parse_log(&String::from_utf8_lossy(&output.stderr))
        .with_context(|| format!("video tidak bisa dibaca: {}", last_line(&output.stderr)))
}

fn last_line(log: &[u8]) -> String {
    let log = String::from_utf8_lossy(log);
    printable(log.trim_end().lines().last().unwrap_or("tidak ada pesan"))
}

#[derive(Deserialize)]
struct Report {
    #[serde(default)]
    streams: Vec<ReportStream>,
    #[serde(default)]
    format: ReportFormat,
}

#[derive(Deserialize)]
struct ReportStream {
    index: u32,
    codec_type: Option<String>,
    codec_name: Option<String>,
    pix_fmt: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    channel_layout: Option<String>,
    avg_frame_rate: Option<String>,
    color_transfer: Option<String>,
    start_time: Option<String>,
    duration: Option<String>,
    #[serde(default)]
    tags: BTreeMap<String, String>,
    #[serde(default)]
    side_data_list: Vec<SideData>,
    #[serde(default)]
    disposition: Disposition,
}

#[derive(Deserialize)]
struct SideData {
    rotation: Option<f64>,
}

#[derive(Default, Deserialize)]
struct Disposition {
    #[serde(default)]
    attached_pic: u8,
}

#[derive(Default, Deserialize)]
struct ReportFormat {
    start_time: Option<String>,
    duration: Option<String>,
}

fn parse_json(json: &[u8]) -> serde_json::Result<Metadata> {
    let report: Report = serde_json::from_slice(json)?;
    let duration = report.format.duration.as_deref().and_then(parse_seconds);
    let video_end = video_end(&report);
    let streams: BTreeMap<_, _> = report
        .streams
        .into_iter()
        .map(|stream| (stream.index, stream.into()))
        .collect();
    Ok(Metadata {
        duration,
        video_end,
        streams: streams.into_values().collect(),
    })
}

/// When the first video track ends, counted from the start of the file.
fn video_end(report: &Report) -> Option<Duration> {
    let track = report.streams.iter().find(|stream| {
        stream.codec_type.as_deref() == Some("video") && stream.disposition.attached_pic == 0
    })?;
    // Matroska has no such field, but most programs that write it add a tag,
    // which counts from the start of the file already.
    let tagged = || parse_duration(track.tags.get("DURATION")?);
    let end = track
        .duration
        .as_deref()
        .and_then(parse_seconds)
        .and_then(|duration| {
            let start = |text: Option<&str>| -> f64 {
                text.and_then(|text| text.parse().ok()).unwrap_or_default()
            };
            let offset =
                start(track.start_time.as_deref()) - start(report.format.start_time.as_deref());
            Duration::try_from_secs_f64(duration.as_secs_f64() + offset).ok()
        })
        .or_else(tagged)?;
    let whole = report.format.duration.as_deref().and_then(parse_seconds);
    Some(whole.map_or(end, |whole| end.min(whole)))
}

fn parse_seconds(text: &str) -> Option<Duration> {
    Duration::try_from_secs_f64(text.parse().ok()?).ok()
}

/// Parses a fraction such as `30000/1001`. Returns `None` for `0/0`.
fn parse_frame_rate(text: &str) -> Option<u32> {
    let (frames, seconds) = text.split_once('/')?;
    let rate = frames.parse::<f64>().ok()? / seconds.parse::<f64>().ok()?;
    let hundredths = (rate * 100.0).round();
    // The cast saturates, and nothing plays that fast anyway.
    (hundredths >= 1.0 && hundredths.is_finite()).then_some(hundredths as u32)
}

impl From<ReportStream> for Stream {
    fn from(stream: ReportStream) -> Self {
        match stream.codec_type.as_deref() {
            Some("video") if stream.disposition.attached_pic != 0 => Self::CoverArt,
            Some("video") => Self::Video {
                codec: stream.codec_name,
                pixel_format: stream.pix_fmt,
                size: stream.width.zip(stream.height).map(|size| {
                    let rotation = stream.side_data_list.iter().find_map(|data| data.rotation);
                    rotated(size, rotation.unwrap_or_default())
                }),
                centi_fps: stream.avg_frame_rate.as_deref().and_then(parse_frame_rate),
                is_hdr: stream
                    .color_transfer
                    .as_deref()
                    .is_some_and(is_hdr_transfer),
            },
            Some("audio") => Self::Audio {
                codec: stream.codec_name,
                layout: stream.channel_layout,
            },
            Some("subtitle") => Self::Subtitle {
                codec: stream.codec_name,
            },
            _ => Self::Other,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{env, fs, process};

    use super::*;

    #[test]
    fn ffprobe_report_becomes_metadata() {
        let json = br#"{
            "streams": [
                {"index": 0, "codec_type": "video", "codec_name": "h264", "pix_fmt": "yuv420p",
                 "width": 640, "height": 360, "disposition": {"attached_pic": 0},
                 "avg_frame_rate": "30000/1001", "color_transfer": "smpte2084",
                 "side_data_list": [{"side_data_type": "x"}, {"rotation": -90}]},
                {"index": 1, "codec_type": "audio", "codec_name": "ac3", "channel_layout": "5.1(side)"},
                {"index": 2, "codec_type": "audio", "codec_name": "pcm_s16le"},
                {"index": 3, "codec_type": "subtitle", "codec_name": "subrip"},
                {"index": 4, "codec_type": "video", "disposition": {"attached_pic": 1}},
                {"index": 5, "codec_type": "data"}, {"index": 6}
            ],
            "format": {"duration": "2.500000"}
        }"#;
        let metadata = parse_json(json).expect("valid JSON");
        assert_eq!(
            metadata,
            Metadata {
                duration: Some(Duration::from_millis(2500)),
                video_end: None,
                streams: vec![
                    Stream::Video {
                        codec: Some("h264".into()),
                        pixel_format: Some("yuv420p".into()),
                        size: Some((360, 640)),
                        centi_fps: Some(2997),
                        is_hdr: true,
                    },
                    Stream::Audio {
                        codec: Some("ac3".into()),
                        layout: Some("5.1(side)".into()),
                    },
                    Stream::Audio {
                        codec: Some("pcm_s16le".into()),
                        layout: None,
                    },
                    Stream::Subtitle {
                        codec: Some("subrip".into()),
                    },
                    Stream::CoverArt,
                    Stream::Other,
                    Stream::Other,
                ],
            }
        );
        assert!(metadata.has_video());
        assert_eq!(metadata.audio_tracks(), 2);
        assert_eq!(metadata.subtitle_tracks(), 1);
    }

    #[test]
    fn cover_art_is_not_a_video_track() {
        let metadata = Metadata {
            streams: vec![Stream::CoverArt],
            ..Metadata::default()
        };
        assert!(!metadata.has_video());
    }

    #[test]
    fn unusable_durations_are_unknown() {
        for duration in ["N/A", "-1", "NaN", "1e300"] {
            let json = format!(r#"{{"format": {{"duration": "{duration}"}}}}"#);
            let metadata = parse_json(json.as_bytes()).expect("valid JSON");
            assert_eq!(metadata.duration, None, "{duration}");
        }
    }

    #[test]
    fn the_end_of_the_video_counts_from_the_start_of_the_file() {
        let seconds = Duration::from_secs_f64;
        for (track, format, end) in [
            (r#""duration": "2""#, r#""duration": "9""#, Some(2.0)),
            // The track starts late.
            (
                r#""start_time": "8", "duration": "12""#,
                r#""start_time": "0", "duration": "20""#,
                Some(20.0),
            ),
            // The whole file does.
            (
                r#""start_time": "1.5", "duration": "10""#,
                r#""start_time": "1.25", "duration": "11""#,
                Some(10.25),
            ),
            (
                r#""start_time": "N/A", "duration": "3""#,
                r#""start_time": "N/A""#,
                Some(3.0),
            ),
            (
                r#""start_time": "8", "tags": {"DURATION": "00:00:12.500000000"}"#,
                r#""duration": "20""#,
                Some(12.5),
            ),
            // No track ends after its file.
            (
                r#""start_time": "8", "duration": "20""#,
                r#""duration": "20""#,
                Some(20.0),
            ),
            (r#""duration": "N/A""#, r#""duration": "9""#, None),
        ] {
            let json = format!(
                r#"{{"streams": [
                    {{"index": 0, "codec_type": "audio", "duration": "99"}},
                    {{"index": 1, "codec_type": "video", "duration": "99",
                      "disposition": {{"attached_pic": 1}}}},
                    {{"index": 2, "codec_type": "video", {track}}}
                ], "format": {{{format}}}}}"#
            );
            let metadata = parse_json(json.as_bytes()).expect("valid JSON");
            assert_eq!(metadata.video_end, end.map(seconds), "{track}");
        }
    }

    #[test]
    fn frame_rates_are_rounded_to_hundredths() {
        let cases = [
            ("25/1", Some(2500)),
            ("24000/1001", Some(2398)),
            ("0/0", None),
            ("0/1", None),
            ("1/0", None),
            ("N/A", None),
        ];
        for (text, expected) in cases {
            assert_eq!(parse_frame_rate(text), expected, "{text}");
        }
    }

    #[test]
    fn only_quarter_turns_swap_width_and_height() {
        for degrees in [90.0, -90.0, 270.0, -270.0] {
            assert_eq!(rotated((4, 3), degrees), (3, 4), "{degrees}");
        }
        for degrees in [0.0, 180.0, -180.0, 360.0, f64::NAN] {
            assert_eq!(rotated((4, 3), degrees), (4, 3), "{degrees}");
        }
    }

    fn tools() -> Tools {
        Tools::find(&env::var_os("PATH").expect("PATH is set")).expect("ffmpeg is on PATH")
    }

    fn block_on<F: Future>(future: F) -> F::Output {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime starts")
            .block_on(future)
    }

    const VIDEO: &str = "-f lavfi -i testsrc2=s=320x180:d=1";
    const AUDIO: &str = "-f lavfi -i sine=d=1";
    const X264: &str = "-c:v libx264 -preset ultrafast";

    /// A filter that tags the frames. As output options, not all tags would make
    /// it into the file.
    fn bt2020(transfer: &str) -> String {
        format!(
            "format=yuv420p10le,setparams=color_primaries=bt2020:color_trc={transfer}:\
             colorspace=bt2020nc"
        )
    }

    // Both readers look at the same real files, so FFmpeg's log format is tested
    // on every version and OS that runs the tests.
    #[test]
    fn both_readers_agree_on_the_media_set() {
        let clips = [
            (
                "portrait.mp4",
                format!("-f lavfi -i testsrc2=s=180x320:d=1 {X264}"),
            ),
            (
                "odd_444.mkv",
                format!("-f lavfi -i testsrc2=s=321x181:d=1 {X264} -pix_fmt yuv444p"),
            ),
            (
                "hdr.mkv",
                format!("{VIDEO} -vf {} -c:v ffv1", bt2020("smpte2084")),
            ),
            (
                "tracks.mkv",
                format!(
                    "{VIDEO} {AUDIO} {AUDIO} -i s.srt -map 0 -map 1 -map 2 -map 3 {X264} \
                     -c:a:0 aac -c:a:1 flac -c:s srt -metadata:s:a:0 language=ind"
                ),
            ),
            (
                "surround.mkv",
                format!("{VIDEO} {AUDIO} -af aformat=channel_layouts=5.1(side) {X264} -c:a ac3"),
            ),
            (
                "mov_text.mp4",
                format!("{VIDEO} -i s.srt -map 0 -map 1 {X264} -c:s mov_text"),
            ),
            (
                "no_duration.mkv",
                format!("{VIDEO} {X264} -f matroska -live 1"),
            ),
            (
                "song.m4a",
                format!(
                    "{AUDIO} -i cover.png -map 0 -map 1 -c:a aac -c:v copy \
                     -disposition:v attached_pic"
                ),
            ),
            (
                "cover.mp4",
                format!(
                    "{VIDEO} -i cover.png -map 0 -map 1 -c:v:0 libx264 -preset ultrafast \
                     -c:v:1 copy -disposition:v:1 attached_pic"
                ),
            ),
            (
                "ntsc.mp4",
                format!("-f lavfi -i testsrc2=s=320x180:d=1:r=30000/1001 {X264}"),
            ),
            // As phones store portrait video.
            (
                "rotated.mp4",
                "-display_rotation 90 -i ntsc.mp4 -c copy".into(),
            ),
            (
                "hlg.mkv",
                format!("{VIDEO} -vf {} -c:v ffv1", bt2020("arib-std-b67")),
            ),
            ("broadcast.ts", format!("{VIDEO} {AUDIO} {X264} -c:a mp2")),
            ("raw.avi", format!("{VIDEO} -c:v rawvideo -pix_fmt bgr24")),
        ];
        let dir = tempfile::tempdir().expect("temp dir");
        let ffmpeg = |name: &str, args: &str| {
            let status = process::Command::new("ffmpeg")
                .current_dir(dir.path())
                .args(["-nostdin", "-v", "error"])
                .args(args.split_whitespace())
                .arg(name)
                .status();
            assert!(status.expect("ffmpeg starts").success(), "{name}");
        };
        let subtitle = "1\n00:00:00,000 --> 00:00:01,000\nhalo\n";
        fs::write(dir.path().join("s.srt"), subtitle).expect("written");
        ffmpeg("cover.png", &format!("{VIDEO} -frames:v 1"));

        let tools = tools();
        let ffprobe = tools.ffprobe.as_deref().expect("ffprobe is on PATH");
        for (name, args) in clips {
            ffmpeg(name, &args);
            let source = dir.path().join(name);
            let json = block_on(probe_with_ffprobe(ffprobe, &source)).expect(name);
            let log = block_on(probe_with_ffmpeg(&tools.ffmpeg, &source)).expect(name);

            assert!(!json.streams.is_empty(), "{name}");
            assert_eq!(log.streams, json.streams, "{name}");
            if let Some(Stream::Video { size, is_hdr, .. }) = json.streams.first() {
                assert_eq!(
                    *size == Some((180, 320)),
                    ["portrait.mp4", "rotated.mp4"].contains(&name)
                );
                assert_eq!(*is_hdr, ["hdr.mkv", "hlg.mkv"].contains(&name), "{name}");
            }
            // The log is only precise to a hundredth of a second.
            assert_eq!(log.duration.is_some(), name != "no_duration.mkv", "{name}");
            match (log.duration, json.duration) {
                (Some(log), Some(json)) => {
                    assert!(log.abs_diff(json) <= Duration::from_millis(10), "{name}");
                }
                (log, json) => assert_eq!(log, json, "{name}"),
            }
        }
    }

    #[test]
    fn files_that_are_not_media_fail_with_ffmpegs_reason() {
        let dir = tempfile::tempdir().expect("temp dir");
        let source = dir.path().join("rusak.mp4");
        fs::write(&source, "bukan video").expect("written");
        let error = block_on(probe_with_ffmpeg(&tools().ffmpeg, &source));
        let error = error.expect_err("there is nothing to read").to_string();
        assert!(error.contains("Invalid data found"), "{error}");
    }
}
