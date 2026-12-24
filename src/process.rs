//! Child processes that never outlive medtui.

use std::{
    io,
    process::{Output, Stdio},
};

use process_wrap::tokio::{ChildWrapper, CommandWrap, KillOnDrop};
use tokio::{
    io::{AsyncRead, AsyncReadExt},
    process::Command,
};

/// How much nicer than medtui a child is. The scale ends at 19.
#[cfg(unix)]
const NICENESS: i32 = 10;

/// Ties `command` to medtui: however medtui ends, the system stops the child.
///
/// The child also gets a lower priority, so the UI stays responsive.
///
/// On Linux, the child is tied to the *thread* that spawns it, so spawn it from
/// one that lives as long as the app and never from `spawn_blocking`. macOS has
/// no such mechanism, which is what `kill_orphans` is for.
///
/// Killing the child also kills everything it started. Package managers may
/// install `ffmpeg` as a launcher that runs the real one.
pub(crate) fn tied_to_app(command: Command) -> CommandWrap {
    #[cfg(unix)]
    let command = with_low_priority(command);
    let mut command = CommandWrap::from(command);
    command.wrap(KillOnDrop);
    #[cfg(unix)]
    {
        // Its own group also keeps Ctrl+C in the terminal from reaching FFmpeg,
        // which would then try to finish the file.
        command.wrap(process_wrap::tokio::ProcessGroup::leader());
    }
    #[cfg(target_os = "linux")]
    {
        let death_signal = nix::sys::signal::Signal::SIGKILL as i32;
        command.wrap(
            process_wrap::tokio::PropagateThreadDeath::new(death_signal)
                .expect("SIGKILL is a signal"),
        );
    }
    #[cfg(windows)]
    {
        use windows::Win32::System::Threading::{BELOW_NORMAL_PRIORITY_CLASS, CREATE_NO_WINDOW};

        // A console of its own keeps Ctrl+C from reaching FFmpeg.
        let flags = CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS;
        command.wrap(process_wrap::tokio::CreationFlags(flags.0));
        // Closed by the system when medtui ends, which kills the job.
        command.wrap(process_wrap::tokio::JobObject);
    }
    command
}

/// Runs `command` to its end, [tied to medtui](tied_to_app), and collects what it
/// prints.
///
/// Dropping the future kills the child and everything it started.
pub(crate) async fn output(mut command: Command) -> io::Result<Output> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut running = Running {
        child: tied_to_app(command).spawn()?,
        has_ended: false,
    };
    let stdout = running.child.stdout().take().expect("stdout is piped");
    let stderr = running.child.stderr().take().expect("stderr is piped");
    // Both pipes are drained at once: a child stalls as soon as one is full.
    let (stdout, stderr, status) =
        tokio::try_join!(read_all(stdout), read_all(stderr), running.child.wait())?;
    running.has_ended = true;
    Ok(Output {
        status,
        stdout,
        stderr,
    })
}

async fn read_all(mut pipe: impl AsyncRead + Unpin) -> io::Result<Vec<u8>> {
    let mut content = Vec::new();
    pipe.read_to_end(&mut content).await?;
    Ok(content)
}

/// Kills the child's whole group when dropped. [`KillOnDrop`] only kills the
/// child itself, which may be a launcher.
struct Running {
    child: Box<dyn ChildWrapper>,
    /// Its ID may belong to another process by now.
    has_ended: bool,
}

impl Drop for Running {
    fn drop(&mut self) {
        if !self.has_ended {
            // Only fails if everything has just ended by itself.
            let _ = self.child.start_kill();
        }
    }
}

/// Lowers the priority before the program starts. Doing it afterwards would miss
/// threads that already exist, because Linux keeps a priority per thread.
#[cfg(unix)]
#[expect(unsafe_code, reason = "std can't set a priority")]
fn with_low_priority(mut command: Command) -> Command {
    let lower_priority = || {
        // SAFETY: takes no pointers. A failure only costs responsiveness.
        unsafe { nix::libc::nice(NICENESS) };
        Ok(())
    };
    // SAFETY: the closure runs between `fork` and `exec`. It only makes system
    // calls and neither allocates nor takes locks.
    unsafe { command.pre_exec(lower_priority) };
    command
}

/// Whether a process with this ID exists. When in doubt, it does.
#[cfg(unix)]
pub(crate) fn is_running(pid: u32) -> bool {
    use nix::{errno::Errno, sys::signal::kill, unistd::Pid};

    // Zero and negative numbers address groups of processes.
    match i32::try_from(pid) {
        Ok(pid @ 1..) => kill(Pid::from_raw(pid), None) != Err(Errno::ESRCH),
        _ => false,
    }
}

/// Whether a process with this ID exists. When in doubt, it does.
#[cfg(windows)]
#[expect(unsafe_code, reason = "std can't look up other processes")]
pub(crate) fn is_running(pid: u32) -> bool {
    use windows::{
        Win32::{
            Foundation::{ERROR_INVALID_PARAMETER, WAIT_OBJECT_0},
            System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject},
        },
        core::Owned,
    };

    // SAFETY: takes no pointers.
    match unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid) } {
        Ok(process) => {
            // SAFETY: the handle was just opened and nobody else closes it.
            let process = unsafe { Owned::new(process) };
            // An ended process exists for as long as someone has a handle to it.
            // SAFETY: the handle is still open.
            unsafe { WaitForSingleObject(*process, 0) != WAIT_OBJECT_0 }
        }
        // Any other error, such as missing rights, means that it exists.
        Err(error) => error.code() != ERROR_INVALID_PARAMETER.to_hresult(),
    }
}

