//! Issue #224: a program line with no space after its line number is a
//! program line. As in BBC BASIC 2, `10PRINT 1`, `50:` and `20GOTO10` are
//! stored, and LIST shows them in the normal form.

use crate::common::{run_binary_read_first, run_in_dir, run_with_limit};
use bbc_basic_interpreter::tokenizer::{tokenize, Token};
use std::path::PathBuf;

/// Give the line number of the tokenized line.
fn line_number_of(text: &str) -> Option<u16> {
    tokenize(text).expect("line tokenizes").line_number
}

#[test]
fn a_statement_directly_after_the_number_makes_a_line_number() {
    assert_eq!(line_number_of("10PRINT 1"), Some(10));
    assert_eq!(line_number_of("10PRINT\"A\""), Some(10));
    assert_eq!(line_number_of("50:"), Some(50));
    assert_eq!(line_number_of("20GOTO10"), Some(20));
    assert_eq!(line_number_of("30A=1"), Some(30));
    assert_eq!(line_number_of("40*FX15"), Some(40));
}

#[test]
fn a_star_command_directly_after_the_number_is_a_star_command() {
    let line = tokenize("40*FX15").expect("line tokenizes");

    assert_eq!(line.tokens, vec![Token::StarCommand("FX15".to_string())]);
}

#[test]
fn a_number_with_an_exponent_is_not_a_line_number() {
    assert_eq!(line_number_of("10E3"), None);
    assert_eq!(line_number_of("2E+2"), None);
}

#[test]
fn a_number_then_an_operator_is_not_a_line_number() {
    assert_eq!(line_number_of("10+5"), None);
    assert_eq!(line_number_of("3.5"), None);
}

#[test]
fn a_program_of_lines_with_no_space_runs() {
    let (result, output) = run_with_limit(&[
        "10PRINT 1",
        "20GOTO 40",
        "30PRINT 9",
        "40A=2",
        "50:",
        "60PRINT\"A\";A",
    ]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "         1\nA2\n");
}

/// The program, with no space after each line number.
const PROGRAM: &str = "10PRINT 1\n20GOTO 40\n30PRINT 9\n40A=2\n50:\n60PRINT\"A\";A\n70*FX15\n";

/// The LIST output of `PROGRAM`.
const LISTING: &str =
    "10 PRINT 1\n20 GOTO 40\n30 PRINT 9\n40 A = 2\n50 :\n60 PRINT \"A\";A\n70 *FX15\n";

#[test]
fn the_prompt_stores_each_line_and_lists_it_in_the_normal_form() {
    let output = run_binary_read_first(&format!("{PROGRAM}LIST\nRUN\nEXIT\n"));

    assert!(!output.contains("Error"), "output: {output}");
    assert!(output.contains(LISTING), "output: {output}");
    assert!(output.contains("         1\nA2\n"), "output: {output}");
}

#[test]
fn the_prompt_still_refuses_a_number_with_an_exponent() {
    let output = run_binary_read_first("10E3\nPRINT 10E3\nLIST\nEXIT\n");

    assert!(
        output.contains("Error: Syntax error: Unknown statement: 10000\n"),
        "output: {output}"
    );
    assert!(output.contains("     10000\n"), "output: {output}");
    assert!(output.contains("No program"), "output: {output}");
}

/// Make an empty directory for one test, with one program file in it.
fn temp_dir_with_file(name: &str, content: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("bbc_issue_224_{}_{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir is created");
    std::fs::write(dir.join("prog.bas"), content).expect("program file is written");
    dir
}

#[test]
fn a_loaded_file_keeps_each_line_and_runs() {
    let dir = temp_dir_with_file("load", PROGRAM);

    let (status, output) = run_in_dir(&dir, &["LOAD \"prog.bas\"", "LIST", "RUN", "EXIT"]);
    let _ = std::fs::remove_dir_all(&dir);

    assert!(status.success());
    assert!(!output.contains("Error"), "output: {output}");
    assert!(output.contains(LISTING), "output: {output}");
    assert!(output.contains("         1\nA2\n"), "output: {output}");
}
