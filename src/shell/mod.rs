//! Run a host command and collect its output (issue #213).
//!
//! A program can start a command only when the user gave the permission
//! `--allow-shell`. The executor checks the permission before it calls
//! `run`, and no other path starts a process.
//!
//! The child gets the current directory and the environment of the
//! interpreter. Its standard input is closed, or (`run_with_input`) gets the
//! input text and then closes. The child starts a new session
//! with no controlling terminal, and its own process group, so that a stop
//! ends each command of a pipeline and each background job. The poll loop reads the 2 output pipes with no block, so
//! a full pipe does not stop the child, and no thread waits on a pipe.

use std::io;
use std::process::{Command, ExitStatus};
use std::time::Duration;

use crate::variables::MAX_STRING_LENGTH;

/// The longest time that a command can run.
pub const TIME_LIMIT: Duration = Duration::from_secs(30);

/// The cause of the end of a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// The command ended by itself
    Exited,
    /// The time limit stopped the command
    TimeLimit,
    /// A stop request (Escape or Quit) stopped the command
    Stopped,
    /// The standard output was longer than the string limit, so the
    /// command stopped (`Mode::Collect` only)
    TooLong,
    /// A signal (SIGSTOP) stopped the child, so the command ended
    Suspended,
}

/// What `run` does with the standard output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Keep it in `Ended::stdout`, with the string limit
    Collect,
    /// Give it to `Watch::output` as it comes, with no limit
    Stream,
}

/// The result of a command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ended {
    pub end: End,
    /// The exit status, or the signal number plus 128 for a stopped child
    pub status: i32,
    /// The signal that stopped the child, if a signal stopped it. A status
    /// above 128 can also be a normal exit status.
    pub signal: Option<i32>,
    /// The standard output with one final new line removed (empty in
    /// `Mode::Stream`). Bytes that are not UTF-8 change to U+FFFD.
    pub stdout: String,
    /// The standard error with one final new line removed, cut at the
    /// string limit. Bytes that are not UTF-8 change to U+FFFD.
    pub stderr: String,
}

/// The caller of `run`: the stop request, and the output in `Mode::Stream`.
pub trait Watch {
    /// True to stop the command. `run` asks about each 10 ms.
    fn stop(&mut self) -> bool;

    /// Text of the standard output, in `Mode::Stream`.
    fn output(&mut self, _text: &str) {}
}

/// A function is a watch with only a stop request.
impl<F: FnMut() -> bool> Watch for F {
    fn stop(&mut self) -> bool {
        self()
    }
}

/// The command `/bin/sh -c text`.
pub fn sh(text: &str) -> Command {
    let mut command = Command::new("/bin/sh");
    command.arg("-c").arg(text);
    command
}

/// Run the command. Stop it at the time limit `limit`, when `watch` asks
/// for a stop, or (in `Mode::Collect`) when the standard output is longer
/// than the string limit. Give an error only if the command does not start
/// or the system fails.
#[cfg(unix)]
pub fn run(
    command: Command,
    limit: Duration,
    mode: Mode,
    watch: &mut dyn Watch,
) -> io::Result<Ended> {
    unix::run(command, None, limit, mode, watch)
}

/// Do `run`, and write `input` to the standard input of the command. The
/// standard input closes after the last byte (issue #215).
///
/// A child that ends before it reads all of the input closes the pipe, and
/// the write then expects the error EPIPE. This needs SIGPIPE ignored, or
/// the signal ends the process. The Rust runtime ignores SIGPIPE in the
/// binary. A host that embeds the library must also ignore SIGPIPE.
#[cfg(unix)]
pub fn run_with_input(
    command: Command,
    input: &[u8],
    limit: Duration,
    mode: Mode,
    watch: &mut dyn Watch,
) -> io::Result<Ended> {
    unix::run(command, Some(input), limit, mode, watch)
}

/// The shell needs a Unix host: process groups and pipes with no block.
#[cfg(not(unix))]
pub fn run(
    _command: Command,
    _limit: Duration,
    _mode: Mode,
    _watch: &mut dyn Watch,
) -> io::Result<Ended> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "SHELL needs a Unix host",
    ))
}

/// The shell needs a Unix host: process groups and pipes with no block.
#[cfg(not(unix))]
pub fn run_with_input(
    command: Command,
    _input: &[u8],
    limit: Duration,
    mode: Mode,
    watch: &mut dyn Watch,
) -> io::Result<Ended> {
    run(command, limit, mode, watch)
}

