//! Issue #231: text after the list of loop variables of NEXT is a syntax
//! error, as text after an expression is (issue #88). A bad NEXT line is a
//! block line, so the run stops before it starts (issue #228).

use crate::common::run_with_limit;

const NEXT_ERROR: &str = "Syntax error at line 20: Expected end of statement after NEXT";

#[test]
fn a_number_after_the_variable_of_next_gives_a_syntax_error() {
    let (result, output) = run_with_limit(&["10 FOR I%=1 TO 2", "20 NEXT I% 2"]);

    assert_eq!(result, Err(NEXT_ERROR.to_string()));
    assert_eq!(output, "");
}

#[test]
fn a_number_after_next_with_no_variable_gives_a_syntax_error() {
    let (result, _) = run_with_limit(&["10 FOR I%=1 TO 2", "20 NEXT 2"]);

    assert_eq!(result, Err(NEXT_ERROR.to_string()));
}

#[test]
fn two_variables_with_no_comma_after_next_give_a_syntax_error() {
    let (result, _) = run_with_limit(&["10 FOR I%=1 TO 2:FOR J%=1 TO 2", "20 NEXT J% I%"]);

    assert_eq!(result, Err(NEXT_ERROR.to_string()));
}

#[test]
fn the_lines_before_a_bad_next_line_do_not_run() {
    let (result, output) = run_with_limit(&["10 PRINT \"A\"", "20 NEXT I% 2"]);

    assert_eq!(result, Err(NEXT_ERROR.to_string()));
    assert_eq!(output, "");
}

#[test]
fn next_with_a_list_of_variables_still_works() {
    let (result, output) = run_with_limit(&[
        "10 FOR I%=1 TO 2:FOR J%=1 TO 2",
        "20 PRINT ;I%;\" \";J%",
        "30 NEXT J%,I%",
    ]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "1 1\n1 2\n2 1\n2 2\n");
}

#[test]
fn next_with_no_variable_still_works() {
    let (result, output) = run_with_limit(&["10 FOR I%=1 TO 2", "20 PRINT ;I%", "30 NEXT"]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "1\n2\n");
}

#[test]
fn next_with_a_statement_after_the_colon_still_works() {
    let (result, output) = run_with_limit(&["10 FOR I%=1 TO 2", "20 NEXT I%:PRINT ;I%"]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "3\n");
}

#[test]
fn next_of_an_array_element_still_works() {
    let (result, output) = run_with_limit(&[
        "10 DIM A%(1)",
        "20 FOR A%(1)=1 TO 2",
        "30 PRINT ;A%(1)",
        "40 NEXT A%(1)",
    ]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "1\n2\n");
}
