//! Reads details of the files in the File panel, in a real pseudo-terminal.
//!
//! Unix only, for the same reason as `terminal.rs`.
#![cfg(unix)]

mod common;

use std::{
    collections::BTreeSet,
    env,
    ffi::OsString,
    fs,
    os::unix::fs::PermissionsExt,
    process::Command,
    thread,
    time::{Duration, Instant},
};

use tempfile::TempDir;

use common::{FAST, clip, folder, session::Session, wait_until};

/// How long the slow programs take for each file.
const SLOW: Duration = Duration::from_secs(1);

const DOWN: &str = "j";

/// The row of the File panel that shows `name`.
fn row(screen: &vt100::Screen, name: &str) -> Option<String> {
    let mut rows = screen.rows(1, 38);
    rows.find(|row| row.contains(name))
        .map(|row| row.trim_end().to_owned())
}

/// The two rows about the highlighted file.
fn details(screen: &vt100::Screen) -> [String; 2] {
    let rows: Vec<_> = screen.rows(2, 36).collect();
    [13, 14].map(|y: usize| rows[y].trim_end().to_owned())
}

fn wait_for_row(session: &Session, name: &str, end: &str) {
    session.wait_for(&format!("{name} with {end}"), |screen| {
        row(screen, name).is_some_and(|row| row.ends_with(end))
    });
}

fn wait_for_details(session: &Session, expected: [&str; 2]) {
    session.wait_for(&format!("{expected:?}"), |screen| {
        details(screen) == expected
    });
}

#[test]
fn details_of_real_files_are_shown_and_a_broken_one_harms_nobody() {
    let dir = folder();
    let video = "-f lavfi -i testsrc2=s=320x180:d=2";
    let input = format!("{video} -f lavfi -i sine=d=2 {FAST} -c:a aac");
    clip(dir.path(), "b.mp4", &input);
    clip(dir.path(), "c.png", &format!("{video} -frames:v 1"));
    for broken in ["a_rusak.mp4", "d_rusak.png"] {
        fs::write(dir.path().join(broken), "bukan media").expect("written");
    }
    let mut session = Session::medtui_in(dir.path(), &[]);

    wait_for_row(&session, "a_rusak.mp4", "11 B     –");
    wait_for_row(&session, "b.mp4", "KB 00:02");
    wait_for_row(&session, "c.png", "KB     –");
    wait_for_details(&session, ["Detail file ini tidak bisa dibaca.", ""]);
    session.send(DOWN);
    wait_for_details(&session, ["320×180 · H.264 · 25 fps", "AAC mono"]);
    session.send(DOWN);
    wait_for_details(&session, ["320×180 · PNG", "sRGB · 8-bit"]);

    session.send("f");
    session.wait_for_all(&["Filter: gambar"]);
    wait_for_row(&session, "c.png", "KB   320×180");
    wait_for_row(&session, "d_rusak.png", "11 B         –");
}

#[test]
fn without_ffmpeg_only_the_details_of_videos_are_missing() {
    let dir = folder();
    clip(
        dir.path(),
        "a.mp4",
        &format!("-f lavfi -i testsrc2=s=320x180:d=2 {FAST}"),
    );
    clip(dir.path(), "b.png", "-i a.mp4 -frames:v 1");
    let nothing = folder();
    let mut session = Session::medtui_with_path(dir.path(), nothing.path().as_os_str());

    wait_for_row(&session, "a.mp4", "KB     –");
    wait_for_details(&session, ["Detail video butuh FFmpeg.", ""]);
    // No dialog took the keys.
    session.send(DOWN);
    wait_for_details(&session, ["320×180 · PNG", "sRGB · 8-bit"]);
    session.send("q");
    assert!(session.wait_for_exit().success());
}

/// An `ffmpeg` and `ffprobe` that take their time.
struct SlowPrograms {
    folder: TempDir,
    /// `PATH` for medtui.
    path: OsString,
}

impl SlowPrograms {
    /// The numbers of the files that were read, and the process that read each.
    fn log(&self) -> Vec<(usize, String)> {
        let log = fs::read_to_string(self.folder.path().join("log")).unwrap_or_default();
        log.lines()
            .map(|line| {
                let (number, process) = line.split_once(' ').expect("two values");
                (number.parse().expect("a number"), process.to_owned())
            })
            .collect()
    }

    /// Whether any of them still runs, or anything they started.
    fn are_running(&self) -> bool {
        let groups: Vec<_> = self.log().into_iter().map(|(_, process)| process).collect();
        let output = Command::new("pgrep")
            .args(["-g", &groups.join(",")])
            .output()
            .expect("this test needs pgrep");
        !groups.is_empty() && output.status.success()
    }
}

