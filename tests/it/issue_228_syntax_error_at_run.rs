//! Issue #228: a stored line that does not parse gives its syntax error only
//! when the run gets to it, as in BBC BASIC 2. The lines before it run, and
//! ON ERROR can catch the error (ERR 16).

use crate::common::{run_binary_read_first, run_with_limit};

/// The text of the bad line in these tests, as the parser gives it
const GOTO_ERROR: &str = "Expected end of statement after GOTO line number";

#[test]
fn lines_before_a_bad_line_run_first() {
    let (result, output) = run_with_limit(&["10 PRINT \"A\"", "20 GOTO 40 A", "40 PRINT \"B\""]);

    assert_eq!(output, "A\n");
    assert_eq!(
        result,
        Err(
            "Syntax error at line 20: Expected end of statement after GOTO line number".to_string()
        )
    );
}

#[test]
fn a_bad_line_that_never_runs_does_not_stop_the_program() {
    let (result, output) = run_with_limit(&["10 PRINT \"A\"", "20 END", "30 GOTO 40 A"]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "A\n");
}

#[test]
fn on_error_catches_the_syntax_error_with_err_16_and_the_line() {
    let (result, output) = run_with_limit(&[
        "10 ON ERROR PRINT ;ERR;\" \";ERL:END",
        "20 PRINT \"A\"",
        "30 GOTO 40 A",
        "40 PRINT \"B\"",
    ]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "A\n16 30\n");
}

#[test]
fn a_bad_line_in_a_procedure_that_is_never_called_does_not_stop_the_program() {
    let (result, output) = run_with_limit(&[
        "10 PRINT \"A\"",
        "20 END",
        "100 DEF PROCX",
        "110 GOTO 40 A",
        "120 ENDPROC",
    ]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "A\n");
}

#[test]
fn a_bad_def_proc_line_gives_its_error_when_the_procedure_is_called() {
    let (result, output) = run_with_limit(&[
        "10 PRINT \"A\"",
        "20 PROCX",
        "30 END",
        "100 DEF PROCX:GOTO 40 A",
        "110 ENDPROC",
    ]);

    assert_eq!(output, "A\n");
    assert_eq!(
        result,
        Err(
            "Syntax error at line 100: Expected end of statement after GOTO line number"
                .to_string()
        )
    );
}

#[test]
fn a_bad_def_fn_line_gives_its_error_when_the_function_is_called() {
    let (result, output) = run_with_limit(&[
        "10 PRINT \"A\"",
        "20 PRINT FNX",
        "30 END",
        "100 DEF FNX:GOTO 40 A",
        "110 =1",
    ]);

    assert_eq!(output, "A\n");
    assert_eq!(
        result,
        Err(
            "Syntax error at line 100: Expected end of statement after GOTO line number"
                .to_string()
        )
    );
}

#[test]
fn goto_gosub_restore_and_data_find_the_lines_around_a_bad_line() {
    let (result, output) = run_with_limit(&[
        "10 GOTO 30",
        "20 GOTO 40 A",
        "30 GOSUB 70",
        "40 RESTORE 60",
        "50 READ A%:PRINT ;A%:END",
        "55 GOTO 40 A",
        "60 DATA 7",
        "65 GOTO 40 A",
        "70 PRINT \"S\":RETURN",
    ]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "S\n7\n");
}

#[test]
fn a_false_block_if_skips_a_bad_line_in_the_block() {
    let (result, output) = run_with_limit(&[
        "10 IF FALSE THEN",
        "20 GOTO 40 A",
        "30 ENDIF",
        "40 PRINT \"B\"",
    ]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "B\n");
}

#[test]
fn a_true_block_if_gives_the_error_of_a_bad_line_in_the_block() {
    let (result, output) = run_with_limit(&[
        "10 IF TRUE THEN",
        "15 PRINT \"A\"",
        "20 GOTO 40 A",
        "30 ENDIF",
        "40 PRINT \"B\"",
    ]);

    assert_eq!(output, "A\n");
    assert_eq!(
        result,
        Err(format!("Syntax error at line 20: {}", GOTO_ERROR))
    );
}

// A bad line with a block word (ELSE or ENDIF at the start, THEN at the end,
// or a CASE word) stops the run before its first line, as before issue #228.
// The block search cannot see the word of a bad line, and it would skip the
// line with no error.

#[test]
fn a_bad_block_else_line_stops_the_run_before_the_first_line() {
    let (result, output) = run_with_limit(&[
        "10 PRINT \"A\"",
        "20 IF FALSE THEN",
        "30 PRINT \"X\"",
        "40 ELSE GOTO 40 A",
        "50 ENDIF",
    ]);

    assert_eq!(output, "");
    assert_eq!(
        result,
        Err(format!("Syntax error at line 40: {}", GOTO_ERROR))
    );
}

#[test]
fn a_bad_when_line_stops_the_run_before_the_first_line() {
    let (result, output) = run_with_limit(&[
        "10 PRINT \"A\"",
        "20 CASE 1 OF",
        "30 WHEN 1 2:PRINT \"W\"",
        "40 ENDCASE",
    ]);

    assert_eq!(output, "");
    assert_eq!(
        result,
        Err("Syntax error at line 30: Unexpected 2 after expression".to_string())
    );
}

#[test]
fn a_variable_named_when_still_works_beside_a_bad_line() {
    let (result, output) =
        run_with_limit(&["10 WHEN = 5", "20 PRINT ;WHEN", "30 END", "40 GOTO 40 A"]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "5\n");
}

#[test]
fn list_shows_the_bad_line_as_typed() {
    let output = run_binary_read_first("10 PRINT \"A\"\n20 GOTO 40 A\nLIST\nEXIT\n");

    assert!(output.contains("20 GOTO 40 A\n"), "{output:?}");
}

#[test]
fn run_in_the_binary_prints_the_lines_before_the_bad_line() {
    let output = run_binary_read_first("10 PRINT \"A\"\n20 GOTO 40 A\nRUN\nEXIT\n");

    let expected = format!("A\nError: Syntax error at line 20: {}\n", GOTO_ERROR);
    assert!(output.contains(&expected), "{output:?}");
}
