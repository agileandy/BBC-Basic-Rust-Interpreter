//! Issue #220: a program line that starts with a colon after the line number
//! is a program line. As in BBC BASIC 2, `50 :` and `50 ::` are empty
//! statements, and a GOTO or a GOSUB to the line goes on at the next
//! statement.

use crate::common::{run_binary_read_first, run_in_dir, run_with_limit};
use bbc_basic_interpreter::executor::Executor;
use bbc_basic_interpreter::runner::run_program;
use bbc_basic_interpreter::ui::Document;
use std::path::PathBuf;

/// Run a program that jumps over line 20 to line 50, which is `line_50`.
fn run_goto_to(line_50: &str) -> (Result<(), String>, String) {
    run_with_limit(&["10 GOTO 50", "20 PRINT 9", line_50, "60 PRINT 1"])
}

#[test]
fn a_goto_to_a_line_with_one_colon_goes_on_at_the_next_line() {
    let (result, output) = run_goto_to("50 :");

    assert_eq!(result, Ok(()));
    assert_eq!(output, "         1\n");
}

#[test]
fn a_goto_to_a_line_with_two_colons_goes_on_at_the_next_line() {
    let (result, output) = run_goto_to("50 ::");

    assert_eq!(result, Ok(()));
    assert_eq!(output, "         1\n");
}

#[test]
fn a_goto_to_a_line_with_a_colon_then_a_statement_runs_the_statement() {
    let (result, output) = run_goto_to("50 : PRINT 2");

    assert_eq!(result, Ok(()));
    assert_eq!(output, "         2\n         1\n");
}

#[test]
fn a_gosub_to_a_line_with_one_colon_returns() {
    let (result, output) =
        run_with_limit(&["10 GOSUB 50", "20 PRINT 1", "30 END", "50 :", "60 RETURN"]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "         1\n");
}

/// The input that types 4 lines at the prompt, lists them and runs them.
const PROMPT_INPUT: &str = "10 GOTO 50\n50 :\n60 ::\n70 : PRINT 2\nLIST\nRUN\nEXIT\n";

#[test]
fn the_prompt_stores_each_colon_line_and_lists_it() {
    let output = run_binary_read_first(PROMPT_INPUT);

    assert!(!output.contains("Error"), "output: {output}");
    assert!(
        output.contains("10 GOTO 50\n50 :\n60 ::\n70 :PRINT 2\n"),
        "output: {output}"
    );
    assert!(output.contains("         2\n"), "output: {output}");
}

/// Make an empty directory for one test, with one program file in it.
fn temp_dir_with_file(name: &str, content: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("bbc_issue_220_{}_{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir is created");
    std::fs::write(dir.join("prog.bas"), content).expect("program file is written");
    dir
}

#[test]
fn a_loaded_file_keeps_each_colon_line_and_a_goto_to_it_works() {
    let dir = temp_dir_with_file(
        "load",
        "10 GOTO 50\n20 PRINT 9\n50 :\n60 ::\n70 : PRINT 2\n",
    );

    let (status, output) = run_in_dir(&dir, &["LOAD \"prog.bas\"", "LIST", "RUN", "EXIT"]);
    let _ = std::fs::remove_dir_all(&dir);

    assert!(status.success());
    assert!(!output.contains("Error"), "output: {output}");
    assert!(
        output.contains("10 GOTO 50\n20 PRINT 9\n50 :\n60 ::\n70 :PRINT 2\n"),
        "output: {output}"
    );
    assert!(output.contains("         2\n"), "output: {output}");
    assert!(!output.contains("         9"), "output: {output}");
}

#[test]
fn the_ide_accepts_each_colon_line_and_runs_the_program() {
    let document = Document::from_text(None, "10 GOTO 50\n20 PRINT 9\n50 :\n60 ::\n70 : PRINT 2\n");

    let (mut program, marks) = document.to_program();
    let messages: Vec<&str> = marks.iter().map(|mark| mark.message.as_str()).collect();
    assert_eq!(messages, Vec::<&str>::new());

    let mut executor = Executor::new();
    let result = run_program(&mut executor, &mut program);
    assert_eq!(result, Ok(()));
    assert_eq!(executor.get_output(), "         2\n");
}
