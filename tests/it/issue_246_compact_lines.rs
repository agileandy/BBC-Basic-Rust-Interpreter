//! Issue #246: a line with no spaces between keywords and names, such as
//! `FORI%=1TO10`, runs as on a BBC Micro. The first reading of a line uses
//! the rule of this interpreter. If that reading does not tokenize or parse,
//! the line is read again with the rule of the BASIC 2 ROM (&8957 to &8A96):
//! at the start of each upper-case word, the longest keyword of the ROM table
//! is a keyword, also when a name character follows it. A keyword with the
//! conditional flag, such as TIME or PAGE, is not a keyword when a name
//! character follows it, so TIMER is a name.

use crate::common::run_with_limit;
use bbc_basic_interpreter::tokenizer::{detokenize, tokenize, tokenize_rom, Token};

/// Give the LIST form of one line.
fn listed(text: &str) -> String {
    detokenize(&tokenize(text).expect("line tokenizes")).expect("line lists")
}

/// Give the tokens of one line.
fn tokens(text: &str) -> Vec<Token> {
    tokenize(text).expect("line tokenizes").tokens
}

/// Give the tokens of one line with the ROM rule only.
fn rom_tokens(text: &str) -> Vec<Token> {
    tokenize_rom(text).expect("line tokenizes").tokens
}

fn name(text: &str) -> Token {
    Token::Identifier(text.to_string())
}

#[test]
fn compact_for_loop_with_upper_case_name_runs() {
    let (result, output) = run_with_limit(&["10 FORI%=1TO3:PRINTI%;:NEXT"]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "         1         2         3");
}

#[test]
fn compact_for_loop_with_lower_case_name_runs() {
    let (result, output) = run_with_limit(&["10 FORi%=1TO3:PRINTi%;:NEXT"]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "         1         2         3");
}

#[test]
fn compact_if_with_no_then_runs() {
    let (result, output) = run_with_limit(&["10 A=2:IFA=2PRINT\"Y\""]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "Y\n");
}

#[test]
fn compact_if_that_prints_a_name_runs() {
    let (result, output) = run_with_limit(&["10 X=1:Y=7", "20 IFX=1PRINTY"]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "         7\n");
}

#[test]
fn compact_print_of_a_name_runs() {
    let (result, output) = run_with_limit(&["10 X=5:PRINTX"]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "         5\n");
}

#[test]
fn list_shows_a_compact_line_with_spaces() {
    assert_eq!(
        listed("10 FORI%=1TO3:PRINTI%;:NEXT"),
        "10 FOR I% = 1 TO 3:PRINT I%;:NEXT"
    );
    assert_eq!(listed("10 IFA=2PRINT\"Y\""), "10 IF A = 2 PRINT \"Y\"");
}

/// The first reading of TOTAL=5 parses, so TOTAL is a name. On a BBC Micro,
/// TOTAL is TO and TAL, and PRINT TOTAL gives "No such variable".
#[test]
fn total_stays_a_name_because_the_first_reading_parses() {
    let (result, output) = run_with_limit(&["10 TOTAL=5:PRINT TOTAL"]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "         5\n");
    assert_eq!(
        rom_tokens("TOTAL=5")[..2],
        [Token::Keyword(0xB8), name("TAL")]
    );
}

#[test]
fn count_percent_stays_a_name() {
    let (result, output) = run_with_limit(&["10 COUNT%=3:PRINT COUNT%"]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "         3\n");
}

/// A line that fails in both readings gives the error of the first reading
#[test]
fn a_line_that_fails_in_both_readings_gives_the_old_error() {
    let (result, _) = run_with_limit(&["10 FORI%=1TO"]);

    assert_eq!(
        result,
        Err("Syntax error at line 10: Unexpected TO after expression".to_string())
    );
    assert_eq!(listed("10 FORI%=1TO"), "10 FORI% = 1 TO");
}

#[test]
fn conditional_keyword_with_a_name_character_is_a_name() {
    let (result, output) = run_with_limit(&["10 TIMER=5:PRINT TIMER", "20 PAGES=1:PRINT PAGES"]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "         5\n         1\n");
    assert_eq!(rom_tokens("TIMER=5")[0], name("TIMER"));
    assert_eq!(rom_tokens("PAGES=1")[0], name("PAGES"));
}

#[test]
fn top_is_still_the_end_of_the_program() {
    let (result, output) = run_with_limit(&["10 IFTOP>PAGE PRINT\"OK\"", "20 T%=TOP:PRINT T%=TOP"]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "OK\n        -1\n");
}

