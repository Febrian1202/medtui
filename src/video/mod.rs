//! Video compression with FFmpeg running as a separate process.

mod args;
pub(crate) mod encode;
mod log;
pub(crate) mod output;
pub(crate) mod probe;
pub(crate) mod progress;
pub(crate) mod tools;

/// The adjustable part of an H.264 + AAC encode into MP4.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct VideoSettings {
    pub(crate) crf: u8,
    /// The encoder's speed preset, such as `veryfast`.
    pub(crate) speed: &'static str,
    /// Upper limit for the shorter side of the picture, in pixels.
    pub(crate) max_short_side: u32,
    pub(crate) audio_kbps: u32,
}

/// File extension of the output container.
pub(crate) const EXTENSION: &str = "mp4";

pub(crate) const FAST_1080P: VideoSettings = VideoSettings {
    crf: 22,
    speed: "veryfast",
    max_short_side: 1080,
    audio_kbps: 160,
};

/// FFmpeg logs the source's name and tags, which could contain escape sequences.
fn printable(line: &str) -> String {
    line.replace(char::is_control, " ")
}
