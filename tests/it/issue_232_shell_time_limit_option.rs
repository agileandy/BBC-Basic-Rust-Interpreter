//! Issue #232: the start option `--shell-time-limit <seconds>` changes the
//! time limit of a host command. With no option, the limit is 30 seconds.

use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use bbc_basic_interpreter::shell;
use bbc_basic_interpreter::ui::{parse_options, Options, Start, USAGE};

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|arg| arg.to_string()).collect()
}

// ---------------------------------------------------------------- options

#[test]
fn the_option_sets_the_time_limit_at_any_position() {
    for list in [
        &["--allow-shell", "--shell-time-limit", "2"][..],
        &["--shell-time-limit", "2", "--allow-shell"],
        &["--allow-shell", "--shell-time-limit", "2", "--ide"],
        &["--ide", "--shell-time-limit", "2", "--allow-shell"],
        &[
            "--no-sound",
            "--shell-time-limit",
            "2",
            "--allow-shell",
            "--ide",
            "a.bas",
        ],
    ] {
        let options = parse_options(args(list)).expect("the options are correct");
        assert_eq!(
            options.shell_time_limit,
            Some(Duration::from_secs(2)),
            "{list:?}"
        );
        assert!(options.allow_shell, "{list:?}");
    }
    assert_eq!(
        parse_options(args(&[
            "--ide",
            "a.bas",
            "--allow-shell",
            "--shell-time-limit",
            "7"
        ])),
        Ok(Options {
            start: Start::Ide(Some("a.bas".to_string())),
            no_sound: false,
            allow_shell: true,
            shell_time_limit: Some(Duration::from_secs(7)),
        })
    );
}

#[test]
fn the_limits_of_the_value_are_1_and_86400() {
    for (value, seconds) in [("1", 1), ("86400", 86400)] {
        let options = parse_options(args(&["--allow-shell", "--shell-time-limit", value]))
            .expect("the value is correct");
        assert_eq!(options.shell_time_limit, Some(Duration::from_secs(seconds)));
    }
}

#[test]
fn with_no_option_the_limit_is_30_seconds() {
    let options = parse_options(args(&["--allow-shell"])).expect("the options are correct");
    assert_eq!(options.shell_time_limit, None);
    assert_eq!(shell::TIME_LIMIT, Duration::from_secs(30));
}

#[test]
fn a_bad_value_gives_the_usage_line() {
    for list in [
        &["--allow-shell", "--shell-time-limit", "0"][..],
        &["--allow-shell", "--shell-time-limit", "86401"],
        &["--allow-shell", "--shell-time-limit", "-1"],
        &["--allow-shell", "--shell-time-limit", "1.5"],
        &["--allow-shell", "--shell-time-limit", "ten"],
        &["--allow-shell", "--shell-time-limit", ""],
        &["--allow-shell", "--shell-time-limit"],
        &["--shell-time-limit", "--allow-shell"],
        &["--allow-shell", "--shell-time-limit", "--ide"],
        &[
            "--allow-shell",
            "--shell-time-limit",
            "2",
            "--shell-time-limit",
            "2",
        ],
    ] {
        assert_eq!(parse_options(args(list)), Err(USAGE), "{list:?}");
    }
}

#[test]
fn the_option_with_no_shell_permission_gives_the_usage_line() {
    for list in [
        &["--shell-time-limit", "2"][..],
        &["--shell-time-limit", "2", "--ide"],
        &["--no-sound", "--shell-time-limit", "2"],
    ] {
        assert_eq!(parse_options(args(list)), Err(USAGE), "{list:?}");
    }
}

#[test]
fn the_usage_line_shows_the_option() {
    assert_eq!(
        USAGE,
        "Usage: bbc-basic-interpreter [--no-sound] [--allow-shell [--shell-time-limit seconds]] [--ide [file]]"
    );
}

// ---------------------------------------------------------------- binary

/// Run the binary with the arguments. A thread reads stdout while the input
/// goes in. Give the exit code and stdout. Kill the binary after 10 seconds.
fn run_binary_with(arguments: &[&str], input: &str) -> (Option<i32>, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_bbc-basic-interpreter"))
        .args(arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("binary starts");
    let mut stdout = child.stdout.take().expect("stdout is piped");
    let reader = thread::spawn(move || {
        let mut output = String::new();
        let _ = stdout.read_to_string(&mut output);
        output
    });
    child
        .stdin
        .take()
        .expect("stdin is piped")
        .write_all(input.as_bytes())
        .expect("input is written");
    let deadline = Instant::now() + Duration::from_secs(10);
    let status = loop {
        if let Some(status) = child.try_wait().expect("child status") {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("interpreter did not stop within 10 seconds");
        }
        thread::sleep(Duration::from_millis(20));
    };
    (
        status.code(),
        reader.join().expect("reader thread completes"),
    )
}

#[test]
fn the_prompt_stops_a_command_at_the_limit_of_the_option() {
    let start = Instant::now();
    let (code, output) = run_binary_with(
        &["--allow-shell", "--shell-time-limit", "1"],
        "10 ON ERROR PRINT REPORT$; \" \"; STR$(ERR) : END\n20 SHELL \"sleep 5\"\nRUN\nEXIT\n",
    );
    let elapsed = start.elapsed();
    assert_eq!(code, Some(0));
    assert!(output.contains("> > > Shell time limit 161\n"), "{output}");
    assert!(elapsed >= Duration::from_secs(1), "{elapsed:?}");
    assert!(elapsed < Duration::from_secs(4), "{elapsed:?}");
}

#[test]
fn the_binary_gives_the_usage_line_for_a_bad_value() {
    for arguments in [
        &["--allow-shell", "--shell-time-limit", "0"][..],
        &["--shell-time-limit", "2"],
    ] {
        let (code, output) = run_binary_with(arguments, "EXIT\n");
        assert_eq!(code, Some(2), "{arguments:?}");
        assert_eq!(output, "", "{arguments:?}");
    }
}
