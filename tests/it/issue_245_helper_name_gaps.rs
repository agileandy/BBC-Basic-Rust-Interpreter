//! Issue #245: the code helper shows no syntax line on the DEF line of a
//! procedure or a function. A call of it on another line still shows the
//! line. The tests call `signature::help_with_names`.

use bbc_basic_interpreter::ui::assist::program_names::scan;
use bbc_basic_interpreter::ui::assist::signature::{help_with_names, Help};

fn help_on(program: &[&str], line: &str) -> Option<Help> {
    let lines: Vec<String> = program.iter().map(|line| line.to_string()).collect();
    let names = scan(&lines);
    help_with_names(line, line.chars().count(), &names)
}

#[test]
fn a_def_line_shows_no_syntax_line() {
    let program = ["10 DEF PROCdraw(x, y)"];
    assert_eq!(help_on(&program, "10 DEF PROCdraw(x, "), None);
}

#[test]
fn a_def_line_after_a_line_number_with_no_space_shows_no_syntax_line() {
    let program = ["10 DEF PROCdraw(x, y)"];
    assert_eq!(help_on(&program, "10DEF PROCdraw(x, "), None);
}

#[test]
fn a_def_line_after_a_colon_shows_no_syntax_line() {
    let program = ["10 DEF PROCdraw(x, y)"];
    assert_eq!(help_on(&program, "10 X%=1:DEF PROCdraw("), None);
}

#[test]
fn a_def_fn_line_with_no_spaces_shows_no_syntax_line() {
    let program = ["10 DEF FNarea(w%, h%) = w% * h%"];
    assert_eq!(help_on(&program, "10DEFFNarea(w%, "), None);
}

#[test]
fn a_call_on_another_line_still_shows_the_syntax_line() {
    let program = ["10 DEF PROCdraw(x, y)"];
    match help_on(&program, "20 PROCdraw(") {
        Some(Help::Def(found)) => assert_eq!(found.syntax, "PROCdraw(x, y)"),
        other => panic!("no syntax line of PROCdraw: {:?}", other),
    }
}

#[test]
fn a_call_after_a_variable_that_ends_in_def_still_shows_the_syntax_line() {
    let program = ["10 DEF PROCdraw(x, y)"];
    assert!(help_on(&program, "20 IF myDEF PROCdraw(").is_some());
}
