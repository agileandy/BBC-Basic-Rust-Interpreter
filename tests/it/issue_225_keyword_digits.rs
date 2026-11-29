//! Issue #225: a keyword with digits directly after it is the keyword and a
//! number, as in BBC BASIC 2. `GOTO40` is `GOTO 40`. A name with letters
//! after a keyword, such as `LENGTH`, stays a name.

use crate::common::{run_binary_read_first, run_with_limit};
use bbc_basic_interpreter::tokenizer::{detokenize, tokenize};

/// Give the LIST form of one line.
fn listed(text: &str) -> String {
    detokenize(&tokenize(text).expect("line tokenizes")).expect("line lists")
}

#[test]
fn goto_with_digits_jumps_to_the_line() {
    let (result, output) = run_with_limit(&["10 GOTO30", "20 PRINT \"NO\"", "30 PRINT \"YES\""]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "YES\n");
}

#[test]
fn gosub_with_digits_calls_the_routine() {
    let (result, output) = run_with_limit(&[
        "10 GOSUB100",
        "20 PRINT \"BACK\"",
        "30 END",
        "100 PRINT \"SUB\"",
        "110 RETURN",
    ]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "SUB\nBACK\n");
}

#[test]
fn print_with_digits_prints_the_number() {
    let (result, output) = run_with_limit(&["10 PRINT1"]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "         1\n");
}

#[test]
fn then_and_else_with_digits_jump_to_the_lines() {
    let (result, output) = run_with_limit(&[
        "10 A=0",
        "20 IF A THEN40 ELSE50",
        "30 END",
        "40 PRINT \"TRUE\":END",
        "50 PRINT \"FALSE\"",
    ]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "FALSE\n");
}

#[test]
fn restore_with_digits_restores_to_the_line() {
    let (result, output) = run_with_limit(&[
        "10 RESTORE100",
        "20 READ A",
        "30 PRINT A",
        "90 DATA 1",
        "100 DATA 2",
    ]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "         2\n");
}

#[test]
fn for_to_with_digits_counts_to_the_number() {
    let (result, output) = run_with_limit(&["10 FOR I=1 TO3:PRINT I;:NEXT"]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "         1         2         3");
}

#[test]
fn list_shows_the_keyword_and_the_number_apart() {
    assert_eq!(listed("20 GOTO40"), "20 GOTO 40");
    assert_eq!(listed("20 GOSUB10"), "20 GOSUB 10");
    assert_eq!(listed("20 PRINT1"), "20 PRINT 1");
    assert_eq!(listed("20 IF A THEN20 ELSE30"), "20 IF A THEN 20 ELSE 30");
    assert_eq!(listed("20 RESTORE100"), "20 RESTORE 100");
}

#[test]
fn names_and_spaced_keywords_list_as_before() {
    assert_eq!(listed("20 GOTO 40"), "20 GOTO 40");
    assert_eq!(listed("20 A1=2"), "20 A1 = 2");
    assert_eq!(listed("20 PRINT X1"), "20 PRINT X1");
    assert_eq!(listed("20 PRINT TAB(1)"), "20 PRINT TAB(1)");
    assert_eq!(listed("20 LENGTH=3"), "20 LENGTH = 3");
}

#[test]
fn names_with_digits_or_letters_after_a_keyword_stay_names() {
    let (result, output) = run_with_limit(&[
        "10 A1=2:X1=5",
        "20 LENGTH=3:TOTAL=4:PRINTER=6",
        "30 PRINT A1,X1,LENGTH,TOTAL,PRINTER",
    ]);

    assert_eq!(result, Ok(()));
    assert_eq!(
        output,
        "         2         5         3         4         6\n"
    );
}

#[test]
fn letters_after_the_digits_start_a_new_name_as_in_the_rom() {
    assert_eq!(listed("20 PRINT1A"), "20 PRINT 1 A");
    let (result, output) = run_with_limit(&["10 A=7", "20 PRINT1A"]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "         1         7\n");
}

#[test]
fn a_goto_with_letters_after_the_line_number_is_a_syntax_error() {
    let (result, _) = run_with_limit(&["10 GOTO20A", "20 END"]);

    assert_eq!(
        result,
        Err(
            "Syntax error at line 10: Expected end of statement after GOTO line number".to_string()
        )
    );
}

#[test]
fn tab_with_a_bracket_is_unchanged() {
    let (result, output) = run_with_limit(&["10 PRINT TAB(3);\"X\""]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "   X\n");
}

#[test]
fn a_procedure_or_function_name_that_starts_with_a_digit_stays_a_name() {
    let (result, output) = run_with_limit(&[
        "10 PROC1",
        "20 PRINT FN2",
        "30 END",
        "40 DEF PROC1:PRINT \"P\":ENDPROC",
        "50 DEF FN2=7",
    ]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "P\n         7\n");
}

#[test]
fn the_prompt_stores_the_line_and_lists_it_in_the_normal_form() {
    let output = run_binary_read_first("10 GOTO30\n20 PRINT \"NO\"\n30 PRINT1\nLIST\nRUN\nEXIT\n");

    assert!(output.contains("10 GOTO 30\n"), "output: {output}");
    assert!(output.contains("30 PRINT 1\n"), "output: {output}");
    assert!(output.contains("         1\n"), "output: {output}");
    assert!(!output.contains("NO\n"), "output: {output}");
}
