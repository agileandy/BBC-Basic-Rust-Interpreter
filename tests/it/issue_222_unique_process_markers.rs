//! Issue #222: the tests of issue #213 look for their `sleep` processes
//! with `pgrep`. A marker that is unique to the test run and to each call
//! keeps them from finding the processes of a second test run.

use std::process::{Child, Command};

use crate::issue_213_shell_command::{sleep_runs, unique_duration};

/// Start `sleep <duration>` with no shell.
fn start_sleep(duration: &str) -> Child {
    Command::new("sleep")
        .arg(duration)
        .spawn()
        .expect("sleep starts")
}

fn stop(mut child: Child) {
    let _ = child.kill();
    let _ = child.wait();
}

#[test]
fn test_each_call_gives_a_different_duration() {
    let first = unique_duration();
    let second = unique_duration();
    assert_ne!(first, second);
    assert_eq!(
        first.len(),
        second.len(),
        "no marker starts a different one"
    );
}

#[test]
fn test_the_duration_holds_the_process_number_of_the_test() {
    let duration = unique_duration();
    let process = format!("{:07}", std::process::id());
    assert!(
        duration.starts_with(&format!("213.{process}")),
        "{duration}"
    );
    assert!(duration.parse::<f64>().is_ok(), "{duration}");
}

#[test]
fn test_a_running_sleep_with_the_duration_is_found() {
    let duration = unique_duration();
    let child = start_sleep(&duration);
    std::thread::sleep(std::time::Duration::from_millis(100));
    let found = sleep_runs(&duration);
    stop(child);
    assert!(found, "sleep {duration}");
}

#[test]
fn test_the_sleep_of_a_different_run_is_not_found() {
    // The fixed marker that the tests of issue #213 used before this issue
    let other = start_sleep("213.25");
    let mine = unique_duration();
    std::thread::sleep(std::time::Duration::from_millis(100));
    let found = sleep_runs(&mine);
    stop(other);
    assert!(!found, "sleep {mine}");
}
