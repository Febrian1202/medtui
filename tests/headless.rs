//! Compresses real clips with the real FFmpeg and inspects the results.
//!
//! Needs `ffmpeg` and `ffprobe` on `PATH`. Clips are generated with `lavfi`.

mod common;

use std::{
    fs,
    path::Path,
    process::{Command, Output, Stdio},
    time::{Duration, Instant},
};

use serde_json::Value;

use common::{FAST, clip, folder, medtui, names, small_clip, truncated_clip};

fn compress(folder: &Path, args: &[&str]) -> Output {
    medtui(folder, &["--preset", "fast-1080p"])
        .args(args)
        .output()
        .expect("medtui starts")
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// Asserts success and that stdout is exactly the path of the result.
fn assert_result(output: &Output, path: &str) {
    assert_eq!(output.status.code(), Some(0), "{}", stderr(output));
    assert_eq!(String::from_utf8_lossy(&output.stdout), format!("{path}\n"));
}

fn assert_failure(output: &Output, code: i32, message: &str) {
    let stderr = stderr(output);
    assert_eq!(output.status.code(), Some(code), "{stderr}");
    assert!(stderr.contains(message), "{stderr}");
    assert!(output.stdout.is_empty(), "stdout must stay clean");
}

fn probe(file: &Path) -> Value {
    let output = Command::new("ffprobe")
        .args(["-v", "error", "-print_format", "json"])
        .args(["-show_format", "-show_streams"])
        .arg(file)
        .output()
        .expect("these tests need ffprobe on PATH");
    assert!(output.status.success(), "{}", stderr(&output));
    serde_json::from_slice(&output.stdout).expect("ffprobe prints JSON")
}

fn dimensions(file: &Path) -> (u64, u64) {
    let video = &probe(file)["streams"][0];
    assert_eq!(video["pix_fmt"], "yuv420p");
    let side = |name: &str| video[name].as_u64().expect("video has a size");
    (side("width"), side("height"))
}

/// Decodes the whole file: a zero exit code from the encoder proves nothing.
fn assert_decodes(file: &Path) {
    let output = Command::new("ffmpeg")
        .args(["-nostdin", "-v", "error", "-i"])
        .arg(file)
        .args(["-f", "null", "-"])
        .output()
        .expect("ffmpeg starts");
    assert!(output.status.success());
    assert_eq!(stderr(&output), "");
}

#[test]
fn result_is_a_streamable_h264_and_aac_mp4_and_the_source_is_untouched() {
    let dir = folder();
    let input =
        format!("-f lavfi -i testsrc2=s=640x360:d=2 -f lavfi -i sine=d=2 {FAST} -c:a libmp3lame");
    clip(dir.path(), "a.mkv", &input);
    let source = fs::read(dir.path().join("a.mkv")).expect("readable");

    let output = compress(dir.path(), &["a.mkv"]);

    assert_result(&output, "a_converted.mp4");
    assert!(stderr(&output).contains('→'), "{}", stderr(&output));
    assert_eq!(names(dir.path()), ["a.mkv", "a_converted.mp4"]);
    assert_eq!(
        fs::read(dir.path().join("a.mkv")).expect("readable"),
        source
    );

    let result = dir.path().join("a_converted.mp4");
    assert_decodes(&result);
    assert_eq!(dimensions(&result), (640, 360));
    let info = probe(&result);
    assert_eq!(info["streams"][0]["codec_name"], "h264");
    assert_eq!(info["streams"][1]["codec_name"], "aac");
    let duration = info["format"]["duration"].as_str().expect("has a duration");
    let duration: f64 = duration.parse().expect("duration is a number");
    assert!((duration - 2.0).abs() < 0.1, "{duration}");

    let bytes = fs::read(&result).expect("readable");
    let find = |needle: &[u8]| bytes.windows(needle.len()).position(|part| part == needle);
    assert!(find(b"ftypisom").is_some(), "not an MP4");
    assert!(find(b"moov") < find(b"mdat"), "index is not at the start");
    // x264 stores its settings in the stream.
    assert!(find(b"crf=22.0").is_some(), "wrong quality");
}

#[test]
fn portrait_is_limited_by_its_short_side() {
    let dir = folder();
    let input = format!("-f lavfi -i testsrc2=s=2160x3840:d=0.2 {FAST}");
    clip(dir.path(), "a.mp4", &input);
    assert_result(&compress(dir.path(), &["a.mp4"]), "a_converted.mp4");
    let result = dir.path().join("a_converted.mp4");
    assert_eq!(dimensions(&result), (1080, 1920));
    assert_decodes(&result);
}

#[test]
fn landscape_is_limited_by_its_short_side() {
    let dir = folder();
    let input = format!("-f lavfi -i testsrc2=s=2560x1440:d=0.2 {FAST}");
    clip(dir.path(), "a.mp4", &input);
    assert_result(&compress(dir.path(), &["a.mp4"]), "a_converted.mp4");
    let result = dir.path().join("a_converted.mp4");
    assert_eq!(dimensions(&result), (1920, 1080));
}

#[test]
fn odd_dimensions_and_444_become_even_and_420() {
    let dir = folder();
    let input = format!("-f lavfi -i testsrc2=s=641x361:d=0.5 -pix_fmt yuv444p {FAST}");
    clip(dir.path(), "a.mkv", &input);
    assert_eq!(
        probe(&dir.path().join("a.mkv"))["streams"][0]["pix_fmt"],
        "yuv444p"
    );
    assert_result(&compress(dir.path(), &["a.mkv"]), "a_converted.mp4");
    let result = dir.path().join("a_converted.mp4");
    assert_eq!(dimensions(&result), (640, 360));
    assert_decodes(&result);
}

#[test]
fn ac3_side_surround_becomes_aac_with_a_known_layout() {
    let dir = folder();
    let input = format!(
        "-f lavfi -i testsrc2=s=320x180:d=1 -f lavfi -i sine=d=1 \
         -af aformat=channel_layouts=5.1(side) {FAST} -c:a ac3"
    );
    clip(dir.path(), "a.mkv", &input);
    let layout = |name: &str| probe(&dir.path().join(name))["streams"][1]["channel_layout"].clone();
    assert_eq!(layout("a.mkv"), "5.1(side)");

    assert_result(&compress(dir.path(), &["a.mkv"]), "a_converted.mp4");

    assert_eq!(layout("a_converted.mp4"), "5.1");
    assert_decodes(&dir.path().join("a_converted.mp4"));
}

#[test]
fn dropped_tracks_are_reported() {
    let dir = folder();
    fs::write(
        dir.path().join("s.srt"),
        "1\n00:00:00,000 --> 00:00:01,000\nhalo\n",
    )
    .expect("written");
    let input = format!(
        "-f lavfi -i testsrc2=s=320x180:d=1 -f lavfi -i sine=d=1 -i s.srt \
         -map 0 -map 1 -map 1 -map 2 {FAST} -c:a aac"
    );
    clip(dir.path(), "a.mkv", &input);

    let output = compress(dir.path(), &["a.mkv"]);

    assert_result(&output, "a_converted.mp4");
    let stderr = stderr(&output);
    assert!(
        stderr.contains("Dibuang: 1 trek audio, 1 subtitle"),
        "{stderr}"
    );
}

#[test]
fn awkward_file_names_work() {
    let mut names = vec!["-video liburan ñ 日本 100%d.mp4"];
    if cfg!(unix) {
        names.push("http:a?b.mp4");
    }
    for name in names {
        let dir = folder();
        let input = format!("-f lavfi -i testsrc2=s=320x180:d=0.2 {FAST}");
        clip(dir.path(), name, &input);
        let expected = name.replace(".mp4", "_converted.mp4");
        assert_result(&compress(dir.path(), &["--", name]), &expected);
        assert!(dir.path().join(expected).is_file());
    }
}

#[test]
fn existing_results_are_kept() {
    let dir = folder();
    let input = format!("-f lavfi -i testsrc2=s=320x180:d=0.2 {FAST}");
    clip(dir.path(), "a.mp4", &input);
    fs::write(dir.path().join("a_converted.mp4"), "user").expect("written");

    assert_result(&compress(dir.path(), &["a.mp4"]), "a_converted_1.mp4");

    let kept = fs::read(dir.path().join("a_converted.mp4")).expect("readable");
    assert_eq!(kept, b"user");
}

#[test]
fn output_dir_receives_the_result() {
    let dir = folder();
    fs::create_dir(dir.path().join("hasil")).expect("created");
    let input = format!("-f lavfi -i testsrc2=s=320x180:d=0.2 {FAST}");
    clip(dir.path(), "a.mp4", &input);
    let expected = Path::new("hasil").join("a_converted.mp4");

    let output = compress(dir.path(), &["--output-dir", "hasil", "a.mp4"]);

    assert_result(&output, &expected.to_string_lossy());
    assert!(dir.path().join(expected).is_file());
    assert_eq!(names(dir.path()), ["a.mp4", "hasil"]);
}

#[test]
fn output_has_a_part_name_until_ffmpeg_is_done() {
    let dir = folder();
    let input = format!("-f lavfi -i testsrc2=s=640x360:d=20 {FAST}");
    clip(dir.path(), "a.mp4", &input);
    let mut child = medtui(dir.path(), &["--preset", "fast-1080p", "a.mp4"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("medtui starts");
    let part = dir
        .path()
        .join(format!("a_converted.mp4.medtui-{}.part", child.id()));

    let deadline = Instant::now() + Duration::from_secs(20);
    while !part.exists() {
        assert!(Instant::now() < deadline, "part file never appeared");
        assert!(child.try_wait().expect("can be polled").is_none(), "exited");
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(!dir.path().join("a_converted.mp4").exists());

    assert!(child.wait().expect("exits").success());
    assert_eq!(names(dir.path()), ["a.mp4", "a_converted.mp4"]);
}

// The file size limit makes FFmpeg fail after it has written part of the output.
#[cfg(unix)]
#[test]
fn failed_encode_leaves_nothing_behind() {
    let dir = folder();
    let input = format!("-f lavfi -i testsrc2=s=640x360:d=5 {FAST}");
    clip(dir.path(), "a.mp4", &input);

    let output = Command::new("sh")
        .current_dir(dir.path())
        .args(["-c", "ulimit -f 40; exec \"$0\" \"$@\""])
        .arg(env!("CARGO_BIN_EXE_medtui"))
        .args(["--preset", "fast-1080p", "a.mp4"])
        .output()
        .expect("sh starts");

    assert_failure(&output, 1, "FFmpeg");
    assert_eq!(names(dir.path()), ["a.mp4"]);
}

#[test]
fn unreadable_sources_fail_with_a_reason() {
    let dir = folder();
    fs::write(dir.path().join("rusak.mp4"), "bukan video").expect("written");
    clip(dir.path(), "lagu.m4a", "-f lavfi -i sine=d=0.2 -c:a aac");

    let broken = compress(dir.path(), &["rusak.mp4"]);
    assert_failure(&broken, 1, "Invalid data found");
    let audio = compress(dir.path(), &["lagu.m4a"]);
    assert_failure(&audio, 1, "tidak punya trek video");
    let missing = compress(dir.path(), &["tidak-ada.mp4"]);
    assert_failure(&missing, 1, "tidak-ada.mp4");
    assert_eq!(names(dir.path()), ["lagu.m4a", "rusak.mp4"]);
}

#[test]
fn images_are_refused() {
    let dir = folder();
    fs::write(dir.path().join("foto.JPG"), "").expect("written");
    let output = compress(dir.path(), &["foto.JPG"]);
    assert_failure(&output, 1, "hanya untuk video");
}

#[test]
fn missing_ffmpeg_stops_with_instructions() {
    let dir = folder();
    fs::write(dir.path().join("a.mp4"), "").expect("written");
    let output = medtui(dir.path(), &["--preset", "fast-1080p", "a.mp4"])
        .env("PATH", dir.path())
        .output()
        .expect("medtui starts");
    assert_failure(&output, 1, "FFmpeg tidak ditemukan");
    assert_eq!(names(dir.path()), ["a.mp4"]);
}

#[test]
fn wrong_arguments_exit_with_code_2() {
    let dir = folder();
    let cases: [(&[&str], &str); 4] = [
        (&["--preset", "cepat", "a.mp4"], "fast-1080p"),
        (&["--preset", "fast-1080p"], "PATH"),
        (&["--output-dir", ".", "a.mp4"], "--preset"),
        (
            &[
                "--preset",
                "fast-1080p",
                "--output-dir",
                "tidak-ada",
                "a.mp4",
            ],
            "folder tidak ditemukan",
        ),
    ];
    for (args, message) in cases {
        let output = medtui(dir.path(), args).output().expect("medtui starts");
        assert_failure(&output, 2, message);
    }
}

#[test]
fn unknown_duration_shows_processed_time_and_size() {
    let dir = folder();
    let input = format!("-f lavfi -i testsrc2=s=320x180:d=2 {FAST} -f matroska -live 1");
    clip(dir.path(), "a.mkv", &input);
    assert!(probe(&dir.path().join("a.mkv"))["format"]["duration"].is_null());

    let output = compress(dir.path(), &["a.mkv"]);

    assert_result(&output, "a_converted.mp4");
    let stderr = stderr(&output);
    let line = stderr.lines().find(|line| line.contains("diproses"));
    let line = line.unwrap_or_else(|| panic!("no progress: {stderr}"));
    assert!(line.contains("B  "), "no size: {line}");
    assert!(!stderr.contains("sisa"), "{stderr}");
    assert!(!line.contains('%'), "{line}");
    assert_decodes(&dir.path().join("a_converted.mp4"));
}

#[test]
fn a_batch_goes_on_after_a_failure_and_ends_with_a_summary() {
    let dir = folder();
    small_clip(dir.path(), "a.mp4");
    fs::write(dir.path().join("rusak.mp4"), "bukan video").expect("written");
    fs::write(dir.path().join("c.png"), "").expect("written");
    small_clip(dir.path(), "c.mp4");

    let output = compress(
        dir.path(),
        &["a.mp4", "rusak.mp4", "hilang.mp4", "c.png", "c.mp4"],
    );

    let stderr = stderr(&output);
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "a_converted.mp4\nc_converted.mp4\n"
    );
    let position = |text: &str| {
        let position = stderr.find(text);
        position.unwrap_or_else(|| panic!("no {text:?} in {stderr}"))
    };
    let order = [
        "[1/5] a.mp4\n",
        "Selesai: ",
        "[2/5] rusak.mp4\n",
        "Gagal: rusak.mp4: ",
        "Invalid data found",
        "[3/5] hilang.mp4\n",
        "Gagal: hilang.mp4: ",
        "[4/5] c.png\n",
        "Gagal: c.png: ini file gambar",
        "[5/5] c.mp4\n",
    ]
    .map(position);
    assert!(order.is_sorted(), "{stderr}");
    assert!(stderr.ends_with("\n2 berhasil, 3 gagal\n"), "{stderr}");
    assert_eq!(
        names(dir.path()),
        [
            "a.mp4",
            "a_converted.mp4",
            "c.mp4",
            "c.png",
            "c_converted.mp4",
            "rusak.mp4"
        ]
    );
}

#[test]
fn sources_with_the_same_stem_get_different_results() {
    let dir = folder();
    fs::create_dir(dir.path().join("hasil")).expect("created");
    // Told apart by their size.
    for (name, size) in [("a.mkv", "320x180"), ("a.mp4", "160x90")] {
        let input = format!("-f lavfi -i testsrc2=s={size}:d=0.2 {FAST}");
        clip(dir.path(), name, &input);
    }
    let result = |name: &str| Path::new("hasil").join(name);

    let output = compress(dir.path(), &["--output-dir", "hasil", "a.mkv", "a.mp4"]);

    let expected = [result("a_converted.mp4"), result("a_converted_1.mp4")];
    let paths = expected.each_ref().map(|path| path.to_string_lossy());
    assert_result(&output, &paths.join("\n"));
    let size = |path: &Path| dimensions(&dir.path().join(path));
    assert_eq!(size(&expected[0]), (320, 180));
    assert_eq!(size(&expected[1]), (160, 90));
}

#[test]
fn a_result_larger_than_its_source_is_saved_with_a_warning() {
    let dir = folder();
    // Encoded at such a low quality that the preset has to spend more.
    let input = "-f lavfi -i testsrc2=s=320x180:d=1,noise=alls=60:allf=t -c:v libx264 -crf 45";
    clip(dir.path(), "a.mp4", input);

    let output = compress(dir.path(), &["a.mp4"]);

    assert_result(&output, "a_converted.mp4");
    let size = |name: &str| fs::metadata(dir.path().join(name)).expect("exists").len();
    assert!(size("a_converted.mp4") > size("a.mp4"));
    let stderr = stderr(&output);
    let warning = stderr
        .lines()
        .find(|line| line.starts_with("! lebih besar (+"));
    assert!(warning.is_some_and(|line| line.ends_with("%)")), "{stderr}");
}

/// FFmpeg exits with code 0 for these.
#[test]
fn a_truncated_source_is_saved_with_a_warning() {
    // An MP4 can only be read if its index comes first.
    for (name, args) in [("a.mp4", "-movflags +faststart"), ("a.mkv", "")] {
        let dir = folder();
        truncated_clip(dir.path(), name, args);

        let output = compress(dir.path(), &[name]);

        assert_result(&output, "a_converted.mp4");
        let stderr = stderr(&output);
        let warning = "! lebih pendek (00:03 dari 00:10), sumber mungkin rusak";
        assert!(stderr.lines().any(|line| line == warning), "{stderr}");
        assert_decodes(&dir.path().join("a_converted.mp4"));
    }
}

#[test]
fn a_source_that_is_whole_gets_no_warning() {
    let dir = folder();
    let video = "-f lavfi -i testsrc2=s=320x180:d=2";
    let audio = "-f lavfi -i sine=d=10";
    let clips = [
        // The container is five times as long as the video.
        ("audio.mkv", format!("{video} {audio} {FAST} -c:a aac")),
        // Matroska counts a track's duration from the start of the file.
        (
            "late.mkv",
            format!("{audio} -itsoffset 8 {video} -map 1 -map 0 {FAST} -c:a aac"),
        ),
        // Timestamps in broadcasts don't start at zero.
        ("a.ts", format!("{video} {audio} {FAST} -c:a aac -shortest")),
        // Each frame is shown for ten seconds.
        (
            "slides.mp4",
            format!("-f lavfi -i testsrc2=s=320x180:r=1/10:d=30 {FAST}"),
        ),
        // There is nothing to compare with.
        ("unknown.mkv", format!("{video} {FAST} -f matroska -live 1")),
    ];
    for (name, args) in clips {
        clip(dir.path(), name, &args);
        let output = compress(dir.path(), &[name]);
        assert_eq!(output.status.code(), Some(0), "{name}");
        assert!(
            !stderr(&output).contains("lebih pendek"),
            "{name}: {}",
            stderr(&output)
        );
    }
}

#[test]
fn cover_art_is_neither_encoded_nor_mistaken_for_the_video() {
    let dir = folder();
    clip(
        dir.path(),
        "cover.png",
        "-f lavfi -i testsrc2=s=64x64 -frames:v 1",
    );
    // The cover comes first, so picking the first video stream would be wrong.
    let input = "-f lavfi -i testsrc2=s=320x180:d=1 -i cover.png -map 1 -map 0 -c:v:0 copy \
         -disposition:v:0 attached_pic -c:v:1 libx264 -preset ultrafast";
    clip(dir.path(), "a.mp4", input);
    let song = "-f lavfi -i sine=d=1 -i cover.png -map 0 -map 1 -c:a aac -c:v copy \
                -disposition:v attached_pic";
    clip(dir.path(), "lagu.m4a", song);

    assert_result(&compress(dir.path(), &["a.mp4"]), "a_converted.mp4");
    let result = dir.path().join("a_converted.mp4");
    assert_eq!(dimensions(&result), (320, 180));
    assert_eq!(probe(&result)["streams"].as_array().map(Vec::len), Some(1));

    let song = compress(dir.path(), &["lagu.m4a"]);
    assert_failure(&song, 1, "tidak punya trek video");
}

/// A folder to use as `PATH`, containing only `ffmpeg`.
///
/// Unix only: Windows packages may install launchers that can't be moved.
#[cfg(unix)]
fn path_with_only_ffmpeg() -> tempfile::TempDir {
    let path = std::env::var_os("PATH").expect("PATH is set");
    let ffmpeg = std::env::split_paths(&path)
        .map(|folder| folder.join("ffmpeg"))
        .find(|file| file.is_file())
        .expect("ffmpeg is on PATH");
    let dir = folder();
    std::os::unix::fs::symlink(ffmpeg, dir.path().join("ffmpeg")).expect("linked");
    dir
}

#[cfg(unix)]
#[test]
fn result_is_the_same_when_ffprobe_is_missing_or_broken() {
    use std::os::unix::fs::PermissionsExt;

    let dir = folder();
    let input = format!("-f lavfi -i testsrc2=s=640x360:d=1 -f lavfi -i sine=d=1 {FAST} -c:a flac");
    clip(dir.path(), "a.mkv", &input);
    let convert = |path: Option<&Path>, result: &str| {
        let mut command = medtui(dir.path(), &["--preset", "fast-1080p", "a.mkv"]);
        if let Some(path) = path {
            command.env("PATH", path);
        }
        let output = command.output().expect("medtui starts");
        assert_result(&output, result);
        assert!(stderr(&output).contains('%'), "duration is unknown");
        fs::read(dir.path().join(result)).expect("readable")
    };

    let expected = convert(None, "a_converted.mp4");
    let path = path_with_only_ffmpeg();
    let without = convert(Some(path.path()), "a_converted_1.mp4");
    let ffprobe = path.path().join("ffprobe");
    fs::write(&ffprobe, "#!/bin/sh\nexit 1\n").expect("written");
    fs::set_permissions(&ffprobe, fs::Permissions::from_mode(0o755)).expect("executable");
    let broken = convert(Some(path.path()), "a_converted_2.mp4");

    assert!(without == expected, "result differs without ffprobe");
    assert!(broken == expected, "result differs with a broken ffprobe");
}
