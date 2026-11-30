//! Issue #236: the list of suggestions in the edit mode of the IDE. The list
//! shows the keywords that start with the word in progress. Tab accepts the
//! selected keyword, and Enter accepts it only after an Up or Down key.
//! The key tests call `App::key`. The screen tests use the test backend of
//! ratatui.

use bbc_basic_interpreter::ui::{App, Mode};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::Terminal;

fn press(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn type_text(app: &mut App, text: &str) {
    for c in text.chars() {
        app.key(press(KeyCode::Char(c)));
    }
}

fn app_with(text: &str) -> App {
    let mut app = App::new(None);
    type_text(&mut app, text);
    app
}

fn lines(app: &App) -> Vec<String> {
    app.document().lines().to_vec()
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

/// The rows of the screen that hold a list row with this name and tag.
fn list_rows(buffer: &Buffer, name: &str, tag: &str) -> Vec<u16> {
    (0..buffer.area.height)
        .filter(|&row| {
            let text = row_text(buffer, row);
            text.split_whitespace()
                .collect::<Vec<_>>()
                .windows(2)
                .any(|pair| pair == [name, tag])
        })
        .collect()
}

/// True if the list of suggestions shows on an 80 by 24 screen.
fn shows_list(app: &App) -> bool {
    let (buffer, _) = draw(app, 80, 24);
    (0..buffer.area.height).any(|row| {
        let text = row_text(&buffer, row);
        text.contains(" stmt") || text.contains(" fn") || text.contains(" val")
    })
}

#[test]
fn typed_pri_shows_print_in_a_list_below_the_cursor() {
    let app = app_with("10 PRI");
    let (buffer, cursor) = draw(&app, 80, 24);
    let rows = list_rows(&buffer, "PRINT", "stmt");
    assert_eq!(rows.len(), 1, "one list row with PRINT");
    assert_eq!(rows[0], cursor.1 + 1, "the first row is below the cursor");
    let text_x = row_text(&buffer, cursor.1).find("PRI").expect("the text") as u16;
    assert_eq!(cursor.0, text_x + 3, "the cursor stays after the text");
}

#[test]
fn tab_accepts_the_selected_keyword() {
    let mut app = app_with("10 PRI");
    app.key(press(KeyCode::Tab));
    assert_eq!(lines(&app)[0], "10 PRINT");
    assert_eq!(app.cursor(), (0, 8));
    assert_eq!(
        app.mode(),
        Mode::Edit,
        "Tab with a list does not change the mode"
    );
    assert!(!shows_list(&app), "the list closes after the accept");
}

#[test]
fn tab_accepts_in_upper_case_for_a_lower_case_word() {
    let mut app = app_with("10 pri");
    app.key(press(KeyCode::Tab));
    assert_eq!(lines(&app)[0], "10 PRINT");
}

#[test]
fn enter_with_no_move_gives_a_new_line_and_no_accept() {
    let mut app = app_with("10 X = CO");
    assert!(shows_list(&app));
    app.key(press(KeyCode::Enter));
    assert_eq!(lines(&app), vec!["10 X = CO", "20 "]);
}

#[test]
fn enter_after_down_accepts_the_selected_keyword() {
    let mut app = app_with("10 X = CO");
    app.key(press(KeyCode::Down));
    app.key(press(KeyCode::Enter));
    let text = lines(&app);
    assert_eq!(text.len(), 1, "no new line");
    let name = text[0].strip_prefix("10 X = ").expect("the start stays");
    assert!(
        ["COS", "COUNT", "COLOUR"].contains(&name.trim_end_matches('(')),
        "a name from the list: {}",
        name
    );
    assert_eq!(app.cursor(), (0, text[0].chars().count()));
}

#[test]
fn up_and_down_move_the_selection_and_not_the_cursor() {
    let mut app = app_with("10 X = CO");
    app.key(press(KeyCode::Down));
    app.key(press(KeyCode::Down));
    app.key(press(KeyCode::Up));
    assert_eq!(app.cursor(), (0, 9));
    assert_eq!(lines(&app), vec!["10 X = CO"]);
}

#[test]
fn a_function_with_arguments_gets_a_bracket() {
    let mut app = app_with("10 X$ = LEF");
    app.key(press(KeyCode::Tab));
    assert_eq!(lines(&app)[0], "10 X$ = LEFT$(");
}

#[test]
fn escape_closes_the_list_and_leaves_the_text() {
    let mut app = app_with("10 PRI");
    app.key(press(KeyCode::Esc));
    assert!(!shows_list(&app));
    assert_eq!(lines(&app), vec!["10 PRI"]);
    app.key(press(KeyCode::Tab));
    assert_eq!(app.mode(), Mode::Run, "Tab with no list changes the mode");
}

#[test]
fn tab_with_no_list_changes_the_mode() {
    let mut app = app_with("10 A = 1");
    app.key(press(KeyCode::Tab));
    assert_eq!(app.mode(), Mode::Run);
}

#[test]
fn print_in_full_then_enter_gives_a_new_line() {
    let mut app = app_with("10 PRINT");
    app.key(press(KeyCode::Enter));
    assert_eq!(lines(&app), vec!["10 PRINT", "20 "]);
}

#[test]
fn the_only_match_equal_to_the_word_shows_no_list() {
    let app = app_with("10 PRINT#");
    assert!(!shows_list(&app));
}

#[test]
fn a_word_equal_to_the_first_name_closes_the_list_and_tab_changes_the_mode() {
    let mut app = app_with("10 EN");
    assert!(shows_list(&app));
    type_text(&mut app, "D");
    assert!(!shows_list(&app), "END is complete");
    app.key(press(KeyCode::Tab));
    assert_eq!(app.mode(), Mode::Run);
    assert_eq!(lines(&app), vec!["10 END"]);
}

#[test]
fn a_typed_character_filters_the_list_again() {
    let mut app = app_with("10 X = CO");
    type_text(&mut app, "U");
    let (buffer, _) = draw(&app, 80, 24);
    assert_eq!(list_rows(&buffer, "COUNT", "val").len(), 1);
    assert!(list_rows(&buffer, "COS", "fn").is_empty());
    assert!(list_rows(&buffer, "COLOUR", "stmt").is_empty());
}

#[test]
fn a_typed_space_closes_the_list() {
    let mut app = app_with("10 PRI");
    type_text(&mut app, " ");
    assert!(!shows_list(&app));
}

#[test]
fn left_closes_the_list_and_moves_the_cursor() {
    let mut app = app_with("10 PRI");
    app.key(press(KeyCode::Left));
    assert!(!shows_list(&app));
    assert_eq!(app.cursor(), (0, 5));
}

#[test]
fn one_letter_shows_no_list() {
    let app = app_with("10 P");
    assert!(!shows_list(&app));
}

#[test]
fn ctrl_space_opens_the_list_with_no_word() {
    let mut app = app_with("10 ");
    assert!(!shows_list(&app));
    app.key(KeyEvent::new(KeyCode::Char(' '), KeyModifiers::CONTROL));
    assert!(shows_list(&app));
    assert_eq!(lines(&app), vec!["10 "], "Ctrl-Space puts no space");
}

#[test]
fn ctrl_space_as_a_nul_character_opens_the_list() {
    let mut app = app_with("10 P");
    app.key(press(KeyCode::Null));
    assert!(shows_list(&app));
    app.key(press(KeyCode::Tab));
    assert!(lines(&app)[0].starts_with("10 P"));
    assert_eq!(app.mode(), Mode::Edit);
}

#[test]
fn no_list_in_a_string() {
    let app = app_with("10 PRINT \"PRI");
    assert!(!shows_list(&app));
}

#[test]
fn no_list_in_a_rem() {
    let app = app_with("10 REM PRI");
    assert!(!shows_list(&app));
}

#[test]
fn the_list_is_above_the_cursor_on_the_last_row_of_the_pane() {
    let mut app = App::new(None);
    for _ in 0..30 {
        type_text(&mut app, "A=1");
        app.key(press(KeyCode::Enter));
    }
    type_text(&mut app, "PRI");
    let (buffer, cursor) = draw(&app, 80, 24);
    let below = row_text(&buffer, cursor.1 + 1);
    assert!(
        !below.contains("PRINT"),
        "no list row below the cursor: {}",
        below
    );
    let rows = list_rows(&buffer, "PRINT", "stmt");
    assert_eq!(rows.len(), 1, "one list row with PRINT");
    assert!(rows[0] < cursor.1, "the list is above the cursor");
    let detail = row_text(&buffer, cursor.1 - 1);
    assert!(
        detail.contains("PRINT"),
        "the line of the form is directly above the cursor: {}",
        detail
    );
}

#[test]
fn the_help_shows_the_keys_of_the_list() {
    let mut app = App::new(None);
    app.key(press(KeyCode::F(1)));
    let (buffer, _) = draw(&app, 80, 24);
    let screen: Vec<String> = (0..buffer.area.height)
        .map(|row| row_text(&buffer, row))
        .collect();
    let has = |key: &str, action: &str| {
        screen.iter().any(|row| {
            row.split(key)
                .skip(1)
                .any(|rest| rest.starts_with(' ') && rest.trim_start().starts_with(action))
        })
    };
    assert!(has("Ctrl-Spc", "suggestions"), "{:#?}", screen);
    assert!(has("Tab", "use suggestion"), "{:#?}", screen);
}
