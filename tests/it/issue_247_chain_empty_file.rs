//! Issue #247: `CHAIN` of a file with no program lines ends the run with no
//! error. In the BASIC 2 ROM, CHAIN (&BF2A) loads the file and jumps into
//! RUN (&BD14). RUN clears the variables and runs from PAGE, so an empty
//! program ends at once. Each test writes its program files to its own
//! temporary directory.

use crate::common::{run_in_dir, run_with_limit};
use std::fs;
use std::path::{Path, PathBuf};

/// A new empty directory with a name that only this test uses.
fn test_dir(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("bbc_issue247_{}_{}", test, std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("test directory is made");
    dir
}

/// Write an empty file `dir/empty.bbas` and give its path as text.
fn empty_program(dir: &Path) -> String {
    let path = dir.join("empty.bbas");
    fs::write(&path, "").expect("program file is written");
    path.to_string_lossy().into_owned()
}

/// Run the program lines with the time limit of `run_with_limit`.
fn run(source: &[String]) -> (Result<(), String>, String) {
    let lines: Vec<&str> = source.iter().map(String::as_str).collect();
    run_with_limit(&lines)
}

#[test]
fn a_program_chains_an_empty_file_and_the_run_ends_with_no_error() {
    let dir = test_dir("program");
    let path = empty_program(&dir);
    let (result, output) = run(&[
        "10 PRINT \"FIRST\"".to_string(),
        format!("20 CHAIN \"{}\"", path),
        "30 PRINT \"NOT HERE\"".to_string(),
    ]);
    assert_eq!(result, Ok(()));
    assert_eq!(output, "FIRST\n");
}

#[test]
fn on_error_does_not_run_after_a_chain_of_an_empty_file() {
    let dir = test_dir("on_error");
    let path = empty_program(&dir);
    let (result, output) = run(&[
        "10 ON ERROR PRINT \"CAUGHT \";ERR: END".to_string(),
        format!("20 CHAIN \"{}\"", path),
    ]);
    assert_eq!(result, Ok(()));
    assert_eq!(output, "");
}

#[test]
fn the_binary_chains_an_empty_file_from_a_program_and_from_the_prompt() {
    let dir = test_dir("binary");
    empty_program(&dir);
    let (_, output) = run_in_dir(
        &dir,
        &[
            "CHAIN \"empty\"",
            "10 CHAIN \"empty\"",
            "RUN",
            "PRINT \"PROMPT\"",
            "EXIT",
        ],
    );
    assert!(!output.contains("Error"), "{}", output);
    assert!(!output.contains("No program to run"), "{}", output);
    assert!(output.contains("PROMPT\n"), "{}", output);
}

#[test]
fn run_with_no_program_still_gives_its_message() {
    // D2: RUN typed at the prompt keeps its behaviour
    let dir = test_dir("run");
    let (_, output) = run_in_dir(&dir, &["RUN", "EXIT"]);
    assert!(output.contains("No program to run"), "{}", output);
}
