//! SHELL$, SHELL, SHELLSTATUS and SHELLERROR$: run a host command (an
//! extension, issue #213). Each form first checks the permission
//! `--allow-shell`. With no permission, no process starts.
//!
//! A variable or an array with one of these names has priority, so that old
//! programs do not change (the rule of issue #140).

use super::Executor;
use crate::error::{BBCBasicError, Result};
use crate::executor::{Interrupt, ShellAnswer};
use crate::parser::Expression;
use crate::shell::{self, CtrlC, End, Mode, Watch};
use std::time::Duration;

/// The permission and the values of the last command.
#[derive(Debug)]
pub(super) struct ShellState {
    /// True after `--allow-shell`
    allowed: bool,
    /// The exit status of the last command. 0 before the first command.
    status: i32,
    /// The standard error of the last command, with no final new line
    error: String,
    /// The longest time that a command can run
    limit: Duration,
    /// True after the answer Run of the console, until the next run
    /// starts (issue #214)
    confirmed: bool,
}

impl Default for ShellState {
    fn default() -> Self {
        Self {
            allowed: false,
            status: 0,
            error: String::new(),
            limit: shell::TIME_LIMIT,
            confirmed: false,
        }
    }
}

/// True for a control character that the SHELL statement does not show:
/// each one other than CR, LF and TAB. On the screen, ESC, VDU 12, VDU 22
/// and the others change the screen.
fn is_hidden_control(c: char) -> bool {
    c.is_ascii_control() && !matches!(c, '\r' | '\n' | '\t')
}

/// The watch of a command of the executor: the stop check of the run loop,
/// and the screen for the output of the SHELL statement.
struct ExecutorWatch<'a> {
    executor: &'a mut Executor,
    /// The interrupt that stopped the command
    interrupt: Option<Interrupt>,
    /// Ctrl-C at the prompt, which has no console
    ctrl_c: Option<CtrlC>,
}

impl Watch for ExecutorWatch<'_> {
    /// The stop check of the console, or Ctrl-C at the prompt as Escape.
    fn stop(&mut self) -> bool {
        self.interrupt = self.executor.take_interrupt();
        if self.ctrl_c.as_ref().is_some_and(CtrlC::take) {
            self.interrupt = Some(Interrupt::Escape);
        }
        self.interrupt.is_some()
    }

    /// Show the text with no hidden control characters. A line feed starts
    /// a new line at column 0.
    fn output(&mut self, text: &str) {
        let text: String = text.chars().filter(|&c| !is_hidden_control(c)).collect();
        if self.executor.console.0.is_none() && !self.executor.keep_output {
            self.executor.write_to_stdout(&text);
            return;
        }
        let mut lines = text.split('\n');
        if let Some(first) = lines.next() {
            self.executor.print_output(first);
        }
        for line in lines {
            self.executor.print_new_line();
            self.executor.print_output(line);
        }
    }
}

impl Executor {
    /// Permit the shell forms (`--allow-shell`). The default is false.
    pub fn set_allow_shell(&mut self, allowed: bool) {
        self.shell.allowed = allowed;
    }

    /// Change the time limit of a command. The default is 30 seconds.
    pub fn set_shell_time_limit(&mut self, limit: Duration) {
        self.shell.limit = limit;
    }

    /// A run starts: the answer Run of the last run ends, and the next host
    /// command asks again (issue #214).
    pub(crate) fn reset_shell_answer(&mut self) {
        self.shell.confirmed = false;
    }

    /// Ask the console to permit the host command `text`, until the answer
    /// Run (issue #214). Give true to run it. Give false at a Quit: the
    /// command does not run, and the run loop ends the program. With no
    /// console (the prompt mode), the user gave `--allow-shell`, so no
    /// question comes. Each form that starts a process calls this first.
    fn confirm_command(&mut self, text: &str) -> Result<bool> {
        if self.shell.confirmed {
            return Ok(true);
        }
        let Some(console) = self.console.0.as_mut() else {
            return Ok(true);
        };
        let answer = console.confirm_shell(text);
        // The question moved the cursor of the console to a new line: COUNT,
        // the comma zones and TAB start from its column
        self.follow_console_column();
        match answer {
            ShellAnswer::Once => Ok(true),
            ShellAnswer::Run => {
                self.shell.confirmed = true;
                Ok(true)
            }
            ShellAnswer::Refuse => match self.take_interrupt() {
                Some(Interrupt::Quit) => Ok(false),
                // Not with the IDE console: it takes Escape at the question
                // as the answer N, so the refusal gives ERR 160. Another
                // console can keep the Escape pending.
                Some(Interrupt::Escape) => Err(BBCBasicError::Escape),
                None => Err(BBCBasicError::ShellRefused),
            },
        }
    }

