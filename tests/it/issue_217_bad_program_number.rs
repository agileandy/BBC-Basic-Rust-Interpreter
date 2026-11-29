//! Issue #217: "Bad program" does not share ERR 254 with "Bad command". As in
//! the BASIC 2 ROM, "Bad program" is a message with no number that ON ERROR
//! does not trap. The runner tests of the message are in `src/runner/mod.rs`,
//! because no program can give it.

use crate::common::run_with_limit;

#[test]
fn on_error_gets_err_254_for_a_bad_command() {
    let (result, output) = run_with_limit(&[
        "10 ON ERROR PRINT ERR;\" \";REPORT$:END",
        "20 *NOSUCHCOMMAND",
    ]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "       254 Bad command\n");
}

/// A line with no statement has an empty statement. A GOTO to it from a
/// function body does not get to a position with no item.
#[test]
fn a_goto_to_an_empty_line_in_a_function_body_does_not_give_bad_program() {
    let (result, output) = run_with_limit(&[
        "10 PRINT FNa",
        "20 END",
        "30 DEF FNa",
        "40 GOTO 50",
        "50",
        "60 =1",
    ]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "         1\n");
}
