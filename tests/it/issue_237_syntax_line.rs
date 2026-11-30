//! Issue #237: the syntax line of the code helper. When the cursor is in the
//! values of a statement or a function, the forms of its catalogue entry show
//! near the cursor, with the current value highlighted. The pure tests call
//! `signature::help`. The screen tests call `App::key` and use the test
//! backend of ratatui.

use bbc_basic_interpreter::ui::assist::signature::{help, Signature};
use bbc_basic_interpreter::ui::App;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::style::Modifier;
use ratatui::Terminal;

/// The syntax line for the cursor at the end of `line`.
fn help_at_end(line: &str) -> Option<Signature> {
    help(line, line.chars().count())
}

/// The highlighted text of each form that shows, or `None` for a form with
/// no highlight.
fn highlights(signature: &Signature) -> Vec<(&'static str, Option<String>)> {
    signature
        .forms
        .iter()
        .map(|form| {
            let text = form.current.clone().map(|range| {
                form.syntax
                    .chars()
                    .skip(range.start)
                    .take(range.len())
                    .collect()
            });
            (form.syntax, text)
        })
        .collect()
}

#[test]
fn mid_highlights_start_after_the_first_comma() {
    let signature = help_at_end("10 A$ = MID$(B$, ").expect("a syntax line");
    assert_eq!(signature.entry.name, "MID$");
    assert_eq!(
        highlights(&signature),
        vec![("MID$(string$, start [, length])", Some("start".to_string()))]
    );
}

#[test]
fn instr_highlights_the_optional_third_argument() {
    let signature = help_at_end("10 X = INSTR(A$, B$, ").expect("a syntax line");
    assert_eq!(
        highlights(&signature),
        vec![("INSTR(string$, find$ [, start])", Some("start".to_string()))]
    );
}

#[test]
fn no_line_after_the_bracket_of_a_function() {
    assert!(help_at_end("10 PRINT LEFT$(A$, 2) ").is_none());
}

#[test]
fn circle_highlights_y_after_the_first_comma() {
    let signature = help_at_end("10 CIRCLE 10, ").expect("a syntax line");
    assert_eq!(
        highlights(&signature),
        vec![("CIRCLE [FILL] x, y, radius", Some("y".to_string()))]
    );
}

#[test]
fn circle_fill_highlights_x_first() {
    let signature = help_at_end("10 CIRCLE FILL ").expect("a syntax line");
    assert_eq!(
        highlights(&signature),
        vec![("CIRCLE [FILL] x, y, radius", Some("x".to_string()))]
    );
}

#[test]
fn no_line_for_an_array() {
    assert!(help_at_end("10 A(1, ").is_none());
}

#[test]
fn no_line_in_a_string() {
    assert!(help_at_end("10 PRINT \"MID$(").is_none());
}

#[test]
fn no_line_after_a_colon() {
    assert!(help_at_end("10 MOVE 1, 2: ").is_none());
}

#[test]
fn no_line_for_a_form_with_no_arguments() {
    assert!(help_at_end("10 PRINT ").is_none());
}

#[test]
fn too_many_commas_show_the_longest_form_with_no_highlight() {
    let signature = help_at_end("10 MOVE 1, 2, ").expect("a syntax line");
    assert_eq!(highlights(&signature), vec![("MOVE x, y", None)]);
}

#[test]
fn the_cursor_in_the_middle_of_the_line_gives_the_call_at_the_cursor() {
    let line = "10 A$ = MID$(B$, 2)";
    let col = line.find("2)").expect("the 2");
    let signature = help(line, col).expect("a syntax line");
    assert_eq!(signature.forms[0].current, Some(14..19));
}

// The screen tests

fn press(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn type_text(app: &mut App, text: &str) {
    for c in text.chars() {
        app.key(press(KeyCode::Char(c)));
    }
}

/// An app with `before` lines of `A=1`, and then `text` on the next line.
fn app_after(before: usize, text: &str) -> App {
    let mut app = App::new(None);
    for _ in 0..before {
        type_text(&mut app, "A=1");
        app.key(press(KeyCode::Enter));
    }
    type_text(&mut app, text);
    app
}

fn draw(app: &App, width: u16, height: u16) -> (Buffer, (u16, u16)) {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).expect("test terminal");
    terminal.draw(|frame| app.draw(frame)).expect("draw");
    let cursor = terminal.get_cursor_position().expect("cursor");
    (terminal.backend().buffer().clone(), (cursor.x, cursor.y))
}

fn row_text(buffer: &Buffer, row: u16) -> String {
    (0..buffer.area.width)
        .map(|x| buffer[(x, row)].symbol())
        .collect()
}

