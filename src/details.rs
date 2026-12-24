//! What the File panel tells about a file, apart from its size.

use std::time::Duration;

use crate::{
    format,
    picture::Picture,
    text,
    video::probe::{Metadata, Stream},
};

const SEPARATOR: &str = " · ";

/// What was read from inside a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Details {
    Video(Metadata),
    Image(Picture),
}

/// The details of a file, or why there are none, as a message for the user.
pub(crate) type Inspected = Result<Details, &'static str>;

impl Details {
    /// The length of a video, if known.
    pub(crate) fn duration(&self) -> Option<Duration> {
        match self {
            Self::Video(metadata) => metadata.duration,
            Self::Image(_) => None,
        }
    }

    /// Width and height as shown.
    pub(crate) fn dimensions(&self) -> Option<(u32, u32)> {
        match self {
            Self::Video(metadata) => metadata.streams.iter().find_map(|stream| match stream {
                Stream::Video { size, .. } => *size,
                _ => None,
            }),
            Self::Image(picture) => Some(picture.size),
        }
    }

    /// Two lines of at most `width` cells that are safe to draw.
    pub(crate) fn lines(&self, width: usize) -> [String; 2] {
        let lines = match self {
            Self::Video(metadata) => [picture_line(metadata, width), sound_line(metadata)],
            Self::Image(picture) => image_lines(picture),
        };
        lines.map(|line| text::truncate(&text::sanitize(&line), width).into_owned())
    }
}

/// Dimensions such as `1920×1080`.
pub(crate) fn dimensions((width, height): (u32, u32)) -> String {
    format!("{width}×{height}")
}

/// Such as `3840×2160 · HEVC 10-bit HDR · 24 fps`.
fn picture_line(metadata: &Metadata, width: usize) -> String {
    let video = metadata.streams.iter().find_map(|stream| match stream {
        Stream::Video {
            codec,
            pixel_format,
            size,
            centi_fps,
            is_hdr,
        } => Some((codec, pixel_format, size, centi_fps, is_hdr)),
        _ => None,
    });
    let Some((codec, pixel_format, size, centi_fps, is_hdr)) = video else {
        return "Tanpa trek video".into();
    };
    let mut format = vec![
        codec
            .as_deref()
            .map_or("codec tak dikenal".into(), codec_name),
    ];
    if let Some(bits) = pixel_format.as_deref().and_then(high_bit_depth) {
        format.push(format!("{bits}-bit"));
    }
    if *is_hdr {
        format.push("HDR".into());
    }
    let line = |fps: Option<String>| {
        let parts = [size.map(dimensions), Some(format.join(" ")), fps];
        parts
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(SEPARATOR)
    };
    let exact = line(centi_fps.map(format::frame_rate));
    if text::width(&exact) <= width {
        exact
    } else {
        // Decimals matter less than the unit after them.
        line(centi_fps.map(|rate| format::frame_rate((rate + 50) / 100 * 100)))
    }
}

/// Such as `AC-3 5.1 +1 trek · 1 subtitle PGS`.
fn sound_line(metadata: &Metadata) -> String {
    let first = metadata.streams.iter().find_map(|stream| match stream {
        Stream::Audio { codec, layout } => Some((codec, layout)),
        _ => None,
    });
    let audio = match first {
        None => "Tanpa audio".into(),
        Some((codec, layout)) => {
            let mut audio = codec
                .as_deref()
                .map_or("Audio tak dikenal".into(), codec_name);
            // `5.1(side)` only differs in where the speakers stand.
            if let Some(layout) = layout.as_deref().and_then(|name| name.split('(').next()) {
                audio = format!("{audio} {layout}");
            }
            match metadata.audio_tracks() - 1 {
                0 => audio,
                others => format!("{audio} +{others} trek"),
            }
        }
    };

    let mut codecs = metadata.streams.iter().filter_map(|stream| match stream {
        Stream::Subtitle { codec } => Some(codec.as_deref()),
        _ => None,
    });
    let count = metadata.subtitle_tracks();
    let Some(codec) = codecs.next() else {
        return audio;
    };
    let subtitles = match codec {
        // One name can't stand for different kinds.
        Some(codec) if codecs.all(|other| other == Some(codec)) => {
            format!("{count} subtitle {}", codec_name(codec))
        }
        _ => format!("{count} subtitle"),
    };
    format!("{audio}{SEPARATOR}{subtitles}")
}

/// Such as `2048×2048 · PNG · transparan` and `sRGB · 8-bit`.
fn image_lines(picture: &Picture) -> [String; 2] {
    let mut parts = vec![dimensions(picture.size), picture.format.into()];
    if picture.has_alpha == Some(true) {
        parts.push("transparan".into());
    }
    let profile = match picture.profile.as_deref() {
        // Programs treat images without a profile as sRGB.
        None => "sRGB",
        Some(name) if name.starts_with("sRGB") => "sRGB",
        Some(name) => name,
    };
    let depth = format!("{}-bit", picture.bits_per_channel);
    [parts.join(SEPARATOR), [profile, &depth].join(SEPARATOR)]
}

/// The usual spelling of FFmpeg's name for a codec.
fn codec_name(codec: &str) -> String {
    let name = match codec {
        "h264" => "H.264",
        "h263" => "H.263",
        "mpeg4" => "MPEG-4",
        "mpeg2video" => "MPEG-2",
        "mpeg1video" => "MPEG-1",
        "prores" => "ProRes",
        "theora" => "Theora",
        "ac3" => "AC-3",
        "eac3" => "E-AC-3",
        "opus" => "Opus",
        "vorbis" => "Vorbis",
        "truehd" => "TrueHD",
        "amr_nb" | "amr_wb" => "AMR",
        "subrip" => "SRT",
        "hdmv_pgs_subtitle" => "PGS",
        "dvd_subtitle" => "VobSub",
        "dvb_subtitle" => "DVB",
        "webvtt" => "WebVTT",
        "mov_text" => "MP4",
        _ if codec.starts_with("pcm_") => "PCM",
        _ => return codec.to_uppercase(),
    };
    name.into()
}

