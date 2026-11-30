//! The worker thread of the RUN pane. It owns the executor and the program
//! for the life of the IDE, because the executor cannot move to another
//! thread. It shows the prompt `>`, reads a typed line or a run request, and
//! runs it with the commands of the prompt mode.
//!
//! The pane and the worker talk through 2 channels and 2 flags. The keys go
//! to the worker, and the worker edits the typed line and shows its echo, as
//! the line editor of a BBC Micro does. The Escape flag and the Quit flag
//! go to the stop check of the run loop.
//!
//! A typed line does not run at once. The worker sends it to the pane and
//! waits for the answer, because only the pane knows the editor text: the
//! pane can refuse the line, or give the program of the editor text. Thus
//! a line that the user typed during a run also gets this check.
//!
//! The worker also sends the picture of the graphics canvas (issue #173),
//! scaled to the picture area that the size flag gives. It sends a picture
//! only if the canvas, the mode or the size changed: during a run at most
//! 30 times in one second, and at the end of each command.

use super::{Screen, ScreenChange};
use crate::commands::{run_command, CommandOutcome};
use crate::executor::{Console, CursorMove, Executor, Interrupt, ShellAnswer};
use crate::graphics::{GraphicsSystem, ScreenMode};
use crate::program::ProgramStore;
use crate::sound;
use crate::tokenizer::expand_short_form;
use crate::ui::canvas::Picture;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The prompt of the pane.
const PROMPT: &str = "> ";
/// The start text of a BBC Micro, before the first prompt (issue #174).
const BANNER: &str = "BBC Computer 32K\n\nBASIC\n\n";
/// The key code of Enter.
pub(super) const ENTER: char = '\r';
/// The key code of the Delete key of a BBC Micro (Backspace).
pub(super) const DELETE: char = '\x7f';

/// A message from the pane to the worker.
pub(super) enum ToWorker {
    /// A typed key
    Key(char),
    /// Ctrl-R: run this program
    Run(ProgramStore),
    /// The answer for the typed line that the worker sent
    Answer(Answer),
    /// The flags changed: stop a wait for a key
    Wake,
}

/// The answer of the pane for a typed line.
pub(super) enum Answer {
    /// Run the line, first with this program if the editor text changed
    Run(Option<ProgramStore>),
    /// Do not run the line: show the prompt again
    Skip,
}

/// A message from the worker to the pane.
pub(super) enum FromWorker {
    /// A change of the text screen. The worker applied it to its screen.
    Screen(ScreenChange),
    /// A typed line, with no line end. The worker waits for the answer.
    Line(String),
    /// A command or a run starts
    Busy,
    /// The command ended, and the prompt shows. `error_line` is the line
    /// number of an error of the editor program (a run with Ctrl-R, or a
    /// typed RUN). `changed` is true if the command changed the program.
    /// `quit` is true after EXIT, QUIT or a program that ran QUIT.
    Ready {
        error_line: Option<u16>,
        changed: bool,
        quit: bool,
    },
    /// The picture of the canvas, or None if the mode has no graphics
    Picture(Option<Picture>),
}

/// The start and the end of the question before a host command (issue #214)
const QUESTION: &str = "Run host command: ";
const CHOICES: &str = "? Y=once A=all N=no";

/// The Unicode format characters (general category Cf, Unicode 15.1), as
/// ranges. A format character has no glyph, or it changes the direction of
/// the text, so it can hide a part of a command.
const FORMAT_CHARACTERS: &[(char, char)] = &[
    ('\u{AD}', '\u{AD}'),
    ('\u{600}', '\u{605}'),
    ('\u{61C}', '\u{61C}'),
    ('\u{6DD}', '\u{6DD}'),
    ('\u{70F}', '\u{70F}'),
    ('\u{890}', '\u{891}'),
    ('\u{8E2}', '\u{8E2}'),
    ('\u{180E}', '\u{180E}'),
    ('\u{200B}', '\u{200F}'),
    ('\u{202A}', '\u{202E}'),
    ('\u{2060}', '\u{2064}'),
    ('\u{2066}', '\u{206F}'),
    ('\u{FEFF}', '\u{FEFF}'),
    ('\u{FFF9}', '\u{FFFB}'),
    ('\u{110BD}', '\u{110BD}'),
    ('\u{110CD}', '\u{110CD}'),
    ('\u{13430}', '\u{1343F}'),
    ('\u{1BCA0}', '\u{1BCA3}'),
    ('\u{1D173}', '\u{1D17A}'),
    ('\u{E0001}', '\u{E0001}'),
    ('\u{E0020}', '\u{E007F}'),
];

