//! Issue #248: more compact forms run as on a BBC Micro.
//!
//! - `SPC` takes a factor with no bracket, as in the BASIC 2 ROM (&8E84,
//!   &92E3, &ADEC): `SPC3` is `SPC(3)`.
//! - In the second reading, an extension name at the start of a word is one
//!   name: `LISTADDL%` is `LISTADD` and `L%`.
//! - The text of `EVAL` has the same second reading as a line.
//! - `UNTIL` directly after an assignment is a syntax error, as in the ROM.
//!   The ROM checks the end of the assignment at &9861: only `:`, the end
//!   of the line or ELSE can follow the value.

use crate::common::run_with_limit;
use bbc_basic_interpreter::tokenizer::{tokenize_expression, tokenize_rom, Token};

fn name(text: &str) -> Token {
    Token::Identifier(text.to_string())
}

#[test]
fn spc_with_no_bracket_takes_a_factor() {
    let (result, output) = run_with_limit(&["10 PRINT\"X\"SPC3\"Y\""]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "X   Y\n");
}

/// SPC N+1 is SPC N, then the value +1. The first reading of SPCN parses as
/// one name, so the test has a space after SPC. After a `;`, a number has
/// no field width (ROM &8D83).
#[test]
fn spc_with_no_bracket_takes_only_the_next_factor() {
    let (result, output) = run_with_limit(&["10 N=2:PRINT\"[\";SPC N;\"]\";SPC N+1"]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "[  ]  1\n");
}

#[test]
fn spc_with_a_bracket_still_works() {
    let (result, output) = run_with_limit(&["10 PRINT\"A\";SPC(2);\"B\""]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "A  B\n");
}

/// The ROM keyword is `TAB(` with its bracket, so TAB still needs it
#[test]
fn tab_with_no_bracket_is_still_an_error() {
    let (result, _) = run_with_limit(&["10 PRINT TAB 5"]);

    assert_eq!(
        result,
        Err("Syntax error at line 10: Expected '(' after TAB".to_string())
    );
}

#[test]
fn until_directly_after_an_assignment_is_a_syntax_error_as_in_the_rom() {
    let (result, _) = run_with_limit(&["10 X=0:REPEATX=X+1UNTILX>9:PRINTX"]);

    assert!(
        result
            .as_ref()
            .is_err_and(|message| message.starts_with("Syntax error at line 10")),
        "{result:?}"
    );
}

#[test]
fn compact_until_after_a_colon_runs() {
    let (result, output) = run_with_limit(&["10 X=0:REPEATX=X+1:UNTILX>9:PRINTX"]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "        10\n");
}

#[test]
fn compact_list_statement_with_a_name_runs() {
    let (result, output) = run_with_limit(&["10 L%=NEWLIST:LISTADDL%,5:PRINTLISTLEN(L%)"]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "         1\n");
}

#[test]
fn extension_name_at_the_start_of_a_word_is_one_name_in_the_second_reading() {
    assert_eq!(rom_tokens("LISTADDL%")[..2], [name("LISTADD"), name("L%")]);
    assert_eq!(
        rom_tokens("LISTADDCOLL%")[..2],
        [name("LISTADDCOL"), name("L%")]
    );
}

/// NOT is a keyword and E% is a name. An extension name must have a name
/// character after it to start a longer word.
#[test]
fn not_and_a_typed_name_is_not_note() {
    assert_eq!(rom_tokens("NOTE%"), [Token::Keyword(0xAC), name("E%")]);
}

#[test]
fn eval_of_a_compact_expression_runs() {
    let (result, output) = run_with_limit(&["10 A%=7:PRINT EVAL(\"A%MOD3\")"]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "         1\n");
}

#[test]
fn eval_text_has_the_second_reading() {
    assert_eq!(
        tokenize_expression("A%MOD3").expect("text tokenizes"),
        [name("A%"), Token::Keyword(0x83), Token::Integer(3)]
    );
}

#[test]
fn eval_keeps_the_first_reading_when_it_parses() {
    let (result, output) = run_with_limit(&["10 TOTAL=5:PRINT EVAL(\"TOTAL+1\")"]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "         6\n");
}

/// Give the tokens of one line with the ROM rule only.
fn rom_tokens(text: &str) -> Vec<Token> {
    tokenize_rom(text).expect("line tokenizes").tokens
}
