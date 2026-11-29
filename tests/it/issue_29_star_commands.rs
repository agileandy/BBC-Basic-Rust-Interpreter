//! Issue #29: the OSCLI statement and the star commands in a program and at
//! the prompt. One table of safe commands (`src/oscli/mod.rs`) runs them. No
//! command starts a process, and no text goes to a shell.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use bbc_basic_interpreter::executor::{Console, Executor, Interrupt};
use bbc_basic_interpreter::program::ProgramStore;
use bbc_basic_interpreter::runner::run_program;
use bbc_basic_interpreter::tokenizer::{detokenize, tokenize};
use bbc_basic_interpreter::ui::App;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::common::{run_binary_read_first, run_in_dir, run_lines, run_with_limit};

/// A new empty directory for one test. The name is unique for the test.
fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("bbc_issue_29_{}_{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temporary directory is made");
    dir
}

/// A directory with one program file, `prog.bas`.
fn dir_with_program(name: &str) -> PathBuf {
    let dir = temp_dir(name);
    fs::write(dir.join("prog.bas"), "10 PRINT 1\n").expect("program file is written");
    dir
}

#[test]
fn oscli_cat_lists_the_program_files() {
    let dir = dir_with_program("oscli_cat");
    let line = format!("10 OSCLI \"CAT \" + \"{}\"", dir.display());
    let (result, output) = run_lines(&[&line]);

    assert_eq!(result, Ok(()));
    assert!(output.contains("prog.bas"), "{}", output);
    assert!(
        output.contains(&format!("Catalog: {}", dir.display())),
        "{}",
        output
    );
}

#[test]
fn a_star_cat_line_lists_the_program_files() {
    let dir = dir_with_program("star_cat");
    let line = format!("10 *CAT {}", dir.display());
    let (result, output) = run_lines(&[&line, "20 PRINT \"after\""]);

    assert_eq!(result, Ok(()));
    assert!(output.contains("prog.bas"), "{}", output);
    assert!(output.ends_with("after\n"), "{}", output);
}

#[test]
fn the_mos_abbreviations_and_letter_case_select_cat() {
    let dir = dir_with_program("abbreviations");
    for command in ["*.", "*C.", "*cat", "* *CAT"] {
        let line = format!("10 {} {}", command, dir.display());
        let (result, output) = run_lines(&[&line]);

        assert_eq!(result, Ok(()), "{}", command);
        assert!(output.contains("prog.bas"), "{}: {}", command, output);
    }
}

#[test]
fn star_fx_15_empties_each_sound_queue() {
    let (result, output) = run_with_limit(&[
        "10 FOR I% = 1 TO 3",
        "20 SOUND 1, -15, 100, 200",
        "30 SOUND 2, -15, 120, 200",
        "40 NEXT",
        "50 PRINT STR$(ADVAL(-6) < 15) \" \" STR$(ADVAL(-7) < 15)",
        "60 *FX 15",
        "70 PRINT STR$(ADVAL(-6)) \" \" STR$(ADVAL(-7))",
    ]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "-1 -1\n15 15\n");
}

#[test]
fn star_fx_21_4_empties_the_queue_of_channel_0_only() {
    let (result, output) = run_with_limit(&[
        "10 FOR I% = 1 TO 3",
        "20 SOUND 0, -15, 4, 200",
        "30 SOUND 1, -15, 100, 200",
        "40 NEXT",
        "50 *FX 21,4",
        "60 PRINT STR$(ADVAL(-5)) \" \" STR$(ADVAL(-6) < 15)",
    ]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "15 -1\n");
}

#[test]
fn star_fx_accepts_a_space_as_the_separator_and_no_space_after_fx() {
    let (result, output) = run_with_limit(&[
        "10 SOUND 3, -15, 100, 200",
        "20 SOUND 3, -15, 100, 200",
        "30 *FX21 7",
        "40 PRINT STR$(ADVAL(-8))",
    ]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "15\n");
}