/// True for a format character (category Cf).
fn is_format(c: char) -> bool {
    FORMAT_CHARACTERS
        .iter()
        .any(|&(first, last)| (first..=last).contains(&c))
}

/// The question before the host command `command`, with all of the
/// command: a long question wraps on the next rows, so that no part of the
/// command is hidden. Each control character and each format character
/// shows as "?", so that a carriage return, an escape code or a direction
/// override cannot hide a part of the command.
fn shell_question(command: &str) -> String {
    let shown: String = command
        .chars()
        .map(|c| {
            if c.is_control() || is_format(c) {
                '?'
            } else {
                c
            }
        })
        .collect();
    format!("{QUESTION}{shown}{CHOICES}")
}

/// The shortest time between 2 pictures during a run: 30 in one second.
const PICTURE_GAP: Duration = Duration::from_micros(1_000_000 / 30);

/// The flags that the pane sets and the stop check reads.
#[derive(Default)]
pub(super) struct Flags {
    pub escape: AtomicBool,
    pub quit: AtomicBool,
    /// The picture area in cells: the width in the high 16 bits and the
    /// height in the low 16 bits. The pane sets it with `pack_size`.
    pub size: AtomicU32,
    /// The pane in cells, packed as `size`: the text screen has this size
    /// before the first MODE. 0 before the first draw.
    pub text: AtomicU32,
}

/// The value of the size flag for an area of `columns` by `rows` cells.
pub(super) fn pack_size(columns: u16, rows: u16) -> u32 {
    (u32::from(columns) << 16) | u32::from(rows)
}

/// What the last picture showed. If it is the same now, the worker sends
/// no picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Shown {
    /// The change count of the canvas (0 in a mode with no graphics)
    changes: u64,
    /// The size flag (0 in a mode with no graphics)
    size: u32,
    graphics: bool,
    colours: u8,
}

/// The result of a wait for a key.
enum KeyWait {
    Key(char),
    TimeOut,
    /// An interrupt, the end of the pane, or (at the prompt) a run request
    Stop,
}

/// The worker end of the channels, with the keys and the requests that came
/// before the worker could use them.
pub(super) struct Link {
    input: Receiver<ToWorker>,
    output: SyncSender<FromWorker>,
    flags: Arc<Flags>,
    keys: VecDeque<char>,
    /// A run request that came during a command
    run: Option<ProgramStore>,
    /// The answer for the last typed line
    answer: Option<Answer>,
    /// True if the pane closed its end of a channel
    closed: bool,
    /// A copy of the text screen of the pane, for VPOS and the prompt
    screen: Screen,
    /// The text size flag of the last fit of the screen
    fitted: u32,
    /// What the last picture showed, and when the worker sent it
    shown: Option<Shown>,
    shown_at: Option<Instant>,
}

/// The canvas and the screen mode of the executor, for a wait at the prompt.
type View<'a> = Option<(&'a GraphicsSystem, ScreenMode)>;

impl Link {
    pub(super) fn new(
        input: Receiver<ToWorker>,
        output: SyncSender<FromWorker>,
        flags: Arc<Flags>,
        screen: Screen,
    ) -> Self {
        Self {
            input,
            output,
            flags,
            keys: VecDeque::new(),
            run: None,
            answer: None,
            closed: false,
            screen,
            fitted: 0,
            shown: None,
            shown_at: None,
        }
    }