/// Ctrl-C while a command runs at the prompt, which has no console. The
/// child has its own process group, so the terminal does not send SIGINT to
/// it. While a `CtrlC` exists, SIGINT sets a flag and does not end the
/// interpreter, so that the watch can stop the command. The last drop puts
/// back the old action of SIGINT.
pub struct CtrlC {
    _private: (),
}

#[cfg(unix)]
mod ctrl_c {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Mutex, PoisonError};

    /// Set by the SIGINT handler
    pub(super) static SEEN: AtomicBool = AtomicBool::new(false);

    /// The count of `CtrlC` values, and the action of SIGINT before the first
    static ACTIVE: Mutex<(usize, Option<libc::sigaction>)> = Mutex::new((0, None));

    extern "C" fn on_sigint(_signal: libc::c_int) {
        SEEN.store(true, Ordering::SeqCst);
    }

    pub(super) fn catch() {
        let mut active = ACTIVE.lock().unwrap_or_else(PoisonError::into_inner);
        if active.0 == 0 {
            SEEN.store(false, Ordering::SeqCst);
            // SAFETY: all-zero sigaction values are valid. The handler only
            // stores to an atomic, which is safe in a signal handler.
            unsafe {
                let mut action: libc::sigaction = std::mem::zeroed();
                action.sa_sigaction = on_sigint as extern "C" fn(libc::c_int) as libc::sighandler_t;
                libc::sigemptyset(&mut action.sa_mask);
                let mut old: libc::sigaction = std::mem::zeroed();
                if libc::sigaction(libc::SIGINT, &action, &mut old) == 0 {
                    active.1 = Some(old);
                }
            }
        }
        active.0 += 1;
    }

    pub(super) fn release() {
        let mut active = ACTIVE.lock().unwrap_or_else(PoisonError::into_inner);
        active.0 = active.0.saturating_sub(1);
        if active.0 == 0 {
            if let Some(old) = active.1.take() {
                // SAFETY: `old` is the action that sigaction gave
                unsafe {
                    libc::sigaction(libc::SIGINT, &old, std::ptr::null_mut());
                }
            }
        }
    }
}

impl CtrlC {
    /// Catch SIGINT until the drop.
    pub fn catch() -> Self {
        #[cfg(unix)]
        ctrl_c::catch();
        Self { _private: () }
    }

    /// True if a SIGINT came after the last call. This call clears it.
    pub fn take(&self) -> bool {
        #[cfg(unix)]
        {
            ctrl_c::SEEN.swap(false, std::sync::atomic::Ordering::SeqCst)
        }
        #[cfg(not(unix))]
        {
            false
        }
    }
}

impl Drop for CtrlC {
    fn drop(&mut self) {
        #[cfg(unix)]
        ctrl_c::release();
    }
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

/// The text with one final new line ("\n" or "\r\n") removed.
fn without_final_new_line(mut text: String) -> String {
    if text.ends_with('\n') {
        text.pop();
        if text.ends_with('\r') {
            text.pop();
        }
    }
    text
}

/// The text of the bytes with one final new line removed, cut at the
/// string limit on a character boundary.
fn text_in_limit(bytes: &[u8]) -> String {
    let mut text = without_final_new_line(String::from_utf8_lossy(bytes).into_owned());
    if text.len() > MAX_STRING_LENGTH {
        let mut cut = MAX_STRING_LENGTH;
        while !text.is_char_boundary(cut) {
            cut -= 1;
        }
        text.truncate(cut);
    }
    text
}

/// A decoder of UTF-8 text that comes in parts. A character that a part
/// cuts waits for the next part.
#[derive(Debug, Default)]
struct Utf8Parts {
    pending: Vec<u8>,
}

impl Utf8Parts {
    /// The text of the bytes that came, with the bytes of a cut character
    /// kept for the next part. A byte that is not UTF-8 changes to U+FFFD.
    fn decode(&mut self, bytes: &[u8]) -> String {
        self.pending.extend_from_slice(bytes);
        let mut text = String::new();
        let mut rest: &[u8] = &self.pending;
        while !rest.is_empty() {
            match std::str::from_utf8(rest) {
                Ok(valid) => {
                    text.push_str(valid);
                    rest = &[];
                }
                Err(error) => {
                    let (valid, after) = rest.split_at(error.valid_up_to());
                    text.push_str(&String::from_utf8_lossy(valid));
                    match error.error_len() {
                        Some(bad) => {
                            text.push('\u{FFFD}');
                            rest = &after[bad..];
                        }
                        // A cut character at the end: keep it
                        None => {
                            rest = after;
                            break;
                        }
                    }
                }
            }
        }
        let used = self.pending.len() - rest.len();
        self.pending.drain(..used);
        text
    }