#[test]
fn star_fx_with_a_known_code_that_has_no_effect_here_does_nothing() {
    let (result, output) = run_lines(&["10 *FX 200,3", "20 *FX 4,1", "30 PRINT \"after\""]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "after\n");
}

#[test]
fn star_fx_with_an_unknown_code_or_a_bad_number_is_a_bad_command() {
    for command in ["*FX 22", "*FX 116", "*FX 163", "*FX 256", "*FX", "*FX 15 x"] {
        let line = format!("10 {}", command);
        let (result, _) = run_lines(&[&line]);

        assert_eq!(
            result,
            Err("Bad command at line 10".to_string()),
            "{}",
            command
        );
    }
}

#[test]
fn an_unknown_command_is_a_bad_command_that_on_error_catches() {
    let (result, output) = run_lines(&[
        "10 ON ERROR PRINT STR$(ERR) : REPORT : PRINT : END",
        "20 *BOGUS",
        "30 PRINT \"not here\"",
    ]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "254\nBad command\n");
}

#[test]
fn an_unknown_command_with_no_handler_stops_the_program() {
    let (result, output) = run_lines(&["10 PRINT \"before\"", "20 OSCLI \"BOGUS\""]);

    assert_eq!(result, Err("Bad command at line 20".to_string()));
    assert_eq!(output, "before\n");
}

#[test]
fn no_text_goes_to_a_shell() {
    let dir = temp_dir("no_shell");
    let marker = dir.join("made_by_shell");
    let line = format!("10 OSCLI \"touch {}\"", marker.display());
    let (result, _) = run_lines(&[&line]);

    assert_eq!(result, Err("Bad command at line 10".to_string()));
    assert!(!marker.exists(), "a shell ran the command");

    let line = format!("10 *touch {}", marker.display());
    let (result, _) = run_lines(&[&line]);

    assert_eq!(result, Err("Bad command at line 10".to_string()));
    assert!(!marker.exists(), "a shell ran the command");
}

#[test]
fn memory_save_load_and_run_are_bad_commands() {
    for command in [
        "*SAVE prog 1900 2000",
        "*LOAD prog 1900",
        "*RUN prog",
        "*/prog",
    ] {
        let line = format!("10 {}", command);
        let (result, _) = run_lines(&[&line]);

        assert_eq!(
            result,
            Err("Bad command at line 10".to_string()),
            "{}",
            command
        );
    }
}

#[test]
fn the_filing_system_commands_have_no_effect() {
    let (result, output) = run_lines(&[
        "10 *TAPE",
        "20 *DISC",
        "30 *DISK",
        "40 *OPT 1,2",
        "50 *",
        "60 *| a comment",
        "70 PRINT \"after\"",
    ]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "after\n");
}

