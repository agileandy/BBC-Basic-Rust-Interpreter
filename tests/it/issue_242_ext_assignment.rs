//! Issue #242: `EXT#channel = length` sets the length of an open file.

use crate::common::run_lines as run;
use std::path::PathBuf;

/// Make an empty temporary directory for one test and return a file path in it.
fn temp_file(name: &str) -> String {
    let dir: PathBuf =
        std::env::temp_dir().join(format!("bbc_issue_242_{}_{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir is created");
    dir.join("data.bin").to_string_lossy().into_owned()
}

/// Give the length of the file on the disk.
fn file_length(file: &str) -> u64 {
    std::fs::metadata(file).expect("file exists").len()
}

#[test]
fn test_ext_assignment_cuts_an_openout_file() {
    let file = temp_file("openout_cut");
    let open = format!("10 X = OPENOUT(\"{}\")", file);
    let (result, output) = run(&[
        &open,
        "20 FOR I = 1 TO 10 : BPUT#X, 65 : NEXT",
        "30 EXT#X = 4",
        "40 PRINT EXT#X; \" \"; PTR#X",
        "50 CLOSE#X",
    ]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "         4 4\n");
    assert_eq!(file_length(&file), 4);
}

#[test]
fn test_ext_assignment_keeps_a_pointer_that_is_before_the_new_end() {
    let file = temp_file("pointer_before_end");
    let open = format!("10 X = OPENOUT(\"{}\")", file);
    let (result, output) = run(&[
        &open,
        "20 FOR I = 1 TO 10 : BPUT#X, 65 : NEXT",
        "30 PTR#X = 2",
        "40 EXT#X = 6",
        "50 BPUT#X, 66",
        "60 PRINT EXT#X; \" \"; PTR#X",
        "70 CLOSE#X",
    ]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "         6 3\n");
    assert_eq!(std::fs::read(&file).unwrap(), b"AABAAA");
}

#[test]
fn test_ext_assignment_cuts_an_openup_file() {
    let file = temp_file("openup_cut");
    std::fs::write(&file, b"ABCDEFGHIJ").unwrap();
    let open = format!("10 X = OPENUP(\"{}\")", file);
    let (result, output) = run(&[
        &open,
        "20 PTR#X = 8",
        "30 EXT#X = 4",
        "40 PRINT EXT#X; \" \"; PTR#X; \" \"; EOF#X",
        "50 PTR#X = 1",
        "60 PRINT BGET#X",
        "70 CLOSE#X",
    ]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "         4 4 -1\n        66\n");
    assert_eq!(std::fs::read(&file).unwrap(), b"ABCD");
}

#[test]
fn test_ext_assignment_with_an_expression_channel_and_length() {
    let file = temp_file("expressions");
    let open = format!("10 X% = OPENOUT(\"{}\")", file);
    let (result, _) = run(&[
        &open,
        "20 FOR I = 1 TO 10 : BPUT#X%, 65 : NEXT",
        "30 N = 2 : EXT#(X%) = N * 3 : CLOSE#X%",
    ]);

    assert_eq!(result, Ok(()));
    assert_eq!(file_length(&file), 6);
}

#[test]
fn test_ext_assignment_on_a_closed_channel_is_the_channel_error() {
    let file = temp_file("closed");
    let open = format!("10 X = OPENOUT(\"{}\")", file);
    let ext = run(&[&open, "20 CLOSE#X", "30 EXT#X = 0"]).0;
    let ptr = run(&[&open, "20 CLOSE#X", "30 PTR#X = 0"]).0;

    assert!(ext.is_err());
    assert_eq!(ext, ptr);
}

#[test]
fn test_ext_assignment_on_an_openin_file_is_the_write_error() {
    let file = temp_file("openin");
    std::fs::write(&file, b"ABCDEFGHIJ").unwrap();
    let open = format!("10 X = OPENIN(\"{}\")", file);
    let ext = run(&[&open, "20 EXT#X = 4"]).0;
    let bput = run(&[&open, "20 BPUT#X, 65"]).0;

    assert!(ext.is_err());
    assert_eq!(ext, bput);
    assert_eq!(file_length(&file), 10);
}

#[test]
fn test_ext_assignment_with_no_equals_is_a_syntax_error() {
    let file = temp_file("no_equals");
    let open = format!("10 X = OPENOUT(\"{}\")", file);
    let (result, _) = run(&[&open, "20 EXT#X"]);

    assert!(result.unwrap_err().contains("Syntax error"));
}

#[test]
fn test_ext_function_and_similar_variable_names_still_work() {
    let file = temp_file("similar_names");
    let open = format!("10 X = OPENOUT(\"{}\")", file);
    let (result, output) = run(&[
        &open,
        "20 BPUT#X, 1 : BPUT#X, 2",
        "30 EXTRA = 5 : ext = 7 : L = EXT#X",
        "40 PRINT EXTRA; ext; L",
        "50 CLOSE#X",
    ]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "         572\n");
}