#[test]
fn top_after_a_value_is_to_and_a_name() {
    let (result, output) = run_with_limit(&["10 P=2:FORI=1TOP:PRINTI;:NEXT"]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "         1         2");
}

#[test]
fn compact_procedure_definition_runs() {
    let (result, output) = run_with_limit(&["10 PROCHI:END", "20 DEFPROCHI:PRINT\"HI\":ENDPROC"]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "HI\n");
    assert_eq!(
        listed("20 DEFPROCHI:PRINT\"HI\":ENDPROC"),
        "20 DEF PROCHI:PRINT \"HI\":ENDPROC"
    );
}

/// The first reading of DEFFNTWICE(N)=2*N parses as an array assignment, so
/// a statement that starts with DEFFN or DEFPROC is DEF in the first reading
#[test]
fn compact_one_line_functions_run() {
    let (result, output) = run_with_limit(&[
        "10 PRINT FNTWICE(4);FNarea(3)",
        "20 END",
        "30 DEFFNTWICE(N)=2*N",
        "40 DEFFNarea(r)=r*2",
    ]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "         86\n");
    assert_eq!(listed("30 DEFFNTWICE(N)=2*N"), "30 DEF FNTWICE(N) = 2 * N");
}

#[test]
fn compact_multi_line_function_runs() {
    let (result, output) = run_with_limit(&[
        "10 PRINT FNsum(2,3)",
        "20 END",
        "30 DEFFNsum(a,b)",
        "40 =a+b",
    ]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "         5\n");
}

#[test]
fn names_that_start_with_def_still_work() {
    let (result, output) = run_with_limit(&[
        "10 DEFAULT=3:DEFINE=4",
        "20 DIM DEFS(2):DEFS(1)=5",
        "30 PRINT DEFAULT;DEFINE;DEFS(1)",
    ]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "         345\n");
}

/// In the ROM rule, a name ends at its `%` or `$`. The first reading of
/// PRINTA%MOD3 fails, so the second reading is used.
#[test]
fn a_name_ends_at_its_type_character() {
    let (result, output) = run_with_limit(&["10 A%=7:PRINTA%MOD3"]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "         1\n");
    assert_eq!(
        rom_tokens("A%MOD3"),
        [name("A%"), Token::Keyword(0x83), Token::Integer(3)]
    );
}

#[test]
fn compact_goto_and_else_run() {
    let (result, output) = run_with_limit(&[
        "10 A=1:IFA=2THENPRINT\"NO\"ELSEGOTO30",
        "20 END",
        "30 PRINT\"YES\"",
    ]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "YES\n");
}

#[test]
fn rem_and_data_after_a_compact_keyword_keep_their_text() {
    assert_eq!(listed("10 REMARK"), "10 REMARK");
    let (result, output) = run_with_limit(&["10 READA$:PRINTA$", "20 DATAHELLO"]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "HELLO\n");
}

#[test]
fn case_of_after_a_typed_name_runs() {
    let (result, output) = run_with_limit(&[
        "10 A%=2",
        "20 CASE A%OF",
        "30 WHEN 1:PRINT\"ONE\"",
        "40 WHEN 2:PRINT\"TWO\"",
        "50 OTHERWISE PRINT\"MANY\"",
        "60 ENDCASE",
    ]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "TWO\n");
}

#[test]
fn extension_names_that_start_with_a_keyword_stay_one_name() {
    for word in [
        "LINE$",
        "LISTADD",
        "LISTADDCOL",
        "LISTCLEAR",
        "LISTDIR$",
        "LISTGET",
        "LISTGET$",
        "LISTINSERT",
        "LISTISSTR",
        "LISTKIND$",
        "LISTLEN",
        "LISTREMOVE",
        "LISTSET",
        "LOADJSON$",
        "NOTE",
        "REPORT$",
        "SAVEJSON",
        "TIME$",
        "TOJSON$",
    ] {
        assert_eq!(rom_tokens(word), [name(word)], "{word}");
    }
}

/// The first reading fails at PRINTLISTLEN, so the second reading must keep
/// LISTADD one name
#[test]
fn list_extension_runs_in_a_compact_line() {
    let (result, output) = run_with_limit(&["10 L%=NEWLIST:LISTADD L%,5:PRINTLISTLEN(L%)"]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "         1\n");
}

#[test]
fn lower_case_words_are_names() {
    assert_eq!(rom_tokens("fori%"), [name("fori%")]);
    assert_eq!(tokens("PRINTx"), [Token::Keyword(0xF1), name("x")]);
}
