//! Run a host command and collect its output (issue #213).
//!
//! A program can start a command only when the user gave the permission
//! `--allow-shell`. The executor checks the permission before it calls
//! `run`, and no other path starts a process.
//!
//! The child gets the current directory and the environment of the
//! interpreter. Its standard input is closed. Two threads read the standard
//! output and the standard error, so that a full pipe does not stop the
//! child. The child has its own process group, so that a stop ends each
//! command of a pipeline.

use std::io::{self, Read};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use crate::variables::MAX_STRING_LENGTH;

/// The longest time that a command can run.
pub const TIME_LIMIT: Duration = Duration::from_secs(30);

/// The time between 2 checks of the child, the time limit and the stop
/// request.
const POLL_STEP: Duration = Duration::from_millis(10);

/// The longest wait for the output pipes to close after the child ends. A
/// process that left the process group can keep a pipe open.
const CLOSE_WAIT: Duration = Duration::from_secs(1);

/// The cause of the end of a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// The command ended by itself
    Exited,
    /// The time limit stopped the command
    TimeLimit,
    /// A stop request (Escape) stopped the command
    Stopped,
    /// The output was longer than the string limit, so the command stopped
    TooLong,
}

/// The result of a command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ended {
    pub end: End,
    /// The exit status, or the signal number plus 128 for a stopped child
    pub status: i32,
    /// The standard output. Bytes that are not UTF-8 change to U+FFFD.
    pub stdout: String,
    /// The standard error. Bytes that are not UTF-8 change to U+FFFD.
    pub stderr: String,
}

/// The command `/bin/sh -c text`.
pub fn sh(text: &str) -> Command {
    let mut command = Command::new("/bin/sh");
    command.arg("-c").arg(text);
    command
}

/// Run the command. Stop it at the time limit `limit`, when `stop` gives
/// true, or when an output is longer than the string limit. Give an error
/// only if the command does not start.
pub fn run(
    mut command: Command,
    limit: Duration,
    stop: &mut dyn FnMut() -> bool,
) -> io::Result<Ended> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let mut child = command.spawn()?;
    let too_long = Arc::new(AtomicBool::new(false));
    let stdout = read_on_thread(child.stdout.take(), Arc::clone(&too_long));
    let stderr = read_on_thread(child.stderr.take(), Arc::clone(&too_long));

    let start = Instant::now();
    let mut end = End::Exited;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if too_long.load(Ordering::SeqCst) {
            end = End::TooLong;
        } else if start.elapsed() >= limit {
            end = End::TimeLimit;
        } else if stop() {
            end = End::Stopped;
        } else {
            thread::sleep(POLL_STEP);
            continue;
        }
        stop_group(&mut child);
        break child.wait()?;
    };

    let stdout = collect(&stdout);
    let stderr = collect(&stderr);
    if end == End::Exited && too_long.load(Ordering::SeqCst) {
        end = End::TooLong;
    }
    Ok(Ended {
        end,
        status: status_value(status),
        stdout,
        stderr,
    })
}

/// The bytes of a pipe, and a message when the pipe closes.
struct PipeText {
    bytes: Arc<Mutex<Vec<u8>>>,
    closed: Receiver<()>,
}

/// Read the pipe to its end on a new thread. Keep a maximum of one byte
/// more than the string limit, and then set `too_long`.
fn read_on_thread<R: Read + Send + 'static>(
    pipe: Option<R>,
    too_long: Arc<AtomicBool>,
) -> PipeText {
    let bytes = Arc::new(Mutex::new(Vec::new()));
    let (sender, closed) = mpsc::channel();
    let kept = Arc::clone(&bytes);
    thread::spawn(move || {
        if let Some(mut pipe) = pipe {
            let mut buffer = [0u8; 8192];
            loop {
                match pipe.read(&mut buffer) {
                    Ok(0) | Err(_) => break,
                    Ok(count) => {
                        let mut kept = kept.lock().unwrap_or_else(PoisonError::into_inner);
                        let room = (MAX_STRING_LENGTH + 1).saturating_sub(kept.len());
                        kept.extend_from_slice(&buffer[..count.min(room)]);
                        if kept.len() > MAX_STRING_LENGTH {
                            too_long.store(true, Ordering::SeqCst);
                        }
                    }
                }
            }
        }
        let _ = sender.send(());
    });
    PipeText { bytes, closed }
}

/// The text of a pipe. Wait a maximum of `CLOSE_WAIT` for the pipe to
/// close, then give the bytes that came.
fn collect(pipe: &PipeText) -> String {
    let _ = pipe.closed.recv_timeout(CLOSE_WAIT);
    let bytes = pipe.bytes.lock().unwrap_or_else(PoisonError::into_inner);
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Stop the child and each process of its process group.
fn stop_group(child: &mut Child) {
    #[cfg(unix)]
    if let Ok(group) = libc::pid_t::try_from(child.id()) {
        // SAFETY: kill has no memory effects. A negative pid is the group.
        unsafe {
            libc::kill(-group, libc::SIGKILL);
        }
        return;
    }
    let _ = child.kill();
}

/// The exit status, or the signal number plus 128.
fn status_value(status: ExitStatus) -> i32 {
    if let Some(code) = status.code() {
        return code;
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(signal) = status.signal() {
            return signal + 128;
        }
    }
    -1
}
