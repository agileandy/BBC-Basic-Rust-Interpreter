//! Issue #215: run a Python script from a program. `PYTHON$(script$,
//! input$)` gives the input text to the script and gives back its output
//! text. It works only with the permission `--allow-shell`.
//!
//! The tests that start Python print a skip note and pass when `python3` is
//! not on the path.

use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use bbc_basic_interpreter::executor::{Console, Executor, Interrupt, ShellAnswer};
use bbc_basic_interpreter::program::ProgramStore;
use bbc_basic_interpreter::runner::run_program;
use bbc_basic_interpreter::tokenizer::tokenize;

use crate::common::run_with_limit;

const DENIED: &str = "Shell not permitted (start with --allow-shell)";

/// True if `python3` starts. If not, print a skip note for the test.
fn has_python(test: &str) -> bool {
    let found = Command::new("python3")
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success());
    if !found {
        eprintln!("skip {test}: python3 is not on the path");
    }
    found
}

/// Write a script with the text to a temporary file that is unique for the
/// test, and give its path.
fn script(test: &str, text: &str) -> PathBuf {
    let path =
        std::env::temp_dir().join(format!("bbc_issue_215_{}_{}.py", test, std::process::id()));
    std::fs::write(&path, text).expect("the script is written");
    path
}

/// Run the program on a thread with a time limit of 10 seconds. With
/// `allow`, the executor has the shell permission. `limit` replaces the
/// time limit of a command.
fn run_program_with(
    source: &[&str],
    allow: bool,
    limit: Option<Duration>,
) -> (Result<(), String>, String) {
    let lines: Vec<String> = source.iter().map(|line| line.to_string()).collect();
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let mut executor = Executor::new();
        executor.set_allow_shell(allow);
        if let Some(limit) = limit {
            executor.set_shell_time_limit(limit);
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
    run_program_with(source, true, None)
}

/// Run the binary with the arguments and the environment variables, write
/// the input, and give stdout. Kill the binary after 10 seconds.
fn run_binary_with(args: &[&str], env: &[(&str, &str)], input: &str) -> String {
    run_binary_in(None, args, env, input)
}

/// Do `run_binary_with` with `dir` (if there is one) as the current
/// directory of the binary.
fn run_binary_in(
    dir: Option<&std::path::Path>,
    args: &[&str],
    env: &[(&str, &str)],
    input: &str,
) -> String {
    let mut command = Command::new(env!("CARGO_BIN_EXE_bbc-basic-interpreter"));
    if let Some(dir) = dir {
        command.current_dir(dir);
    }
    command
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    for (name, value) in env {
        command.env(name, value);
    }
    let mut child = command.spawn().expect("binary starts");
    // Read stdout on a thread, so that a full pipe cannot block the child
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

// ---------------------------------------------------------------- permission

#[test]
fn test_python_with_no_permission_gives_err_160_and_runs_no_process() {
    let marker = std::env::temp_dir().join(format!("bbc_issue_215_denied_{}", std::process::id()));
    let _ = std::fs::remove_file(&marker);
    let path = script(
        "denied",
        &format!("open({:?}, 'w').close()\n", marker.display().to_string()),
    );
    let line = format!(
        "20 A$ = PYTHON$(\"{}\", \"\")",
        path.display().to_string().replace('"', "\"\"")
    );
    let (result, output) =
        run_with_limit(&["10 ON ERROR PRINT REPORT$; \" \"; STR$(ERR) : END", &line]);
    assert_eq!(result, Ok(()));
    assert_eq!(output, format!("{DENIED} 160\n"));
    thread::sleep(Duration::from_millis(200));
    assert!(!marker.exists(), "no process ran");
}

// ---------------------------------------------------------------- input and output

#[test]
fn test_python_gives_the_input_to_the_script_and_gives_back_its_output() {
    if !has_python("input_output") {
        return;
    }
    let path = script(
        "input_output",
        "import sys\nprint(sys.stdin.read().upper())\n",
    );
    let line = format!("10 A$ = PYTHON$(\"{}\", \"abc def\")", path.display());
    let (result, output) = run_allowed(&[&line, "20 PRINT \"[\" + A$ + \"]\""]);
    assert_eq!(result, Ok(()));
    assert_eq!(output, "[ABC DEF]\n");
}

#[test]
fn test_python_json_round_trip_with_jsonget() {
    if !has_python("json") {
        return;
    }
    let path = script(
        "json",
        "import json, sys\n\
         data = json.load(sys.stdin)\n\
         json.dump({'total': sum(data['items']), 'name': data['name']}, sys.stdout)\n",
    );
    let line = format!("40 R$ = PYTHON$(\"{}\", J$)", path.display());
    let (result, output) = run_allowed(&[
        "10 J$ = JSONSET$(\"\", \"name\", \"box\")",
        "20 J$ = JSONADD$(J$, \"items\", 3)",
        "30 J$ = JSONADD$(J$, \"items\", 4)",
        &line,
        "50 PRINT JSONGET(R$, \"total\")",
        "60 PRINT JSONGET$(R$, \"name\")",
    ]);
    assert_eq!(result, Ok(()));
    assert_eq!(output, "         7\nbox\n");
}

#[test]
fn test_python_gives_an_input_that_is_longer_than_a_pipe_buffer() {
    if !has_python("long_input") {
        return;
    }
    let path = script("long_input", "import sys\nprint(len(sys.stdin.read()))\n");
    let line = format!("20 PRINT PYTHON$(\"{}\", A$)", path.display());
    let (result, output) = run_allowed(&["10 A$ = STRING$(65535, \"x\")", &line]);
    assert_eq!(result, Ok(()));
    assert_eq!(output, "65535\n");
}

#[test]
fn test_python_script_that_does_not_read_the_input_is_not_an_error() {
    if !has_python("no_read") {
        return;
    }
    let path = script("no_read", "print('done')\n");
    let line = format!("20 PRINT PYTHON$(\"{}\", A$)", path.display());
    let (result, output) = run_allowed(&["10 A$ = STRING$(65535, \"x\")", &line]);
    assert_eq!(result, Ok(()));
    assert_eq!(output, "done\n");
}

#[test]
fn test_python_sets_shellstatus_and_shellerror() {
    if !has_python("status") {
        return;
    }
    let path = script(
        "status",
        "import sys\nsys.stderr.write('a note\\n')\nprint('ok')\n",
    );
    let line = format!("10 A$ = PYTHON$(\"{}\", \"\")", path.display());
    let (result, output) = run_allowed(&[
        &line,
        "20 PRINT A$",
        "30 PRINT SHELLSTATUS",
        "40 PRINT SHELLERROR$",
    ]);
    assert_eq!(result, Ok(()));
    assert_eq!(output, "ok\n         0\na note\n");
}

// ---------------------------------------------------------------- errors

#[test]
fn test_python_script_that_fails_gives_the_last_line_of_its_error_output() {
    if !has_python("fails") {
        return;
    }
    let path = script("fails", "raise ValueError('bad value')\n");
    let line = format!("10 A$ = PYTHON$(\"{}\", \"\")", path.display());
    let (result, _) = run_allowed(&[&line]);
    assert_eq!(
        result,
        Err("Python error: ValueError: bad value at line 10".to_string())
    );
}

#[test]
fn test_python_script_that_fails_is_err_162_that_on_error_catches() {
    if !has_python("fails_caught") {
        return;
    }
    let path = script(
        "fails_caught",
        "import sys\nsys.stderr.write('first\\nsecond\\n')\nsys.exit(3)\n",
    );
    let line = format!("20 A$ = PYTHON$(\"{}\", \"\")", path.display());
    let (result, output) = run_allowed(&[
        "10 ON ERROR PRINT REPORT$; \" \"; STR$(ERR); \" \"; STR$(SHELLSTATUS) : END",
        &line,
    ]);
    assert_eq!(result, Ok(()));
    assert_eq!(output, "Python error: second 162 3\n");
}

#[test]
fn test_python_script_that_fails_with_no_error_output_gives_the_exit_status() {
    if !has_python("fails_silent") {
        return;
    }
    let path = script("fails_silent", "import sys\nsys.exit(4)\n");
    let line = format!("10 A$ = PYTHON$(\"{}\", \"\")", path.display());
    let (result, _) = run_allowed(&[&line]);
    assert_eq!(
        result,
        Err("Python error: exit status 4 at line 10".to_string())
    );
}

#[test]
fn test_python_script_that_is_not_there_gives_file_not_found() {
    let path =
        std::env::temp_dir().join(format!("bbc_issue_215_missing_{}.py", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let line = format!("10 A$ = PYTHON$(\"{}\", \"\")", path.display());
    let (result, _) = run_allowed(&[&line]);
    assert_eq!(
        result,
        Err(format!("File not found: {} at line 10", path.display()))
    );
}

#[test]
fn test_python_script_that_runs_too_long_stops_at_the_time_limit() {
    if !has_python("time_limit") {
        return;
    }
    let path = script("time_limit", "import time\ntime.sleep(30)\n");
    let line = format!("10 A$ = PYTHON$(\"{}\", \"\")", path.display());
    let start = Instant::now();
    let (result, _) = run_program_with(&[&line], true, Some(Duration::from_millis(300)));
    assert_eq!(result, Err("Shell time limit at line 10".to_string()));
    assert!(
        start.elapsed() < Duration::from_secs(5),
        "the limit stopped it"
    );
}

#[test]
fn test_python_with_one_argument_is_a_syntax_error() {
    let (result, _) = run_allowed(&["10 A$ = PYTHON$(\"a.py\")"]);
    assert_eq!(
        result,
        Err("Syntax error at line 10: PYTHON$ requires 2 arguments".to_string())
    );
}

// ---------------------------------------------------------------- old programs

#[test]
fn test_a_variable_and_an_array_named_python_still_work() {
    let (result, output) = run_with_limit(&[
        "10 PYTHON$ = \"snake\"",
        "20 DIM PYTHON$(2)",
        "30 PYTHON$(1) = \"one\"",
        "40 PYTHON = 3",
        "50 PRINT PYTHON$; \" \"; PYTHON$(1); \" \"; PYTHON",
    ]);
    assert_eq!(result, Ok(()));
    assert_eq!(output, "snake one 3\n");
}

// ---------------------------------------------------------------- the binary

/// The lines of the example program, then RUN and EXIT.
fn example_input() -> String {
    let source =
        std::fs::read_to_string("examples/python_stats.bas").expect("the example is there");
    format!("{source}RUN\nEXIT\n")
}

#[test]
fn test_the_example_runs_in_the_binary_with_allow_shell() {
    if !has_python("example") {
        return;
    }
    let output = run_binary_with(&["--allow-shell"], &[], &example_input());
    assert!(output.contains("Mean: 5\n"), "{output}");
    assert!(output.contains("Standard deviation: 2\n"), "{output}");
}

#[test]
fn test_the_example_with_no_allow_shell_gives_err_160() {
    let output = run_binary_with(&[], &[], &example_input());
    assert!(output.contains(DENIED), "{output}");
}

#[test]
fn test_python_that_cannot_start_gives_an_error_that_says_so() {
    let output = run_binary_with(
        &["--allow-shell"],
        &[("BBCBASIC_PYTHON", "/nonexistent/bbc_issue_215_python")],
        &example_input(),
    );
    assert!(
        output.contains("Python error: cannot start /nonexistent/bbc_issue_215_python"),
        "{output}"
    );
}

// ---------------------------------------------------------------- review P1 to P5

#[test]
fn test_a_missing_script_sets_shellstatus_and_shellerror() {
    if !has_python("missing_status") {
        return;
    }
    let before = script("missing_status", "import sys\nsys.stderr.write('old')\n");
    let missing = std::env::temp_dir().join(format!(
        "bbc_issue_215_missing_status_none_{}.py",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&missing);
    let first = format!("20 A$ = PYTHON$(\"{}\", \"\")", before.display());
    let second = format!("30 A$ = PYTHON$(\"{}\", \"\")", missing.display());
    let (result, output) = run_allowed(&[
        "10 ON ERROR PRINT STR$(SHELLSTATUS); \" \"; SHELLERROR$ : END",
        &first,
        &second,
    ]);
    assert_eq!(result, Ok(()));
    assert_eq!(output, "2 No such file or directory (os error 2)\n");
}

#[test]
fn test_a_script_path_that_starts_with_a_minus_is_not_an_option() {
    if !has_python("minus") {
        return;
    }
    let dir = std::env::temp_dir().join(format!("bbc_issue_215_minus_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("the directory is made");
    std::fs::write(dir.join("-c"), "print('ran the file')\n").expect("the script is written");
    let output = run_binary_in(
        Some(&dir),
        &["--allow-shell"],
        &[],
        "PRINT PYTHON$(\"-c\", \"\")\nEXIT\n",
    );
    let _ = std::fs::remove_dir_all(&dir);
    assert!(output.contains("ran the file"), "{output}");
}

#[test]
fn test_an_empty_bbcbasic_python_uses_python3() {
    if !has_python("empty_env") {
        return;
    }
    let output = run_binary_with(
        &["--allow-shell"],
        &[("BBCBASIC_PYTHON", "")],
        &example_input(),
    );
    assert!(output.contains("Mean: 5\n"), "{output}");
}

#[test]
fn test_a_script_that_a_signal_stops_gives_the_signal() {
    if !has_python("signal") {
        return;
    }
    let path = script(
        "signal",
        "import os, signal\nos.kill(os.getpid(), signal.SIGKILL)\n",
    );
    let line = format!("10 A$ = PYTHON$(\"{}\", \"\")", path.display());
    let (result, _) = run_allowed(&[&line]);
    assert_eq!(
        result,
        Err("Python error: stopped by signal 9 at line 10".to_string())
    );
}

#[test]
fn test_a_script_that_exits_with_130_gives_the_exit_status() {
    if !has_python("exit_130") {
        return;
    }
    let path = script("exit_130", "import sys\nsys.exit(130)\n");
    let line = format!("10 A$ = PYTHON$(\"{}\", \"\")", path.display());
    let (result, _) = run_allowed(&[&line]);
    assert_eq!(
        result,
        Err("Python error: exit status 130 at line 10".to_string())
    );
}

// ---------------------------------------------------------------- the confirm of #214

/// A console that refuses each host command. It keeps the question texts
/// and the text that the program wrote.
struct Refusing(Arc<Mutex<Vec<String>>>, Arc<Mutex<String>>);

impl Console for Refusing {
    fn write(&mut self, text: &str) {
        self.1.lock().unwrap().push_str(text);
    }
    fn clear(&mut self) {}
    fn read_line(&mut self) -> Option<String> {
        None
    }
    fn read_key(&mut self, _limit: Option<Duration>) -> Option<char> {
        None
    }
    fn interrupt(&mut self) -> Option<Interrupt> {
        None
    }
    fn confirm_shell(&mut self, command: &str) -> ShellAnswer {
        self.0.lock().unwrap().push(command.to_string());
        ShellAnswer::Refuse
    }
}

/// Run the program with the shell permission and the refusing console, on a
/// thread with a time limit of 10 seconds. Give the result, the output and
/// the question texts.
fn run_refused(source: &[&str]) -> (Result<(), String>, String, Vec<String>) {
    let lines: Vec<String> = source.iter().map(|line| line.to_string()).collect();
    let asked = Arc::new(Mutex::new(Vec::new()));
    let console_asked = Arc::clone(&asked);
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let text = Arc::new(Mutex::new(String::new()));
        let mut executor = Executor::new();
        executor.set_allow_shell(true);
        executor.set_console(Box::new(Refusing(console_asked, Arc::clone(&text))));
        let mut program = ProgramStore::new();
        for line in &lines {
            program.store_line(tokenize(line).expect("line tokenizes"));
        }
        let result = run_program(&mut executor, &mut program);
        let output = executor.get_output().to_string() + &text.lock().unwrap();
        let _ = sender.send((result, output));
    });
    let (result, output) = receiver
        .recv_timeout(Duration::from_secs(10))
        .expect("the program stops in 10 seconds");
    let asked = asked.lock().unwrap().clone();
    (result, output, asked)
}

/// The program that PYTHON$ starts in this process.
fn python_program() -> String {
    std::env::var("BBCBASIC_PYTHON")
        .ok()
        .filter(|program| !program.is_empty())
        .unwrap_or_else(|| "python3".to_string())
}

#[test]
fn test_a_refusal_gives_err_160_and_runs_no_script() {
    let marker =
        std::env::temp_dir().join(format!("bbc_issue_215_refused_mark_{}", std::process::id()));
    let _ = std::fs::remove_file(&marker);
    let path = script(
        "refused",
        &format!("open({:?}, 'w').close()\n", marker.display().to_string()),
    );
    let line = format!("20 A$ = PYTHON$(\"{}\", \"\")", path.display());
    let (result, output, asked) = run_refused(&[
        "10 ON ERROR PRINT STR$(ERR) + \" \" + REPORT$ : END",
        &line,
        "30 PRINT \"not here\"",
    ]);
    assert_eq!(result, Ok(()));
    assert_eq!(output, "160 Shell command refused\n");
    assert_eq!(asked, [format!("{} {}", python_program(), path.display())]);
    thread::sleep(Duration::from_millis(200));
    assert!(!marker.exists(), "no process ran");
}

#[test]
fn test_a_missing_script_asks_no_question() {
    let missing = std::env::temp_dir().join(format!(
        "bbc_issue_215_refused_none_{}.py",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&missing);
    let line = format!("10 A$ = PYTHON$(\"{}\", \"\")", missing.display());
    let (result, _, asked) = run_refused(&[&line]);
    assert_eq!(
        result,
        Err(format!("File not found: {} at line 10", missing.display()))
    );
    assert!(asked.is_empty(), "{asked:?}");
}

/// The environment variable that tells the inner test to run.
const CHILD: &str = "BBC_ISSUE_215_CHILD";

/// The program in BBCBASIC_PYTHON of the inner test
const FAKE_PYTHON: &str = "/nonexistent/bbc_issue_215_fake_python";

/// The inner test of `test_the_question_names_the_program_of_bbcbasic_python`.
/// It runs only in a child process that has BBCBASIC_PYTHON set, so that
/// no other test sees the variable.
#[test]
fn test_child_question_names_bbcbasic_python() {
    if std::env::var(CHILD).as_deref() != Ok("1") {
        return;
    }
    let path = script("child_question", "print('not run')\n");
    let line = format!("10 A$ = PYTHON$(\"{}\", \"\")", path.display());
    let (result, _, asked) = run_refused(&[&line]);
    assert_eq!(result, Err("Shell command refused at line 10".to_string()));
    assert_eq!(asked, [format!("{FAKE_PYTHON} {}", path.display())]);
}

#[test]
fn test_the_question_names_the_program_of_bbcbasic_python() {
    let output = Command::new(std::env::current_exe().expect("the test binary is known"))
        .args([
            "issue_215_python_script::test_child_question_names_bbcbasic_python",
            "--exact",
            "--nocapture",
        ])
        .env(CHILD, "1")
        .env("BBCBASIC_PYTHON", FAKE_PYTHON)
        .output()
        .expect("the test binary starts");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stdout}\n{stderr}");
    assert!(stdout.contains("1 passed"), "{stdout}");
}
