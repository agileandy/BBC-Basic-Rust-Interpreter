//! Issue #226: after a Quit of the IDE during GET, GET gives -1 and the rest
//! of the statement runs. An error in that part must not show: the run ends
//! with no error. An Escape still gives the error Escape (ERR 17).

use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use bbc_basic_interpreter::executor::{Console, Executor, Interrupt};
use bbc_basic_interpreter::program::ProgramStore;
use bbc_basic_interpreter::runner::run_program;
use bbc_basic_interpreter::tokenizer::tokenize;

/// A console that keeps the text and gives `kind` after a read of a key. An
/// Escape comes one time for each read. A Quit stays after the first read,
/// as the console of the IDE does (the console of issue #221).
struct InterruptWhenReading {
    text: Arc<Mutex<String>>,
    kind: Interrupt,
    reading: bool,
    quit: bool,
}

impl Console for InterruptWhenReading {
    fn write(&mut self, text: &str) {
        self.text.lock().unwrap().push_str(text);
    }
    fn clear(&mut self) {}
    fn read_line(&mut self) -> Option<String> {
        self.reading = true;
        None
    }
    fn read_key(&mut self, _limit: Option<Duration>) -> Option<char> {
        self.reading = true;
        None
    }
    fn interrupt(&mut self) -> Option<Interrupt> {
        if self.quit {
            return Some(Interrupt::Quit);
        }
        if !std::mem::take(&mut self.reading) {
            return None;
        }
        self.quit = self.kind == Interrupt::Quit;
        Some(self.kind)
    }
}

/// Run the program with a console that gives `kind` at each read.
fn run_reading(source: &[&str], kind: Interrupt) -> (Result<(), String>, String) {
    run_on(source, move |text| {
        Box::new(InterruptWhenReading {
            text,
            kind,
            reading: false,
            quit: false,
        })
    })
}

/// A console that keeps the text and gives one Escape after the first
/// write: the Escape comes during the statement that writes.
struct EscapeAfterFirstWrite {
    text: Arc<Mutex<String>>,
    escape: Option<bool>,
}

impl Console for EscapeAfterFirstWrite {
    fn write(&mut self, text: &str) {
        self.text.lock().unwrap().push_str(text);
        self.escape.get_or_insert(true);
    }
    fn clear(&mut self) {}
    fn read_line(&mut self) -> Option<String> {
        None
    }
    fn read_key(&mut self, _limit: Option<Duration>) -> Option<char> {
        None
    }
    fn interrupt(&mut self) -> Option<Interrupt> {
        match self.escape {
            Some(true) => {
                self.escape = Some(false);
                Some(Interrupt::Escape)
            }
            _ => None,
        }
    }
}

/// Run the program with an Escape after the first write.
fn run_escape_after_write(source: &[&str]) -> (Result<(), String>, String) {
    run_on(source, |text| {
        Box::new(EscapeAfterFirstWrite { text, escape: None })
    })
}

/// Run the program with the console that `console` makes. Give the result
/// and the text of the console. The time limit of 5 seconds stops a program
/// that loops.
fn run_on(
    source: &[&str],
    console: impl FnOnce(Arc<Mutex<String>>) -> Box<dyn Console> + Send + 'static,
) -> (Result<(), String>, String) {
    let lines: Vec<String> = source.iter().map(|line| line.to_string()).collect();
    let text = Arc::new(Mutex::new(String::new()));
    let console_text = Arc::clone(&text);
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let mut executor = Executor::new();
        executor.set_console(console(console_text));
        let mut program = ProgramStore::new();
        for line in &lines {
            program.store_line(tokenize(line).expect("line tokenizes"));
        }
        let _ = sender.send(run_program(&mut executor, &mut program));
    });
    let result = receiver
        .recv_timeout(Duration::from_secs(5))
        .expect("the program stops in 5 seconds");
    let console_text = text.lock().unwrap().clone();
    (result, console_text)
}

/// The 2 statements of the finding: GET gives -1 after a Quit, and the
/// rest of the statement fails.
const FAILS_AFTER_GET: [&str; 2] = ["20 ON GET GOTO 30", "20 PRINT 1/(GET+1)"];

const HANDLER: &str = "10 ON ERROR PRINT \"trapped \"; ERR : END";

#[test]
fn a_quit_during_get_hides_the_error_of_the_rest_of_the_statement() {
    for wait in FAILS_AFTER_GET {
        let (result, text) = run_reading(&[wait, "30 PRINT \"not here\""], Interrupt::Quit);

        assert_eq!(result, Ok(()), "{wait}");
        assert_eq!(text, "", "{wait}");
    }
}

#[test]
fn a_quit_during_get_gives_no_error_to_the_handler() {
    for wait in FAILS_AFTER_GET {
        let (result, text) =
            run_reading(&[HANDLER, wait, "30 PRINT \"not here\""], Interrupt::Quit);

        assert_eq!(result, Ok(()), "{wait}");
        assert_eq!(text, "", "{wait}");
    }
}

#[test]
fn an_escape_during_get_still_gives_err_17_to_the_handler() {
    for wait in FAILS_AFTER_GET {
        let (result, text) =
            run_reading(&[HANDLER, wait, "30 PRINT \"not here\""], Interrupt::Escape);

        assert_eq!(result, Ok(()), "{wait}");
        assert_eq!(text, "trapped 17\n", "{wait}");
    }
}

#[test]
fn an_escape_during_get_with_no_handler_stops_with_escape() {
    for wait in FAILS_AFTER_GET {
        let (result, text) = run_reading(&[wait, "30 PRINT \"not here\""], Interrupt::Escape);

        assert_eq!(result, Err("Escape at line 20".to_string()), "{wait}");
        assert_eq!(text, "", "{wait}");
    }
}

#[test]
fn a_real_error_with_no_quit_is_unchanged() {
    // The console gives an interrupt only after a read, and these lines
    // read no key
    let (result, text) = run_reading(&["20 PRINT 1/0"], Interrupt::Quit);
    assert_eq!(result, Err("Division by zero at line 20".to_string()));
    assert_eq!(text, "");

    let (result, text) = run_reading(&[HANDLER, "20 PRINT 1/0"], Interrupt::Quit);
    assert_eq!(result, Ok(()));
    assert_eq!(text, "trapped 18\n");
}

/// The statement writes, the Escape comes, and then the statement fails
const FAILS_AFTER_WRITE: &str = "20 PRINT \"x\"; 1/0";

#[test]
fn an_escape_during_a_statement_that_fails_gives_err_17_to_the_handler() {
    let (result, text) =
        run_escape_after_write(&[HANDLER, FAILS_AFTER_WRITE, "30 PRINT \"not here\""]);

    assert_eq!(result, Ok(()));
    assert_eq!(text, "xtrapped 17\n");
}

#[test]
fn an_escape_during_a_statement_that_fails_with_no_handler_stops_with_escape() {
    let (result, text) = run_escape_after_write(&[FAILS_AFTER_WRITE, "30 PRINT \"not here\""]);

    assert_eq!(result, Err("Escape at line 20".to_string()));
    assert_eq!(text, "x");
}
