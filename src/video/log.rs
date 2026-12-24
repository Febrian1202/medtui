//! Reads metadata from the log of `ffmpeg -i`.
//!
//! The log is meant for people, but it is all there is without `ffprobe`:
//!
//! ```text
//! Input #0, matroska,webm, from 'file:a.mkv':
//!   Metadata:
//!     title           : Liburan
//!   Duration: 00:12:04.00, start: 0.000000, bitrate: 4771 kb/s
//!   Stream #0:0: Video: hevc (Main 10), yuv420p10le(tv, bt709), 3840x2160 [SAR 1:1 DAR 16:9]
//!     Side data:
//!       Display Matrix: rotation of 90.00 degrees
//!   Stream #0:1(eng): Audio: ac3, 48000 Hz, 5.1(side), fltp, 448 kb/s (default)
//! ```
//!
//! Tags are indented further than the lines that matter, so a tag's text can't
//! pass for one of them. Side data is indented like tags, but only the names of
//! tags are padded to 16 characters.

use std::{collections::BTreeMap, time::Duration};

use super::probe::{Metadata, Stream, is_hdr_transfer, rotated};

/// Parses the description of the first input. Returns `None` if FFmpeg couldn't
/// open it.
pub(super) fn parse_log(log: &str) -> Option<Metadata> {
    let mut lines = log.lines();
    lines.find(|line| line.starts_with("Input #0, "))?;

    let mut duration = None;
    // MPEG-TS repeats streams that belong to several programs.
    let mut streams = BTreeMap::new();
    let mut last = None;
    for line in lines {
        if let Some(rest) = line.strip_prefix("  Duration: ") {
            duration = rest.split(',').next().and_then(parse_duration);
        } else if let Some((index, stream)) =
            line.strip_prefix("  Stream #0:").and_then(parse_stream)
        {
            streams.insert(index, stream);
            last = Some(index);
        } else if let Some(degrees) = parse_rotation(line)
            && let Some(stream) = last.and_then(|index| streams.get_mut(&index))
            && let Stream::Video {
                size: Some(size), ..
            } = stream
        {
            *size = rotated(*size, degrees);
        }
    }
    Some(Metadata {
        duration,
        video_end: None,
        streams: streams.into_values().collect(),
    })
}

/// Parses the line about a video that has to be turned before it is shown.
fn parse_rotation(line: &str) -> Option<f64> {
    let text = line.trim_start();
    let degrees = text
        .strip_prefix("Display Matrix: rotation of ")
        // Before FFmpeg 8.
        .or_else(|| text.strip_prefix("displaymatrix: rotation of "))?;
    first_word(degrees).parse().ok()
}

/// Parses `01:02:03.45`. Returns `None` for `N/A`.
pub(super) fn parse_duration(text: &str) -> Option<Duration> {
    let mut parts = text.split(':');
    let hours: u64 = parts.next()?.parse().ok()?;
    let minutes: u64 = parts.next()?.parse().ok()?;
    let seconds: f64 = parts.next()?.parse().ok()?;
    let whole = Duration::from_secs(hours.checked_mul(3600)?.checked_add(minutes * 60)?);
    whole.checked_add(Duration::try_from_secs_f64(seconds).ok()?)
}

/// Parses what follows `Stream #0:`, such as `1[0x2](eng): Audio: aac, …`.
fn parse_stream(text: &str) -> Option<(u32, Stream)> {
    let (id, text) = text.split_once(": ")?;
    let index = id.split(['[', '(']).next()?.parse().ok()?;
    let (kind, properties) = text.split_once(": ")?;
    // This also splits inside brackets, as in `yuv420p(tv, bt709)`. That's fine:
    // every value is read from the start of its field.
    let fields: Vec<_> = properties.split(',').map(str::trim).collect();
    // The codec may be followed by its profile and tag: `aac (LC) (mp4a / …)`.
    let codec = fields.first().and_then(|field| known(first_word(field)));

    let stream = match kind {
        "Video" if properties.contains("(attached pic)") => Stream::CoverArt,
        "Video" => Stream::Video {
            codec,
            pixel_format: fields
                .get(1)
                .and_then(|field| known(field.split('(').next()?)),
            size: fields.iter().find_map(|field| parse_size(field)),
            centi_fps: fields.iter().find_map(|field| parse_frame_rate(field)),
            // Follows the pixel format: `yuv420p10le(tv, bt2020nc/bt2020/smpte2084)`.
            is_hdr: fields.iter().skip(1).any(|field| {
                let transfer = field.trim_end_matches(')').rsplit('/').next();
                transfer.is_some_and(is_hdr_transfer)
            }),
        },
        "Audio" => Stream::Audio {
            codec,
            layout: fields
                .iter()
                .skip_while(|field| !field.ends_with(" Hz"))
                .nth(1)
                // Without a layout, FFmpeg writes `3 channels` instead.
                .filter(|field| !field.ends_with(" channels"))
                .and_then(|field| known(first_word(field))),
        },
        "Subtitle" => Stream::Subtitle { codec },
        _ => Stream::Other,
    };
    Some((index, stream))
}

fn first_word(text: &str) -> &str {
    text.split(' ').next().unwrap_or_default()
}

fn known(value: &str) -> Option<String> {
    (!matches!(value, "" | "none" | "unknown")).then(|| value.into())
}

