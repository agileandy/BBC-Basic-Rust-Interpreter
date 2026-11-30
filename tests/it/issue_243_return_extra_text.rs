//! Issue 243: text after RETURN gives a syntax error.
//!
//! The BASIC 2 ROM checks the end of the statement after RETURN (&B8B6
//! calls &9857). Text other than a colon, the end of the line or ELSE gives
//! error 16, "Syntax error".

use crate::common::run_with_limit as run;

#[test]
fn test_return_with_a_number_gives_syntax_error() {
    let (result, output) = run(&["10 GOSUB 30", "20 END", "30 RETURN 5"]);
    let message = result.expect_err("RETURN 5 gives an error");
    assert!(
        message.starts_with("Syntax error at line 30"),
        "message: {}",
        message
    );
    assert_eq!(output, "");
}

#[test]
fn test_return_with_a_number_is_err_16() {
    let (result, output) = run(&[
        "10 ON ERROR GOTO 100",
        "20 GOSUB 40",
        "30 END",
        "40 RETURN 5",
        "100 PRINT ERR; \" \"; ERL",
        "110 END",
    ]);
    assert_eq!(result, Ok(()));
    assert_eq!(output, "        16 40\n");
}

#[test]
fn test_return_alone_still_works() {
    let (result, output) = run(&["10 GOSUB 40", "20 PRINT \"back\"", "30 END", "40 RETURN"]);
    assert_eq!(result, Ok(()));
    assert_eq!(output, "back\n");
}

#[test]
fn test_return_then_colon_still_works() {
    let (result, output) = run(&[
        "10 GOSUB 40",
        "20 PRINT \"back\"",
        "30 END",
        "40 RETURN : PRINT 1",
    ]);
    assert_eq!(result, Ok(()));
    assert_eq!(output, "back\n");
}

#[test]
fn test_return_before_else_still_works() {
    let (result, output) = run(&[
        "10 GOSUB 40",
        "20 PRINT \"back\"",
        "30 END",
        "40 IF 1 THEN RETURN ELSE PRINT \"else\"",
    ]);
    assert_eq!(result, Ok(()));
    assert_eq!(output, "back\n");
}

#[test]
fn test_lower_case_return_names_are_variables() {
    let (result, output) = run(&[
        "10 return = 5",
        "20 returned = 6",
        "30 PRINT return + returned",
    ]);
    assert_eq!(result, Ok(()));
    assert_eq!(output, "        11\n");
}
