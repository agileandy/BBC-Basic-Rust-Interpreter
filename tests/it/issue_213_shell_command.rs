//! Issue #213: run a host command from a program. `SHELL$(command$)`, the
//! statement `SHELL command$`, `SHELLSTATUS` and `SHELLERROR$` work only
//! with the permission `--allow-shell`.

use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use bbc_basic_interpreter::executor::{Console, Executor, Interrupt};
use bbc_basic_interpreter::program::ProgramStore;
use bbc_basic_interpreter::runner::run_program;
use bbc_basic_interpreter::shell::{self, End, Mode};
use bbc_basic_interpreter::tokenizer::tokenize;
use bbc_basic_interpreter::ui::{parse_options, Options, Start, USAGE};

use crate::common::{run_binary_read_first, run_with_limit};

const DENIED: &str = "Shell not permitted (start with --allow-shell)";

/// A `sleep` duration that is unique to this test run and to each call
/// (issue #222): the process number of the test binary and a counter. Each
/// part has a fixed width, so that no marker is the start of a different one.
pub(crate) fn unique_duration() -> String {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let count = COUNT.fetch_add(1, Ordering::Relaxed) % 100;
    format!("213.{:07}{count:02}", std::process::id())
}

/// True if a process with `sleep <duration>` in its command line runs.
pub(crate) fn sleep_runs(duration: &str) -> bool {
    let pattern = format!("sleep {}", duration.replace('.', "\\."));
    let found = Command::new("pgrep")
        .args(["-f", &pattern])
        .output()
        .expect("pgrep runs");
    !found.stdout.is_empty()
}

/// Run the program on a thread with a time limit of 10 seconds. With
/// `allow`, the executor has the shell permission. `limit` replaces the
/// time limit of a command. The output of the SHELL statement goes to the
/// output buffer, as the text of PRINT does.
fn run_program_with(
    source: &[&str],
    allow: bool,
    limit: Option<Duration>,
    console: Option<Box<dyn Console + Send>>,
) -> (Result<(), String>, String) {
    let lines: Vec<String> = source.iter().map(|line| line.to_string()).collect();
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let mut executor = Executor::new();
        executor.set_allow_shell(allow);
        if let Some(limit) = limit {
            executor.set_shell_time_limit(limit);
        }
        if let Some(console) = console {
            executor.set_console(console);
        }
        let mut program = ProgramStore::new();
        for line in &lines {
            program.store_line(tokenize(line).expect("line tokenizes"));
        }
        let result = run_program(&mut executor, &mut program);
        let _ = sender.send((result, executor.get_output().to_string()));
    });
    receiver
        .recv_timeout(Duration::from_secs(10))
        .expect("the program stops in 10 seconds")
}

/// Run the program with the shell permission.
fn run_allowed(source: &[&str]) -> (Result<(), String>, String) {
    run_program_with(source, true, None, None)
}

/// A path in the temporary directory that is unique for the test.
fn marker(test: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("bbc_issue_213_{}_{}", test, std::process::id()));
    let _ = std::fs::remove_file(&path);
    path
}

fn error_at_10(message: &str) -> Result<(), String> {
    Err(format!("{message} at line 10"))
}

// ---------------------------------------------------------------- permission

#[test]
fn test_shell_function_with_no_permission_gives_the_error_and_runs_no_process() {
    let path = marker("denied_function");
    let line = format!("10 A$ = SHELL$(\"touch {}\")", path.display());
    let (result, _) = run_with_limit(&[&line]);
    assert_eq!(result, error_at_10(DENIED));
    thread::sleep(Duration::from_millis(200));
    assert!(!path.exists(), "no process ran");
}

#[test]
fn test_shell_statement_with_no_permission_gives_the_error_and_runs_no_process() {
    let path = marker("denied_statement");
    let line = format!("10 SHELL \"touch {}\"", path.display());
    let (result, _) = run_with_limit(&[&line]);
    assert_eq!(result, error_at_10(DENIED));
    thread::sleep(Duration::from_millis(200));
    assert!(!path.exists(), "no process ran");
}

#[test]
fn test_shell_status_and_error_with_no_permission_give_the_error() {
    let (result, _) = run_with_limit(&["10 PRINT SHELLSTATUS"]);
    assert_eq!(result, error_at_10(DENIED));
    let (result, _) = run_with_limit(&["10 PRINT SHELLERROR$"]);
    assert_eq!(result, error_at_10(DENIED));
}