/// Kills FFmpegs whose medtui was killed before it could stop them.
///
/// Process IDs are reused, so none are stored. An orphan is recognized by its
/// arguments: those medtui uses, ending in a part file whose owner is gone.
#[cfg(any(target_os = "macos", all(test, unix)))]
pub(crate) fn kill_orphans() {
    use nix::{
        sys::signal::{Signal, kill},
        unistd::Pid,
    };

    let processes = std::process::Command::new("ps")
        .args(["-axww", "-o", "pid=", "-o", "command="])
        .stdin(std::process::Stdio::null())
        .output();
    // This is only a cleanup: without `ps`, medtui works just as well.
    let Ok(processes) = processes else { return };
    for line in String::from_utf8_lossy(&processes.stdout).lines() {
        if let Some(pid) = orphan(line) {
            // Fails if it just ended, or if it belongs to another user.
            let _ = kill(Pid::from_raw(pid), Signal::SIGKILL);
        }
    }
}

/// Returns the process ID in a line of `ps` if it is an orphaned FFmpeg.
#[cfg(any(target_os = "macos", all(test, unix)))]
fn orphan(line: &str) -> Option<i32> {
    use crate::video::output::part_owner;

    let (pid, command) = line.trim_start().split_once(' ')?;
    let owner = part_owner(command)?;
    let is_orphan = command.contains(" -progress pipe:1 ") && !is_running(owner);
    is_orphan.then(|| pid.parse().ok())?
}

#[cfg(test)]
mod tests {
    use std::process;

    use super::*;

    /// The ID of a process that has ended.
    fn dead_pid() -> u32 {
        let mut child = process::Command::new(std::env::current_exe().expect("has a path"))
            .arg("--list")
            .stdout(process::Stdio::null())
            .spawn()
            .expect("test binary starts");
        child.wait().expect("exits");
        child.id()
    }

    #[test]
    fn running_and_ended_processes_are_told_apart() {
        assert!(is_running(process::id()));
        assert!(!is_running(dead_pid()));
        assert!(!is_running(0) || cfg!(windows));
        assert!(!is_running(u32::MAX));
    }

    /// Belongs to another user, so it can't be signalled or opened.
    #[test]
    fn processes_of_other_users_are_running() {
        assert!(is_running(if cfg!(windows) { 4 } else { 1 }));
    }

    /// Runs `command` to its end, tied to the app, and returns what it prints.
    fn printed_by_child(command: Command) -> String {
        let output = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime starts")
            .block_on(output(command));
        let output = output.expect("runs to its end").stdout;
        String::from_utf8_lossy(&output).trim().to_owned()
    }

    #[cfg(unix)]
    #[test]
    fn children_have_a_lower_priority_than_medtui() {
        // The shell prints its own niceness. macOS' `nice` can't do that.
        let print = ["-c", "ps -o nice= -p $$"];
        let ours = process::Command::new("sh").args(print).output();
        let ours = ours.expect("sh runs").stdout;
        let ours: i32 = String::from_utf8_lossy(&ours)
            .trim()
            .parse()
            .expect("a number");
        let mut command = Command::new("sh");
        command.args(print);
        assert_eq!(printed_by_child(command).parse(), Ok((ours + 10).min(19)));
    }

    #[cfg(windows)]
    #[test]
    fn children_have_a_lower_priority_than_medtui() {
        let mut command = Command::new("powershell");
        command.args([
            "-NoProfile",
            "-Command",
            "(Get-Process -Id $PID).PriorityClass",
        ]);
        assert_eq!(printed_by_child(command), "BelowNormal");
    }

    #[cfg(unix)]
    mod orphans {
        use std::{
            os::unix::process::ExitStatusExt,
            process::{Child, Command, Stdio},
        };

        use super::*;

        /// Starts a process that looks like an FFmpeg started by medtui, except
        /// for `arguments`.
        fn impostor(arguments: &[&str]) -> Child {
            Command::new("sh")
                .args(["-c", "read line", "ffmpeg"])
                .args(arguments)
                .stdin(Stdio::piped())
                .spawn()
                .expect("sh starts")
        }

        fn part(owner: u32) -> String {
            format!("file:Film saya/a_converted.mp4.medtui-{owner}.part")
        }

        #[test]
        fn only_an_encoder_without_an_owner_is_killed() {
            let dead = dead_pid();
            let orphan = &part(dead);
            let mut killed = impostor(&["-progress", "pipe:1", "-nostats", orphan]);
            let mut spared = [
                // Its medtui, this test, is still running.
                impostor(&["-progress", "pipe:1", "-nostats", &part(process::id())]),
                // A user looking at the leftovers with their own FFmpeg.
                impostor(&["-i", orphan]),
                impostor(&["-progress", "pipe:1", "-i", orphan, "out.mp4"]),
            ];

            kill_orphans();

            let status = killed.wait().expect("exits");
            assert_eq!(status.signal(), Some(9), "{status}");
            for child in &mut spared {
                assert!(child.try_wait().expect("can be polled").is_none());
                child.kill().expect("killed");
                child.wait().expect("exits");
            }
        }
    }
}
