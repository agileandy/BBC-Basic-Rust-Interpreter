//! Issue #218: a keyword that ends in `$` ends the word, so `CHR$65` is
//! `CHR$` and `65`, as in the keyword table of the BBC BASIC 2 ROM.
//! A `$` ends a variable name, so no variable name starts with `CHR$`.

use crate::common::{run_binary_read_first, run_with_limit as run};

/// Each program, and the text that it prints. The argument follows the
/// keyword with no space.
const CASES: &[(&[&str], &str)] = &[
    (&["10 PRINT CHR$65"], "A\n"),
    (&["10 PRINT CHR$65;CHR$66"], "AB\n"),
    (&["10 X% = 67", "20 A$=CHR$X%", "30 PRINT A$"], "C\n"),
    (&["10 X = 68", "20 PRINT CHR$X"], "D\n"),
    (&["10 PRINT STR$12"], "12\n"),
    (&["10 V = 34", "20 PRINT STR$V"], "34\n"),
    (&["10 PRINT \"[\";INKEY$0;\"]\""], "[]\n"),
];

#[test]
fn test_each_dollar_keyword_with_an_argument_and_no_space() {
    for &(source, expected) in CASES {
        let (result, output) = run(source);

        assert_eq!(result, Ok(()), "{source:?}");
        assert_eq!(output, expected, "{source:?}");
    }
}

/// LIST prints the line from its tokens, and the tokens keep no spaces. So
/// LIST puts a space after the keyword, as for `CHR$ 65` typed with a space.
#[test]
fn test_list_puts_a_space_after_the_keyword() {
    let output = run_binary_read_first("10 PRINT CHR$65;CHR$66\n20 A$=CHR$X%\nLIST\nEXIT\n");

    assert!(output.contains("10 PRINT CHR$ 65;CHR$ 66\n"), "{output:?}");
    assert!(output.contains("20 A$ = CHR$ X%\n"), "{output:?}");
}

/// The text that LIST prints runs with the same result
#[test]
fn test_the_listed_line_runs_the_same() {
    let (result, output) = run(&["10 PRINT CHR$ 65;CHR$ 66"]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "AB\n");
}

#[test]
fn test_a_variable_and_an_array_named_chr_still_work() {
    let (result, output) = run(&[
        "10 CHR = 5",
        "20 CHR% = 6",
        "30 DIM CHR(2)",
        "40 CHR(1) = 7",
        "50 PRINT CHR;CHR%;CHR(1)",
    ]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "         567\n");
}

#[test]
fn test_a_lower_case_word_is_still_a_name() {
    let (result, _) = run(&["10 PRINT chr$65"]);

    assert_eq!(
        result,
        Err("No such variable: chr$65 at line 10".to_string())
    );
}