#[test]
fn test_no_permission_is_err_160() {
    let (result, output) = run_with_limit(&[
        "10 ON ERROR PRINT REPORT$; \" \"; STR$(ERR) : END",
        "20 A$ = SHELL$(\"echo hi\")",
    ]);
    assert_eq!(result, Ok(()));
    assert_eq!(output, format!("{DENIED} 160\n"));
}

// ---------------------------------------------------------------- output

#[test]
fn test_shell_function_gives_the_output_with_no_final_new_line() {
    let (result, output) = run_allowed(&[
        "10 A$ = SHELL$(\"echo hello\")",
        "20 PRINT \"[\" + A$ + \"]\"",
    ]);
    assert_eq!(result, Ok(()));
    assert_eq!(output, "[hello]\n");
}

#[test]
fn test_shell_function_removes_only_one_final_new_line() {
    let (result, output) =
        run_allowed(&["10 A$ = SHELL$(\"printf 'a\\n\\n'\")", "20 PRINT LEN(A$)"]);
    assert_eq!(result, Ok(()));
    assert_eq!(output.trim(), "2");
}

#[test]
fn test_shell_statement_writes_the_output_to_the_screen() {
    let (result, output) = run_allowed(&["10 SHELL \"printf 'a\\nb'\"", "20 PRINT \"|\""]);
    assert_eq!(result, Ok(()));
    assert_eq!(output, "a\nb|\n");
}

#[test]
fn test_shell_runs_in_the_current_directory() {
    let (result, output) = run_allowed(&["10 PRINT SHELL$(\"pwd -P\")"]);
    assert_eq!(result, Ok(()));
    let here = std::env::current_dir().unwrap().canonicalize().unwrap();
    assert_eq!(output, format!("{}\n", here.display()));
}

#[test]
fn test_bytes_that_are_not_utf8_change_to_the_replacement_character() {
    let (result, output) = run_allowed(&["10 PRINT SHELL$(\"printf 'a\\377b'\")"]);
    assert_eq!(result, Ok(()));
    assert_eq!(output, "a\u{FFFD}b\n");
}

// ---------------------------------------------------------------- status

#[test]
fn test_shell_status_is_0_before_the_first_command() {
    let (result, output) = run_allowed(&["10 PRINT SHELLSTATUS"]);
    assert_eq!(result, Ok(()));
    assert_eq!(output.trim(), "0");
}

#[test]
fn test_shell_status_gives_the_exit_status_and_is_not_an_error() {
    let (result, output) = run_allowed(&[
        "10 A$ = SHELL$(\"exit 3\")",
        "20 PRINT SHELLSTATUS",
        "30 SHELL \"true\"",
        "40 PRINT SHELLSTATUS",
    ]);
    assert_eq!(result, Ok(()));
    let values: Vec<&str> = output.split_whitespace().collect();
    assert_eq!(values, ["3", "0"]);
}

#[test]
fn test_shell_error_gives_the_error_output() {
    let (result, output) = run_allowed(&[
        "10 A$ = SHELL$(\"echo out; echo oops >&2\")",
        "20 PRINT \"[\" + A$ + \"][\" + SHELLERROR$ + \"]\"",
    ]);
    assert_eq!(result, Ok(()));
    assert_eq!(output, "[out][oops]\n");
}

#[test]
fn test_a_command_that_is_not_there_gives_status_127() {
    let (result, output) = run_allowed(&[
        "10 A$ = SHELL$(\"no_such_command_issue_213\")",
        "20 PRINT SHELLSTATUS",
        "30 PRINT LEN(SHELLERROR$) > 0",
    ]);
    assert_eq!(result, Ok(()));
    let values: Vec<&str> = output.split_whitespace().collect();
    assert_eq!(values, ["127", "-1"]);
}

// ---------------------------------------------------------------- limits

#[test]
fn test_output_at_the_string_limit_is_correct() {
    let (result, output) = run_allowed(&[
        "10 A$ = SHELL$(\"head -c 65535 /dev/zero | tr '\\0' x\")",
        "20 PRINT LEN(A$)",
    ]);
    assert_eq!(result, Ok(()));
    assert_eq!(output.trim(), "65535");
}

