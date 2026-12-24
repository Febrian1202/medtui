//! Which files medtui can work with, decided by their extension.

use std::path::Path;

const IMAGE_EXTENSIONS: &[&str] = &[
    "jpg", "jpeg", "png", "webp", "ico", "gif", "bmp", "tif", "tiff",
];
const VIDEO_EXTENSIONS: &[&str] = &[
    "mp4", "m4v", "mkv", "webm", "mov", "avi", "3gp", "ts", "mts", "m2ts", "mpg", "mpeg", "wmv",
    "flv", "ogv", "vob",
];

/// What a supported file holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MediaKind {
    Image,
    Video,
}

impl MediaKind {
    /// Returns `None` if the file isn't supported.
    pub(crate) fn from_path(path: &Path) -> Option<Self> {
        let extension = path.extension()?;
        let is_one_of = |known: &[&str]| {
            known
                .iter()
                .any(|known| extension.eq_ignore_ascii_case(known))
        };
        if is_one_of(IMAGE_EXTENSIONS) {
            Some(Self::Image)
        } else {
            is_one_of(VIDEO_EXTENSIONS).then_some(Self::Video)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind(name: &str) -> Option<MediaKind> {
        MediaKind::from_path(Path::new(name))
    }

    #[test]
    fn every_listed_extension_is_recognised_in_any_case() {
        for (extensions, expected) in [
            (IMAGE_EXTENSIONS, MediaKind::Image),
            (VIDEO_EXTENSIONS, MediaKind::Video),
        ] {
            for extension in extensions {
                assert_eq!(kind(&format!("a.{extension}")), Some(expected));
                let upper = extension.to_ascii_uppercase();
                assert_eq!(kind(&format!("a.b.{upper}")), Some(expected));
            }
        }
    }

    #[test]
    fn other_names_are_not_media() {
        for name in ["a.txt", "a.mp3", "mp4", ".mp4", "a.mp4.part", "a", ""] {
            assert_eq!(kind(name), None, "{name}");
        }
    }
}
