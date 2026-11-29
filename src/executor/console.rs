//! The seam between the interpreter and the screen and keyboard of a front
//! end (issue #171).
//!
//! With no console, the executor uses standard output and standard input,
//! as the command prompt does. The IDE gives a console that sends the text
//! to its run pane and takes the keys from it.

use crate::graphics::{GraphicsSystem, ScreenMode};
use std::time::Duration;

/// A request to stop the program. The run loop asks for it before each
/// statement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Interrupt {
    /// The Escape key: the error `Escape` (ERR 17). ON ERROR can trap it.
    Escape,
    /// The front end closes: the program stops at once, with no error.
    Quit,
}

/// A move of the text cursor (issue #200).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorMove {
    /// VDU 31 and TAB(x, y): to column x of row y
    To(u8, u8),
    /// VDU 8: one column left
    Left,
    /// VDU 9: one column right
    Right,
    /// VDU 10: one row down, in the same column
    Down,
    /// VDU 11: one row up
    Up,
    /// VDU 30: to the top left
    Home,
}

/// The answer of the user to the question before a host command (issue
/// #214).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellAnswer {
    /// Run this command. The next command asks again.
    Once,
    /// Run this command and each other command until the end of the run
    Run,
    /// Do not run the command: the error ERR 160
    Refuse,
}

/// The screen and the keyboard of a front end.
pub trait Console {
    /// Show program text. A line feed starts a new line, a carriage return
    /// goes to column 0, and a backspace goes back one column.
    fn write(&mut self, text: &str);

    /// Clear the text screen (CLS).
    fn clear(&mut self);

    /// Read one line for INPUT, with no line end. None if an interrupt
    /// stopped the read, or at the end of input.
    fn read_line(&mut self) -> Option<String>;

    /// Read one key for GET or INKEY. With a limit, wait for a maximum of
    /// the limit. None if no key comes.
    fn read_key(&mut self, limit: Option<Duration>) -> Option<char>;

    /// Give the pending interrupt, if there is one. An Escape stops the
    /// program one time, so this call clears it. A Quit stays.
    fn interrupt(&mut self) -> Option<Interrupt>;

    /// Empty the buffer of the keys that came before a read: `*FX 15` and
    /// `*FX 21,0` (issue #29). The default does nothing.
    fn flush_keys(&mut self) {}

    /// Ask the user to permit the host command `command` (issue #214). The
    /// executor asks only with `--allow-shell`, and not after the answer
    /// Run in the same run. The default gives Once: no question.
    fn confirm_shell(&mut self, _command: &str) -> ShellAnswer {
        ShellAnswer::Once
    }

    /// MODE selected a screen mode. A clear of the screen comes after it.
    /// The default does nothing (issue #174).
    fn screen_mode(&mut self, _mode: ScreenMode) {}

    /// The text colours changed (COLOUR, VDU 17 or MODE): the logical
    /// foreground and background colours. The default does nothing.
    fn text_colours(&mut self, _foreground: u8, _background: u8) {}

    /// Move the text cursor, and give true. A console that cannot move its
    /// cursor gives false: the default (issue #200). The executor then
    /// sends the codes of the prompt mode as text.
    fn move_cursor(&mut self, _movement: CursorMove) -> bool {
        false
    }

    /// The text cursor: the column and the row, if the console has a text
    /// screen with rows. The default gives None.
    fn cursor(&mut self) -> Option<(usize, usize)> {
        None
    }

    /// See the graphics canvas and the screen mode at the stop check, before
    /// each statement. A front end that shows the canvas reads it here
    /// (issue #173). The call must be fast when the canvas did not change.
    /// With no implementation, it does nothing.
    fn see_graphics(&mut self, _graphics: &GraphicsSystem, _mode: ScreenMode) {}
}

/// The console of an executor, if a front end gave one.
#[derive(Default)]
pub(super) struct ConsoleSlot(pub(super) Option<Box<dyn Console>>);

impl std::fmt::Debug for ConsoleSlot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0.is_some() {
            "Some(<console>)"
        } else {
            "None"
        })
    }
}