#[test]
fn test_output_longer_than_the_string_limit_gives_string_too_long() {
    let (result, _) = run_allowed(&["10 A$ = SHELL$(\"head -c 65536 /dev/zero | tr '\\0' x\")"]);
    assert_eq!(result, error_at_10("String too long"));
}

#[test]
fn test_output_with_no_end_gives_string_too_long_and_the_command_ends() {
    let start = Instant::now();
    let (result, _) = run_allowed(&["10 A$ = SHELL$(\"yes\")"]);
    assert_eq!(result, error_at_10("String too long"));
    assert!(start.elapsed() < Duration::from_secs(5));
}

#[test]
fn test_the_time_limit_gives_err_161() {
    let (result, _) = run_program_with(
        &["10 A$ = SHELL$(\"sleep 10\")"],
        true,
        Some(Duration::from_secs(1)),
        None,
    );
    assert_eq!(result, error_at_10("Shell time limit"));
    let (result, output) = run_program_with(
        &[
            "10 ON ERROR PRINT REPORT$; \" \"; STR$(ERR) : END",
            "20 SHELL \"sleep 10\"",
        ],
        true,
        Some(Duration::from_secs(1)),
        None,
    );
    assert_eq!(result, Ok(()));
    assert_eq!(output, "Shell time limit 161\n");
}

#[test]
fn test_the_default_time_limit_is_30_seconds() {
    assert_eq!(shell::TIME_LIMIT, Duration::from_secs(30));
}

#[test]
fn test_the_function_stops_a_command_at_the_time_limit() {
    let start = Instant::now();
    let ended = shell::run(
        shell::sh("sleep 10"),
        Duration::from_secs(1),
        Mode::Collect,
        &mut || false,
    )
    .expect("sh starts");
    assert_eq!(ended.end, End::TimeLimit);
    assert_eq!(ended.status, 128 + 9);
    assert!(start.elapsed() < Duration::from_secs(4));
}

#[test]
fn test_the_function_stops_a_pipeline_at_the_time_limit() {
    let start = Instant::now();
    let duration = unique_duration();
    let ended = shell::run(
        shell::sh(&format!("sleep {duration} | cat")),
        Duration::from_secs(1),
        Mode::Collect,
        &mut || false,
    )
    .expect("sh starts");
    assert_eq!(ended.end, End::TimeLimit);
    // The pipes close at once: no wait for a process that kept a pipe open
    assert!(start.elapsed() < Duration::from_millis(1800));
    thread::sleep(Duration::from_millis(200));
    assert!(!sleep_runs(&duration), "each command of the pipeline ended");
}

#[test]
fn test_the_function_stops_a_command_at_a_stop_request() {
    let start = Instant::now();
    let mut stop = || start.elapsed() > Duration::from_millis(300);
    let ended = shell::run(
        shell::sh("sleep 10"),
        shell::TIME_LIMIT,
        Mode::Collect,
        &mut stop,
    )
    .expect("sh starts");
    assert_eq!(ended.end, End::Stopped);
    assert!(start.elapsed() < Duration::from_secs(4));
}

#[test]
fn test_the_function_gives_the_exit_status_and_both_outputs() {
    let ended = shell::run(
        shell::sh("printf out; printf err >&2; exit 5"),
        shell::TIME_LIMIT,
        Mode::Collect,
        &mut || false,
    )
    .expect("sh starts");
    assert_eq!(ended.end, End::Exited);
    assert_eq!(ended.status, 5);
    assert_eq!(ended.stdout, "out");
    assert_eq!(ended.stderr, "err");
}

// ---------------------------------------------------------------- Escape

/// A console that keeps the text and the time of each write. It gives the
/// interrupt `kind` after the flag is set. An Escape clears the flag, and a
/// Quit stays, as the console of the IDE does.
struct InterruptLater {
    text: Arc<Mutex<Vec<(Instant, String)>>>,
    flag: Arc<AtomicBool>,
    kind: Interrupt,
}

