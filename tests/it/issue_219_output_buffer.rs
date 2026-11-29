//! Issue #219: at the command prompt, the executor keeps no copy of the
//! printed text, so a long program does not use more memory for each line.
//! The library default keeps the text in the output buffer for the tests.

use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use bbc_basic_interpreter::commands::run_command;
use bbc_basic_interpreter::executor::Executor;
use bbc_basic_interpreter::program::ProgramStore;
use bbc_basic_interpreter::runner::run_program;
use bbc_basic_interpreter::tokenizer::tokenize;

use crate::common::run_binary_read_first;

/// The values that a test reads after a run: the result, the output buffer,
/// and the text of the integer variables C% and P%.
type Run = (Result<(), String>, String, String);

/// Run the program on a thread with a time limit of 10 seconds. `keep` is
/// the output setting of the executor, and `allow` the shell permission.
/// After the run, keep the output, and print C% and P% at the prompt.
fn run_with(source: &[&str], keep: bool, allow: bool) -> Run {
    let lines: Vec<String> = source.iter().map(|line| line.to_string()).collect();
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let mut executor = Executor::new();
        executor.set_keep_output(keep);
        executor.set_allow_shell(allow);
        let mut program = ProgramStore::new();
        for line in &lines {
            program.store_line(tokenize(line).expect("line tokenizes"));
        }
        let result = run_program(&mut executor, &mut program);
        let output = executor.get_output().to_string();
        executor.clear_output();
        executor.set_keep_output(true);
        let printed = run_command(&mut executor, &mut program, "PRINT ;C%;\" \";P%");
        assert!(printed.is_ok(), "{printed:?}");
        let _ = sender.send((result, output, executor.get_output().to_string()));
    });
    receiver
        .recv_timeout(Duration::from_secs(10))
        .expect("the program stops in 10 seconds")
}

#[test]
fn test_prompt_mode_keeps_no_text_after_10000_lines() {
    let (result, output, values) = run_with(
        &[
            "10 FOR I% = 1 TO 10000",
            "20 PRINT \"x\"",
            "30 NEXT",
            "40 PRINT \"ABC\";",
            "50 C% = COUNT",
            "60 P% = POS",
        ],
        false,
        false,
    );
    assert_eq!(result, Ok(()));
    assert_eq!(output, "");
    assert_eq!(values, "3 3\n");
}

#[test]
fn test_default_executor_keeps_the_text_in_the_buffer() {
    let mut executor = Executor::new();
    let mut program = ProgramStore::new();
    for line in ["10 PRINT \"AB\";", "20 PRINT COUNT"] {
        program.store_line(tokenize(line).expect("line tokenizes"));
    }
    assert_eq!(run_program(&mut executor, &mut program), Ok(()));
    assert_eq!(executor.get_output(), "AB         2\n");
}

#[test]
fn test_shell_statement_in_prompt_mode_keeps_no_text() {
    let (result, output, values) = run_with(
        &["10 SHELL \"printf k15\"", "20 C% = COUNT", "30 P% = POS"],
        false,
        true,
    );
    assert_eq!(result, Ok(()));
    assert_eq!(output, "");
    assert_eq!(values, "3 3\n");
}

#[test]
fn test_shell_statement_in_default_mode_keeps_the_text() {
    let (result, output, values) = run_with(
        &["10 SHELL \"printf k15\"", "20 C% = COUNT", "30 P% = POS"],
        true,
        true,
    );
    assert_eq!(result, Ok(()));
    assert_eq!(output, "k15");
    assert_eq!(values, "3 3\n");
}

#[test]
fn test_binary_prompt_still_shows_the_printed_text() {
    let output = run_binary_read_first(
        "10 FOR I%=1 TO 2\n20 PRINT \"L\";I%\n30 NEXT\nRUN\nPRINT \"CD\";\nEXIT\n",
    );
    assert!(output.contains("> L1\nL2\n> CD> Goodbye!\n"), "{output:?}");
}
