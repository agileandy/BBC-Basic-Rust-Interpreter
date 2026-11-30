//! Issue #241: the WIDTH statement. The rule is the rule of the BASIC 2 ROM:
//! `WIDTH n` keeps the low byte of n-1 (&B4A0). Before each character of
//! PRINT, except a carriage return, the print routine writes a new line if
//! COUNT is more than that value (&B567). `WIDTH 0` keeps 255, so the text
//! does not wrap. Only the language entry sets 255 (&803E): RUN and NEW keep
//! the width. VDU writes to OSWRCH and does not wrap.

use crate::common::{run_binary_read_first, run_with_limit as run};

#[test]
fn test_width_5_prints_8_characters_on_2_lines() {
    let (result, output) = run(&["10 WIDTH 5", "20 PRINT \"ABCDEFGH\""]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "ABCDE\nFGH\n");
}

#[test]
fn test_width_0_prints_8_characters_on_1_line() {
    let (result, output) = run(&["10 WIDTH 5 : WIDTH 0", "20 PRINT \"ABCDEFGH\""]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "ABCDEFGH\n");
}

#[test]
fn test_text_of_the_width_does_not_wrap() {
    let (result, output) = run(&["10 WIDTH 5", "20 PRINT \"ABCDE\"", "30 PRINT \"F\""]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "ABCDE\nF\n");
}

#[test]
fn test_width_1_prints_each_character_on_a_line() {
    let (result, output) = run(&["10 WIDTH 1", "20 PRINT \"ABC\""]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "A\nB\nC\n");
}

#[test]
fn test_pos_after_a_wrap_is_the_column_on_the_new_line() {
    let (result, output) = run(&[
        "10 WIDTH 5",
        "20 PRINT \"ABCDEFGH\"; : P% = POS : C% = COUNT",
        "30 WIDTH 0 : PRINT P%; C%",
    ]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "ABCDE\nFGH         33\n");
}

#[test]
fn test_width_applies_to_the_spaces_of_a_number_field() {
    let (result, output) = run(&["10 WIDTH 4", "20 PRINT 7"]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "    \n    \n 7\n");
}

#[test]
fn test_width_takes_the_integer_value_of_an_expression() {
    let (result, output) = run(&["10 W = 2.7", "20 WIDTH W + 1", "30 PRINT \"ABCDEFGH\""]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "ABC\nDEF\nGH\n");
}

#[test]
fn test_vdu_output_does_not_wrap() {
    let (result, output) = run(&["10 WIDTH 2", "20 VDU 65, 66, 67, 68", "30 PRINT"]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "ABCD\n");
}

#[test]
fn test_a_variable_named_widthx_still_works() {
    let (result, output) = run(&["10 WIDTHX = 3", "20 PRINT WIDTHX"]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "         3\n");
}

#[test]
fn test_width_with_no_value_is_a_syntax_error() {
    let (result, _) = run(&["10 WIDTH"]);

    assert!(result.is_err(), "WIDTH with no value gives an error");
}

#[test]
fn test_tokens_after_the_value_are_a_syntax_error() {
    let (result, _) = run(&["10 WIDTH 5 6"]);

    assert!(result.is_err(), "the tokens after the value give an error");
}

#[test]
fn test_run_keeps_the_width() {
    let output = run_binary_read_first("10 PRINT \"ABCDEFGH\"\nWIDTH 5\nRUN\nRUN\nEXIT\n");

    assert_eq!(
        output.matches("ABCDE\nFGH\n").count(),
        2,
        "output: {output:?}"
    );
}

#[test]
fn test_new_keeps_the_width() {
    let output = run_binary_read_first("WIDTH 5\nNEW\n10 PRINT \"ABCDEFGH\"\nRUN\nEXIT\n");

    assert!(output.contains("ABCDE\nFGH\n"), "output: {output:?}");
}