    /// The text of the bytes that wait, at the end of the output.
    fn finish(&mut self) -> String {
        let text = String::from_utf8_lossy(&self.pending).into_owned();
        self.pending.clear();
        text
    }
}

#[cfg(unix)]
mod unix {
    use super::{
        status_value, text_in_limit, without_final_new_line, End, Ended, Mode, Utf8Parts, Watch,
    };
    use crate::variables::MAX_STRING_LENGTH;
    use std::fs::File;
    use std::io::{self, Read, Write};
    use std::os::fd::{AsRawFd, OwnedFd};
    use std::os::unix::process::CommandExt;
    use std::process::{Child, Command, ExitStatus, Stdio};
    use std::time::{Duration, Instant};

    /// The longest wait for the next check of the child, the time limit
    /// and the stop request, in milliseconds.
    const POLL_STEP_MS: libc::c_int = 10;

    /// The longest wait, after the child ends, for the 2 pipes to close. A
    /// process that left the process group can keep a pipe open.
    const CLOSE_WAIT: Duration = Duration::from_secs(1);

    /// The most reads of one pipe between 2 checks, so that a fast command
    /// does not delay the checks.
    const READS_EACH_STEP: usize = 16;

    /// The most bytes of an output to keep: the string limit and a final
    /// "\r\n", which does not count.
    const KEEP_LIMIT: usize = MAX_STRING_LENGTH + 2;

    /// The state of the child that `child_state` sees.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(super) enum ChildState {
        Running,
        Exited,
        /// A signal (SIGSTOP) stopped the child. It does not continue.
        Suspended,
    }

    /// The state of the child. An ended child stays a zombie (it is not
    /// reaped), so that its process number, which is also the number of its
    /// process group, cannot go to a new process before `stop_group`.
    pub(super) fn child_state(child: &Child) -> io::Result<ChildState> {
        let pid = libc::id_t::from(child.id());
        // SAFETY: an all-zero siginfo_t is valid. waitid writes only to it.
        let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
        let flags = libc::WEXITED | libc::WSTOPPED | libc::WNOHANG | libc::WNOWAIT;
        loop {
            // SAFETY: `info` is a valid siginfo_t for the call to write
            if unsafe { libc::waitid(libc::P_PID, pid, &mut info, flags) } == 0 {
                // With WNOHANG and no change, the structure stays zero
                return Ok(if info.si_signo != libc::SIGCHLD {
                    ChildState::Running
                } else if info.si_code == libc::CLD_STOPPED {
                    ChildState::Suspended
                } else {
                    ChildState::Exited
                });
            }
            let error = io::Error::last_os_error();
            if error.kind() != io::ErrorKind::Interrupted {
                return Err(error);
            }
        }
    }

    /// An output pipe of the child, with no block. None after it closes.
    struct Pipe(Option<File>);

    impl Pipe {
        fn new(pipe: Option<impl Into<OwnedFd>>) -> io::Result<Self> {
            let Some(pipe) = pipe else {
                return Ok(Self(None));
            };
            let file = File::from(pipe.into());
            let fd = file.as_raw_fd();
            // SAFETY: fcntl on a descriptor that this function owns
            let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
            if flags < 0 || unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0
            {
                return Err(io::Error::last_os_error());
            }
            Ok(Self(Some(file)))
        }

        fn is_closed(&self) -> bool {
            self.0.is_none()
        }

        /// Read the bytes that wait, and give each part to `take`.
        fn read(&mut self, buffer: &mut [u8], take: &mut dyn FnMut(&[u8])) -> io::Result<()> {
            for _ in 0..READS_EACH_STEP {
                let Some(file) = self.0.as_mut() else {
                    return Ok(());
                };
                match file.read(buffer) {
                    Ok(0) => self.0 = None,
                    Ok(count) => take(&buffer[..count]),
                    Err(error) if error.kind() == io::ErrorKind::WouldBlock => return Ok(()),
                    Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                    Err(error) => return Err(error),
                }
            }
            Ok(())
        }
    }

