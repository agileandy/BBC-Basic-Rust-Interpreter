//! Issue 239: a program can set the clock with `TIME =` and the memory
//! values with `PAGE =`, `HIMEM =` and `LOMEM =`, as the BASIC 2 ROM does.

use crate::common::run_with_limit as run;

#[test]
fn test_time_set_to_zero_counts_from_zero() {
    let (result, output) = run(&["10 TIME = 0", "20 PRINT TIME < 10"]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "        -1\n");
}

#[test]
fn test_time_set_to_1000_counts_from_1000() {
    let (result, output) = run(&[
        "10 TIME = 1000",
        "20 PRINT TIME >= 1000",
        "30 PRINT TIME < 1010",
    ]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "        -1\n        -1\n");
}

#[test]
fn test_time_counts_on_after_the_assignment() {
    let (result, output) = run(&[
        "10 TIME = 0",
        "20 REPEAT UNTIL TIME >= 2",
        "30 PRINT TIME >= 2",
    ]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "        -1\n");
}

#[test]
fn test_time_assignment_after_a_colon_and_then() {
    let (result, output) = run(&[
        "10 X = 1 : TIME = 500",
        "20 IF X THEN TIME = 700",
        "30 PRINT TIME >= 700",
    ]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "        -1\n");
}

#[test]
fn test_time_with_a_string_is_type_mismatch() {
    let (result, _) = run(&["10 TIME = \"A\""]);

    assert!(result.unwrap_err().contains("Type mismatch"));
}

#[test]
fn test_time_with_tokens_after_the_value_is_an_error() {
    let (result, _) = run(&["10 TIME = 0 0"]);

    assert!(result.is_err());
}

#[test]
fn test_time_string_keeps_its_error() {
    let (result, _) = run(&["10 TIME$ = \"Mon,01 Jan 2026.00:00:00\""]);

    assert!(result.unwrap_err().contains("TIME$ cannot be set"));
}

#[test]
fn test_himem_set_to_himem_runs() {
    let (result, output) = run(&["10 HIMEM = HIMEM", "20 PRINT ~HIMEM"]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "      8000\n");
}

#[test]
fn test_himem_keeps_a_new_value() {
    let (result, output) = run(&["10 HIMEM = &7000", "20 PRINT ~HIMEM"]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "      7000\n");
}

#[test]
fn test_himem_keeps_only_16_bits() {
    let (result, output) = run(&["10 HIMEM = &12345", "20 PRINT ~HIMEM"]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "      2345\n");
}

#[test]
fn test_lower_himem_limits_dim_space() {
    let (result, _) = run(&["10 HIMEM = &1A00", "20 DIM B% 1000"]);

    assert!(result.unwrap_err().contains("No room"));
}

#[test]
fn test_lomem_moves_the_dim_space() {
    let (result, output) = run(&["10 LOMEM = &3000", "20 DIM B% 10", "30 PRINT ~LOMEM, ~B%"]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "      3000      3000\n");
}

#[test]
fn test_lomem_removes_the_variables_but_not_a_to_z() {
    let (result, output) = run(&[
        "10 A% = 7 : X = 5",
        "20 LOMEM = LOMEM",
        "30 PRINT A%",
        "40 PRINT X",
    ]);

    assert_eq!(output, "         7\n");
    assert!(result.unwrap_err().contains("No such variable"));
}

#[test]
fn test_clear_puts_lomem_back_to_top() {
    let (result, output) = run(&["10 LOMEM = &3000", "20 CLEAR", "30 PRINT LOMEM = TOP"]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "        -1\n");
}

#[test]
fn test_page_keeps_only_the_high_byte() {
    let (result, output) = run(&["10 PAGE = &1234", "20 PRINT ~PAGE"]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "      1200\n");
}

#[test]
fn test_page_set_to_page_runs() {
    let (result, output) = run(&["10 PAGE = PAGE", "20 PRINT ~PAGE"]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "      1900\n");
}

#[test]
fn test_variables_with_similar_names_still_work() {
    let (result, output) = run(&[
        "10 TIMER = 1 : PAGES = 2 : HIMEMX = 3 : LOMEMY = 4",
        "20 PRINT TIMER + PAGES + HIMEMX + LOMEMY",
    ]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "        10\n");
}