impl Console for InterruptLater {
    fn write(&mut self, text: &str) {
        self.text
            .lock()
            .unwrap()
            .push((Instant::now(), text.to_string()));
    }
    fn clear(&mut self) {}
    fn read_line(&mut self) -> Option<String> {
        None
    }
    fn read_key(&mut self, _limit: Option<Duration>) -> Option<char> {
        None
    }
    fn interrupt(&mut self) -> Option<Interrupt> {
        let set = match self.kind {
            Interrupt::Escape => self.flag.swap(false, Ordering::SeqCst),
            Interrupt::Quit => self.flag.load(Ordering::SeqCst),
        };
        set.then_some(self.kind)
    }
}

/// Run the program with the permission and a console that gives `kind`
/// after `delay` (None: never). Give the result, the writes and the time
/// of the start.
fn run_with_console(
    source: &[&str],
    kind: Interrupt,
    delay: Option<Duration>,
) -> (Result<(), String>, Vec<(Instant, String)>, Instant) {
    let flag = Arc::new(AtomicBool::new(false));
    let text = Arc::new(Mutex::new(Vec::new()));
    let console = InterruptLater {
        text: Arc::clone(&text),
        flag: Arc::clone(&flag),
        kind,
    };
    if let Some(delay) = delay {
        thread::spawn(move || {
            thread::sleep(delay);
            flag.store(true, Ordering::SeqCst);
        });
    }
    let start = Instant::now();
    let (result, _) = run_program_with(source, true, None, Some(Box::new(console)));
    let writes = text.lock().unwrap().clone();
    (result, writes, start)
}

fn joined(writes: &[(Instant, String)]) -> String {
    writes.iter().map(|(_, text)| text.as_str()).collect()
}

#[test]
fn test_escape_stops_the_command() {
    let (result, _, start) = run_with_console(
        &["10 SHELL \"sleep 10\""],
        Interrupt::Escape,
        Some(Duration::from_millis(300)),
    );
    assert_eq!(result, error_at_10("Escape"));
    assert!(start.elapsed() < Duration::from_secs(4));
}

#[test]
fn test_a_quit_stops_the_command_and_the_program_with_no_error() {
    // With no ON ERROR, an Escape error would end the run with
    // "Escape at line 10". A Quit ends it with no error.
    for line in ["10 SHELL \"sleep 10\"", "10 A$ = SHELL$(\"sleep 10\")"] {
        let (result, writes, start) = run_with_console(
            &[line, "20 PRINT \"after\""],
            Interrupt::Quit,
            Some(Duration::from_millis(300)),
        );
        assert_eq!(result, Ok(()), "{line}");
        assert_eq!(joined(&writes), "", "{line}");
        assert!(start.elapsed() < Duration::from_secs(4), "{line}");
    }
}

#[test]
fn test_shell_statement_shows_the_output_as_it_comes() {
    let (result, writes, start) = run_with_console(
        &["10 SHELL \"echo first; sleep 1; echo second\""],
        Interrupt::Escape,
        None,
    );
    assert_eq!(result, Ok(()));
    assert_eq!(joined(&writes), "first\nsecond\n");
    let (first, _) = writes.first().expect("a write");
    assert!(
        first.duration_since(start) < Duration::from_millis(800),
        "the first line shows before the command ends"
    );
}

#[test]
fn test_shell_statement_has_no_string_limit() {
    let (result, output) = run_allowed(&["10 SHELL \"head -c 70000 /dev/zero | tr '\\0' x\""]);
    assert_eq!(result, Ok(()));
    assert_eq!(output, "x".repeat(70000));
}

#[test]
fn test_shell_statement_shows_a_character_split_between_2_reads() {
    // The 2 bytes of U+00E9 come in 2 writes of the command
    let (result, output) = run_allowed(&["10 SHELL \"printf '\\303'; sleep 0.2; printf '\\251'\""]);
    assert_eq!(result, Ok(()));
    assert_eq!(output, "\u{e9}");
}

// ---------------------------------------------------------------- review K1, K2, K5, K7

#[test]
fn test_a_large_error_output_does_not_stop_the_command() {
    let (result, output) = run_allowed(&[
        "10 A$ = SHELL$(\"head -c 70000 /dev/zero | tr '\\0' e >&2; echo ok\")",
        "20 PRINT A$; \" \"; LEN(SHELLERROR$); \" \"; SHELLSTATUS",
    ]);
    assert_eq!(result, Ok(()));
    let values: Vec<&str> = output.split_whitespace().collect();
    assert_eq!(values, ["ok", "65535", "0"]);
}

