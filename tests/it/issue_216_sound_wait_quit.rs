//! Issue #216: a Quit of the IDE while a SOUND waits for a place in a full
//! queue stops the program. Only an Escape gives the error Escape (ERR 17),
//! which an error handler can trap.
//!
//! The fake output takes no samples, so a full queue stays full and the
//! SOUND waits until an interrupt stops it.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use bbc_basic_interpreter::executor::{Console, Executor, Interrupt};
use bbc_basic_interpreter::program::ProgramStore;
use bbc_basic_interpreter::runner::run_program;
use bbc_basic_interpreter::sound::{lock, SharedEngine, SoundOutput};
use bbc_basic_interpreter::tokenizer::tokenize;

/// An output that takes no samples.
struct SilentOutput;

impl SoundOutput for SilentOutput {
    fn stop(&mut self) {}
}

/// A console that keeps the text and gives `kind` while a SOUND waits. An
/// Escape comes one time for each wait. A Quit stays after the first wait,
/// as the console of the IDE does.
struct InterruptWhenWaiting {
    text: Arc<Mutex<String>>,
    engine: Arc<Mutex<Option<SharedEngine>>>,
    kind: Interrupt,
    quit: AtomicBool,
}

impl Console for InterruptWhenWaiting {
    fn write(&mut self, text: &str) {
        self.text.lock().unwrap().push_str(text);
    }
    fn clear(&mut self) {}
    fn read_line(&mut self) -> Option<String> {
        None
    }
    fn read_key(&mut self, _limit: Option<Duration>) -> Option<char> {
        None
    }
    fn interrupt(&mut self) -> Option<Interrupt> {
        if self.quit.load(Ordering::SeqCst) {
            return Some(Interrupt::Quit);
        }
        let engine = self.engine.lock().unwrap().clone()?;
        let waiting = lock(&engine).is_waiting();
        if waiting && self.kind == Interrupt::Quit {
            self.quit.store(true, Ordering::SeqCst);
        }
        waiting.then_some(self.kind)
    }
}

/// Run the program with the silent output and a console that gives `kind`
/// while a SOUND waits. Give the result and the text of the console. The
/// time limit of 5 seconds stops a program that traps the interrupt and
/// loops.
fn run_waiting(source: &[&str], kind: Interrupt) -> (Result<(), String>, String) {
    let lines: Vec<String> = source.iter().map(|line| line.to_string()).collect();
    let slot: Arc<Mutex<Option<SharedEngine>>> = Arc::new(Mutex::new(None));
    let text = Arc::new(Mutex::new(String::new()));
    let (factory_slot, console_slot, console_text) =
        (Arc::clone(&slot), Arc::clone(&slot), Arc::clone(&text));
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let mut executor = Executor::new();
        executor.set_sound_output(Box::new(move |engine: SharedEngine| {
            *factory_slot.lock().unwrap() = Some(engine);
            Box::new(SilentOutput) as Box<dyn SoundOutput>
        }));
        executor.set_console(Box::new(InterruptWhenWaiting {
            text: console_text,
            engine: console_slot,
            kind,
            quit: AtomicBool::new(false),
        }));
        let mut program = ProgramStore::new();
        for line in &lines {
            program.store_line(tokenize(line).expect("line tokenizes"));
        }
        let result = run_program(&mut executor, &mut program);
        executor.stop_sound();
        let _ = sender.send(result);
    });
    let result = receiver
        .recv_timeout(Duration::from_secs(5))
        .expect("the program stops in 5 seconds");
    let console_text = text.lock().unwrap().clone();
    (result, console_text)
}

/// A program that fills the queue of channel 1. A trapped error starts the
/// SOUND loop again, so a trap loops with no end.
const LOOP_ON_ERROR: [&str; 3] = [
    "10 ON ERROR GOTO 20",
    "20 FOR I% = 1 TO 6 : SOUND 1, -15, 53, 200 : NEXT",
    "30 PRINT \"not here\"",
];

#[test]
fn a_quit_while_a_sound_waits_ends_the_run_and_is_not_trapped() {
    let (result, text) = run_waiting(&LOOP_ON_ERROR, Interrupt::Quit);

    assert_eq!(result, Ok(()));
    assert_eq!(text, "");
}

#[test]
fn a_quit_while_a_sound_waits_gives_no_error_to_a_handler() {
    let (result, text) = run_waiting(
        &[
            "10 ON ERROR PRINT \"trapped \"; ERR : END",
            "20 FOR I% = 1 TO 6 : SOUND 1, -15, 53, 200 : NEXT",
            "30 PRINT \"not here\"",
        ],
        Interrupt::Quit,
    );

    assert_eq!(result, Ok(()));
    assert_eq!(text, "");
}

#[test]
fn a_quit_while_a_sound_waits_with_no_handler_ends_with_no_error() {
    let (result, text) = run_waiting(
        &[
            "20 FOR I% = 1 TO 6 : SOUND 1, -15, 53, 200 : NEXT",
            "30 PRINT \"not here\"",
        ],
        Interrupt::Quit,
    );

    assert_eq!(result, Ok(()));
    assert_eq!(text, "");
}

#[test]
fn an_escape_while_a_sound_waits_still_gives_err_17() {
    let (result, text) = run_waiting(
        &[
            "10 ON ERROR PRINT \"trapped \"; ERR : END",
            "20 FOR I% = 1 TO 6 : SOUND 1, -15, 53, 200 : NEXT",
            "30 PRINT \"not here\"",
        ],
        Interrupt::Escape,
    );

    assert_eq!(result, Ok(()));
    assert_eq!(text, "trapped 17\n");
}

#[test]
fn an_escape_while_a_sound_waits_with_no_handler_stops_with_escape() {
    let (result, text) = run_waiting(
        &[
            "20 FOR I% = 1 TO 6 : SOUND 1, -15, 53, 200 : NEXT",
            "30 PRINT \"not here\"",
        ],
        Interrupt::Escape,
    );

    assert_eq!(result, Err("Escape at line 20".to_string()));
    assert_eq!(text, "");
}
