//! Run a command-line tool to its end, or stop it: at a deadline, or when it
//! answers with more than the console will hold.
//!
//! `Command::output` waits for as long as the tool runs and keeps all it
//! prints, so a tool that hangs holds its thread and its process until the
//! console restarts.

use std::io::{Read, Result};
use std::process::{Child, Command, Output, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::thread::{Builder, sleep};
use std::time::{Duration, Instant};

/// The most one stream of one run may hold.
pub(crate) const MAX_STREAM_BYTES: u64 = 64 * 1024 * 1024;

const POLL: Duration = Duration::from_millis(10);

/// How long a finished tool's last bytes, or a killed tool's end, are waited for.
const GRACE: Duration = Duration::from_secs(2);

/// How a run ended.
pub(crate) enum Ended {
    Finished(Output),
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

/// Kill the tool and see it off. One the kernel cannot end yet (blocked on a
/// dead mount) is left to a thread of its own rather than waited for here.
fn stop(mut child: Child) {
    let _ = child.kill();
    let until = Instant::now() + GRACE;
    while Instant::now() < until {
        if !matches!(child.try_wait(), Ok(None)) {
            return;
        }
        sleep(POLL);
    }
    let _ = Builder::new().spawn(move || child.wait());
}

/// [`Command::output`] with a deadline and a ceiling. A tool that exits and
/// leaves another process holding its output open is [`Ended::Late`] too, since
/// its output has no end; that other process is not killed.
pub(crate) fn run(cmd: &mut Command, limit: Duration) -> Result<Ended> {
    // A day at most, so that no limit overflows the clock.
    let deadline = Instant::now() + limit.min(Duration::from_secs(86_400));
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let stdout = child.stdout.take().expect("stdout was piped");
    let stderr = child.stderr.take().expect("stderr was piped");
    let (stdout, stderr) = match drain(stdout).and_then(|o| Ok((o, drain(stderr)?))) {
        Ok(pipes) => pipes,
        Err(e) => {
            stop(child);
            return Err(e);
        }
    };
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => sleep(POLL),
            Ok(None) => {
                stop(child);
                return Ok(Ended::Late);
            }
            Err(e) => {
                stop(child);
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
    Ok(Ended::Finished(Output {
        status,
        stdout,
        stderr,
    }))
}