    /// The standard input pipe of the child, with no block, and the bytes
    /// that it did not write yet. The pipe closes after the last byte.
    struct Input<'a> {
        pipe: Pipe,
        rest: &'a [u8],
    }

    impl Input<'_> {
        /// Write the bytes that the pipe takes now. Close the pipe after the
        /// last byte, or when the child closed its end: a child does not
        /// have to read its input.
        fn write(&mut self) -> io::Result<()> {
            while let Some(file) = self.pipe.0.as_mut() {
                if self.rest.is_empty() {
                    self.pipe.0 = None;
                    break;
                }
                match file.write(self.rest) {
                    Ok(count) => self.rest = &self.rest[count..],
                    Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
                    Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                    Err(error) if error.kind() == io::ErrorKind::BrokenPipe => {
                        self.pipe.0 = None;
                    }
                    Err(error) => return Err(error),
                }
            }
            Ok(())
        }
    }

    /// Wait a maximum of one step for a pipe to have bytes or to close, or
    /// for the input pipe to take bytes.
    fn wait_for_pipes(pipes: [&Pipe; 2], input: Option<&Input>) {
        let input = input
            .and_then(|input| input.pipe.0.as_ref())
            .map(|file| (file, libc::POLLOUT));
        let mut fds: Vec<libc::pollfd> = pipes
            .iter()
            .filter_map(|pipe| pipe.0.as_ref())
            .map(|file| (file, libc::POLLIN))
            .chain(input)
            .map(|(file, events)| libc::pollfd {
                fd: file.as_raw_fd(),
                events,
                revents: 0,
            })
            .collect();
        if fds.is_empty() {
            std::thread::sleep(Duration::from_millis(POLL_STEP_MS as u64));
            return;
        }
        // SAFETY: the array has `fds.len()` items, and each descriptor is open
        unsafe {
            libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, POLL_STEP_MS);
        }
    }

    /// Stop each process of the process group of the child.
    fn stop_group(child: &Child) {
        if let Ok(group) = libc::pid_t::try_from(child.id()) {
            // SAFETY: kill has no memory effects. A negative pid is the group.
            unsafe {
                libc::kill(-group, libc::SIGKILL);
            }
        }
    }

    /// Run the command. With no `input`, the standard input is closed.
    pub(super) fn run(
        mut command: Command,
        input: Option<&[u8]>,
        limit: Duration,
        mode: Mode,
        watch: &mut dyn Watch,
    ) -> io::Result<Ended> {
        command
            .stdin(if input.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        // A new session: a new process group (number = the child), and no
        // controlling terminal. An open of /dev/tty then fails at once, and
        // the terminal stop signals cannot stop a process of the group.
        // SAFETY: setsid is async-signal-safe, and the closure uses no
        // memory of the parent
        unsafe {
            command.pre_exec(|| {
                if libc::setsid() < 0 {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let mut child = command.spawn()?;
        let result = watch_child(&mut child, input, limit, mode, watch);
        if result.is_err() {
            // No process of the command stays after an error
            stop_group(&child);
            let _ = child.wait();
        }
        result
    }

    /// Read the output of the child until it ends, or stop it.
    fn watch_child(
        child: &mut Child,
        input: Option<&[u8]>,
        limit: Duration,
        mode: Mode,
        watch: &mut dyn Watch,
    ) -> io::Result<Ended> {
        let mut out = Pipe::new(child.stdout.take())?;
        let mut err = Pipe::new(child.stderr.take())?;
        let mut input = match input {
            Some(rest) => Some(Input {
                pipe: Pipe::new(child.stdin.take())?,
                rest,
            }),
            None => None,
        };
        let mut buffer = [0u8; 8192];
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let mut parts = Utf8Parts::default();
        let start = Instant::now();
        let mut end = End::Exited;
        // The status of the child, and the time limit for the pipes to close
        let mut exited: Option<(ExitStatus, Instant)> = None;

        loop {
            if let Some(input) = input.as_mut() {
                input.write()?;
            }
            wait_for_pipes([&out, &err], input.as_ref());
            out.read(&mut buffer, &mut |bytes| match mode {
                // The final new line (2 bytes) does not count. One byte more
                // than that is sufficient to know.
                Mode::Collect => {
                    let room = (KEEP_LIMIT + 1).saturating_sub(stdout.len());
                    stdout.extend_from_slice(&bytes[..bytes.len().min(room)]);
                }
                Mode::Stream => watch.output(&parts.decode(bytes)),
            })?;
            err.read(&mut buffer, &mut |bytes| {
                let room = KEEP_LIMIT.saturating_sub(stderr.len());
                stderr.extend_from_slice(&bytes[..bytes.len().min(room)]);
            })?;

            if let Some((_, close_by)) = exited {
                if (out.is_closed() && err.is_closed()) || Instant::now() >= close_by {
                    break;
                }
                continue;
            }
            if mode == Mode::Collect && stdout.len() > KEEP_LIMIT {
                end = End::TooLong;
            } else {
                match child_state(child)? {
                    ChildState::Exited => {
                        // Stop the background jobs, so that their pipes
                        // close. The child is not reaped yet, so the group
                        // number is still its number.
                        stop_group(child);
                        exited = Some((child.wait()?, Instant::now() + CLOSE_WAIT));
                        continue;
                    }
                    ChildState::Suspended => end = End::Suspended,
                    ChildState::Running if start.elapsed() >= limit => end = End::TimeLimit,
                    ChildState::Running if watch.stop() => end = End::Stopped,
                    ChildState::Running => continue,
                }
            }
            stop_group(child);
            exited = Some((child.wait()?, Instant::now()));
            break;
        }

        if mode == Mode::Stream {
            let rest = parts.finish();
            if !rest.is_empty() {
                watch.output(&rest);
            }
        }
        let status = exited.map_or(-1, |(status, _)| status_value(status));
        let signal = exited.and_then(|(status, _)| {
            use std::os::unix::process::ExitStatusExt;
            status.signal()
        });
        // The limit is for the text with no final new line: each byte that
        // is not UTF-8 is 3 bytes of it
        let stdout = without_final_new_line(String::from_utf8_lossy(&stdout).into_owned());
        if end == End::Exited && stdout.len() > MAX_STRING_LENGTH {
            end = End::TooLong;
        }
        Ok(Ended {
            end,
            status,
            signal,
            stdout,
            stderr: text_in_limit(&stderr),
        })
    }
}

#[cfg(all(test, unix))]
mod unix_tests {
    use super::unix::{child_state, ChildState};
    use std::process::{Child, Command};
    use std::time::{Duration, Instant};

    fn has_exited(child: &Child) -> std::io::Result<bool> {
        child_state(child).map(|state| state == ChildState::Exited)
    }

    #[test]
    fn the_exit_check_does_not_reap_the_child() {
        let mut child = Command::new("/bin/sh")
            .args(["-c", "sleep 0.2"])
            .spawn()
            .expect("sh starts");
        assert_eq!(
            child_state(&child).expect("waitid works"),
            ChildState::Running
        );
        let deadline = Instant::now() + Duration::from_secs(5);
        while !has_exited(&child).expect("waitid works") {
            assert!(Instant::now() < deadline, "the child ends");
            std::thread::sleep(Duration::from_millis(10));
        }
        // A zombie still has its process number: signal 0 finds it
        let pid = libc::pid_t::try_from(child.id()).unwrap();
        assert_eq!(unsafe { libc::kill(pid, 0) }, 0);
        assert!(child.wait().expect("reap").success());
    }
}

#[cfg(test)]
mod tests {
    use super::Utf8Parts;

    #[test]
    fn a_character_cut_between_2_parts_waits_for_the_second_part() {
        let mut parts = Utf8Parts::default();
        assert_eq!(parts.decode(b"a\xc3"), "a");
        assert_eq!(parts.decode(b"\xa9b"), "\u{e9}b");
        assert_eq!(parts.finish(), "");
    }

    #[test]
    fn a_byte_that_is_not_utf8_changes_to_the_replacement_character() {
        let mut parts = Utf8Parts::default();
        assert_eq!(parts.decode(b"a\xffb"), "a\u{FFFD}b");
        assert_eq!(parts.decode(b"\xe2\x82"), "");
        assert_eq!(parts.finish(), "\u{FFFD}");
    }
}
