//! Reads what is known about an image without decoding its pixels.

use std::{fs::File, io::BufReader, path::Path};

use image::{
    ImageDecoder, ImageFormat, ImageReader, ImageResult,
    metadata::Orientation::{Rotate90, Rotate90FlipH, Rotate270, Rotate270FlipH},
};

/// What the app knows about an image before converting it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Picture {
    /// Width and height as shown, after applying the EXIF orientation.
    pub(crate) size: (u32, u32),
    /// Decided by the content, not by the file's extension.
    pub(crate) format: &'static str,
    /// Whether pixels can be transparent. `None` if only decoding would tell.
    pub(crate) has_alpha: Option<bool>,
    /// Name of the embedded color profile, if it has one.
    pub(crate) profile: Option<String>,
    pub(crate) bits_per_channel: u16,
}

impl Picture {
    /// Blocks while it reads the start of the file, or all of a JPEG.
    pub(crate) fn read(file: &Path) -> ImageResult<Self> {
        let mut reader = ImageReader::new(BufReader::new(File::open(file)?));
        // The extension only decides if the content doesn't.
        if let Ok(format) = ImageFormat::from_path(file) {
            reader.set_format(format);
        }
        let reader = reader.with_guessed_format()?;
        let format = reader.format();
        let mut decoder = reader.into_decoder()?;

        let (width, height) = decoder.dimensions();
        // Neither a broken orientation nor a broken profile makes the image
        // unusable.
        let is_turned = matches!(
            decoder.orientation(),
            Ok(Rotate90 | Rotate270 | Rotate90FlipH | Rotate270FlipH)
        );
        let color = decoder.original_color_type();
        let profile = decoder.icc_profile().ok().flatten();
        Ok(Self {
            size: if is_turned {
                (height, width)
            } else {
                (width, height)
            },
            format: format.map_or("gambar", name),
            // The decoder always adds an alpha channel to a GIF.
            has_alpha: (format != Some(ImageFormat::Gif)).then(|| decoder.color_type().has_alpha()),
            profile: profile.map(|profile| {
                profile_name(&profile).unwrap_or_else(|| "profil tanpa nama".into())
            }),
            bits_per_channel: color.bits_per_pixel() / u16::from(color.channel_count()),
        })
    }
}

fn name(format: ImageFormat) -> &'static str {
    match format {
        ImageFormat::Png => "PNG",
        ImageFormat::Jpeg => "JPG",
        ImageFormat::Gif => "GIF",
        ImageFormat::WebP => "WebP",
        ImageFormat::Tiff => "TIFF",
        ImageFormat::Bmp => "BMP",
        ImageFormat::Ico => "ICO",
        // The others are not compiled in, so they have no decoder.
        _ => "gambar",
    }
}

/// Reads the description from an ICC profile. Every version stores it under the
/// same tag, but version 4 in another type.
fn profile_name(profile: &[u8]) -> Option<String> {
    const TAG_TABLE: usize = 128;
    const TAG_LENGTH: usize = 12;
    let count = number(profile, TAG_TABLE)?;
    let tag = profile
        .get(TAG_TABLE + 4..)?
        .as_chunks::<TAG_LENGTH>()
        .0
        .iter()
        .take(count)
        .find(|tag| tag.starts_with(b"desc"))?;
    let text = profile.get(number(tag, 4)?..)?;
    let name = match text.get(..4)? {
        b"desc" => {
            let length = number(text, 8)?;
            String::from_utf8_lossy(text.get(12..)?.get(..length)?).into_owned()
        }
        // The first translation is good enough.
        b"mluc" => {
            let (length, offset) = (number(text, 20)?, number(text, 24)?);
            let (units, _) = text.get(offset..)?.get(..length)?.as_chunks();
            let units: Vec<_> = units.iter().copied().map(u16::from_be_bytes).collect();
            String::from_utf16_lossy(&units)
        }
        _ => return None,
    };
    let name = name.trim_matches(|c: char| c == '\0' || c.is_whitespace());
    (!name.is_empty()).then(|| name.into())
}

