//! Run a command-line tool to its end, or stop it: at a deadline, or when it
//! answers with more than the console will hold.
//!
//! `Command::output` waits for as long as the tool runs and keeps all it
//! prints, so a tool that hangs holds its thread and its process until the
//! console restarts.

use std::io::{Read, Result};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Output, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::thread::{Builder, sleep};
use std::time::{Duration, Instant};

use crate::slots::{Slot, Slots};

/// The most one stream of one run may hold.
const MAX_STREAM_BYTES: u64 = 64 * 1024 * 1024;

const POLL: Duration = Duration::from_millis(10);

/// How long a finished tool's last bytes, or a killed tool's end, are waited for.
const GRACE: Duration = Duration::from_secs(2);

/// Why a run was given no answer, when the tool itself did not fail. Each reads
/// on from the tool's name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Stopped {
    /// Not finished in time, and killed. Nothing it printed was read.
    #[error("did not finish in {limit:?} and was stopped")]
    Late { limit: Duration },
    /// It printed more than the console will hold, so nothing of it was read.
    #[error("answered with more than {mib} MiB, which is more than the console reads")]
    TooLong { mib: u64 },
    /// As many as the console allows at once are running. Nothing was started.
    #[error(
        "cannot start: all {limit} places the console keeps for it are in use; try again when one has finished"
    )]
    Busy { limit: usize },
}

/// A run that gave no output.
#[derive(Debug, thiserror::Error)]
pub enum RunError {
    /// The tool could not be started, or its pipes could not be read.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Stopped(#[from] Stopped),
}

/// Run a tool to its end, at most `limit` long and as one of `slots`. The slot
/// comes back with the output, to be held for as long as the output is read.
///
/// The tools of the estate, the cloud CLIs and `ssh` are run here, and the host's
/// own commands by [`system`]: clippy refuses `Command::output`,
/// `Command::status` and `Child::wait_with_output` in this workspace
/// (`clippy.toml`). Whatever stdin, stdout and stderr `cmd` was given are
/// replaced: no input, and both outputs read here.
pub fn output(
    cmd: &mut Command,
    limit: Duration,
    slots: &Slots,
) -> std::result::Result<(Output, Slot), RunError> {
    let slot = slots
        .try_acquire()
        .map_err(|busy| Stopped::Busy { limit: busy.limit })?;
    match run(cmd, limit, slot)? {
        Ended::Finished(output, slot) => Ok((output, slot)),
        Ended::Late => Err(Stopped::Late { limit }.into()),
        Ended::TooLong => Err(Stopped::TooLong {
            mib: MAX_STREAM_BYTES / (1024 * 1024),
        }
        .into()),
    }
}

/// Run a command of the host itself (`ip`, `wg`, `hostname`), which answers at
/// once or is stuck. Limited in time and size, not counted.
pub fn system(cmd: &mut Command) -> std::result::Result<Output, RunError> {
    output(cmd, Duration::from_secs(30), &Slots::new(1)).map(|(output, _)| output)
}

/// How a run ended.
enum Ended<H> {
    /// With what was held for the run, given back.
    Finished(Output, H),
    /// Not finished in time, and killed.
    Late,
    /// More than [`MAX_STREAM_BYTES`] on one stream.
    TooLong,
}

/// Read a pipe to its end on its own thread, so a tool that writes more than
/// the pipe holds is never blocked on it. `None`: it held too much, and was
/// closed there.
fn drain(pipe: impl Read + Send + 'static) -> Result<Receiver<Result<Option<Vec<u8>>>>> {
    let (tx, rx) = channel();
    Builder::new().spawn(move || {
        let mut out = Vec::new();
        let read = pipe.take(MAX_STREAM_BYTES + 1).read_to_end(&mut out);
        let _ = tx.send(read.map(|n| (n as u64 <= MAX_STREAM_BYTES).then_some(out)));
    })?;
    Ok(rx)
}