    /// Send the picture of the canvas if the canvas, the mode or the size
    /// changed after the last picture. With no `force`, wait for the gap
    /// after the last picture. A canvas that no statement changed since the
    /// start gives no picture.
    fn picture(&mut self, graphics: &GraphicsSystem, mode: ScreenMode, force: bool) {
        if graphics.changes() == 0 {
            return;
        }
        let size = self.flags.size.load(Ordering::Relaxed);
        let shown = Shown {
            changes: if mode.has_graphics {
                graphics.changes()
            } else {
                0
            },
            size: if mode.has_graphics { size } else { 0 },
            graphics: mode.has_graphics,
            colours: mode.colours,
        };
        if self.shown == Some(shown) {
            return;
        }
        let now = Instant::now();
        let early = self
            .shown_at
            .is_some_and(|at| now.duration_since(at) < PICTURE_GAP);
        if early && !force {
            return;
        }
        let (columns, rows) = ((size >> 16) as usize, (size & 0xFFFF) as usize);
        self.send(FromWorker::Picture(Picture::of(
            graphics, mode, columns, rows,
        )));
        self.shown = Some(shown);
        self.shown_at = Some(now);
    }

    fn send(&mut self, message: FromWorker) {
        if self.output.send(message).is_err() {
            self.closed = true;
        }
    }

    fn write(&mut self, text: &str) {
        if !text.is_empty() {
            self.change(ScreenChange::Text(text.to_string()));
        }
    }

    /// Apply a change to the copy of the text screen, and send it to the
    /// pane. If the pane has a new size, first fit the screen to it.
    fn change(&mut self, change: ScreenChange) {
        self.fit();
        self.screen.apply(&change);
        self.send(FromWorker::Screen(change));
    }

    /// If the size of the pane changed, fit the text screen to it. The fit
    /// goes in the sequence of the changes, so that the 2 screens stay the
    /// same.
    fn fit(&mut self) {
        let size = self.flags.text.load(Ordering::Relaxed);
        if size == 0 || size == self.fitted {
            return;
        }
        self.fitted = size;
        let fit = ScreenChange::Fit((size >> 16) as usize, (size & 0xFFFF) as usize);
        self.screen.apply(&fit);
        self.send(FromWorker::Screen(fit));
    }

    /// Start a new line if the cursor is not at the start of an empty
    /// line, so that the prompt does not write over text.
    fn new_line(&mut self) {
        if !self.screen.at_free_line() {
            self.write("\n");
        }
    }

    fn is_quit(&self) -> bool {
        self.closed || self.flags.quit.load(Ordering::SeqCst)
    }

    /// True if a wait must stop. At the prompt, Escape does nothing and a
    /// run request stops the wait. In a program, Escape stops the wait.
    fn stopped(&self, at_prompt: bool) -> bool {
        self.is_quit()
            || if at_prompt {
                self.run.is_some()
            } else {
                self.flags.escape.load(Ordering::SeqCst)
            }
    }

    /// Keep a message of the pane for later use.
    fn keep(&mut self, message: ToWorker) {
        match message {
            ToWorker::Key(key) => self.keys.push_back(key),
            ToWorker::Run(program) => self.run = Some(program),
            ToWorker::Answer(answer) => self.answer = Some(answer),
            ToWorker::Wake => {}
        }
    }

    /// Wait for the next key, for a maximum of `limit` if there is a limit.
    /// A new size of the pane fits the text screen during the wait. With a
    /// view of the canvas, it also gets a new picture.
    fn next_key(&mut self, limit: Option<Duration>, at_prompt: bool, view: View) -> KeyWait {
        let deadline = limit.map(|limit| Instant::now() + limit);
        loop {
            if self.stopped(at_prompt) {
                return KeyWait::Stop;
            }
            if let Some(key) = self.keys.pop_front() {
                return KeyWait::Key(key);
            }
            self.fit();
            if let Some((graphics, mode)) = view {
                self.picture(graphics, mode, true);
            }
            let message = match deadline {
                None => self
                    .input
                    .recv()
                    .map_err(|_| RecvTimeoutError::Disconnected),
                Some(deadline) => self
                    .input
                    .recv_timeout(deadline.saturating_duration_since(Instant::now())),
            };
            match message {
                Ok(message) => self.keep(message),
                Err(RecvTimeoutError::Timeout) => return KeyWait::TimeOut,
                Err(RecvTimeoutError::Disconnected) => self.closed = true,
            }
        }
    }

