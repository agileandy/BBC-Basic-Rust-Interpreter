//! Issue #214: before a host command runs, a console can ask the user to
//! permit it once, for the rest of the run, or not at all. The IDE asks. The
//! prompt mode, which has no console, asks nothing.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::Duration;

use bbc_basic_interpreter::commands::run_command;
use bbc_basic_interpreter::executor::{Console, Executor, Interrupt, ShellAnswer};
use bbc_basic_interpreter::program::ProgramStore;
use bbc_basic_interpreter::runner::run_program;
use bbc_basic_interpreter::tokenizer::tokenize;

const REFUSED: &str = "Shell command refused";

/// The answers that the fake console gives, the commands that it saw, and
/// the Quit flag that it sets when it answers.
#[derive(Clone, Default)]
struct Script {
    answers: Arc<Mutex<VecDeque<ShellAnswer>>>,
    asked: Arc<Mutex<Vec<String>>>,
    quit: Arc<AtomicBool>,
    quit_on_answer: bool,
    /// The text that the program wrote to the console
    text: Arc<Mutex<String>>,
}

impl Script {
    fn new(answers: &[ShellAnswer]) -> Self {
        let script = Self::default();
        script
            .answers
            .lock()
            .unwrap()
            .extend(answers.iter().copied());
        script
    }

    fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }
}

/// A console that gives the answers of its script.
struct Asking(Script);

impl Console for Asking {
    fn write(&mut self, text: &str) {
        self.0.text.lock().unwrap().push_str(text);
    }
    fn clear(&mut self) {}
    fn read_line(&mut self) -> Option<String> {
        None
    }
    fn read_key(&mut self, _limit: Option<Duration>) -> Option<char> {
        None
    }
    fn interrupt(&mut self) -> Option<Interrupt> {
        self.0
            .quit
            .load(Ordering::SeqCst)
            .then_some(Interrupt::Quit)
    }
    fn confirm_shell(&mut self, command: &str) -> ShellAnswer {
        self.0.asked.lock().unwrap().push(command.to_string());
        if self.0.quit_on_answer {
            self.0.quit.store(true, Ordering::SeqCst);
        }
        self.0
            .answers
            .lock()
            .unwrap()
            .pop_front()
            .expect("the script has an answer for each question")
    }
}

/// A console with no `confirm_shell`: the default implementation. It keeps
/// the text that the program wrote.
struct Silent(Arc<Mutex<String>>);

impl Console for Silent {
    fn write(&mut self, text: &str) {
        self.0.lock().unwrap().push_str(text);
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
}

/// The console of a run: the fake console with a script, the default
/// implementation, or no console (the prompt mode).
#[derive(Clone)]
enum With {
    Script(Script),
    Silent,
    NoConsole,
}

/// Run the program `runs` times in one executor with the shell permission,
/// on a thread with a time limit of 10 seconds. Then run each typed line.
/// Give the result of each run and of each typed line, and the output.
fn run_times(
    source: &[&str],
    runs: usize,
    typed: &[&str],
    with: With,
) -> (Vec<Result<(), String>>, String) {
    let lines: Vec<String> = source.iter().map(|line| line.to_string()).collect();
    let typed: Vec<String> = typed.iter().map(|line| line.to_string()).collect();
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let mut executor = Executor::new();
        executor.set_allow_shell(true);
        // The text of the console, if there is one
        let text = Arc::new(Mutex::new(String::new()));
        match with {
            With::Script(script) => {
                let script = Script {
                    text: Arc::clone(&text),
                    ..script
                };
                executor.set_console(Box::new(Asking(script)));
            }
            With::Silent => executor.set_console(Box::new(Silent(Arc::clone(&text)))),
            With::NoConsole => {}
        }
        let mut program = ProgramStore::new();
        for line in &lines {
            program.store_line(tokenize(line).expect("line tokenizes"));
        }
        let mut results: Vec<Result<(), String>> = (0..runs)
            .map(|_| run_program(&mut executor, &mut program))
            .collect();
        for line in &typed {
            results.push(run_command(&mut executor, &mut program, line).map(|_| ()));
        }
        let output = executor.get_output().to_string() + &text.lock().unwrap();
        let _ = sender.send((results, output));
    });
    receiver
        .recv_timeout(Duration::from_secs(10))
        .expect("the program stops in 10 seconds")
}

/// Run the program one time with the console.
fn run_once(source: &[&str], with: With) -> (Result<(), String>, String) {
    let (mut results, output) = run_times(source, 1, &[], with);
    (results.remove(0), output)
}

/// A path in the temporary directory that is unique for the test.
fn marker(test: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("bbc_issue_214_{}_{}", test, std::process::id()));
    let _ = std::fs::remove_file(&path);
    path
}

const TWO_COMMANDS: &[&str] = &[
    "10 A$ = SHELL$(\"echo one\")",
    "20 B$ = SHELL$(\"echo two\")",
    "30 PRINT A$ + B$",
];