/// Stop a tool and whatever it started. `az` and `gcloud` are scripts around the
/// program that does the work, and killing the script alone would leave it.
#[allow(unsafe_code)]
fn stop(mut child: Child, held: impl Send + 'static) {
    if let Ok(group) = libc::pid_t::try_from(child.id()) {
        // SAFETY: `killpg` takes two integers and touches no memory. The group is
        // the child's own (`process_group(0)` at its start), and the child has not
        // been waited for, so its id is not yet another process's.
        unsafe { libc::killpg(group, libc::SIGKILL) };
    }
    let _ = child.kill();
    see_off(child, held, GRACE);
}

/// Wait for a killed tool to be gone. One the kernel cannot end yet (blocked on
/// a dead mount) is left to a thread of its own rather than waited for here,
/// and what was held for the run stays held until the process is gone.
fn see_off(mut child: Child, held: impl Send + 'static, grace: Duration) {
    let until = Instant::now() + grace;
    while Instant::now() < until {
        if !matches!(child.try_wait(), Ok(None)) {
            return;
        }
        sleep(POLL);
    }
    let _ = Builder::new().spawn(move || {
        let _held = held;
        child.wait()
    });
}

/// [`Command::output`] with a deadline and a ceiling. A tool that exits and
/// leaves another process holding its output open is [`Ended::Late`] too, since
/// its output has no end; that other process is not killed. `held` is given back
/// with the output, and otherwise let go when the tool is gone.
fn run<H: Send + 'static>(cmd: &mut Command, limit: Duration, held: H) -> Result<Ended<H>> {
    // A day at most, so that no limit overflows the clock.
    let deadline = Instant::now() + limit.min(Duration::from_secs(86_400));
    let mut child = cmd
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let stdout = child.stdout.take().expect("stdout was piped");
    let stderr = child.stderr.take().expect("stderr was piped");
    let (stdout, stderr) = match drain(stdout).and_then(|o| Ok((o, drain(stderr)?))) {
        Ok(pipes) => pipes,
        Err(e) => {
            stop(child, held);
            return Err(e);
        }
    };
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => sleep(POLL),
            Ok(None) => {
                stop(child, held);
                return Ok(Ended::Late);
            }
            Err(e) => {
                stop(child, held);
                return Err(e);
            }
        }
    };
    let until = deadline.max(Instant::now() + GRACE);
    let mut streams = Vec::with_capacity(2);
    for pipe in [stdout, stderr] {
        match pipe.recv_timeout(until.saturating_duration_since(Instant::now())) {
            Err(_) => return Ok(Ended::Late),
            Ok(read) => match read? {
                None => return Ok(Ended::TooLong),
                Some(bytes) => streams.push(bytes),
            },
        }
    }
    let stderr = streams.pop().unwrap_or_default();
    let stdout = streams.pop().unwrap_or_default();
    let output = Output {
        status,
        stdout,
        stderr,
    };
    Ok(Ended::Finished(output, held))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_process_that_outlives_its_stop_keeps_its_place() {
        let slots = Slots::new(1);
        let held = slots.try_acquire().expect("a slot");
        let child = Command::new("/bin/sleep").arg("2").spawn().expect("sleep");
        let started = Instant::now();
        see_off(child, held, Duration::ZERO);
        assert!(
            started.elapsed() < Duration::from_secs(1),
            "it was waited for"
        );
        // Long enough for the thread it was left to, short of the process's end.
        sleep(Duration::from_millis(500));
        assert_eq!(slots.in_use(), 1, "the process is still there");
        while slots.in_use() > 0 && started.elapsed() < Duration::from_secs(20) {
            sleep(POLL);
        }
        assert_eq!(slots.in_use(), 0, "the place comes back with its end");
    }

    #[test]
    fn a_stopped_tool_takes_what_it_started_with_it() {
        let left = std::env::temp_dir().join(format!("genaryx-left-behind-{}", std::process::id()));
        let script = format!("(sleep 2; : > '{}') & wait", left.display());
        let ended = run(
            Command::new("/bin/sh").args(["-c", &script]),
            Duration::from_millis(300),
            (),
        );
        assert!(matches!(ended, Ok(Ended::Late)));
        sleep(Duration::from_secs(3));
        assert!(!left.exists(), "what the tool started was still running");
    }
}