    /// Wait for the answer of the pane for a typed line. None if the pane
    /// closes.
    fn wait_for_answer(&mut self) -> Option<Answer> {
        loop {
            if let Some(answer) = self.answer.take() {
                return Some(answer);
            }
            if self.is_quit() {
                return None;
            }
            match self.input.recv() {
                Ok(message) => self.keep(message),
                Err(_) => self.closed = true,
            }
        }
    }

    /// Read one typed line, with its echo. Enter ends the line, and the
    /// Delete key removes the last character. Give None if the wait stops.
    /// At the prompt, the line end of the echo waits for the answer of the
    /// pane: a refused line is removed, and the prompt stays (issue #199).
    fn read_line(&mut self, at_prompt: bool, view: View) -> Option<String> {
        let mut line = String::new();
        loop {
            match self.next_key(None, at_prompt, view) {
                KeyWait::Key(ENTER) => {
                    if !at_prompt {
                        self.write("\n");
                    }
                    return Some(line);
                }
                KeyWait::Key(DELETE | '\x08') => {
                    if line.pop().is_some() {
                        self.write("\x08 \x08");
                    }
                }
                KeyWait::Key(key) if !key.is_control() => {
                    line.push(key);
                    self.write(&key.to_string());
                }
                KeyWait::Key(_) | KeyWait::TimeOut => {}
                KeyWait::Stop => {
                    if !line.is_empty() && at_prompt {
                        // A run request: the next prompt is on a new line
                        self.write("\n");
                        self.write(PROMPT);
                    }
                    return None;
                }
            }
        }
    }
}

impl Link {
    /// Show the question before the host command `command` on a new line,
    /// and wait for Y, A or N in each case (issue #214). Other keys do
    /// nothing. Escape is N, and it gives no Escape error. At a Quit, give
    /// Refuse: the Quit stays.
    fn confirm_shell(&mut self, command: &str) -> ShellAnswer {
        // A resize during the run: the new line check and the wrap of the
        // question use the size of the pane now
        self.fit();
        self.new_line();
        self.write(&shell_question(command));
        let (answer, echo) = loop {
            match self.next_key(None, false, None) {
                KeyWait::Key(key) => match key.to_ascii_uppercase() {
                    'Y' => break (ShellAnswer::Once, "Y"),
                    'A' => break (ShellAnswer::Run, "A"),
                    'N' => break (ShellAnswer::Refuse, "N"),
                    _ => {}
                },
                KeyWait::TimeOut => {}
                KeyWait::Stop if self.is_quit() => return ShellAnswer::Refuse,
                KeyWait::Stop => {
                    // Escape: the answer N, so that no Escape error comes
                    self.flags.escape.store(false, Ordering::SeqCst);
                    self.keys.clear();
                    break (ShellAnswer::Refuse, "N");
                }
            }
        };
        self.write(echo);
        self.write("\n");
        answer
    }
}

/// The console that the worker gives to its executor.
struct WorkerConsole(Rc<RefCell<Link>>);

impl Console for WorkerConsole {
    fn write(&mut self, text: &str) {
        self.0.borrow_mut().write(text);
    }

    fn clear(&mut self) {
        self.0.borrow_mut().change(ScreenChange::Clear);
    }

    fn read_line(&mut self) -> Option<String> {
        self.0.borrow_mut().read_line(false, None)
    }

    fn read_key(&mut self, limit: Option<Duration>) -> Option<char> {
        match self.0.borrow_mut().next_key(limit, false, None) {
            KeyWait::Key(key) => Some(key),
            KeyWait::TimeOut | KeyWait::Stop => None,
        }
    }

