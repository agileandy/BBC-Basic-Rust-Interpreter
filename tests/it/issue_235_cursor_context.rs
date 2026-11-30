//! Issue #235: the code helper finds the word in progress, the kind of
//! position and the current call at the cursor of a line.

use bbc_basic_interpreter::ui::assist::context::{context, Call, Context, Position, Word};

/// The context with the cursor at the end of the line.
fn at_end(line: &str) -> Context {
    context(line, line.chars().count())
}

fn word(start: usize, text: &str) -> Option<Word> {
    Some(Word {
        start,
        text: text.to_string(),
    })
}

fn call(keyword: &str, start: usize, argument: usize) -> Option<Call> {
    Some(Call {
        keyword: keyword.to_string(),
        start,
        argument,
    })
}

#[test]
fn an_empty_line_is_a_statement_start_with_no_word_and_no_call() {
    assert_eq!(
        context("", 0),
        Context {
            word: None,
            position: Position::StatementStart,
            call: None,
        }
    );
}

#[test]
fn the_cursor_in_or_directly_after_the_line_number_is_a_line_number() {
    assert_eq!(at_end("1").position, Position::LineNumber);
    assert_eq!(at_end("1").word, None);
    assert_eq!(context("10 PRINT", 0).position, Position::LineNumber);
    assert_eq!(context("10 PRINT", 2).position, Position::LineNumber);
}

#[test]
fn the_cursor_after_the_line_number_and_a_space_is_a_statement_start() {
    assert_eq!(at_end("10 ").position, Position::StatementStart);
}

#[test]
fn the_cursor_at_column_0_of_a_line_with_no_number_is_a_statement_start() {
    let found = context("PRINT X", 0);
    assert_eq!(found.position, Position::StatementStart);
    assert_eq!(found.word, None);
    assert_eq!(found.call, None);
}

#[test]
fn a_cursor_past_the_end_of_the_line_counts_as_the_end_of_the_line() {
    assert_eq!(context("10 PRI", 99), at_end("10 PRI"));
}

#[test]
fn a_word_after_the_line_number_is_a_word_at_the_statement_start() {
    let found = at_end("10 PRI");
    assert_eq!(found.word, word(3, "PRI"));
    assert_eq!(found.position, Position::StatementStart);
}

#[test]
fn a_word_after_a_colon_is_a_word_at_the_statement_start() {
    let found = at_end("X = 1 : PRO");
    assert_eq!(found.word, word(8, "PRO"));
    assert_eq!(found.position, Position::StatementStart);
}

#[test]
fn a_word_after_then_is_a_word_at_the_statement_start() {
    let found = at_end("10 IF X THEN PRI");
    assert_eq!(found.word, word(13, "PRI"));
    assert_eq!(found.position, Position::StatementStart);
}

#[test]
fn the_cursor_directly_after_then_is_the_word_then_in_an_expression() {
    let found = at_end("10 IF X THEN");
    assert_eq!(found.word, word(8, "THEN"));
    assert_eq!(found.position, Position::Expression);
}

#[test]
fn a_word_after_else_is_a_word_at_the_statement_start() {
    let found = at_end("10 IF X THEN 20 ELSE PRI");
    assert_eq!(found.word, word(21, "PRI"));
    assert_eq!(found.position, Position::StatementStart);
}

#[test]
fn a_word_after_the_first_word_of_a_statement_is_in_an_expression() {
    let found = at_end("10 PRINT MI");
    assert_eq!(found.word, word(9, "MI"));
    assert_eq!(found.position, Position::Expression);
}

#[test]
fn a_space_after_the_first_word_is_an_expression_with_no_word() {
    let found = at_end("10 PRINT ");
    assert_eq!(found.word, None);
    assert_eq!(found.position, Position::Expression);
}

#[test]
fn the_letters_of_a_hex_number_are_no_word() {
    assert_eq!(at_end("10 X = &AB").word, None);
    assert_eq!(at_end("10 X = &FF").word, None);
    assert_eq!(at_end("10 X = A").word, word(7, "A"));
}

#[test]
fn the_word_keeps_a_type_suffix_and_digits_and_underscores() {
    assert_eq!(at_end("10 PRINT my_val2$").word, word(9, "my_val2$"));
    assert_eq!(at_end("10 PRINT count%").word, word(9, "count%"));
    assert_eq!(at_end("10 PRINT x#").word, word(9, "x#"));
}

#[test]
fn the_text_after_the_cursor_is_not_part_of_the_word() {
    assert_eq!(context("10 PRINT", 6).word, word(3, "PRI"));
}

#[test]
fn a_word_directly_after_a_digit_or_a_full_stop_is_no_word() {
    assert_eq!(at_end("10 PRINT 1E").word, None);
    assert_eq!(at_end("10 PRINT 1.5E").word, None);
}

#[test]
fn a_short_form_is_not_a_word_in_progress() {
    assert_eq!(at_end("10 P.").word, None);
    assert_eq!(at_end("10 P.MI").word, None);
}

#[test]
fn text_in_quotes_is_a_string_with_no_call() {
    let found = at_end("PRINT \"A, B");
    assert_eq!(found.position, Position::String);
    assert_eq!(found.call, None);
}

#[test]
fn a_doubled_quote_does_not_end_the_string() {
    assert_eq!(at_end("PRINT \"A\"\":B").position, Position::String);
}

