//! Issue #238: the code helper suggests the procedures, the functions and the
//! variables of the program. The scan tests call `program_names::scan`. The
//! key tests call `App::key` and use the test backend of ratatui.

use bbc_basic_interpreter::ui::assist::complete::{Item, Suggestions, TYPED};
use bbc_basic_interpreter::ui::assist::program_names::{scan, Def, ProgramNames};
use bbc_basic_interpreter::ui::App;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::style::Modifier;
use ratatui::Terminal;
use std::time::{Duration, Instant};

fn scan_of(lines: &[&str]) -> ProgramNames {
    let lines: Vec<String> = lines.iter().map(|line| line.to_string()).collect();
    scan(&lines)
}

fn def(name: &str, args: &[&str]) -> Def {
    Def {
        name: name.to_string(),
        args: args.iter().map(|arg| arg.to_string()).collect(),
    }
}

// The scan

#[test]
fn a_def_with_arguments_gives_its_argument_names() {
    let names = scan_of(&["10 DEF PROCdraw(x, y)", "20 DEF FNarea(w%, h%) = w% * h%"]);
    assert_eq!(names.procs, vec![def("PROCdraw", &["x", "y"])]);
    assert_eq!(names.fns, vec![def("FNarea", &["w%", "h%"])]);
}

#[test]
fn a_def_with_no_arguments_has_no_argument_names() {
    let names = scan_of(&["10 DEF PROCinit", "20 DEF FNzero = 0"]);
    assert_eq!(names.procs, vec![def("PROCinit", &[])]);
    assert_eq!(names.fns, vec![def("FNzero", &[])]);
}

#[test]
fn the_arguments_of_a_def_are_variables() {
    let names = scan_of(&["10 DEF PROCdraw(x, y$, RETURN z%)"]);
    assert_eq!(names.procs, vec![def("PROCdraw", &["x", "y$", "z%"])]);
    assert_eq!(names.vars, ["x", "y$", "z%"]);
}

#[test]
fn a_def_in_a_string_or_a_rem_or_data_gives_no_name() {
    let names = scan_of(&[
        "10 PRINT \"DEF PROCfake\"",
        "20 REM DEF PROCold(a)",
        "30 DATA DEF PROCdata, b = 1",
        "40 *DEF PROCstar",
    ]);
    assert_eq!(names, ProgramNames::default());
}

#[test]
fn a_name_used_before_its_def_is_found() {
    let names = scan_of(&[
        "10 PROCdraw(1, 2)",
        "20 END",
        "30 DEF PROCdraw(x, y)",
        "40 ENDPROC",
    ]);
    assert_eq!(names.procs, vec![def("PROCdraw", &["x", "y"])]);
}

#[test]
fn assignment_targets_are_variables() {
    let names = scan_of(&[
        "10 count% = 1",
        "20 LET name$ = \"Ann\"",
        "30 total += count%",
        "40 IF count% > 0 THEN flag = TRUE ELSE flag = FALSE",
        "50 a = 1: b = 2",
        "60 PRINT c",
    ]);
    assert_eq!(names.vars, ["a", "b", "count%", "flag", "name$", "total"]);
}

#[test]
fn a_keyword_assignment_is_no_variable() {
    let names = scan_of(&["10 TIME = 0", "20 HIMEM = HIMEM - 100"]);
    assert!(names.vars.is_empty(), "{:?}", names.vars);
}

#[test]
fn an_array_and_a_structure_keep_their_bracket() {
    let names = scan_of(&["10 DIM grid(10, 10), name$(5), point{x, y}, block% 100"]);
    assert_eq!(names.vars, ["block%", "grid(", "name$(", "point{"]);
}

#[test]
fn for_local_input_and_read_give_variables() {
    let names = scan_of(&[
        "10 FOR i% = 1 TO 10",
        "20 LOCAL t, s$, list()",
        "30 INPUT \"Name\", who$, age",
        "40 READ colour%, shade",
        "50 NEXT",
    ]);
    assert_eq!(
        names.vars,
        ["age", "colour%", "i%", "list(", "s$", "shade", "t", "who$"]
    );
}

#[test]
fn the_names_are_sorted_with_no_duplicates() {
    let names = scan_of(&[
        "10 b = 1",
        "20 a = 2",
        "30 b = 3",
        "40 DEF PROCz",
        "50 DEF PROCz",
    ]);
    assert_eq!(names.vars, ["a", "b"]);
    assert_eq!(names.procs, vec![def("PROCz", &[])]);
}

#[test]
fn the_scan_of_2000_lines_is_fast() {
    let lines: Vec<String> = (0..2000)
        .map(|n| match n % 4 {
            0 => format!("{} DEF PROCdraw{}(x, y, colour%)", n * 10 + 10, n),
            1 => format!(
                "{} count{}% = count{}% + 1: PRINT \"Total\"; count%",
                n * 10 + 10,
                n,
                n
            ),
            2 => format!("{} FOR i% = 1 TO 10: DIM grid{}(10): NEXT", n * 10 + 10, n),
            _ => format!("{} REM a comment with DEF PROCnot and x = 1", n * 10 + 10),
        })
        .collect();
    // The best of a few runs, so that a busy machine gives no false failure
    let best = (0..5)
        .map(|_| {
            let start = Instant::now();
            let names = scan(&lines);
            let took = start.elapsed();
            assert_eq!(names.procs.len(), 500);
            took
        })
        .min()
        .expect("a time");
    let limit = if cfg!(debug_assertions) {
        Duration::from_millis(50)
    } else {
        Duration::from_millis(5)
    };
    assert!(best < limit, "the scan took {:?}", best);
}

// The order of the list