    fn interrupt(&mut self) -> Option<Interrupt> {
        let mut link = self.0.borrow_mut();
        if link.is_quit() {
            return Some(Interrupt::Quit);
        }
        if link.flags.escape.swap(false, Ordering::SeqCst) {
            // As on a BBC Micro, Escape empties the key buffer
            link.keys.clear();
            return Some(Interrupt::Escape);
        }
        None
    }

    fn flush_keys(&mut self) {
        // Keep the other messages that came, and remove each key
        let mut link = self.0.borrow_mut();
        loop {
            match link.input.try_recv() {
                Ok(message) => link.keep(message),
                Err(TryRecvError::Disconnected) => {
                    link.closed = true;
                    break;
                }
                Err(TryRecvError::Empty) => break,
            }
        }
        link.keys.clear();
    }

    fn confirm_shell(&mut self, command: &str) -> ShellAnswer {
        // A key typed before the question is not the answer
        self.flush_keys();
        self.0.borrow_mut().confirm_shell(command)
    }

    fn screen_mode(&mut self, mode: ScreenMode) {
        self.0.borrow_mut().change(ScreenChange::Mode(mode));
    }

    fn text_colours(&mut self, foreground: u8, background: u8) {
        self.0
            .borrow_mut()
            .change(ScreenChange::Colours(foreground, background));
    }

    fn move_cursor(&mut self, movement: CursorMove) -> bool {
        self.0.borrow_mut().change(ScreenChange::Move(movement));
        true
    }

    fn cursor(&mut self) -> Option<(usize, usize)> {
        let screen = &self.0.borrow().screen;
        Some((screen.col, screen.row))
    }

    fn see_graphics(&mut self, graphics: &GraphicsSystem, mode: ScreenMode) {
        self.0.borrow_mut().picture(graphics, mode, false);
    }
}

/// A command for the worker: the text, and true if it is a run request of
/// the pane (Ctrl-R).
struct Command {
    line: String,
    run_request: bool,
}

/// Read the next command: a run request, or a typed line that the pane
/// accepts. None if the pane closes.
fn next_command(link: &mut Link, program: &mut ProgramStore, view: View) -> Option<Command> {
    loop {
        let line = link.read_line(true, view);
        if let Some(run) = link.run.take() {
            *program = run;
            if line.is_some() {
                // The line end of the typed line
                link.write("\n");
            }
            link.write("RUN\n");
            return Some(Command {
                line: "RUN".to_string(),
                run_request: true,
            });
        }
        let line = line?;
        link.send(FromWorker::Line(line.clone()));
        match link.wait_for_answer()? {
            Answer::Run(editor_program) => {
                link.write("\n");
                if let Some(editor_program) = editor_program {
                    *program = editor_program;
                }
                return Some(Command {
                    line,
                    run_request: false,
                });
            }
            Answer::Skip => {
                // Remove the echo of the line: the prompt before it stays
                link.write(&"\x08 \x08".repeat(line.chars().count()));
            }
        }
    }
}

