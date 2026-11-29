//! Issue #230: in the IDE, a program with a line that does not parse runs
//! as at the prompt (issue #228). The lines before the bad line run, and the
//! syntax error shows when the run gets to it. The editor keeps its mark on
//! the bad line.

use bbc_basic_interpreter::ui::{App, Mode};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::Terminal;
use std::time::Duration;

/// The time limit for a run that must end.
const LIMIT: Duration = Duration::from_secs(5);

/// The error of the bad line 20 in these tests
const LINE_20_ERROR: &str = "Syntax error at line 20: Unexpected 3 after expression";

fn press(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn ctrl(letter: char) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(letter), KeyModifiers::CONTROL)
}

fn type_text(app: &mut App, text: &str) {
    for c in text.chars() {
        app.key(press(KeyCode::Char(c)));
    }
}

/// An app with the program text in the editor.
fn app_with(text: &str) -> App {
    let mut app = App::new(None);
    app.paste(text);
    app
}

/// The rows of the pane with no spaces at the end, from the first prompt
/// line, with no empty rows at the end.
fn pane_rows(app: &App) -> Vec<String> {
    let mut terminal = Terminal::new(TestBackend::new(80, 24)).expect("test terminal");
    terminal.draw(|frame| app.draw(frame)).expect("draw");
    let buffer: Buffer = terminal.backend().buffer().clone();
    let mut rows: Vec<String> = (1..buffer.area.height - 1)
        .map(|row| {
            (0..buffer.area.width)
                .map(|x| buffer[(x, row)].symbol())
                .collect::<String>()
                .trim_end()
                .to_string()
        })
        .skip_while(|row| !row.starts_with('>'))
        .collect();
    while rows.last().is_some_and(String::is_empty) {
        rows.pop();
    }
    rows
}

/// Press Ctrl-R and wait for the end of the run.
fn run(app: &mut App) {
    app.key(ctrl('r'));
    assert!(app.wait_for_run(LIMIT), "the run did not end");
}

#[test]
fn a_program_with_a_bad_line_after_end_runs() {
    let mut app = app_with("10 PRINT \"A\"\n20 END\n30 X = 2 3");
    run(&mut app);

    assert_eq!(app.mode(), Mode::Run);
    assert_eq!(pane_rows(&app), ["> RUN", "A", ">"]);
}

#[test]
fn a_bad_line_in_the_middle_runs_the_lines_before_it_and_shows_the_error() {
    let mut app = app_with("10 PRINT \"A\"\n20 X = 2 3\n30 PRINT \"B\"");
    run(&mut app);

    assert_eq!(app.mode(), Mode::Run);
    assert_eq!(
        pane_rows(&app),
        ["> RUN", "A", &format!("Error: {}", LINE_20_ERROR), ">"]
    );
}

#[test]
fn enter_on_the_empty_prompt_after_the_syntax_error_goes_to_the_bad_line() {
    let mut app = app_with("10 PRINT \"A\"\n20 X = 2 3\n30 PRINT \"B\"");
    run(&mut app);
    app.key(press(KeyCode::Enter));
    assert!(app.wait_for_run(LIMIT));

    assert_eq!(app.mode(), Mode::Edit);
    assert_eq!(app.cursor().0, 1);
}

#[test]
fn on_error_in_the_ide_catches_the_syntax_error_with_err_16() {
    let mut app = app_with("10 ON ERROR PRINT ;ERR;\" \";ERL:END\n20 X = 2 3");
    run(&mut app);

    assert_eq!(pane_rows(&app), ["> RUN", "16 20", ">"]);
}

#[test]
fn the_editor_keeps_the_mark_on_the_bad_line_after_the_run() {
    let mut app = app_with("10 PRINT \"A\"\n20 X = 2 3\n30 END");
    run(&mut app);
    app.key(press(KeyCode::Tab));
    app.key(press(KeyCode::Tab));

    let marks = app.marks();
    assert_eq!(marks.len(), 1);
    assert_eq!(marks[0].index, 1);
    assert_eq!(marks[0].message, LINE_20_ERROR);
}

#[test]
fn a_bad_case_line_stops_the_run_before_the_first_line() {
    let mut app = app_with("10 PRINT \"A\"\n20 CASE 1 OF\n30 WHEN 1 2:PRINT \"W\"\n40 ENDCASE");
    run(&mut app);

    assert_eq!(
        pane_rows(&app),
        [
            "> RUN",
            "Error: Syntax error at line 30: Unexpected 2 after expression",
            ">"
        ]
    );
}

#[test]
fn a_typed_line_runs_with_a_bad_line_in_the_text() {
    let mut app = app_with("10 PRINT \"A\"\n20 X = 2 3");
    app.key(press(KeyCode::Tab));
    type_text(&mut app, "PRINT \"T\"");
    app.key(press(KeyCode::Enter));
    assert!(app.wait_for_run(LIMIT));

    assert_eq!(app.mode(), Mode::Run);
    assert_eq!(pane_rows(&app), ["> PRINT \"T\"", "T", ">"]);
}

#[test]
fn ctrl_r_with_a_line_that_has_no_number_still_does_not_run() {
    let mut app = app_with("10 PRINT 1\nPRINT 2\n30 END");
    app.key(press(KeyCode::Tab));
    app.key(ctrl('r'));

    assert_eq!(app.mode(), Mode::Edit);
    assert_eq!(app.cursor().0, 1);
    assert!(!app.is_running());
    assert_eq!(app.message(), "No line number");
}