/// The height the programs report is 1000 plus the number in the file's name.
fn slow_programs(delay: Duration) -> SlowPrograms {
    let folder = folder();
    let log = folder.path().join("log");
    let script = format!(
        r#"#!/bin/sh
for source; do :; done
number=${{source##*/f}}
number=${{number%.mp4}}
echo "$number $$" >> '{}'
sleep {}
echo '{{"streams": [{{"index": 0, "codec_type": "video", "codec_name": "h264",
"width": 100, "height": 1'$number'}}], "format": {{"duration": "61"}}}}'
"#,
        log.display(),
        delay.as_secs()
    );
    for name in ["ffmpeg", "ffprobe"] {
        let program = folder.path().join(name);
        fs::write(&program, &script).expect("written");
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).expect("executable");
    }
    let system = env::var_os("PATH").expect("PATH is set");
    let folders = [folder.path().to_owned()]
        .into_iter()
        .chain(env::split_paths(&system));
    let path = env::join_paths(folders).expect("valid PATH");
    SlowPrograms { folder, path }
}

#[test]
fn a_thousand_files_can_be_browsed_while_details_are_read() {
    const MOVES: usize = 100;
    let dir = folder();
    for number in 0..1000 {
        fs::write(dir.path().join(format!("f{number:03}.mp4")), "x").expect("written");
    }
    let programs = slow_programs(SLOW);
    let mut session = Session::medtui_with_path(dir.path(), &programs.path);
    session.wait_for_all(&["▸[ ] f000.mp4"]);

    let start = Instant::now();
    let mut slowest = Duration::ZERO;
    for number in 1..=MOVES {
        let pressed = Instant::now();
        session.send(DOWN);
        session.wait_for_all(&[&format!("▸[ ] f{number:03}.mp4")]);
        slowest = slowest.max(pressed.elapsed());
    }
    let elapsed = start.elapsed();
    println!("{MOVES} moves took {elapsed:?}, the slowest {slowest:?}");
    // Not even one file was waited for.
    assert!(slowest < SLOW / 2, "{slowest:?}");

    // The highlighted file goes first, and its details are its own.
    wait_for_details(&session, ["100×1100 · H.264", "Tanpa audio"]);
    session.send(DOWN);
    session.wait_for_all(&["▸[ ] f101.mp4"]);
    session.wait_for("no details of another file", |screen| {
        details(screen)[0] != "100×1100 · H.264"
    });
    wait_for_details(&session, ["100×1101 · H.264", "Tanpa audio"]);
    for number in 97..=105 {
        wait_for_row(&session, &format!("f{number:03}.mp4"), "01:01");
    }

    // Files that were never on the screen, or only in passing, were left alone.
    let read: Vec<_> = programs.log().into_iter().map(|(file, _)| file).collect();
    assert!(read.iter().all(|&number| number <= 106), "{read:?}");
    assert!(read.len() < 60, "{read:?}");

    // Going back to a file that was read doesn't read it again.
    session.send("k");
    wait_for_details(&session, ["100×1100 · H.264", "Tanpa audio"]);
    let distinct: BTreeSet<_> = read.iter().collect();
    assert_eq!(distinct.len(), read.len(), "read twice: {read:?}");
}

#[test]
fn quitting_does_not_wait_for_files_being_read() {
    let dir = folder();
    fs::write(dir.path().join("f000.mp4"), "x").expect("written");
    let programs = slow_programs(Duration::from_secs(60));
    let mut session = Session::medtui_with_path(dir.path(), &programs.path);
    wait_until("the file to be read", Duration::from_secs(10), || {
        programs.are_running()
    });
    wait_for_details(&session, ["Memuat…", ""]);

    let start = Instant::now();
    session.send("q");
    assert!(session.wait_for_exit().success());
    assert!(start.elapsed() < Duration::from_secs(2), "{start:?}");
    wait_until("the reader to stop", Duration::from_secs(2), || {
        !programs.are_running()
    });
}

#[test]
#[ignore = "takes 15 seconds"]
fn files_that_never_finish_do_not_hold_up_the_others() {
    let dir = folder();
    // One for each file that is read at the same time.
    for number in 0..4 {
        fs::write(dir.path().join(format!("f{number:03}.mp4")), "x").expect("written");
    }
    let image = "-f lavfi -i testsrc2=s=320x180 -frames:v 1";
    clip(dir.path(), "z.png", image);
    let programs = slow_programs(Duration::from_secs(60));
    let mut session = Session::medtui_with_path(dir.path(), &programs.path);
    session.wait_for_all(&["▸[ ] f000.mp4"]);
    session.send(&DOWN.repeat(4));
    wait_for_details(&session, ["Memuat…", ""]);

    // Most of the limit. What is left fits in the usual timeout.
    thread::sleep(Duration::from_secs(10));
    wait_for_details(&session, ["320×180 · PNG", "sRGB · 8-bit"]);
    wait_for_row(&session, "f000.mp4", "1 B     –");
    wait_until("the readers to stop", Duration::from_secs(2), || {
        !programs.are_running()
    });
}