#[test]
fn test_a_background_job_does_not_delay_the_result() {
    let start = Instant::now();
    let duration = unique_duration();
    let line = format!("10 PRINT SHELL$(\"sleep {duration} & echo hi\")");
    let (result, output) = run_allowed(&[&line]);
    assert_eq!(result, Ok(()));
    assert_eq!(output, "hi\n");
    assert!(start.elapsed() < Duration::from_millis(800));
    thread::sleep(Duration::from_millis(200));
    assert!(!sleep_runs(&duration), "the background job ended");
}

#[test]
fn test_a_process_that_leaves_the_group_does_not_hold_the_result() {
    // The process keeps the output pipe open after it leaves the group
    let start = Instant::now();
    let (result, output) = run_allowed(&[
        "10 PRINT SHELL$(\"echo hi; perl -e 'use POSIX; POSIX::setsid(); sleep 3' &\")",
    ]);
    assert_eq!(result, Ok(()));
    assert_eq!(output, "hi\n");
    assert!(start.elapsed() < Duration::from_millis(2500));
}

#[test]
fn test_the_string_limit_applies_to_the_text_after_the_utf8_change() {
    // 30000 bytes that are not UTF-8 become 90000 bytes of U+FFFD. LEN has
    // no store of a variable, so only SHELL$ can give the error.
    let (result, _) = run_allowed(&[
        "10 PRINT LEN(SHELL$(\"head -c 30000 /dev/zero | LC_ALL=C tr '\\0' '\\377'\"))",
    ]);
    assert_eq!(result, error_at_10("String too long"));
}

#[test]
fn test_a_carriage_return_before_the_final_new_line_is_removed() {
    let (result, output) = run_allowed(&[
        "10 A$ = SHELL$(\"printf 'a\\r\\n'; printf 'e\\r\\n' >&2\")",
        "20 PRINT LEN(A$); \" \"; LEN(SHELLERROR$)",
    ]);
    assert_eq!(result, Ok(()));
    let values: Vec<&str> = output.split_whitespace().collect();
    assert_eq!(values, ["1", "1"]);
}

// ---------------------------------------------------------------- review K9 to K12

#[test]
fn test_the_string_limit_applies_after_the_final_new_line_is_removed() {
    for ending in ["echo", "printf '\\r\\n'"] {
        let line =
            format!("10 PRINT LEN(SHELL$(\"head -c 65535 /dev/zero | tr '\\0' x; {ending}\"))");
        let (result, output) = run_allowed(&[&line]);
        assert_eq!(result, Ok(()), "{ending}");
        assert_eq!(output.trim(), "65535", "{ending}");
    }
    let (result, _) =
        run_allowed(&["10 PRINT LEN(SHELL$(\"head -c 65536 /dev/zero | tr '\\0' x; echo\"))"]);
    assert_eq!(result, error_at_10("String too long"));
}

#[test]
fn test_shell_statement_drops_the_control_bytes_but_not_cr_lf_and_tab() {
    let (result, output) =
        run_allowed(&["10 SHELL \"printf 'a\\033[31mb\\014c\\026d\\te\\177f\\r\\n'\""]);
    assert_eq!(result, Ok(()));
    assert_eq!(output, "a[31mbcd\tef\r\n");
}

#[test]
fn test_shell_function_keeps_the_control_bytes() {
    let (result, output) = run_allowed(&["10 PRINT LEN(SHELL$(\"printf '\\033\\014\\026'\"))"]);
    assert_eq!(result, Ok(()));
    assert_eq!(output.trim(), "3");
}

#[test]
fn test_ctrl_c_at_the_prompt_stops_the_command_and_not_the_interpreter() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_bbc-basic-interpreter"))
        .arg("--allow-shell")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("binary starts");
    let mut stdout = child.stdout.take().expect("stdout is piped");
    let reader = thread::spawn(move || {
        let mut output = String::new();
        let _ = stdout.read_to_string(&mut output);
        output
    });
    let mut stdin = child.stdin.take().expect("stdin is piped");
    let duration = unique_duration();
    stdin
        .write_all(format!("SHELL \"sleep {duration}\"\n").as_bytes())
        .expect("input is written");
    thread::sleep(Duration::from_millis(700));
    let sent = Command::new("kill")
        .args(["-INT", &child.id().to_string()])
        .status()
        .expect("kill runs");
    assert!(sent.success());
    stdin
        .write_all(b"PRINT \"still here\"\nEXIT\n")
        .expect("input is written");
    drop(stdin);

    let deadline = Instant::now() + Duration::from_secs(10);
    while child.try_wait().expect("child status").is_none() {
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("interpreter did not stop within 10 seconds");
        }
        thread::sleep(Duration::from_millis(20));
    }
    let output = reader.join().expect("reader thread completes");
    assert!(output.contains("Escape"), "{output}");
    assert!(output.contains("still here"), "{output}");
    assert!(!sleep_runs(&duration), "no child is left");
}

