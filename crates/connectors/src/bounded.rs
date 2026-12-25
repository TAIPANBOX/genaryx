//! Run a command-line tool to its end, or stop it at a deadline.
//!
//! `Command::output` waits for as long as the tool runs, so a tool that hangs
//! holds its thread and its process until the console restarts.

use std::io::Read;
use std::process::{Command, Output, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

/// Read a pipe to its end on its own thread, so a tool that writes more than
/// the pipe holds is never blocked on it.
fn drain(mut pipe: impl Read + Send + 'static) -> Receiver<std::io::Result<Vec<u8>>> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let mut out = Vec::new();
        let read = pipe.read_to_end(&mut out).map(|_| out);
        let _ = tx.send(read);
    });
    rx
}

/// [`Command::output`] with a deadline. `Ok(None)`: the tool had not finished in
/// `limit` and was killed. A tool that exits and leaves another process holding
/// its output open counts as not finished too, since its output has no end.
pub(crate) fn output_within(cmd: &mut Command, limit: Duration) -> std::io::Result<Option<Output>> {
    let deadline = Instant::now() + limit;
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let stdout = drain(child.stdout.take().expect("stdout was piped"));
    let stderr = drain(child.stderr.take().expect("stderr was piped"));
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(10));
            }
            late_or_failed => {
                let _ = child.kill();
                let _ = child.wait();
                return late_or_failed.map(|_| None);
            }
        }
    };
    let rest = |pipe: Receiver<std::io::Result<Vec<u8>>>| {
        pipe.recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .ok()
            .transpose()
    };
    Ok(match (rest(stdout)?, rest(stderr)?) {
        (Some(stdout), Some(stderr)) => Some(Output {
            status,
            stdout,
            stderr,
        }),
        _ => None,
    })
}
