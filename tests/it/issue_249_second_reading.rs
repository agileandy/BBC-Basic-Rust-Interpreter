//! Issue #249: the second reading of a line (issue #246) is faster and more
//! exact. The keyword maps are built once. A second reading with a statement
//! keyword where a value is expected is not kept. If both readings fail, the
//! error of the second reading is given when it is more specific.

use crate::common::run_with_limit;
use bbc_basic_interpreter::commands::run_command;
use bbc_basic_interpreter::executor::Executor;
use bbc_basic_interpreter::program::ProgramStore;
use bbc_basic_interpreter::tokenizer::{detokenize, tokenize};
use std::time::{Duration, Instant};

/// `PRINTTOTAL` is not read again as `PRINT TO TAL`, so the line keeps the
/// first reading and its error
#[test]
fn print_total_is_not_read_as_print_to_tal() {
    let (result, _) = run_with_limit(&["10 TOTAL=5", "20 PRINTTOTAL"]);

    assert_eq!(
        result,
        Err("Syntax error at line 20: Invalid assignment".to_string())
    );
    assert_eq!(
        detokenize(&tokenize("20 PRINTTOTAL").expect("line tokenizes")).expect("line lists"),
        "20 PRINTTOTAL"
    );
}

/// The first reading of `PRINTMID$A$` is an assignment. The second reading
/// gives the real fault.
#[test]
fn print_mid_with_no_bracket_gives_the_mid_error() {
    let (result, _) = run_with_limit(&["10 PRINTMID$A$"]);

    assert_eq!(
        result,
        Err("Syntax error at line 10: Expected '(' after MID$".to_string())
    );
}

/// A statement keyword after a keyword that it can follow is not a value
#[test]
fn compact_statement_keyword_pairs_still_run() {
    let (result, output) = run_with_limit(&[
        "10 TRACEON:TRACEOFF:ONERRORGOTO40",
        "20 PROCHI:END",
        "30 DEFPROCHI:PRINT\"HI\":ENDPROC",
    ]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "HI\n");
}

/// A name with a `%` or a `$` before its last character is not a parse of
/// the first reading, so `X=A%MOD3` is `X = A% MOD 3` (finding F1 of #248)
#[test]
fn a_typed_name_and_a_keyword_with_no_space_are_two_words() {
    let (result, output) = run_with_limit(&["10 A%=7:X=A%MOD3:PRINT X", "20 PRINTA%MOD3"]);

    assert_eq!(result, Ok(()));
    assert_eq!(output, "         1\n         1\n");
    assert_eq!(
        detokenize(&tokenize("10 X=A%MOD3").expect("line tokenizes")).expect("line lists"),
        "10 X = A% MOD 3"
    );
}

/// The LOAD of a 2000-line program takes less than 2 seconds
#[test]
fn load_of_a_2000_line_program_is_fast() {
    let dir = std::env::temp_dir().join(format!("bbc_issue249_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir is made");
    let file = dir.join("BIG.bbas");
    let text: String = (1..=2000)
        .map(|n| {
            format!(
                "{} A%=A%+{}:PRINT A%;\" \";B$:FORI%=1TO3:PRINTI%;:NEXT\n",
                n * 10,
                n
            )
        })
        .collect();
    std::fs::write(&file, text).expect("file is written");
    let mut executor = Executor::new();
    let mut program = ProgramStore::new();

    let start = Instant::now();
    let result = run_command(
        &mut executor,
        &mut program,
        &format!("LOAD \"{}\"", file.display()),
    );
    let elapsed = start.elapsed();
    std::fs::remove_dir_all(&dir).ok();

    assert!(result.is_ok(), "{result:?}");
    eprintln!("LOAD of 2000 lines: {elapsed:?}");
    assert!(elapsed < Duration::from_secs(2), "{elapsed:?}");
}
