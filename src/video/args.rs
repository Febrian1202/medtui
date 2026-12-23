//! Builds FFmpeg's command line.

use std::{ffi::OsString, path::Path};

use super::VideoSettings;

/// Arguments for encoding `source` into the temporary file `part`.
pub(super) fn encode_args(source: &Path, part: &Path, settings: &VideoSettings) -> Vec<OsString> {
    let crf = settings.crf.to_string();
    let scale = scale_filter(settings.max_short_side);
    let audio_bitrate = format!("{}k", settings.audio_kbps);

    // `-y` only ever overwrites our own part file. Without it, FFmpeg can skip
    // the encode and still exit with code 0.
    let mut args: Vec<OsString> = ["-nostdin", "-y", "-hide_banner"].map(Into::into).into();
    args.extend(["-progress", "pipe:1", "-nostats", "-i"].map(Into::into));
    args.push(file_url(source));
    // Capital V skips cover art.
    args.extend(["-map", "0:V:0", "-map", "0:a:0?"].map(Into::into));
    args.extend(["-c:v", "libx264", "-preset", settings.speed, "-crf", &crf].map(Into::into));
    args.extend(["-pix_fmt", "yuv420p", "-vf", &scale].map(Into::into));
    args.extend(["-c:a", "aac", "-b:a", &audio_bitrate].map(Into::into));
    // Maps layouts such as AC-3's 5.1(side) to ones that players recognize.
    args.extend(["-af", "aformat=channel_layouts=7.1|5.1|stereo|mono"].map(Into::into));
    // The extension is `.part`, so FFmpeg can't guess the container.
    args.extend(["-movflags", "+faststart", "-f", "mp4"].map(Into::into));
    args.push(file_url(part));
    args
}

/// Limits the shorter side to `max` without enlarging, keeping both sides even.
fn scale_filter(max: u32) -> String {
    format!(
        "scale=w='if(gte(iw,ih),-2,trunc(min({max},iw)/2)*2)'\
         :h='if(gte(iw,ih),trunc(min({max},ih)/2)*2,-2)'"
    )
}

/// Names a local file so that FFmpeg can't mistake it for an option or, when
/// it contains a colon, for a protocol such as `http:`.
pub(super) fn file_url(path: &Path) -> OsString {
    let mut url = OsString::from("file:");
    url.push(path);
    url
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::video::FAST_1080P;

    #[test]
    fn fast_1080p_uses_the_preset_and_every_mandatory_argument() {
        let args = encode_args(
            Path::new("-klip a.mov"),
            Path::new("out/x.part"),
            &FAST_1080P,
        );
        let expected = [
            "-nostdin",
            "-y",
            "-hide_banner",
            "-progress",
            "pipe:1",
            "-nostats",
            "-i",
            "file:-klip a.mov",
            "-map",
            "0:V:0",
            "-map",
            "0:a:0?",
            "-c:v",
            "libx264",
            "-preset",
            "veryfast",
            "-crf",
            "22",
            "-pix_fmt",
            "yuv420p",
            "-vf",
            "scale=w='if(gte(iw,ih),-2,trunc(min(1080,iw)/2)*2)':h='if(gte(iw,ih),trunc(min(1080,ih)/2)*2,-2)'",
            "-c:a",
            "aac",
            "-b:a",
            "160k",
            "-af",
            "aformat=channel_layouts=7.1|5.1|stereo|mono",
            "-movflags",
            "+faststart",
            "-f",
            "mp4",
            "file:out/x.part",
        ];
        assert_eq!(args, expected.map(OsString::from));
    }
}