/// The rows of the screen that contain `text`.
fn rows_with(buffer: &Buffer, text: &str) -> Vec<u16> {
    (0..buffer.area.height)
        .filter(|&row| row_text(buffer, row).contains(text))
        .collect()
}

/// The text of the reversed cells in the row that contains `text`.
fn reversed_in_row_with(buffer: &Buffer, text: &str) -> String {
    let rows = rows_with(buffer, text);
    assert_eq!(rows.len(), 1, "one row with {:?}", text);
    (0..buffer.area.width)
        .map(|x| &buffer[(x, rows[0])])
        .filter(|cell| cell.modifier.contains(Modifier::REVERSED))
        .map(|cell| cell.symbol())
        .collect()
}

const MID_FORM: &str = "MID$(string$, start [, length])";
const MID_SUMMARY: &str = "Characters from the middle of a string";

#[test]
fn the_line_shows_above_the_cursor() {
    let app = app_after(3, "A$ = MID$(B$, ");
    let (buffer, cursor) = draw(&app, 80, 24);
    assert_eq!(rows_with(&buffer, MID_FORM), vec![cursor.1 - 2]);
    assert_eq!(rows_with(&buffer, MID_SUMMARY), vec![cursor.1 - 1]);
    assert_eq!(reversed_in_row_with(&buffer, MID_FORM), "start");
    let text_x = row_text(&buffer, cursor.1).find("A$ =").expect("the text") as u16;
    assert_eq!(cursor.0, text_x + 14, "the cursor stays after the text");
}

#[test]
fn the_line_shows_below_the_cursor_on_the_first_row_of_the_pane() {
    let app = app_after(0, "10 A$ = MID$(B$, ");
    let (buffer, cursor) = draw(&app, 80, 24);
    assert_eq!(rows_with(&buffer, MID_FORM), vec![cursor.1 + 1]);
    assert_eq!(rows_with(&buffer, MID_SUMMARY), vec![cursor.1 + 2]);
}

#[test]
fn a_typed_comma_moves_the_highlight() {
    let mut app = app_after(3, "X = INSTR(A$");
    let (buffer, _) = draw(&app, 80, 24);
    assert_eq!(reversed_in_row_with(&buffer, "INSTR(string$"), "string$");
    type_text(&mut app, ",");
    let (buffer, _) = draw(&app, 80, 24);
    assert_eq!(reversed_in_row_with(&buffer, "INSTR(string$"), "find$");
}

#[test]
fn escape_hides_the_line_and_a_typed_character_shows_it_again() {
    let mut app = app_after(3, "A$ = MID$(B$");
    app.key(press(KeyCode::Esc));
    let (buffer, _) = draw(&app, 80, 24);
    assert!(rows_with(&buffer, MID_FORM).is_empty(), "Escape hides it");
    assert!(app.document().lines()[3].ends_with("A$ = MID$(B$"));
    type_text(&mut app, ",");
    let (buffer, _) = draw(&app, 80, 24);
    assert_eq!(reversed_in_row_with(&buffer, MID_FORM), "start");
}

#[test]
fn escape_closes_the_list_first_and_then_the_line() {
    let mut app = app_after(3, "A$ = MID$(B$, LE");
    let (buffer, cursor) = draw(&app, 80, 24);
    assert!(
        row_text(&buffer, cursor.1 + 1).contains("LEFT$"),
        "the list is below the cursor"
    );
    assert_eq!(
        rows_with(&buffer, MID_FORM).len(),
        1,
        "the two show together"
    );
    app.key(press(KeyCode::Esc));
    let (buffer, cursor) = draw(&app, 80, 24);
    assert!(!row_text(&buffer, cursor.1 + 1).contains("LEFT$"));
    assert_eq!(rows_with(&buffer, MID_FORM).len(), 1, "the line stays");
    app.key(press(KeyCode::Esc));
    let (buffer, _) = draw(&app, 80, 24);
    assert!(rows_with(&buffer, MID_FORM).is_empty());
}

#[test]
fn on_the_first_row_the_line_shows_below_the_list() {
    let app = app_after(0, "10 A$ = MID$(B$, LE");
    let (buffer, cursor) = draw(&app, 80, 24);
    let list = rows_with(&buffer, " fn");
    assert!(!list.is_empty(), "the list shows");
    assert_eq!(
        list[0],
        cursor.1 + 1,
        "the list is directly below the cursor"
    );
    let form = rows_with(&buffer, MID_FORM);
    assert_eq!(form.len(), 1);
    assert!(
        form[0] > *list.last().expect("a row"),
        "the line is below the list"
    );
}