#[test]
fn test_the_answer_once_runs_the_command_and_the_next_command_asks_again() {
    let script = Script::new(&[ShellAnswer::Once, ShellAnswer::Once]);
    let (result, output) = run_once(TWO_COMMANDS, With::Script(script.clone()));
    assert_eq!(result, Ok(()));
    assert_eq!(output, "onetwo\n");
    assert_eq!(script.asked(), ["echo one", "echo two"]);
}

#[test]
fn test_the_answer_run_asks_no_question_for_a_second_command_of_the_run() {
    let script = Script::new(&[ShellAnswer::Run]);
    let (result, output) = run_once(TWO_COMMANDS, With::Script(script.clone()));
    assert_eq!(result, Ok(()));
    assert_eq!(output, "onetwo\n");
    assert_eq!(script.asked(), ["echo one"]);
}

#[test]
fn test_the_answer_refuse_gives_the_error_and_runs_no_process() {
    let path = marker("refuse");
    let line = format!("10 SHELL \"touch {}\"", path.display());
    let script = Script::new(&[ShellAnswer::Refuse]);
    let (result, _) = run_once(&[&line], With::Script(script.clone()));
    assert_eq!(result, Err(format!("{REFUSED} at line 10")));
    assert!(!path.exists(), "no process ran");
    assert_eq!(script.asked(), [format!("touch {}", path.display())]);
}

#[test]
fn test_on_error_catches_the_refusal_as_err_160() {
    let script = Script::new(&[ShellAnswer::Refuse]);
    let (result, output) = run_once(
        &[
            "10 ON ERROR PRINT STR$(ERR) + \" \" + REPORT$: END",
            "20 A$ = SHELL$(\"echo no\")",
            "30 PRINT \"not here\"",
        ],
        With::Script(script),
    );
    assert_eq!(result, Ok(()));
    assert_eq!(output, format!("160 {REFUSED}\n"));
}

#[test]
fn test_a_refusal_keeps_the_status_of_the_last_command() {
    let script = Script::new(&[ShellAnswer::Once, ShellAnswer::Refuse]);
    let (result, output) = run_once(
        &[
            "10 ON ERROR PRINT STR$(SHELLSTATUS): END",
            "20 SHELL \"exit 3\"",
            "30 SHELL \"exit 4\"",
        ],
        With::Script(script),
    );
    assert_eq!(result, Ok(()));
    assert_eq!(output, "3\n");
}

#[test]
fn test_a_new_run_asks_again_after_the_answer_run() {
    let script = Script::new(&[ShellAnswer::Run, ShellAnswer::Run]);
    let (results, output) = run_times(TWO_COMMANDS, 2, &[], With::Script(script.clone()));
    assert_eq!(results, [Ok(()), Ok(())]);
    assert_eq!(output, "onetwo\nonetwo\n");
    assert_eq!(script.asked(), ["echo one", "echo one"]);
}

#[test]
fn test_a_typed_line_after_a_run_with_the_answer_run_asks_again() {
    let script = Script::new(&[ShellAnswer::Run, ShellAnswer::Once]);
    let (results, output) = run_times(
        TWO_COMMANDS,
        1,
        &["PRINT SHELL$(\"echo three\")"],
        With::Script(script.clone()),
    );
    assert_eq!(results, [Ok(()), Ok(())]);
    assert_eq!(output, "onetwo\nthree\n");
    assert_eq!(script.asked(), ["echo one", "echo three"]);
}

#[test]
fn test_a_quit_during_the_question_stops_the_program_with_no_error() {
    let mut script = Script::new(&[ShellAnswer::Refuse]);
    script.quit_on_answer = true;
    let (result, output) = run_once(
        &[
            "10 ON ERROR PRINT \"trapped\": END",
            "20 A$ = SHELL$(\"echo no\")",
            "30 PRINT \"not here\"",
        ],
        With::Script(script.clone()),
    );
    assert_eq!(result, Ok(()));
    assert_eq!(output, "");
    assert_eq!(script.asked(), ["echo no"]);
}

#[test]
fn test_a_console_with_no_question_runs_the_command_once() {
    // The default implementation of the method gives Once
    let (result, output) = run_once(TWO_COMMANDS, With::Silent);
    assert_eq!(result, Ok(()));
    assert_eq!(output, "onetwo\n");
}

#[test]
fn test_the_prompt_mode_asks_nothing() {
    // The prompt mode has no console
    let (results, output) = run_times(TWO_COMMANDS, 2, &[], With::NoConsole);
    assert_eq!(results, [Ok(()), Ok(())]);
    assert_eq!(output, "onetwo\nonetwo\n");
}

#[test]
fn test_with_no_permission_no_question_comes() {
    let script = Script::new(&[]);
    let console = Asking(script.clone());
    let mut executor = Executor::new();
    executor.set_console(Box::new(console));
    let mut program = ProgramStore::new();
    program.store_line(tokenize("10 A$ = SHELL$(\"echo no\")").expect("line tokenizes"));
    let result = run_program(&mut executor, &mut program);
    assert_eq!(
        result,
        Err("Shell not permitted (start with --allow-shell) at line 10".to_string())
    );
    assert!(script.asked().is_empty());
}