// ---------------------------------------------------------------- review K14 to K16

#[test]
fn test_a_pending_quit_starts_no_second_command() {
    let path = marker("pending_quit");
    let line = format!(
        "10 IF SHELL$(\"sleep 5\") = \"\" THEN SHELL \"touch {}\"",
        path.display()
    );
    let (result, _, start) = run_with_console(
        &[&line, "20 PRINT \"after\""],
        Interrupt::Quit,
        Some(Duration::from_millis(300)),
    );
    assert_eq!(result, Ok(()));
    assert!(start.elapsed() < Duration::from_secs(4));
    thread::sleep(Duration::from_millis(200));
    assert!(!path.exists(), "no process ran after the Quit");
}

#[test]
fn test_a_pending_quit_keeps_the_values_of_the_last_command() {
    // One expression, so the run loop does not check between the 2 calls.
    // A second process, also one that stops at once, would set SHELLERROR$
    // to its error output, which is empty.
    let (result, writes, _) = run_with_console(
        &["10 PRINT SHELL$(\"echo first >&2; sleep 5\") + SHELL$(\"true\") + SHELLERROR$"],
        Interrupt::Quit,
        Some(Duration::from_millis(300)),
    );
    assert_eq!(result, Ok(()));
    assert_eq!(joined(&writes), "first\n");
}

#[test]
fn test_shell_statement_with_no_console_does_not_keep_the_output() {
    // Prompt mode (issue #219): the text goes to stdout at once, and not to
    // the buffer
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let mut executor = Executor::new();
        executor.set_allow_shell(true);
        executor.set_keep_output(false);
        let mut program = ProgramStore::new();
        program.store_line(tokenize("10 SHELL \"printf k15\"").expect("line tokenizes"));
        let result = run_program(&mut executor, &mut program);
        let _ = sender.send((result, executor.get_output().to_string()));
    });
    let (result, output) = receiver
        .recv_timeout(Duration::from_secs(10))
        .expect("the program stops in 10 seconds");
    assert_eq!(result, Ok(()));
    assert_eq!(output, "");
}

#[test]
fn test_binary_shows_a_partial_line_of_the_shell_statement_in_sequence() {
    let output = run_binary_with(
        &["--allow-shell"],
        "SHELL \"printf 'abc'\"\nPRINT \"|\"\nSHELL \"printf 'p1\\rp2\\n'\"\nEXIT\n",
    );
    assert!(output.contains("> abc> |\n"), "{output:?}");
    assert!(output.contains("p1\rp2\n"), "{output:?}");
}

#[test]
fn test_a_command_that_reads_the_terminal_fails_at_once() {
    // The command has no controlling terminal, so the open fails and the
    // command does not stop for 30 seconds
    let start = Instant::now();
    let (result, output) = run_allowed(&[
        "10 A$ = SHELL$(\"read x < /dev/tty\")",
        "20 PRINT SHELLSTATUS <> 0",
    ]);
    assert_eq!(result, Ok(()));
    assert_eq!(output.trim(), "-1");
    assert!(start.elapsed() < Duration::from_secs(3));
}

#[test]
fn test_a_terminal_stop_signal_does_not_stop_the_command() {
    // The command has its own session, so its process group is orphaned,
    // and the system discards SIGTSTP, SIGTTIN and SIGTTOU (POSIX). This is
    // the signal that a read of the terminal gives to a background group.
    let (result, output) = run_allowed(&["10 PRINT SHELL$(\"kill -TSTP $$; echo after\")"]);
    assert_eq!(result, Ok(()));
    assert_eq!(output, "after\n");
}