/// Bits per channel in a pixel format such as `yuv420p10le`, if more than 8.
fn high_bit_depth(pixel_format: &str) -> Option<u32> {
    let name = pixel_format
        .strip_suffix("le")
        .or_else(|| pixel_format.strip_suffix("be"))?;
    let digits = name.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    // Some formats, such as `rgb48le`, count the bits of all channels.
    name[digits..]
        .parse()
        .ok()
        .filter(|bits| (9..=16).contains(bits))
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: usize = 36;

    fn video(codec: &str, pixel_format: &str, centi_fps: u32, is_hdr: bool) -> Stream {
        Stream::Video {
            codec: Some(codec.into()),
            pixel_format: Some(pixel_format.into()),
            size: Some((3840, 2160)),
            centi_fps: Some(centi_fps),
            is_hdr,
        }
    }

    fn audio(codec: &str, layout: &str) -> Stream {
        Stream::Audio {
            codec: Some(codec.into()),
            layout: Some(layout.into()),
        }
    }

    fn subtitle(codec: &str) -> Stream {
        Stream::Subtitle {
            codec: Some(codec.into()),
        }
    }

    fn lines(streams: Vec<Stream>) -> [String; 2] {
        let duration = None;
        Details::Video(Metadata {
            duration,
            streams,
            ..Metadata::default()
        })
        .lines(WIDTH)
    }

    #[test]
    fn videos_read_as_in_the_wireframe() {
        let streams = vec![
            video("hevc", "yuv420p10le", 2400, true),
            audio("ac3", "5.1(side)"),
            audio("aac", "stereo"),
            subtitle("hdmv_pgs_subtitle"),
        ];
        assert_eq!(
            lines(streams),
            [
                "3840×2160 · HEVC 10-bit HDR · 24 fps",
                "AC-3 5.1 +1 trek · 1 subtitle PGS"
            ]
        );
    }

    #[test]
    fn a_frame_rate_loses_its_decimals_only_if_they_do_not_fit() {
        let streams = vec![video("h264", "yuv420p", 2997, false)];
        assert_eq!(lines(streams)[0], "3840×2160 · H.264 · 29,97 fps");
        let streams = vec![video("hevc", "yuv420p10le", 2398, true)];
        assert_eq!(lines(streams)[0], "3840×2160 · HEVC 10-bit HDR · 24 fps");
    }

    #[test]
    fn missing_tracks_and_properties_are_named() {
        assert_eq!(lines(Vec::new()), ["Tanpa trek video", "Tanpa audio"]);
        let streams = vec![
            Stream::Video {
                codec: None,
                pixel_format: None,
                size: None,
                centi_fps: None,
                is_hdr: false,
            },
            Stream::Audio {
                codec: None,
                layout: None,
            },
            Stream::Subtitle { codec: None },
        ];
        assert_eq!(
            lines(streams),
            ["codec tak dikenal", "Audio tak dikenal · 1 subtitle"]
        );
    }

    #[test]
    fn different_kinds_of_subtitles_are_only_counted() {
        let same = vec![subtitle("subrip"), subtitle("subrip")];
        assert_eq!(lines(same)[1], "Tanpa audio · 2 subtitle SRT");
        let mixed = vec![subtitle("subrip"), subtitle("ass")];
        assert_eq!(lines(mixed)[1], "Tanpa audio · 2 subtitle");
    }

    #[test]
    fn only_more_than_eight_bits_are_mentioned() {
        for (name, expected) in [
            ("yuv420p", None),
            ("yuv420p10le", Some(10)),
            ("yuv444p12be", Some(12)),
            ("p010le", Some(10)),
            ("gray16le", Some(16)),
            ("rgb48le", None),
            ("rgb24", None),
            ("le", None),
            ("", None),
        ] {
            assert_eq!(high_bit_depth(name), expected, "{name}");
        }
    }

    #[test]
    fn images_read_as_in_the_wireframe() {
        let picture = Picture {
            size: (2048, 2048),
            format: "PNG",
            has_alpha: Some(true),
            profile: Some("sRGB IEC61966-2.1".into()),
            bits_per_channel: 8,
        };
        let expected = ["2048×2048 · PNG · transparan", "sRGB · 8-bit"];
        assert_eq!(Details::Image(picture.clone()).lines(WIDTH), expected);

        let photo = Picture {
            format: "JPG",
            has_alpha: Some(false),
            profile: Some("Display P3".into()),
            ..picture.clone()
        };
        let expected = ["2048×2048 · JPG", "Display P3 · 8-bit"];
        assert_eq!(Details::Image(photo).lines(WIDTH), expected);

        let untagged = Picture {
            profile: None,
            ..picture
        };
        assert_eq!(Details::Image(untagged).lines(WIDTH)[1], "sRGB · 8-bit");
    }

    #[test]
    fn text_from_the_file_is_made_safe_and_fits() {
        let picture = Picture {
            size: (1, 1),
            format: "PNG",
            has_alpha: None,
            profile: Some(format!("a\x1b[31m{}", "日本".repeat(30))),
            bits_per_channel: 8,
        };
        let [_, line] = Details::Image(picture).lines(WIDTH);
        assert!(line.starts_with("a\u{fffd}[31m日"), "{line}");
        assert!(text::width(&line) <= WIDTH, "{line}");
    }
}