/// The selected item of the list for the cursor at the end of `line`.
fn first_item(line: &str, names: &ProgramNames) -> Item {
    Suggestions::open_with_names(line, line.chars().count(), TYPED, names)
        .expect("a list")
        .selected()
        .clone()
}

#[test]
fn keywords_come_first_at_a_statement_start_and_variables_in_an_expression() {
    let names = scan_of(&["10 count% = 1"]);
    assert_eq!(first_item("20 co", &names).tag(), "stmt");
    assert_eq!(
        first_item("20 X = co", &names),
        Item::Var("count%".to_string())
    );
    assert_eq!(
        first_item("20 X = CO", &names),
        Item::Var("count%".to_string()),
        "no attention to case"
    );
}

#[test]
fn a_complete_keyword_shows_no_list_also_with_a_matching_variable() {
    let names = scan_of(&["10 cost = 1"]);
    assert!(Suggestions::open_with_names("20 X = COS", 10, TYPED, &names).is_none());
}

// The key tests

fn press(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn type_text(app: &mut App, text: &str) {
    for c in text.chars() {
        app.key(press(KeyCode::Char(c)));
    }
}

/// An app with the lines of `program`, and then `text` on the next line.
fn app_after(program: &[&str], text: &str) -> App {
    let mut app = App::new(None);
    for line in program {
        type_text(&mut app, line);
        // Escape closes a list that the typed text can open
        app.key(press(KeyCode::Esc));
        app.key(press(KeyCode::Enter));
    }
    type_text(&mut app, text);
    app
}

fn draw(app: &App) -> Buffer {
    let mut terminal = Terminal::new(TestBackend::new(80, 24)).expect("test terminal");
    terminal.draw(|frame| app.draw(frame)).expect("draw");
    terminal.backend().buffer().clone()
}

fn row_text(buffer: &Buffer, row: u16) -> String {
    (0..buffer.area.width)
        .map(|x| buffer[(x, row)].symbol())
        .collect()
}

fn rows_with(buffer: &Buffer, text: &str) -> Vec<u16> {
    (0..buffer.area.height)
        .filter(|&row| row_text(buffer, row).contains(text))
        .collect()
}

/// The rows of the screen that hold a list row with this name and tag.
fn list_rows(buffer: &Buffer, name: &str, tag: &str) -> Vec<u16> {
    (0..buffer.area.height)
        .filter(|&row| {
            row_text(buffer, row)
                .split_whitespace()
                .collect::<Vec<_>>()
                .windows(2)
                .any(|pair| pair == [name, tag])
        })
        .collect()
}

/// The text of the reversed cells in the one row that contains `text`.
fn reversed_in_row_with(buffer: &Buffer, text: &str) -> String {
    let rows = rows_with(buffer, text);
    assert_eq!(rows.len(), 1, "one row with {:?}", text);
    (0..buffer.area.width)
        .map(|x| &buffer[(x, rows[0])])
        .filter(|cell| cell.modifier.contains(Modifier::REVERSED))
        .map(|cell| cell.symbol())
        .collect()
}

// No space after the comma: only the syntax line holds "PROCdraw(x, y)"
const DRAW_PROGRAM: &[&str] = &["10 DEF PROCdraw(x,y)", "20 ENDPROC"];

#[test]
fn a_typed_proc_name_shows_the_procedures_of_the_program() {
    let app = app_after(DRAW_PROGRAM, "PROCdr");
    let buffer = draw(&app);
    assert_eq!(list_rows(&buffer, "PROCdraw", "proc").len(), 1);
}

#[test]
fn tab_gives_the_procedure_and_the_syntax_line_shows_its_arguments() {
    let mut app = app_after(DRAW_PROGRAM, "PROCdr");
    app.key(press(KeyCode::Tab));
    assert!(app.document().lines()[2].ends_with(" PROCdraw("));
    let buffer = draw(&app);
    assert_eq!(reversed_in_row_with(&buffer, "PROCdraw(x, y)"), "x");
    type_text(&mut app, "1,");
    let buffer = draw(&app);
    assert_eq!(reversed_in_row_with(&buffer, "PROCdraw(x, y)"), "y");
}

#[test]
fn a_typed_variable_name_shows_the_variable_and_tab_accepts_it() {
    let mut app = app_after(&["10 count% = 1"], "PRINT cou");
    let buffer = draw(&app);
    assert_eq!(list_rows(&buffer, "count%", "var").len(), 1);
    app.key(press(KeyCode::Tab));
    assert!(
        app.document().lines()[1].ends_with(" PRINT count%"),
        "{:?}",
        app.document().lines()
    );
}

#[test]
fn a_function_of_the_program_shows_in_an_expression() {
    let mut app = app_after(&["10 DEF FNarea(w,h) = w * h"], "X = FNar");
    let buffer = draw(&app);
    assert_eq!(list_rows(&buffer, "FNarea", "fn").len(), 1);
    app.key(press(KeyCode::Tab));
    assert!(app.document().lines()[1].ends_with(" X = FNarea("));
    let buffer = draw(&app);
    assert_eq!(reversed_in_row_with(&buffer, "FNarea(w, h)"), "w");
}

#[test]
fn a_new_variable_does_not_suggest_itself() {
    let app = app_after(&[], "10 total = 1: tot");
    let buffer = draw(&app);
    assert!(
        list_rows(&buffer, "total", "var").len() == 1,
        "the variable of the line shows"
    );
    // The scan finds `nam` in the line in work, but it is the word itself
    let app = app_after(&["10 name = 1"], "INPUT nam");
    let buffer = draw(&app);
    assert_eq!(list_rows(&buffer, "name", "var").len(), 1);
    assert!(
        list_rows(&buffer, "nam", "var").is_empty(),
        "no row for itself"
    );
}