/// Parses `320x180 [SAR 1:1 DAR 16:9]`.
fn parse_size(field: &str) -> Option<(u32, u32)> {
    let (width, height) = first_word(field).split_once('x')?;
    Some((width.parse().ok()?, height.parse().ok()?))
}

/// Parses `29.97 fps`.
fn parse_frame_rate(field: &str) -> Option<u32> {
    let rate: f64 = field.strip_suffix(" fps")?.parse().ok()?;
    Some((rate * 100.0).round() as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn video(codec: &str, pixel_format: Option<&str>, size: Option<(u32, u32)>) -> Stream {
        Stream::Video {
            codec: Some(codec.into()),
            pixel_format: pixel_format.map(Into::into),
            size,
            centi_fps: None,
            is_hdr: false,
        }
    }

    fn audio(codec: &str, layout: Option<&str>) -> Stream {
        Stream::Audio {
            codec: Some(codec.into()),
            layout: layout.map(Into::into),
        }
    }

    fn streams(lines: &str) -> Vec<Stream> {
        let log = format!("Input #0, matroska,webm, from 'file:a.mkv':\n{lines}");
        parse_log(&log).expect("input was opened").streams
    }

    #[test]
    fn tags_that_imitate_the_log_are_ignored() {
        let log = "\
Input #0, matroska,webm, from 'file:multi.mkv':
  Metadata:
    title           : x
                    :   Stream #0:9: Video: fake, yuv420p, 1x1
                    :   Duration: 09:09:09.09
  Duration: 01:02:03.45, start: 0.000000, bitrate: 763 kb/s
  Stream #0:0: Video: h264 (High), yuv420p(tv, progressive), 320x180 [SAR 1:1 DAR 16:9]
    Metadata:
      DURATION        : 00:00:01.000000000
  Stream #0:1(eng): Audio: aac (LC), 44100 Hz, mono, fltp (default)
At least one output file must be specified
";
        assert_eq!(
            parse_log(log),
            Some(Metadata {
                duration: Some(Duration::from_millis(3_723_450)),
                video_end: None,
                streams: vec![
                    video("h264", Some("yuv420p"), Some((320, 180))),
                    audio("aac", Some("mono")),
                ],
            })
        );
    }

    #[test]
    fn details_in_brackets_do_not_hide_the_values() {
        let lines = "
  Stream #0:0[0x1](und): Video: hevc (Main 10) (hvc1 / 0x31637668), yuv420p10le(tv, bt2020nc/bt2020/smpte2084, progressive), 3840x2160 [SAR 1:1 DAR 16:9], 23.98 fps, 23.98 tbr
  Stream #0:1: Audio: ac3, 48000 Hz, 5.1(side), fltp, 448 kb/s
";
        assert_eq!(
            streams(lines),
            [
                Stream::Video {
                    codec: Some("hevc".into()),
                    pixel_format: Some("yuv420p10le".into()),
                    size: Some((3840, 2160)),
                    centi_fps: Some(2398),
                    is_hdr: true,
                },
                audio("ac3", Some("5.1(side)")),
            ]
        );
    }

    #[test]
    fn unknown_properties_are_none() {
        let lines = "
  Stream #0:0: Video: h264, none, 90k tbr
  Stream #0:1: Audio: pcm_s16le, 48000 Hz, 3 channels, s16
  Stream #0:2: Audio: none
  Stream #0:3: Data: none
";
        assert_eq!(
            streams(lines),
            [
                video("h264", None, None),
                audio("pcm_s16le", None),
                Stream::Audio {
                    codec: None,
                    layout: None
                },
                Stream::Other,
            ]
        );
    }

    // MPEG-TS lists streams per program: out of order, and once per program.
    #[test]
    fn streams_are_unique_and_sorted_by_index() {
        let lines = "
  Program 1
  Stream #0:10[0x101]: Audio: mp2, 48000 Hz, stereo, fltp
  Stream #0:2[0x100]: Video: h264, yuv420p, 320x180
  Program 2
  Stream #0:10[0x101]: Audio: mp2, 48000 Hz, stereo, fltp
";
        assert_eq!(
            streams(lines),
            [
                video("h264", Some("yuv420p"), Some((320, 180))),
                audio("mp2", Some("stereo")),
            ]
        );
    }

    #[test]
    fn a_rotation_turns_the_video_it_follows() {
        for name in ["Display Matrix", "displaymatrix"] {
            let lines = format!(
                "
  Stream #0:0: Video: h264, yuv420p, 320x180
    Metadata:
      Display Matrix  : rotation of 90.00 degrees
      title           : x
                      : {name}: rotation of 90.00 degrees
  Stream #0:1: Video: h264, yuv420p, 320x180
    Side data:
      {name}: rotation of -90.00 degrees
"
            );
            assert_eq!(
                streams(&lines),
                [
                    video("h264", Some("yuv420p"), Some((320, 180))),
                    video("h264", Some("yuv420p"), Some((180, 320))),
                ]
            );
        }
    }

    #[test]
    fn missing_duration_is_unknown() {
        let log = "Input #0, matroska,webm, from 'a':\n  Duration: N/A, start: 0.000000\n";
        assert_eq!(parse_log(log), Some(Metadata::default()));
    }

    #[test]
    fn unopened_input_has_no_metadata() {
        let log = "[in#0 @ 0x5] Error opening input: No such file or directory\n";
        assert_eq!(parse_log(log), None);
    }
}
