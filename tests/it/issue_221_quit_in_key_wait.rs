//! Issue #221: a Quit of the IDE while GET, GET$, INKEY with a time, INKEY$
//! with a time or INPUT waits for the user stops the program with no error.
//! Only an Escape gives the error Escape (ERR 17).

use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use bbc_basic_interpreter::executor::{Console, Executor, Interrupt};
use bbc_basic_interpreter::program::ProgramStore;
use bbc_basic_interpreter::runner::run_program;
use bbc_basic_interpreter::tokenizer::tokenize;

/// A console that keeps the text and gives `kind` after a read of a key or
/// a line. An Escape comes one time for each read. A Quit stays after the
/// first read, as the console of the IDE does.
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

/// Run the program with a console that gives `kind` at each read. Give the
/// result and the text of the console. The time limit of 5 seconds stops a
/// program that traps the interrupt and loops.
fn run_reading(source: &[&str], kind: Interrupt) -> (Result<(), String>, String) {
    let lines: Vec<String> = source.iter().map(|line| line.to_string()).collect();
    let text = Arc::new(Mutex::new(String::new()));
    let console_text = Arc::clone(&text);
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let mut executor = Executor::new();
        executor.set_console(Box::new(InterruptWhenReading {
            text: console_text,
            kind,
            reading: false,
            quit: false,
        }));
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

/// Each wait for the user, as the statement of line 20.
const WAITS: [&str; 5] = [
    "20 A% = GET",
    "20 A$ = GET$",
    "20 A% = INKEY(100)",
    "20 A$ = INKEY$(100)",
    "20 INPUT A$",
];

/// The text that the wait shows before it reads: INPUT shows its prompt.
fn prompt(wait: &str) -> &'static str {
    if wait.contains("INPUT") {
        "?"
    } else {
        ""
    }
}

#[test]
fn a_quit_while_the_program_waits_with_no_handler_ends_with_no_error() {
    for wait in WAITS {
        let (result, text) = run_reading(&[wait, "30 PRINT \"not here\""], Interrupt::Quit);

        assert_eq!(result, Ok(()), "{wait}");
        assert_eq!(text, prompt(wait), "{wait}");
    }
}

#[test]
fn a_quit_while_the_program_waits_gives_no_error_to_a_handler() {
    for wait in WAITS {
        let (result, text) = run_reading(
            &[
                "10 ON ERROR PRINT \"trapped \"; ERR : END",
                wait,
                "30 PRINT \"not here\"",
            ],
            Interrupt::Quit,
        );

        assert_eq!(result, Ok(()), "{wait}");
        assert_eq!(text, prompt(wait), "{wait}");
    }
}

#[test]
fn an_escape_while_the_program_waits_still_gives_err_17() {
    for wait in WAITS {
        let (result, text) = run_reading(
            &[
                "10 ON ERROR PRINT \"trapped \"; ERR : END",
                wait,
                "30 PRINT \"not here\"",
            ],
            Interrupt::Escape,
        );

        assert_eq!(result, Ok(()), "{wait}");
        assert_eq!(text, format!("{}trapped 17\n", prompt(wait)), "{wait}");
    }
}

#[test]
fn an_escape_while_the_program_waits_with_no_handler_stops_with_escape() {
    for wait in WAITS {
        let (result, text) = run_reading(&[wait, "30 PRINT \"not here\""], Interrupt::Escape);

        assert_eq!(result, Err("Escape at line 20".to_string()), "{wait}");
        assert_eq!(text, prompt(wait), "{wait}");
    }
}