#[test]
fn a_closed_string_is_followed_by_an_expression() {
    assert_eq!(at_end("PRINT \"A:B\" ; X").position, Position::Expression);
}

#[test]
fn a_colon_in_a_string_does_not_start_a_statement() {
    assert_eq!(at_end("PRINT \"A:\" PRI").position, Position::Expression);
}

#[test]
fn the_rest_of_the_line_after_rem_is_a_rem() {
    assert_eq!(at_end("10 REM PRI").position, Position::Rem);
    assert_eq!(at_end("10 X = 1 : REM A : PRI").position, Position::Rem);
}

#[test]
fn the_cursor_directly_after_rem_is_the_word_rem_at_the_statement_start() {
    let found = at_end("10 REM");
    assert_eq!(found.word, word(3, "REM"));
    assert_eq!(found.position, Position::StatementStart);
}

#[test]
fn a_lower_case_rem_is_not_a_rem() {
    assert_eq!(
        at_end("10 rem = 1 : PRI").position,
        Position::StatementStart
    );
}

#[test]
fn the_rest_of_the_line_after_data_is_data() {
    let found = at_end("10 DATA 1, 2");
    assert_eq!(found.position, Position::Data);
    assert_eq!(found.call, None);
}

#[test]
fn a_statement_that_starts_with_a_star_is_a_star_command() {
    assert_eq!(at_end("10 *CAT").position, Position::StarCommand);
    assert_eq!(at_end("*FX 15").position, Position::StarCommand);
}

#[test]
fn a_word_that_starts_with_proc_is_a_proc_name() {
    let found = at_end("PROCdr");
    assert_eq!(found.word, word(0, "PROCdr"));
    assert_eq!(found.position, Position::ProcName);
    assert_eq!(at_end("10 DEF PROCdr").position, Position::ProcName);
}

#[test]
fn a_word_that_starts_with_fn_is_an_fn_name() {
    let found = at_end("10 X = FNsq");
    assert_eq!(found.word, word(7, "FNsq"));
    assert_eq!(found.position, Position::FnName);
}

#[test]
fn a_lower_case_proc_or_fn_is_not_a_name_of_a_procedure_or_a_function() {
    assert_eq!(at_end("10 PRINT procx").position, Position::Expression);
    assert_eq!(at_end("10 PRINT fnx").position, Position::Expression);
}

#[test]
fn a_function_call_counts_the_commas_before_the_cursor() {
    assert_eq!(at_end("PRINT MID$(a$, ").call, call("MID$", 6, 1));
    assert_eq!(at_end("PRINT MID$(").call, call("MID$", 6, 0));
}

#[test]
fn a_comma_in_brackets_of_a_statement_call_does_not_count() {
    assert_eq!(at_end("CIRCLE 10, (2, 3").call, call("CIRCLE", 0, 1));
}

#[test]
fn a_statement_call_after_a_colon_counts_its_own_commas() {
    assert_eq!(at_end("10 A = 1 : CIRCLE 1, 2").call, call("CIRCLE", 11, 1));
}

#[test]
fn a_closed_inner_call_returns_the_cursor_to_the_outer_call() {
    assert_eq!(
        at_end("10 PRINT MID$(LEFT$(a$, 2), ").call,
        call("MID$", 9, 1)
    );
}

#[test]
fn the_innermost_open_call_is_the_call() {
    assert_eq!(
        at_end("10 PRINT MID$(LEFT$(a$, ").call,
        call("LEFT$", 14, 1)
    );
}

#[test]
fn a_comma_in_a_string_does_not_count() {
    assert_eq!(at_end("PRINT INSTR(\"a,b\", ").call, call("INSTR", 6, 1));
}

#[test]
fn an_assignment_is_not_a_statement_call() {
    assert_eq!(at_end("X = 1").call, None);
    assert_eq!(at_end("10 X = MID$(a$, ").call, call("MID$", 7, 1));
}

#[test]
fn a_lower_case_name_before_a_bracket_is_not_a_call() {
    assert_eq!(at_end("10 X = a(1, ").call, None);
    assert_eq!(at_end("10 mid$(").call, None);
}

#[test]
fn a_procedure_or_a_function_with_brackets_is_a_call() {
    assert_eq!(at_end("10 PROCdraw(1, ").call, call("PROCdraw", 3, 1));
    assert_eq!(at_end("10 X = FNsq(2").call, call("FNsq", 7, 0));
}

#[test]
fn a_second_keyword_of_a_statement_call_does_not_change_the_keyword() {
    assert_eq!(at_end("10 CIRCLE FILL 1, 2, ").call, call("CIRCLE", 3, 2));
}

#[test]
fn a_colon_ends_the_call_of_the_statement_before_it() {
    assert_eq!(at_end("10 CIRCLE 1, 2 : X = ").call, None);
}

#[test]
fn the_cursor_on_the_first_word_is_not_in_its_statement_call() {
    assert_eq!(at_end("10 CIRCLE").call, None);
}

#[test]
fn a_multi_byte_character_before_the_cursor_does_not_move_the_columns() {
    let found = at_end("10 PRINT \"é\", MI");
    assert_eq!(found.word, word(14, "MI"));
    assert_eq!(found.position, Position::Expression);
}