#[test]
fn test_a_stopped_command_gives_err_163() {
    let start = Instant::now();
    let (result, _) = run_allowed(&["10 A$ = SHELL$(\"kill -STOP $$; echo never\")"]);
    assert_eq!(result, error_at_10("Shell command stopped"));
    assert!(start.elapsed() < Duration::from_secs(3));
    let (result, output) = run_allowed(&[
        "10 ON ERROR PRINT REPORT$; \" \"; STR$(ERR) : END",
        "20 SHELL \"kill -STOP $$\"",
    ]);
    assert_eq!(result, Ok(()));
    assert_eq!(output, "Shell command stopped 163\n");
}

// ---------------------------------------------------------------- old names

#[test]
fn test_variables_and_arrays_with_the_new_names_still_work() {
    let source = [
        "10 SHELLSTATUS = 5",
        "20 SHELLERROR$ = \"e\"",
        "30 SHELL = 7",
        "40 DIM SHELL$(2), SHELLSTATUS(2)",
        "50 SHELL$(1) = \"s\"",
        "60 SHELLSTATUS(1) = 9",
        "70 PRINT STR$(SHELLSTATUS) + SHELLERROR$ + STR$(SHELL) + SHELL$(1) + STR$(SHELLSTATUS(1))",
    ];
    // With no permission and with the permission, the names keep their meaning
    let (result, output) = run_with_limit(&source);
    assert_eq!(result, Ok(()));
    assert_eq!(output, "5e7s9\n");
    let (result, output) = run_allowed(&source);
    assert_eq!(result, Ok(()));
    assert_eq!(output, "5e7s9\n");
}

// ---------------------------------------------------------------- options

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|arg| arg.to_string()).collect()
}

#[test]
fn test_allow_shell_option_at_any_position() {
    for list in [
        &["--allow-shell"][..],
        &["--allow-shell", "--ide"],
        &["--ide", "--allow-shell"],
        &["--no-sound", "--allow-shell", "--ide", "a.bas"],
    ] {
        let options = parse_options(args(list)).expect("the options are correct");
        assert!(options.allow_shell, "{list:?}");
    }
    assert_eq!(
        parse_options(args(&["--ide"])),
        Ok(Options {
            start: Start::Ide(None),
            no_sound: false,
            allow_shell: false,
            shell_time_limit: None,
        })
    );
}

#[test]
fn test_allow_shell_two_times_gives_the_usage() {
    assert_eq!(
        parse_options(args(&["--allow-shell", "--allow-shell"])),
        Err(USAGE)
    );
    // Issue #232: the time limit option is inside the brackets of the flag
    assert!(USAGE.contains("[--allow-shell ["));
}

// ---------------------------------------------------------------- binary

/// Run the binary with the arguments, write the input, and give stdout.
/// Kill the binary after 10 seconds.
fn run_binary_with(arguments: &[&str], input: &str) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_bbc-basic-interpreter"))
        .args(arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("binary starts");
    let mut stdout = child.stdout.take().expect("stdout is piped");
    let reader = thread::spawn(move || {
        let mut output = String::new();
        let _ = stdout.read_to_string(&mut output);
        output
    });
    child
        .stdin
        .take()
        .expect("stdin is piped")
        .write_all(input.as_bytes())
        .expect("input is written");
    let deadline = Instant::now() + Duration::from_secs(10);
    while child.try_wait().expect("child status").is_none() {
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("interpreter did not stop within 10 seconds");
        }
        thread::sleep(Duration::from_millis(20));
    }
    reader.join().expect("reader thread completes")
}

#[test]
fn test_binary_with_no_option_gives_the_error() {
    let output = run_binary_read_first("10 PRINT SHELL$(\"echo issue213\")\nRUN\nEXIT\n");
    assert!(output.contains(&format!("{DENIED} at line 10")), "{output}");
    assert!(!output.contains("\nissue213"), "{output}");
}

#[test]
fn test_binary_with_the_option_runs_the_command() {
    let output = run_binary_with(
        &["--allow-shell"],
        "10 PRINT SHELL$(\"echo issue\" + STR$(213))\nRUN\nSHELL \"echo typed\"\nPRINT SHELLSTATUS\nEXIT\n",
    );
    assert!(output.contains("issue213\n"), "{output}");
    assert!(output.contains("typed\n"), "{output}");
    assert!(!output.contains("Error"), "{output}");
}