/// The big-endian number at `offset`.
fn number(bytes: &[u8], offset: usize) -> Option<usize> {
    let bytes = bytes.get(offset..)?.first_chunk()?;
    usize::try_from(u32::from_be_bytes(*bytes)).ok()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use image::{
        ExtendedColorType, ImageEncoder,
        codecs::{jpeg::JpegEncoder, png::PngEncoder},
    };

    use super::*;

    /// An ICC profile with nothing but a description.
    fn profile(description: &[u8]) -> Vec<u8> {
        let mut profile = vec![0; 128];
        profile.extend(2_u32.to_be_bytes());
        for tag in [b"cprt", b"desc"] {
            profile.extend(tag);
            profile.extend(156_u32.to_be_bytes());
            profile.extend((description.len() as u32).to_be_bytes());
        }
        profile.extend(description);
        profile
    }

    fn version_2(name: &str) -> Vec<u8> {
        let mut text = b"desc\0\0\0\0".to_vec();
        text.extend((name.len() as u32 + 1).to_be_bytes());
        text.extend(name.as_bytes());
        text.push(0);
        profile(&text)
    }

    fn version_4(name: &str) -> Vec<u8> {
        let name: Vec<_> = name.encode_utf16().flat_map(u16::to_be_bytes).collect();
        let mut text = b"mluc\0\0\0\0".to_vec();
        for number in [1, 12] {
            text.extend(u32::to_be_bytes(number));
        }
        text.extend(b"enUS");
        for number in [name.len() as u32, 28] {
            text.extend(u32::to_be_bytes(number));
        }
        text.extend(name);
        profile(&text)
    }

    fn read(name: &str, content: &[u8]) -> ImageResult<Picture> {
        let dir = tempfile::tempdir().expect("temp dir");
        let file = dir.path().join(name);
        fs::write(&file, content).expect("written");
        Picture::read(&file)
    }

    fn encode(size: (u32, u32), color: ExtendedColorType, format: ImageFormat) -> Vec<u8> {
        let mut content = std::io::Cursor::new(Vec::new());
        let pixels =
            vec![200; (size.0 * size.1) as usize * usize::from(color.bits_per_pixel() / 8)];
        image::write_buffer_with_format(&mut content, &pixels, size.0, size.1, color, format)
            .expect("encodes");
        content.into_inner()
    }

    #[test]
    fn every_format_is_recognised() {
        use ExtendedColorType::{Rgb8, Rgba8};
        for (extension, name, format, color, has_alpha) in [
            ("jpg", "JPG", ImageFormat::Jpeg, Rgb8, Some(false)),
            ("png", "PNG", ImageFormat::Png, Rgba8, Some(true)),
            ("webp", "WebP", ImageFormat::WebP, Rgba8, Some(true)),
            ("ico", "ICO", ImageFormat::Ico, Rgba8, Some(true)),
            ("gif", "GIF", ImageFormat::Gif, Rgba8, None),
            ("bmp", "BMP", ImageFormat::Bmp, Rgb8, Some(false)),
            ("tif", "TIFF", ImageFormat::Tiff, Rgb8, Some(false)),
        ] {
            let content = encode((30, 20), color, format);
            let picture = read(&format!("a.{extension}"), &content).expect(extension);
            let expected = Picture {
                size: (30, 20),
                format: name,
                has_alpha,
                profile: None,
                bits_per_channel: 8,
            };
            assert_eq!(picture, expected);
        }
    }

    #[test]
    fn the_content_decides_over_the_extension() {
        let content = encode((3, 2), ExtendedColorType::Rgb16, ImageFormat::Png);
        let picture = read("a.jpg", &content).expect("readable");
        assert_eq!((picture.format, picture.bits_per_channel), ("PNG", 16));
    }

    #[test]
    fn files_that_are_no_images_are_errors() {
        for name in [
            "a.png", "a.jpg", "a.ico", "a.bmp", "a.tif", "a.gif", "a.webp",
        ] {
            assert!(read(name, b"bukan gambar").is_err(), "{name}");
            assert!(read(name, b"").is_err(), "{name}");
        }
        assert!(Picture::read(Path::new("hilang.png")).is_err());
    }

    #[test]
    fn photos_are_measured_the_way_they_are_shown() {
        for (orientation, expected) in [(1, (30, 20)), (3, (30, 20)), (6, (20, 30)), (8, (20, 30))]
        {
            // Little-endian TIFF with a single tag, the orientation.
            let mut exif = b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0".to_vec();
            exif.extend([orientation, 0, 0, 0, 0, 0, 0, 0]);
            let mut content = Vec::new();
            let mut encoder = JpegEncoder::new(&mut content);
            encoder.set_exif_metadata(exif).expect("supported");
            encoder
                .write_image(&[0; 30 * 20 * 3], 30, 20, ExtendedColorType::Rgb8)
                .expect("encodes");
            let picture = read("a.jpg", &content).expect("readable");
            assert_eq!(picture.size, expected, "{orientation}");
        }
    }

    #[test]
    fn the_name_of_the_color_profile_is_read() {
        let mut content = Vec::new();
        let mut encoder = PngEncoder::new(&mut content);
        encoder
            .set_icc_profile(version_4("Display P3"))
            .expect("supported");
        encoder
            .write_image(&[0; 3], 1, 1, ExtendedColorType::Rgb8)
            .expect("encodes");
        let picture = read("a.png", &content).expect("readable");
        assert_eq!(picture.profile.as_deref(), Some("Display P3"));
    }

    #[test]
    fn both_versions_of_profiles_have_names() {
        assert_eq!(
            profile_name(&version_2("sRGB é")).as_deref(),
            Some("sRGB é")
        );
        assert_eq!(profile_name(&version_4("P3 é")).as_deref(), Some("P3 é"));
        assert_eq!(profile_name(&version_2("  ")), None);
    }

    #[test]
    fn broken_profiles_have_no_name() {
        for whole in [version_2("sRGB"), version_4("sRGB")] {
            for length in 0..whole.len() {
                profile_name(&whole[..length]);
            }
            // Every number is as large as it gets.
            for offset in (128..whole.len() - 4).step_by(4) {
                let mut broken = whole.clone();
                broken[offset..offset + 4].fill(0xff);
                profile_name(&broken);
            }
            assert_eq!(profile_name(&whole[..150]), None);
        }
    }

    // A header may promise more pixels than fit in memory.
    #[test]
    fn huge_images_are_measured_too() {
        let mut content = encode((1, 1), ExtendedColorType::Rgb8, ImageFormat::Bmp);
        content[18..22].copy_from_slice(&60_000_i32.to_le_bytes());
        content[22..26].copy_from_slice(&60_000_i32.to_le_bytes());
        let picture = read("a.bmp", &content).expect("the header is fine");
        assert_eq!(picture.size, (60_000, 60_000));
    }
}
