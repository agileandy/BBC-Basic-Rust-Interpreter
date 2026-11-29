//! Issue #213: run a host command from a program. `SHELL$(command$)`, the
//! statement `SHELL command$`, `SHELLSTATUS` and `SHELLERROR$` work only
//! with the permission `--allow-shell`.

use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use bbc_basic_interpreter::executor::{Console, Executor, Interrupt};
use bbc_basic_interpreter::program::ProgramStore;
use bbc_basic_interpreter::runner::run_program;
use bbc_basic_interpreter::shell::{self, End};
use bbc_basic_interpreter::tokenizer::tokenize;
use bbc_basic_interpreter::ui::{parse_options, Options, Start, USAGE};

use crate::common::{run_binary_read_first, run_with_limit};

const DENIED: &str = "Shell not permitted (start with --allow-shell)";

/// Run the program on a thread with a time limit of 10 seconds. With
/// `allow`, the executor has the shell permission. `limit` replaces the
/// time limit of a command.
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
    let ended = shell::run(shell::sh("sleep 10"), Duration::from_secs(1), &mut || false)
        .expect("sh starts");
    assert_eq!(ended.end, End::TimeLimit);
    assert_eq!(ended.status, 128 + 9);
    assert!(start.elapsed() < Duration::from_secs(4));
}

#[test]
fn test_the_function_stops_a_pipeline_at_the_time_limit() {
    let start = Instant::now();
    // A duration that no other test uses, so that pgrep finds only this one
    let ended = shell::run(
        shell::sh("sleep 213.25 | cat"),
        Duration::from_secs(1),
        &mut || false,
    )
    .expect("sh starts");
    assert_eq!(ended.end, End::TimeLimit);
    // The pipes close at once: no wait for a process that kept a pipe open
    assert!(start.elapsed() < Duration::from_millis(1800));
    thread::sleep(Duration::from_millis(200));
    let found = Command::new("pgrep")
        .args(["-f", "sleep 213.25"])
        .output()
        .expect("pgrep runs");
    assert!(
        found.stdout.is_empty(),
        "each command of the pipeline ended"
    );
}

#[test]
fn test_the_function_stops_a_command_at_a_stop_request() {
    let start = Instant::now();
    let mut stop = || start.elapsed() > Duration::from_millis(300);
    let ended = shell::run(shell::sh("sleep 10"), shell::TIME_LIMIT, &mut stop).expect("sh starts");
    assert_eq!(ended.end, End::Stopped);
    assert!(start.elapsed() < Duration::from_secs(4));
}

#[test]
fn test_the_function_gives_the_exit_status_and_both_outputs() {
    let ended = shell::run(
        shell::sh("printf out; printf err >&2; exit 5"),
        shell::TIME_LIMIT,
        &mut || false,
    )
    .expect("sh starts");
    assert_eq!(ended.end, End::Exited);
    assert_eq!(ended.status, 5);
    assert_eq!(ended.stdout, "out");
    assert_eq!(ended.stderr, "err");
}

// ---------------------------------------------------------------- Escape

/// A console that keeps the text, and gives Escape after the flag is set.
struct EscapeLater {
    text: Arc<Mutex<String>>,
    escape: Arc<AtomicBool>,
}

impl Console for EscapeLater {
    fn write(&mut self, text: &str) {
        self.text.lock().unwrap().push_str(text);
    }
    fn clear(&mut self) {}
    fn read_line(&mut self) -> Option<String> {
        None
    }
    fn read_key(&mut self, _limit: Option<Duration>) -> Option<char> {
        None
    }
    fn interrupt(&mut self) -> Option<Interrupt> {
        self.escape
            .swap(false, Ordering::SeqCst)
            .then_some(Interrupt::Escape)
    }
}

#[test]
fn test_escape_stops_the_command() {
    let escape = Arc::new(AtomicBool::new(false));
    let console = EscapeLater {
        text: Arc::new(Mutex::new(String::new())),
        escape: Arc::clone(&escape),
    };
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(300));
        escape.store(true, Ordering::SeqCst);
    });
    let start = Instant::now();
    let (result, _) = run_program_with(
        &["10 SHELL \"sleep 10\""],
        true,
        None,
        Some(Box::new(console)),
    );
    assert_eq!(result, error_at_10("Escape"));
    assert!(start.elapsed() < Duration::from_secs(4));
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
        })
    );
}

#[test]
fn test_allow_shell_two_times_gives_the_usage() {
    assert_eq!(
        parse_options(args(&["--allow-shell", "--allow-shell"])),
        Err(USAGE)
    );
    assert!(USAGE.contains("[--allow-shell]"));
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