/// The loop of the worker thread: the prompt, then a typed line or a run
/// request, until the pane closes. `allow_shell` is the permission of the
/// shell forms (issue #213). `limit` replaces the time limit of a host
/// command (issue #232).
pub(super) fn run_worker(link: Link, allow_shell: bool, limit: Option<Duration>) {
    let link = Rc::new(RefCell::new(link));
    let mut executor = Executor::new();
    executor.set_allow_shell(allow_shell);
    if let Some(limit) = limit {
        executor.set_shell_time_limit(limit);
    }
    executor.set_console(Box::new(WorkerConsole(Rc::clone(&link))));
    // The worker owns the sound. The first SOUND opens the audio device. A
    // note to stderr writes over the screen, so no note in the IDE. The drop
    // of the executor at the end of the worker stops the device.
    executor.set_sound_output(sound::factory(Box::new(std::io::sink())));
    let mut program = ProgramStore::new();
    link.borrow_mut().write(BANNER);
    link.borrow_mut().write(PROMPT);

    loop {
        let view = Some((executor.graphics(), executor.screen_mode()));
        let Some(command) = next_command(&mut link.borrow_mut(), &mut program, view) else {
            return;
        };

        link.borrow_mut().send(FromWorker::Busy);
        let before = program.clone();
        let result = run_command(&mut executor, &mut program, command.line.trim());
        let changed = before.list() != program.list();
        // The IDE stays open after a quit: only Ctrl-Q leaves it
        let quit = result == Ok(CommandOutcome::Quit);

        let mut link = link.borrow_mut();
        let error = result.err();
        if let Some(error) = &error {
            link.new_line();
            link.write(&format!("Error: {}\n", error));
        }
        if link.is_quit() {
            return;
        }
        // Only an error of the editor program has a line of the editor
        let editor_run = !changed && (command.run_request || is_run(&command.line));
        let error_line = error.as_deref().filter(|_| editor_run).and_then(error_line);
        // The last picture of the command comes before the end of the run
        link.picture(executor.graphics(), executor.screen_mode(), true);
        link.new_line();
        link.write(PROMPT);
        link.send(FromWorker::Ready {
            error_line,
            changed,
            quit,
        });
    }
}

/// True if the typed line is the command RUN, also as a short form.
fn is_run(line: &str) -> bool {
    expand_short_form(line.trim()).eq_ignore_ascii_case("run")
}