#[test]
fn star_help_shows_the_name_and_the_version() {
    let (result, output) = run_lines(&["10 *HELP"]);

    assert_eq!(result, Ok(()));
    assert_eq!(
        output,
        format!("BBC BASIC Interpreter {}\n", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn star_delete_removes_the_file() {
    let dir = temp_dir("delete");
    let file = dir.join("old.txt");
    fs::write(&file, "x").expect("file is written");
    let line = format!("10 *DELETE {}", file.display());
    let (result, _) = run_lines(&[&line]);

    assert_eq!(result, Ok(()));
    assert!(!file.exists());
}

#[test]
fn star_delete_of_a_missing_file_is_file_not_found() {
    let dir = temp_dir("delete_missing");
    let file = dir.join("none.txt");
    let line = format!("10 *DELETE {}", file.display());
    let (result, _) = run_lines(&[&line]);

    assert_eq!(
        result,
        Err(format!("File not found: {} at line 10", file.display()))
    );
}

#[test]
fn star_dir_changes_the_working_directory() {
    let dir = temp_dir("dir");
    fs::create_dir(dir.join("sub")).expect("subdirectory is made");
    fs::write(dir.join("sub").join("inner.bas"), "10 PRINT 1\n").expect("file is written");

    let (status, output) = run_in_dir(&dir, &["10 *DIR sub", "RUN", "*CAT", "EXIT"]);

    assert!(status.success());
    assert!(output.contains("inner.bas"), "{}", output);
}

#[test]
fn star_dir_to_a_missing_directory_is_an_error() {
    let dir = temp_dir("dir_missing");
    let (status, output) = run_in_dir(&dir, &["*DIR missing", "EXIT"]);

    assert!(status.success());
    assert!(
        output.contains("Error: Directory not found: missing"),
        "{}",
        output
    );
}

#[test]
fn the_star_command_is_the_rest_of_the_line() {
    // As in BBC BASIC, the colon and the text after it go to the command
    let (result, output) = run_lines(&["10 *FX 15 : PRINT \"X\""]);

    assert_eq!(result, Err("Bad command at line 10".to_string()));
    assert_eq!(output, "");
}

#[test]
fn a_star_command_can_follow_a_colon_and_then() {
    let (result, output) = run_lines(&["10 PRINT \"A\" : *FX 15", "20 IF TRUE THEN *FX 15"]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "A\n");
}

#[test]
fn list_shows_the_star_command_as_typed() {
    let output = run_binary_read_first("10 *fx 15,  0\n20 PRINT 2*3\nLIST\nEXIT\n");

    assert!(output.contains("10 *fx 15,  0\n"), "{}", output);
    assert!(output.contains("20 PRINT 2 * 3\n"), "{}", output);
}

#[test]
fn oscli_of_a_number_is_a_type_mismatch() {
    let (result, _) = run_lines(&["10 OSCLI 5"]);

    assert_eq!(result, Err("Type mismatch at line 10".to_string()));
}

#[test]
fn a_variable_and_an_array_named_oscli_still_work() {
    let (result, output) = run_lines(&[
        "10 oscli = 5",
        "20 DIM oscli(2)",
        "30 oscli(1) = 3",
        "40 X = 2",
        "50 Y = X *oscli",
        "60 PRINT STR$(oscli) \" \" STR$(oscli(1)) \" \" STR$(Y)",
    ]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "5 3 10\n");
}

#[test]
fn the_prompt_runs_star_commands_and_a_piped_program() {
    let output = run_binary_read_first(
        "*HELP\n*FX 15\n*BOGUS\n10 *FX 15\n20 OSCLI \"HELP\"\n30 PRINT \"done\"\nRUN\nEXIT\n",
    );

    let version = format!("BBC BASIC Interpreter {}\n", env!("CARGO_PKG_VERSION"));
    assert_eq!(output.matches(&version).count(), 2, "{}", output);
    assert!(output.contains("Error: Bad command"), "{}", output);
    assert!(output.contains("done\n"), "{}", output);
}

/// A console that counts the calls to empty its key buffer.
struct CountFlushes(Arc<AtomicUsize>);

impl Console for CountFlushes {
    fn write(&mut self, _text: &str) {}
    fn clear(&mut self) {}
    fn read_line(&mut self) -> Option<String> {
        None
    }
    fn read_key(&mut self, _limit: Option<Duration>) -> Option<char> {
        None
    }
    fn interrupt(&mut self) -> Option<Interrupt> {
        None
    }
    fn flush_keys(&mut self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn star_fx_15_and_21_0_empty_the_key_buffer_of_the_console() {
    let flushes = Arc::new(AtomicUsize::new(0));
    let mut executor = Executor::new();
    executor.set_console(Box::new(CountFlushes(Arc::clone(&flushes))));
    let mut program = ProgramStore::new();
    for line in [
        "10 *FX 15",
        "20 *FX 15,1",
        "30 *FX 21,0",
        "40 *FX 21,4",
        "50 *FX 200",
    ] {
        program.store_line(tokenize(line).expect("line tokenizes"));
    }

    assert_eq!(run_program(&mut executor, &mut program), Ok(()));
    assert_eq!(flushes.load(Ordering::SeqCst), 3);
}

/// The text of `*HELP`.
fn help_line() -> String {
    format!("BBC BASIC Interpreter {}\n", env!("CARGO_PKG_VERSION"))
}

#[test]
fn a_star_command_can_follow_repeat_with_no_colon() {
    let (result, output) = run_with_limit(&["10 REPEAT *HELP", "20 UNTIL TRUE"]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, help_line());
}

#[test]
fn a_star_command_can_be_the_handler_of_on_error() {
    let (result, output) = run_with_limit(&[
        "10 ON ERROR *HELP",
        "20 IF E% END",
        "30 E% = 1 : ERROR 1, \"x\"",
    ]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, help_line());
}

#[test]
fn a_star_command_can_follow_else_endif_and_otherwise_at_a_line_start() {
    let (result, output) = run_with_limit(&[
        "10 IF FALSE THEN",
        "20 PRINT \"no\"",
        "30 ELSE *HELP",
        "40 ENDIF *HELP",
        "50 CASE 2 OF",
        "60 WHEN 1: PRINT \"one\"",
        "70 OTHERWISE *HELP",
        "80 ENDCASE",
    ]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, help_line().repeat(3));
}

#[test]
fn list_shows_a_star_command_after_repeat_and_on_error_as_typed() {
    for line in ["10 REPEAT *HELP", "10 ON ERROR *FX 15"] {
        let tokenized = tokenize(line).expect("line tokenizes");
        assert_eq!(detokenize(&tokenized), Ok(line.to_string()));
    }
}

#[test]
fn star_cat_lists_program_files_with_an_extension_in_upper_case() {
    let dir = temp_dir("upper_case");
    fs::write(dir.join("GAME.BAS"), "10 PRINT 1\n").expect("file is written");
    fs::write(dir.join("Tool.BBas"), "10 PRINT 1\n").expect("file is written");
    fs::write(dir.join("notes.txt"), "x").expect("file is written");
    let line = format!("10 *CAT {}", dir.display());
    let (result, output) = run_lines(&[&line]);

    assert_eq!(result, Ok(()));
    assert!(output.contains("GAME.BAS"), "{}", output);
    assert!(output.contains("Tool.BBas"), "{}", output);
    assert!(!output.contains("notes.txt"), "{}", output);
    assert!(output.contains("2 file(s)"), "{}", output);
}

/// The environment variable that gives the project directory to the child
/// run of `ide_save_after_star_dir_child`.
const CHILD_DIR: &str = "BBC_ISSUE_29_IDE_DIR";

/// Ctrl-S in the IDE saves to the file that it opened, also after a program
/// changed the working directory with *DIR. The test changes the working
/// directory, so it runs in a child process of this test binary.
#[test]
fn the_ide_saves_to_the_opened_file_after_star_dir() {
    let dir = temp_dir("ide_save");
    fs::create_dir(dir.join("sub")).expect("subdirectory is made");
    let status = Command::new(std::env::current_exe().expect("test binary path"))
        .args([
            "issue_29_star_commands::ide_save_after_star_dir_child",
            "--exact",
            "--ignored",
            "--test-threads=1",
        ])
        .env(CHILD_DIR, &dir)
        .stdout(Stdio::null())
        .stderr(Stdio::inherit())
        .status()
        .expect("child test runs");

    assert!(status.success(), "the child test failed");
    assert!(dir.join("prog.bas").is_file(), "no save to the opened file");
    assert!(!dir.join("sub").join("prog.bas").exists());
}

#[test]
#[ignore = "the child run of the_ide_saves_to_the_opened_file_after_star_dir"]
fn ide_save_after_star_dir_child() {
    let dir = std::env::var_os(CHILD_DIR).expect("the parent test gives the directory");
    std::env::set_current_dir(&dir).expect("the working directory changes");
    let mut app = App::new(Some("prog.bas".to_string()));
    app.paste("10 *DIR sub");
    app.key(KeyEvent::new(KeyCode::Char('r'), KeyModifiers::CONTROL));
    assert!(app.wait_for_run(Duration::from_secs(5)), "the run ends");
    assert!(std::env::current_dir().unwrap().ends_with("sub"));

    app.key(KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL));

    assert!(app.message().starts_with("Saved"), "{}", app.message());
    assert!(app.stop_worker(Duration::from_secs(5)));
}
