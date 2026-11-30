//! Issue #240: `CHAIN file$` in a program loads the named program and runs
//! it, as at the command prompt. The variables are cleared, except the
//! resident integer variables `@%` and `A%` to `Z%`. The libraries of
//! INSTALL stay. Each test writes its program files to its own temporary
//! directory.

use crate::common::{run_in_dir, run_with_limit};
use bbc_basic_interpreter::ui::App;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::backend::TestBackend;
use ratatui::Terminal;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// A new empty directory with a name that only this test uses.
fn test_dir(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("bbc_issue240_{}_{}", test, std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("test directory is made");
    dir
}

/// Write the lines to `dir/file` and give the path as text.
fn write_program(dir: &Path, file: &str, lines: &[&str]) -> String {
    let path = dir.join(file);
    fs::write(&path, lines.join("\n") + "\n").expect("program file is written");
    path.to_string_lossy().into_owned()
}

/// Run the program lines with the time limit of `run_with_limit`.
fn run(source: &[String]) -> (Result<(), String>, String) {
    let lines: Vec<&str> = source.iter().map(String::as_str).collect();
    run_with_limit(&lines)
}

/// The program `dir/second.bbas` that prints SECOND, and its path.
fn second_program(dir: &Path) -> String {
    write_program(dir, "second.bbas", &["10 PRINT \"SECOND\""])
}

#[test]
fn a_program_chains_a_second_program_that_prints_a_value() {
    let dir = test_dir("second");
    let path = second_program(&dir);
    let (result, output) = run(&[
        "10 PRINT \"FIRST\"".to_string(),
        format!("20 CHAIN \"{}\"", path),
        "30 PRINT \"NOT HERE\"".to_string(),
    ]);
    assert_eq!(result, Ok(()));
    assert_eq!(output, "FIRST\nSECOND\n");
}

#[test]
fn the_file_name_can_be_a_string_variable_with_no_extension() {
    let dir = test_dir("variable");
    second_program(&dir);
    let name = dir.join("second").to_string_lossy().into_owned();
    let (result, output) = run(&[format!("10 F$=\"{}\": CHAIN F$", name)]);
    assert_eq!(result, Ok(()));
    assert_eq!(output, "SECOND\n");
}

#[test]
fn a_percent_keeps_its_value_and_a_real_variable_does_not() {
    let dir = test_dir("resident");
    let path = write_program(&dir, "second.bbas", &["10 PRINT A%", "20 PRINT X"]);
    let (result, output) = run(&[format!("10 A%=42: X=7: CHAIN \"{}\"", path)]);
    assert_eq!(output.trim(), "42");
    assert_eq!(result, Err("No such variable: X at line 20".to_string()));
}

#[test]
fn the_print_format_at_percent_stays() {
    let dir = test_dir("format");
    let path = write_program(&dir, "second.bbas", &["10 PRINT 1"]);
    let (result, output) = run(&[format!("10 @%=3: CHAIN \"{}\"", path)]);
    assert_eq!(result, Ok(()));
    assert_eq!(output, "  1\n");
}

#[test]
fn a_missing_file_gives_file_not_found_at_the_chain_line() {
    let dir = test_dir("missing");
    let name = dir.join("nosuch").to_string_lossy().into_owned();
    let (result, output) = run(&[
        "10 PRINT \"FIRST\"".to_string(),
        format!("20 CHAIN \"{}\"", name),
    ]);
    assert_eq!(output, "FIRST\n");
    assert_eq!(
        result,
        Err(format!("File not found: {}.bbas at line 20", name))
    );
}

#[test]
fn on_error_catches_a_missing_file() {
    let dir = test_dir("on_error");
    let name = dir.join("nosuch").to_string_lossy().into_owned();
    let (result, output) = run(&[
        "10 ON ERROR PRINT \"CAUGHT \";ERR;\" \";ERL: END".to_string(),
        format!("20 CHAIN \"{}\"", name),
    ]);
    assert_eq!(result, Ok(()));
    assert_eq!(output, "CAUGHT 214 20\n");
}

#[test]
fn a_program_chains_itself_and_a_percent_counts_the_runs() {
    let dir = test_dir("itself");
    let path = dir.join("self.bbas").to_string_lossy().into_owned();
    write_program(
        &dir,
        "self.bbas",
        &[
            "10 A%=A%+1: PRINT ;A%",
            &format!("20 IF A%<3 CHAIN \"{}\"", path),
        ],
    );
    let (result, output) = run(&[format!("10 A%=0: CHAIN \"{}\"", path)]);
    assert_eq!(result, Ok(()));
    assert_eq!(output, "1\n2\n3\n");
}

#[test]
fn the_libraries_of_install_stay_after_chain() {
    let dir = test_dir("library");
    let library = write_program(
        &dir,
        "greetlib.bbas",
        &["10 DEF PROCgreet", "20 PRINT \"HELLO\"", "30 ENDPROC"],
    );
    let path = write_program(&dir, "second.bbas", &["10 PROCgreet"]);
    let (result, output) = run(&[
        format!("10 INSTALL \"{}\"", library),
        format!("20 CHAIN \"{}\"", path),
    ]);
    assert_eq!(result, Ok(()));
    assert_eq!(output, "HELLO\n");
}

#[test]
fn chain_in_a_procedure_and_in_a_function_body_runs_the_second_program() {
    let dir = test_dir("routines");
    let path = second_program(&dir);
    let (result, output) = run(&[
        "10 PROCgo".to_string(),
        "20 END".to_string(),
        "30 DEF PROCgo".to_string(),
        format!("40 CHAIN \"{}\"", path),
        "50 ENDPROC".to_string(),
    ]);
    assert_eq!(result, Ok(()));
    assert_eq!(output, "SECOND\n");

    let (result, output) = run(&[
        "10 X=FNgo".to_string(),
        "20 END".to_string(),
        "30 DEF FNgo".to_string(),
        format!("40 CHAIN \"{}\"", path),
        "50 =1".to_string(),
    ]);
    assert_eq!(result, Ok(()));
    assert_eq!(output, "SECOND\n");
}

#[test]
fn tokens_after_the_file_name_are_a_syntax_error() {
    let (result, _) = run(&["10 CHAIN \"a\" \"b\"".to_string()]);
    assert_eq!(
        result,
        Err("Syntax error at line 10: Unexpected \"b\" after expression".to_string())
    );
}

#[test]
fn chain_with_no_file_name_is_a_syntax_error() {
    let (result, _) = run(&["10 CHAIN".to_string()]);
    assert_eq!(
        result,
        Err("Syntax error at line 10: Expected expression".to_string())
    );
}

#[test]
fn a_lower_case_variable_chain_still_works() {
    let (result, output) = run(&[
        "10 chain=5: chain$=\"A\"".to_string(),
        "20 PRINT ;chain;chain$".to_string(),
    ]);
    assert_eq!(result, Ok(()));
    assert_eq!(output, "5A\n");
}

#[test]
fn the_binary_chains_from_a_program_and_from_a_typed_line() {
    let dir = test_dir("binary");
    second_program(&dir);
    write_program(
        &dir,
        "first.bbas",
        &["10 PRINT \"FIRST\"", "20 CHAIN \"second\""],
    );
    let (_, output) = run_in_dir(
        &dir,
        &[
            "10 PRINT \"ONE\"",
            "20 CHAIN \"first\"",
            "RUN",
            "PRINT \"TYPED\": CHAIN \"second\"",
            "LIST",
            "EXIT",
        ],
    );
    assert!(output.contains("ONE\nFIRST\nSECOND\n"), "{}", output);
    assert!(output.contains("TYPED\nSECOND\n"), "{}", output);
    // The chained program is the program in memory now
    assert!(output.contains("10 PRINT \"SECOND\""), "{}", output);
}

/// The rows of the screen of the app, with no spaces at the end.
fn screen_rows(app: &App) -> Vec<String> {
    let mut terminal = Terminal::new(TestBackend::new(80, 24)).expect("test terminal");
    terminal.draw(|frame| app.draw(frame)).expect("draw");
    let buffer = terminal.backend().buffer();
    (0..buffer.area.height)
        .map(|row| {
            (0..buffer.area.width)
                .map(|x| buffer[(x, row)].symbol())
                .collect::<String>()
                .trim_end()
                .to_string()
        })
        .collect()
}

#[test]
fn in_the_ide_chain_runs_the_second_program_and_the_editor_text_stays() {
    let dir = test_dir("ide");
    let path = second_program(&dir);
    let text = format!("10 PRINT \"FIRST\"\n20 CHAIN \"{}\"", path);
    let mut app = App::new(None);
    app.paste(&text);
    app.key(KeyEvent::new(KeyCode::Char('r'), KeyModifiers::CONTROL));
    assert!(
        app.wait_for_run(Duration::from_secs(5)),
        "the run did not end"
    );
    let screen = screen_rows(&app);
    assert!(
        screen.windows(2).any(|rows| rows == ["FIRST", "SECOND"]),
        "{:?}",
        screen
    );
    assert_eq!(
        app.document().lines(),
        ["10 PRINT \"FIRST\"", &format!("20 CHAIN \"{}\"", path)]
    );
}

#[test]
fn the_prompt_chain_evaluates_its_expression() {
    // R1: the typed CHAIN is the statement, not a command with text
    let dir = test_dir("prompt_expression");
    second_program(&dir);
    write_program(&dir, "ab.bbas", &["10 PRINT \"AB\""]);
    let (_, output) = run_in_dir(
        &dir,
        &[
            "F$=\"second\"",
            "CHAIN F$",
            "CHAIN \"a\"+\"b\"",
            "chain \"second\"",
            "EXIT",
        ],
    );
    assert!(!output.contains("Error"), "{}", output);
    assert_eq!(output.matches("SECOND\n").count(), 2, "{}", output);
    assert!(output.contains("AB\n"), "{}", output);
}

#[test]
fn the_prompt_chain_with_a_statement_after_it_loads_the_named_file() {
    // R1: the colon ends the expression, as in a program line
    let dir = test_dir("prompt_colon");
    second_program(&dir);
    let (_, output) = run_in_dir(&dir, &["CHAIN \"second\":PRINT \"AFTER\"", "EXIT"]);
    assert!(output.contains("SECOND\n"), "{}", output);
    assert!(!output.contains("AFTER"), "{}", output);
    assert!(!output.contains("Error"), "{}", output);
}

#[test]
fn the_prompt_chain_and_the_program_chain_give_file_not_found() {
    // R2
    let dir = test_dir("prompt_missing");
    let (_, output) = run_in_dir(
        &dir,
        &["CHAIN \"nosuch\"", "10 CHAIN \"nosuch\"", "RUN", "EXIT"],
    );
    assert!(
        output.contains("Error: File not found: nosuch.bbas\n"),
        "{}",
        output
    );
    assert!(
        output.contains("Error: File not found: nosuch.bbas at line 10\n"),
        "{}",
        output
    );
    assert!(!output.contains("Failed to read file"), "{}", output);
}

#[test]
fn a_bad_line_in_the_chained_file_tells_its_place_in_the_chained_file() {
    // R3
    let dir = test_dir("bad_line");
    let path = write_program(
        &dir,
        "bad.bbas",
        &["10 PRINT 1", "20 PRINT 2", "PRINT 3", "70000 PRINT 4"],
    );
    let (result, output) = run(&[
        "10 PRINT \"FIRST\"".to_string(),
        format!("20 CHAIN \"{}\"", path),
    ]);
    assert_eq!(output, "FIRST\n");
    assert_eq!(
        result,
        Err(
            "Syntax error at line 20: Bad line 3 in the chained file: no line number: PRINT 3"
                .to_string()
        )
    );

    let path = write_program(&dir, "range.bbas", &["10 PRINT 1", "70000 PRINT 4"]);
    let (result, _) = run(&[format!("20 CHAIN \"{}\"", path)]);
    assert_eq!(
        result,
        Err(
            "Syntax error at line 20: Bad line 2 in the chained file: Line number out of range"
                .to_string()
        )
    );
}

#[test]
fn an_empty_file_name_gives_the_error_of_the_prompt() {
    // R4: the same text as LOAD "" at the prompt
    let (result, _) = run(&["10 CHAIN \"\"".to_string()]);
    assert_eq!(
        result,
        Err("Syntax error at line 10: Filename cannot be empty".to_string())
    );
    let (result, output) = run(&[
        "10 ON ERROR PRINT \"CAUGHT \";ERR: END".to_string(),
        "20 CHAIN \"\"".to_string(),
    ]);
    assert_eq!(result, Ok(()));
    assert_eq!(output, "CAUGHT 16\n");

    let dir = test_dir("empty_name");
    let (_, output) = run_in_dir(&dir, &["LOAD \"\"", "CHAIN \"\"", "EXIT"]);
    assert!(
        output.contains("Error: Filename cannot be empty\n"),
        "{}",
        output
    );
    assert!(
        output.contains("Error: Syntax error: Filename cannot be empty\n"),
        "{}",
        output
    );
}