/// The line number in the text of an error: "... at line N".
fn error_line(message: &str) -> Option<u16> {
    const AT_LINE: &str = " at line ";
    let rest = &message[message.find(AT_LINE)? + AT_LINE.len()..];
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    /// A link with a picture area of 4 by 2 cells, and the pane end of its
    /// output channel. The input channel stays open.
    fn link() -> (Link, Receiver<FromWorker>, mpsc::Sender<ToWorker>) {
        let (input, worker_input) = mpsc::channel();
        let (worker_output, output) = mpsc::sync_channel(16);
        let flags = Arc::new(Flags::default());
        flags.size.store(pack_size(4, 2), Ordering::Relaxed);
        (
            Link::new(worker_input, worker_output, flags, Screen::default()),
            output,
            input,
        )
    }

    fn pictures(output: &Receiver<FromWorker>) -> Vec<Option<Picture>> {
        output
            .try_iter()
            .filter_map(|message| match message {
                FromWorker::Picture(picture) => Some(picture),
                _ => None,
            })
            .collect()
    }

    fn mode(number: i32) -> ScreenMode {
        ScreenMode::from_number(number).expect("a mode")
    }

    #[test]
    fn a_canvas_that_did_not_change_gives_no_picture() {
        let (mut link, output, _input) = link();
        let mut graphics = GraphicsSystem::new();
        // No statement drew since the start
        link.picture(&graphics, mode(0), true);
        assert!(pictures(&output).is_empty());
        graphics.plot(69, 0, 0);
        link.picture(&graphics, mode(0), true);
        link.picture(&graphics, mode(0), true);
        assert_eq!(pictures(&output).len(), 1);
        // A new size gives a new picture of the same canvas
        link.flags.size.store(pack_size(8, 4), Ordering::Relaxed);
        link.picture(&graphics, mode(0), true);
        assert_eq!(pictures(&output).len(), 1);
    }

    #[test]
    fn during_a_run_the_pictures_come_at_most_30_times_in_one_second() {
        let (mut link, output, _input) = link();
        let mut graphics = GraphicsSystem::new();
        graphics.plot(69, 0, 0);
        link.picture(&graphics, mode(0), false);
        graphics.plot(69, 4, 0);
        // Directly after a picture: no picture, then one after the gap
        link.picture(&graphics, mode(0), false);
        assert_eq!(pictures(&output).len(), 1);
        link.shown_at = Some(Instant::now() - PICTURE_GAP);
        link.picture(&graphics, mode(0), false);
        assert_eq!(pictures(&output).len(), 1);
        // The end of a command does not wait for the gap
        graphics.plot(69, 8, 0);
        link.picture(&graphics, mode(0), true);
        assert_eq!(pictures(&output).len(), 1);
    }

    #[test]
    fn a_mode_with_no_graphics_gives_one_empty_picture() {
        let (mut link, output, _input) = link();
        let mut graphics = GraphicsSystem::new();
        graphics.clear();
        link.picture(&graphics, mode(3), true);
        graphics.clear();
        link.flags.size.store(pack_size(8, 4), Ordering::Relaxed);
        link.picture(&graphics, mode(3), true);
        assert_eq!(pictures(&output), [None]);
    }

    #[test]
    fn the_error_line_comes_from_the_text_of_the_error() {
        assert_eq!(error_line("Division by zero at line 20"), Some(20));
        assert_eq!(error_line("Syntax error at line 10: x"), Some(10));
        assert_eq!(error_line("Escape"), None);
    }

    #[test]
    fn flush_keys_removes_each_key_and_keeps_the_other_messages() {
        let (mut link, _output, input) = link();
        link.keys.push_back('a');
        input.send(ToWorker::Key('b')).unwrap();
        input.send(ToWorker::Run(ProgramStore::new())).unwrap();
        let link = Rc::new(RefCell::new(link));
        WorkerConsole(Rc::clone(&link)).flush_keys();
        let link = link.borrow();
        assert!(link.keys.is_empty());
        assert!(link.run.is_some());
        assert!(!link.closed);
    }

    #[test]
    fn flush_keys_marks_a_closed_input_channel() {
        let (link, _output, input) = link();
        drop(input);
        let link = Rc::new(RefCell::new(link));
        WorkerConsole(Rc::clone(&link)).flush_keys();
        assert!(link.borrow().closed);
    }

    /// The last text of a test, which stops the thread of the pane
    const END: &str = "<end of test>";

    /// Ask the question for `command` with a console of the link. A thread
    /// acts as the pane: when the question shows, it gives `answer` to the
    /// link. Give the answer of the console and the text that it showed.
    fn confirm(
        command: &str,
        answer: impl FnOnce(&mpsc::Sender<ToWorker>, &Flags) + Send + 'static,
    ) -> (ShellAnswer, String, Rc<RefCell<Link>>) {
        let (link, output, input) = link();
        let flags = Arc::clone(&link.flags);
        let pane = std::thread::spawn(move || {
            let mut text = String::new();
            let mut answer = Some(answer);
            while let Ok(message) = output.recv_timeout(Duration::from_secs(5)) {
                if let FromWorker::Screen(ScreenChange::Text(part)) = message {
                    if part == END {
                        break;
                    }
                    text.push_str(&part);
                    let asked = part.contains(QUESTION);
                    if let Some(answer) = asked.then(|| answer.take()).flatten() {
                        answer(&input, &flags);
                        // A Quit sends no key: stop a wait for a key
                        let _ = input.send(ToWorker::Wake);
                    }
                }
            }
            text
        });
        let link = Rc::new(RefCell::new(link));
        let given = WorkerConsole(Rc::clone(&link)).confirm_shell(command);
        link.borrow_mut()
            .send(FromWorker::Screen(ScreenChange::Text(END.into())));
        (given, pane.join().expect("the pane thread ends"), link)
    }

    fn keys(keys: &'static str) -> impl FnOnce(&mpsc::Sender<ToWorker>, &Flags) + Send {
        move |input, _| {
            for key in keys.chars() {
                input.send(ToWorker::Key(key)).unwrap();
            }
        }
    }

    #[test]
    fn the_keys_y_a_and_n_in_each_case_give_their_answers() {
        for (key, answer, echo) in [
            ("y", ShellAnswer::Once, "Y"),
            ("Y", ShellAnswer::Once, "Y"),
            ("a", ShellAnswer::Run, "A"),
            ("A", ShellAnswer::Run, "A"),
            ("n", ShellAnswer::Refuse, "N"),
            ("N", ShellAnswer::Refuse, "N"),
        ] {
            let (given, text, _) = confirm("echo hi", keys(key));
            assert_eq!(given, answer, "key {key}");
            assert!(
                text.contains(&format!(
                    "Run host command: echo hi? Y=once A=all N=no{echo}\n"
                )),
                "{text:?}"
            );
        }
    }

    #[test]
    fn other_keys_do_nothing() {
        let (given, _, _) = confirm("echo hi", keys("x\r q\x7fy"));
        assert_eq!(given, ShellAnswer::Once);
    }

    #[test]
    fn escape_is_the_answer_n_and_gives_no_escape_error() {
        let (given, text, link) = confirm("echo hi", |input, flags| {
            flags.escape.store(true, Ordering::SeqCst);
            input.send(ToWorker::Wake).unwrap();
        });
        assert_eq!(given, ShellAnswer::Refuse);
        assert!(text.contains("N=noN\n"), "{text:?}");
        assert_eq!(WorkerConsole(link).interrupt(), None);
    }

    #[test]
    fn a_quit_during_the_question_gives_no_and_stays() {
        let (given, _, link) = confirm("echo hi", |_, flags| {
            flags.quit.store(true, Ordering::SeqCst);
        });
        assert_eq!(given, ShellAnswer::Refuse);
        assert_eq!(WorkerConsole(link).interrupt(), Some(Interrupt::Quit));
    }

    #[test]
    fn a_key_typed_before_the_question_is_not_the_answer() {
        let (link, output, input) = link();
        input.send(ToWorker::Key('a')).unwrap();
        let link = Rc::new(RefCell::new(link));
        link.borrow_mut().keys.push_back('a');
        let pane = std::thread::spawn(move || {
            while let Ok(message) = output.recv_timeout(Duration::from_secs(5)) {
                if let FromWorker::Screen(ScreenChange::Text(part)) = message {
                    if part.contains(QUESTION) {
                        input.send(ToWorker::Key('y')).unwrap();
                        return;
                    }
                }
            }
        });
        let given = WorkerConsole(Rc::clone(&link)).confirm_shell("echo hi");
        assert_eq!(given, ShellAnswer::Once);
        pane.join().expect("the pane thread ends");
    }

    #[test]
    fn the_question_shows_no_control_character_and_no_format_character() {
        assert_eq!(
            shell_question("ls caf\u{e9}"),
            "Run host command: ls caf\u{e9}? Y=once A=all N=no"
        );
        // A carriage return or an escape code cannot hide the command
        assert_eq!(
            shell_question("rm x\rls\x1b"),
            "Run host command: rm x?ls?? Y=once A=all N=no"
        );
        // Nor can a format character: a zero width space, a direction
        // override or isolate, a byte order mark or a tag character
        assert_eq!(
            shell_question("a\u{200b}b\u{202e}c\u{2066}d\u{2069}e\u{feff}f\u{e0041}g\u{ad}h"),
            "Run host command: a?b?c?d?e?f?g?h? Y=once A=all N=no"
        );
    }

    #[test]
    fn a_command_longer_than_the_width_shows_each_character() {
        // The tail of a long command is not cut: it wraps on the next rows
        let command = format!("echo{}; rm -rf ~/issue214", " ".repeat(300));
        let (given, _, link) = confirm(&command, keys("y"));
        assert_eq!(given, ShellAnswer::Once);
        let link = link.borrow();
        let screen = &link.screen;
        assert!(command.len() > screen.width);
        let shown: String = screen
            .history
            .iter()
            .chain(&screen.grid)
            .flat_map(|row| row.glyphs.iter().map(|glyph| glyph.c))
            .collect();
        assert!(
            shown.contains(&format!("{QUESTION}{command}{CHOICES}Y")),
            "{shown:?}"
        );
    }

    #[test]
    fn run_is_the_run_command_also_as_a_short_form() {
        assert!(is_run(" RUN "));
        assert!(is_run("run"));
        assert!(!is_run("RUN 10"));
        assert!(!is_run("LIST"));
    }
}
