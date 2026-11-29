//! Issue #228: a stored line that does not parse gives its syntax error only
//! when the run gets to it, as in BBC BASIC 2. The lines before it run, and
//! ON ERROR can catch the error (ERR 16).

use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use crate::common::{run_binary_read_first, run_with_limit};
use bbc_basic_interpreter::executor::Executor;
use bbc_basic_interpreter::program::ProgramStore;
use bbc_basic_interpreter::runner::{run_typed_line, RunOutcome};
use bbc_basic_interpreter::tokenizer::tokenize;

/// The text of the bad line in these tests, as the parser gives it
const GOTO_ERROR: &str = "Expected end of statement after GOTO line number";

/// Store the program lines, run the typed line, and give the result and the
/// output. Panic if the run does not stop in 5 seconds.
fn typed(program_lines: &[&str], typed_line: &str) -> (Result<RunOutcome, String>, String) {
    let program_lines: Vec<String> = program_lines.iter().map(|l| l.to_string()).collect();
    let typed_line = typed_line.to_string();
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let mut executor = Executor::new();
        let mut program = ProgramStore::new();
        for line in &program_lines {
            program.store_line(tokenize(line).expect("line tokenizes"));
        }
        let typed = tokenize(&typed_line).expect("typed line tokenizes");
        let result = run_typed_line(&mut executor, &program, &typed);
        let _ = sender.send((result, executor.get_output().to_string()));
    });
    receiver
        .recv_timeout(Duration::from_secs(5))
        .expect("typed line stops in 5 seconds")
}

// Review K1: a bad DEF FN line gives its syntax error before the argument
// count check, as a bad DEF PROC line does
#[test]
fn a_bad_def_fn_line_with_parameters_gives_its_error_with_err_16() {
    let (result, output) = run_with_limit(&[
        "10 ON ERROR PRINT ;ERR;\" \";ERL:END",
        "20 PRINT FNX(1)",
        "30 END",
        "100 DEF FNX(A):GOTO 40 A",
        "110 =1",
    ]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "16 100\n");
}

#[test]
fn a_bad_def_fn_line_with_parameters_gives_the_syntax_error_text() {
    let (result, _) = run_with_limit(&[
        "10 PRINT FNX(1)",
        "20 END",
        "100 DEF FNX(A):GOTO 40 A",
        "110 =1",
    ]);

    assert_eq!(
        result,
        Err(format!("Syntax error at line 100: {}", GOTO_ERROR))
    );
}

// Review K2: the scan of a false WHILE and the scan of an empty FOR EACH
// read each statement of a line, so a bad line with WHILE, ENDWHILE, FOR or
// NEXT stops the run before it starts
#[test]
fn a_bad_while_line_stops_the_run_before_the_first_line() {
    let (result, output) = run_with_limit(&[
        "10 WHILE FALSE",
        "20 WHILE X 2",
        "30 PRINT \"IN\"",
        "40 ENDWHILE",
        "50 PRINT \"BAD\"",
        "60 ENDWHILE",
        "70 PRINT \"OK\"",
    ]);

    assert_eq!(output, "");
    assert_eq!(
        result,
        Err("Syntax error at line 20: Unexpected 2 after expression".to_string())
    );
}

#[test]
fn a_bad_next_line_stops_the_run_before_the_first_line() {
    let (result, output) = run_with_limit(&[
        "10 PRINT \"A\"",
        "20 FOR I% = 1 TO 2",
        "30 NEXT I%:GOTO 40 A",
    ]);

    assert_eq!(output, "");
    assert!(
        result
            .as_ref()
            .is_err_and(|error| error.starts_with("Syntax error at line 30: ")),
        "{result:?}"
    );
}

#[test]
fn the_scan_of_an_empty_for_each_stops_at_a_bad_def_line() {
    let (result, output) = run_with_limit(&[
        "10 E = NEWLIST",
        "20 ON ERROR PRINT ;ERR;\" \";ERL:END",
        "30 FOR EACH N IN E",
        "40 PRINT \"IN\"",
        "50 END",
        "60 DEF PROCX:GOTO 40 A",
        "70 NEXT",
        "80 PRINT \"AFTER\"",
    ]);

    // The same result as with "60 DEF PROCX", a DEF line that parses
    assert_eq!(result, Ok(()));
    assert_eq!(output, "156 30\n");
}

// Review K3: the run passes a bad DEF line with no effect, as it passes a
// DEF line that parses
#[test]
fn the_run_passes_a_bad_def_line_with_no_effect() {
    let (result, output) =
        run_with_limit(&["10 PRINT \"A\"", "20 DEF PROCX:GOTO 40 A", "30 PRINT \"B\""]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "A\nB\n");
}

// Review K4: ON ERROR GOTO catches the error of a bad DEF PROC line
#[test]
fn on_error_goto_catches_the_error_of_a_bad_def_proc_line() {
    let (result, output) = run_with_limit(&[
        "10 ON ERROR GOTO 100",
        "20 PROCX",
        "30 END",
        "100 PRINT ;ERR;\" \";ERL:END",
        "200 DEF PROCX:GOTO 40 A",
        "210 ENDPROC",
    ]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "16 200\n");
}

// Review K5: in a typed run, a block search in a program with a bad block
// line gives the error of that line. A typed line that does no block search
// runs, also when it goes to a stored line.
#[test]
fn a_typed_goto_into_a_program_with_a_bad_when_line_gives_the_error() {
    let (result, output) = typed(
        &[
            "10 PRINT \"A\"",
            "20 CASE 1 OF",
            "30 WHEN 1 2:PRINT \"W\"",
            "40 ENDCASE",
        ],
        "GOTO 10",
    );

    // Line 10 runs, then the CASE search stops the run
    assert_eq!(output, "A\n");
    assert_eq!(
        result,
        Err("Syntax error at line 30: Unexpected 2 after expression".to_string())
    );
}

#[test]
fn a_typed_goto_into_a_program_with_a_bad_else_line_gives_the_error() {
    let (result, output) = typed(
        &[
            "10 PRINT \"A\"",
            "20 IF FALSE THEN",
            "30 PRINT \"X\"",
            "40 ELSE GOTO 40 A",
            "50 ENDIF",
        ],
        "GOTO 10",
    );

    assert_eq!(output, "A\n");
    assert_eq!(
        result,
        Err(format!("Syntax error at line 40: {}", GOTO_ERROR))
    );
}

#[test]
fn a_typed_print_runs_beside_a_program_with_a_bad_when_line() {
    let (result, output) = typed(
        &["10 CASE 1 OF", "20 WHEN 1 2:PRINT \"W\"", "30 ENDCASE"],
        "PRINT \"T\"",
    );

    assert_eq!(result, Ok(RunOutcome::Ended));
    assert_eq!(output, "T\n");
}

// Review K6: WHEN, OTHERWISE and ENDCASE are block words only at the start
// of a line
#[test]
fn a_bad_line_with_when_after_the_start_runs_the_lines_before_it() {
    let (result, output) = run_with_limit(&["10 PRINT \"A\"", "30 X=WHEN 2"]);

    assert_eq!(output, "A\n");
    assert!(
        result
            .as_ref()
            .is_err_and(|error| error.starts_with("Syntax error at line 30: ")),
        "{result:?}"
    );
}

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
