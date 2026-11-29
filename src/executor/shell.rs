//! SHELL$, SHELL, SHELLSTATUS and SHELLERROR$: run a host command (an
//! extension, issue #213). Each form first checks the permission
//! `--allow-shell`. With no permission, no process starts.
//!
//! A variable or an array with one of these names has priority, so that old
//! programs do not change (the rule of issue #140).

use super::Executor;
use crate::error::{BBCBasicError, Result};
use crate::parser::Expression;
use crate::shell::{self, End};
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
}

impl Default for ShellState {
    fn default() -> Self {
        Self {
            allowed: false,
            status: 0,
            error: String::new(),
            limit: shell::TIME_LIMIT,
        }
    }
}

/// The text with one final new line removed.
fn without_final_new_line(mut text: String) -> String {
    if text.ends_with('\n') {
        text.pop();
    }
    text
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
        self.run_shell(&command).map(without_final_new_line)
    }

    /// SHELL command$: show the standard output on the screen.
    pub(super) fn execute_shell(&mut self, command: &Expression) -> Result<()> {
        self.check_shell()?;
        let command = self.eval_string(command)?;
        let output = self.run_shell(&command)?;
        let mut lines = output.split('\n');
        if let Some(first) = lines.next() {
            self.print_output(first);
        }
        for line in lines {
            self.print_new_line();
            self.print_output(line);
        }
        Ok(())
    }

    /// Run `/bin/sh -c command`, keep its status and its error output, and
    /// give its standard output. Escape stops the command.
    fn run_shell(&mut self, command: &str) -> Result<String> {
        self.check_shell()?;
        let limit = self.shell.limit;
        let ended = shell::run(shell::sh(command), limit, &mut || {
            self.take_interrupt().is_some()
        });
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
        self.shell.error = without_final_new_line(ended.stderr);
        match ended.end {
            End::Exited => Ok(ended.stdout),
            End::TimeLimit => Err(BBCBasicError::ShellTimeLimit),
            End::Stopped => Err(BBCBasicError::Escape),
            End::TooLong => Err(BBCBasicError::StringTooLong),
        }
    }
}
