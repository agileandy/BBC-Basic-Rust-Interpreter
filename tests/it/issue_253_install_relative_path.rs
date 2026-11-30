//! Issue #253: INSTALL of a relative name with a directory part, such as
//! "lib/numbers", searches the directory of the program file first, then the
//! working directory. Before, only the working directory was used, so a
//! program found its libraries only from one start directory.

use crate::common::run_in_dir;
use std::fs;
use std::path::{Path, PathBuf};

/// An empty directory for one test
fn test_dir(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("bbc_issue_253_{}_{}", test, std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("test dir is made");
    dir
}

/// Write `lib/rel.bbas` in `dir`, with a procedure that prints `text`
fn write_library(dir: &Path, text: &str) {
    fs::create_dir_all(dir.join("lib")).expect("lib dir is made");
    let source = format!("DEF PROCrel\nPRINT \"{text}\"\nENDPROC\n");
    fs::write(dir.join("lib/rel.bbas"), source).expect("library is written");
}

/// Write `prog.bas` in `dir`, which installs "lib/rel" and calls it
fn write_program(dir: &Path) -> String {
    let path = dir.join("prog.bas");
    fs::write(&path, "10 INSTALL \"lib/rel\"\n20 PROCrel\n").expect("program is written");
    path.to_string_lossy().into_owned()
}

#[test]
fn a_name_with_a_directory_part_is_found_from_the_program_directory() {
    let program_dir = test_dir("program");
    let start_dir = test_dir("program_start");
    write_library(&program_dir, "program directory");
    let program = write_program(&program_dir);

    let (_, output) = run_in_dir(&start_dir, &[&format!("CHAIN \"{program}\""), "EXIT"]);

    assert!(output.contains("program directory"), "{output}");
    assert!(!output.contains("File not found"), "{output}");
}

#[test]
fn the_program_directory_comes_before_the_working_directory() {
    let program_dir = test_dir("order_program");
    let start_dir = test_dir("order_start");
    write_library(&program_dir, "program directory");
    write_library(&start_dir, "working directory");
    let program = write_program(&program_dir);

    let (_, output) = run_in_dir(&start_dir, &[&format!("CHAIN \"{program}\""), "EXIT"]);

    assert!(output.contains("program directory"), "{output}");
    assert!(!output.contains("working directory"), "{output}");
}

#[test]
fn the_working_directory_is_used_when_the_program_directory_has_no_file() {
    let program_dir = test_dir("cwd_program");
    let start_dir = test_dir("cwd_start");
    write_library(&start_dir, "working directory");
    let program = write_program(&program_dir);

    let (_, output) = run_in_dir(&start_dir, &[&format!("CHAIN \"{program}\""), "EXIT"]);

    assert!(output.contains("working directory"), "{output}");
}

#[test]
fn a_name_that_starts_with_a_dot_uses_only_the_working_directory() {
    let program_dir = test_dir("dot_program");
    let start_dir = test_dir("dot_start");
    write_library(&program_dir, "program directory");
    write_library(&start_dir, "working directory");
    let path = program_dir.join("prog.bas");
    fs::write(&path, "10 INSTALL \"./lib/rel\"\n20 PROCrel\n").expect("program is written");

    let (_, output) = run_in_dir(
        &start_dir,
        &[&format!("CHAIN \"{}\"", path.display()), "EXIT"],
    );

    assert!(output.contains("working directory"), "{output}");
    assert!(!output.contains("program directory"), "{output}");
}

#[test]
fn the_library_demo_runs_from_the_examples_directory() {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples");

    let (_, output) = run_in_dir(&examples, &["CHAIN \"library_demo.bas\"", "EXIT"]);

    assert!(!output.contains("Error"), "{output}");
    assert!(output.contains("clamp 100"), "{output}");
}

#[test]
fn the_library_demo_runs_from_another_directory() {
    let start_dir = test_dir("demo_start");
    let demo = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/library_demo.bas");

    let (_, output) = run_in_dir(
        &start_dir,
        &[&format!("CHAIN \"{}\"", demo.display()), "EXIT"],
    );

    assert!(!output.contains("Error"), "{output}");
    assert!(output.contains("clamp 100"), "{output}");
}