    /// Tell if `name(...)` is a call of SHELL$.
    pub(super) fn is_shell_call(&self, name: &str) -> bool {
        name == "SHELL$" && !self.variables.has_array(name)
    }

    /// Tell if `name` is SHELLSTATUS, and not a variable.
    pub(super) fn is_shell_status(&self, name: &str) -> bool {
        name == "SHELLSTATUS" && !self.variables.has_variable(name)
    }

    /// Tell if `name` is SHELLERROR$, and not a variable.
    pub(super) fn is_shell_error(&self, name: &str) -> bool {
        name == "SHELLERROR$" && !self.variables.has_variable(name)
    }

    /// The error if the shell is not permitted.
    fn check_shell(&self) -> Result<()> {
        if self.shell.allowed {
            Ok(())
        } else {
            Err(BBCBasicError::ShellNotPermitted)
        }
    }

    /// SHELLSTATUS: the exit status of the last command.
    pub(super) fn shell_status(&self) -> Result<i32> {
        self.check_shell()?;
        Ok(self.shell.status)
    }

    /// SHELLERROR$: the standard error of the last command.
    pub(super) fn shell_error(&self) -> Result<String> {
        self.check_shell()?;
        Ok(self.shell.error.clone())
    }

    /// SHELL$(command$): the standard output, with one final new line removed.
    pub(super) fn eval_shell_function(&mut self, args: &[Expression]) -> Result<String> {
        self.check_shell()?;
        let [command] = args else {
            return Err(BBCBasicError::SyntaxError {
                message: "SHELL$ requires 1 argument".to_string(),
                line: None,
            });
        };
        let command = self.eval_string(command)?;
        self.run_shell(&command, Mode::Collect)
    }

    /// SHELL command$: show the standard output on the screen as it comes,
    /// with no string limit.
    pub(super) fn execute_shell(&mut self, command: &Expression) -> Result<()> {
        self.check_shell()?;
        let command = self.eval_string(command)?;
        self.run_shell(&command, Mode::Stream).map(|_| ())
    }

    /// Run `/bin/sh -c command`, keep its status and its error output, and
    /// give its standard output (empty in `Mode::Stream`). Escape stops the
    /// command with the error Escape. A Quit stops the command with no
    /// error: the Quit stays, and the run loop then ends the program.
    fn run_shell(&mut self, command: &str, mode: Mode) -> Result<String> {
        self.check_shell()?;
        // A pending interrupt starts no process: an earlier command of the
        // same statement can have stopped at a Quit, which stays
        match self.take_interrupt() {
            Some(Interrupt::Escape) => return Err(BBCBasicError::Escape),
            Some(Interrupt::Quit) => return Ok(String::new()),
            None => {}
        }
        if !self.confirm_command(command)? {
            return Ok(String::new());
        }
        let limit = self.shell.limit;
        // The prompt has no console: Ctrl-C must stop the command, not the
        // interpreter
        let ctrl_c = self.console.0.is_none().then(CtrlC::catch);
        let mut watch = ExecutorWatch {
            executor: self,
            interrupt: None,
            ctrl_c,
        };
        let ended = shell::run(shell::sh(command), limit, mode, &mut watch);
        let interrupt = watch.interrupt;
        // The old action of SIGINT comes back here
        drop(watch);
        let ended = match ended {
            Ok(ended) => ended,
            // The shell did not start: the status of sh for a missing command
            Err(error) => {
                self.shell.status = 127;
                self.shell.error = error.to_string();
                return Ok(String::new());
            }
        };
        self.shell.status = ended.status;
        self.shell.error = ended.stderr;
        match ended.end {
            End::Exited => Ok(ended.stdout),
            End::TimeLimit => Err(BBCBasicError::ShellTimeLimit),
            End::Stopped if interrupt == Some(Interrupt::Quit) => Ok(String::new()),
            End::Stopped => Err(BBCBasicError::Escape),
            End::TooLong => Err(BBCBasicError::StringTooLong),
            End::Suspended => Err(BBCBasicError::ShellStopped),
        }
    }

    /// Write output of the SHELL statement to stdout at once, with no copy
    /// in the output buffer, so that a large output uses no memory. Keep the
    /// print column as PRINT does: CR and LF set it to 0.
    fn write_to_stdout(&mut self, text: &str) {
        use std::io::Write;
        for c in text.chars() {
            match c {
                '\r' | '\n' => self.column = 0,
                _ => self.column += 1,
            }
        }
        let mut stdout = std::io::stdout().lock();
        // A closed stdout is not an error of the program
        let _ = stdout.write_all(text.as_bytes());
        let _ = stdout.flush();
    }
}
