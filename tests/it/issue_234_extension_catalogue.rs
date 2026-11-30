//! Issue #234: the extension keywords in the catalogue of the code helper.
//! Each extension statement and function has an entry with the extension
//! mark. No keyword of the tokenizer has the mark.

use std::collections::HashSet;

use bbc_basic_interpreter::tokenizer::create_keyword_maps;
use bbc_basic_interpreter::ui::assist::catalogue::{entries, find, Kind};

use crate::common::run_with_limit;

/// The names of the extensions. The code has no single list of them. The
/// sources are the README sections "Non-Standard Extensions" and "Host
/// commands and Python", the table of `src/extensions/mod.rs`, and the name
/// matches of the parser, the executor and `src/matrix/mod.rs`.
///
/// `STRING$` and `REPORT$` are also in the BBC BASIC manual, so the entries
/// of issue #233 keep them with no mark. `SQRT` is in the executor, but a
/// program cannot call it: `SQRT(16)` gives "Array".
const EXTENSION_NAMES: &[&str] = &[
    // JSON text
    "LOADJSON$",
    "SAVEJSON",
    "JSONVALID",
    "JSONGET$",
    "JSONGET",
    "JSONTYPE$",
    "JSONLEN",
    "JSONKEY$",
    "JSONSET$",
    "JSONSETJSON$",
    "JSONADD$",
    "JSONDEL$",
    // Directories
    "LISTDIR$",
    "MKDIR",
    "RMDIR",
    // Lists
    "NEWLIST",
    "LISTADD",
    "LISTSET",
    "LISTINSERT",
    "LISTREMOVE",
    "LISTCLEAR",
    "LISTLEN",
    "LISTGET",
    "LISTGET$",
    "LISTISSTR",
    // Maps
    "NEWMAP",
    "MAPPUT",
    "MAPGET",
    "MAPGET$",
    "MAPHAS",
    "MAPLEN",
    "MAPKEY$",
    "MAPISSTR",
    "MAPREMOVE",
    "MAPCLEAR",
    // FOR EACH v IN collection
    "EACH",
    "IN",
    // JSON and collections
    "JSONTOLIST",
    "JSONTOMAP",
    "TOJSON$",
    "LISTKIND$",
    "MAPKIND$",
    "LISTADDCOL",
    "MAPPUTCOL",
    // Strings
    "UPPER$",
    "LOWER$",
    // Matrix statements
    "MATTRANSPOSE",
    "MATINVERSE",
    "MATRELU",
    "MATSIGMOID",
    "MATTANH",
    "MATSOFTMAX",
    // Matrix functions
    "MATDET",
    "MATMEAN",
    "MATSTDEV",
    "MATMIN",
    "MATMAX",
    "MATDOT",
    // Sound
    "NOTE",
    // Host commands and Python
    "SHELL$",
    "SHELL",
    "SHELLSTATUS",
    "SHELLERROR$",
    "PYTHON$",
];

const SHELL_NAMES: &[&str] = &["SHELL$", "SHELL", "SHELLSTATUS", "SHELLERROR$", "PYTHON$"];

/// The token names of the 4 tokenizer tables.
fn token_names() -> HashSet<String> {
    let (main, extended) = create_keyword_maps();
    main.into_keys().chain(extended.into_keys()).collect()
}

/// The keyword part of an entry name: the first word, with no `#` at its end.
fn keyword_of(name: &str) -> &str {
    let first_word = name.split(' ').next().unwrap_or(name);
    first_word.strip_suffix('#').unwrap_or(first_word)
}

#[test]
fn the_list_of_extension_names_has_no_duplicates() {
    let mut seen = HashSet::new();

    for name in EXTENSION_NAMES {
        assert!(seen.insert(*name), "duplicate name {name}");
    }
}

#[test]
fn each_extension_name_has_an_entry_with_the_extension_mark() {
    let missing: Vec<&str> = EXTENSION_NAMES
        .iter()
        .copied()
        .filter(|name| !matches!(find(name), Some(entry) if entry.name == *name && entry.extension))
        .collect();

    assert_eq!(missing, Vec::<&str>::new());
}

#[test]
fn each_entry_with_the_extension_mark_is_in_the_list() {
    let unknown: Vec<&str> = entries()
        .iter()
        .filter(|entry| entry.extension && !EXTENSION_NAMES.contains(&entry.name))
        .map(|entry| entry.name)
        .collect();

    assert_eq!(unknown, Vec::<&str>::new());
}

#[test]
fn no_keyword_of_the_tokenizer_has_the_extension_mark() {
    let tokens = token_names();

    let marked: Vec<&str> = entries()
        .iter()
        .filter(|entry| entry.extension && tokens.contains(keyword_of(entry.name)))
        .map(|entry| entry.name)
        .collect();

    assert_eq!(marked, Vec::<&str>::new());
}

#[test]
fn no_extension_name_is_a_token_name() {
    let tokens = token_names();

    for name in EXTENSION_NAMES {
        assert!(!tokens.contains(*name), "{name} is a token name");
    }
}

#[test]
fn string_dollar_and_report_dollar_keep_the_entries_of_issue_233() {
    let string = find("STRING$").expect("STRING$ is in the catalogue");
    let report = find("REPORT").expect("REPORT is in the catalogue");

    assert!(!string.extension);
    assert!(!report.extension);
    assert!(report.forms.iter().any(|form| form.syntax == "REPORT$"));
}

#[test]
fn the_summary_of_each_shell_form_says_that_it_needs_allow_shell() {
    for name in SHELL_NAMES {
        let entry = find(name).unwrap_or_else(|| panic!("{name} is in the catalogue"));
        assert!(
            entry.summary.contains("--allow-shell"),
            "{name}: {}",
            entry.summary
        );
    }
}

#[test]
fn each_is_a_statement_with_the_form_of_for_each() {
    let each = find("EACH").expect("EACH is in the catalogue");
    let for_entry = find("FOR").expect("FOR is in the catalogue");

    assert_eq!(each.kind, Kind::Statement);
    assert!(each.extension);
    assert_eq!(each.forms[0].syntax, "FOR EACH v IN collection");
    assert!(!for_entry.extension);
    assert!(for_entry
        .forms
        .iter()
        .all(|form| !form.syntax.contains("EACH")));
}

#[test]
fn in_is_a_statement_with_the_form_of_for_each() {
    let in_entry = find("IN").expect("IN is in the catalogue");

    assert_eq!(in_entry.kind, Kind::Statement);
    assert!(in_entry.extension);
    assert_eq!(in_entry.forms[0].syntax, "FOR EACH v IN collection");
}

#[test]
fn the_kinds_of_the_extensions_follow_the_plan() {
    let kind = |name: &str| find(name).map(|entry| entry.kind);

    assert_eq!(kind("SAVEJSON"), Some(Kind::Statement));
    assert_eq!(kind("MAPPUT"), Some(Kind::Statement));
    assert_eq!(kind("MATTRANSPOSE"), Some(Kind::Statement));
    assert_eq!(kind("SHELL"), Some(Kind::Statement));
    assert_eq!(kind("JSONGET$"), Some(Kind::Function));
    assert_eq!(kind("MATDET"), Some(Kind::Function));
    assert_eq!(kind("SHELL$"), Some(Kind::Function));
    assert_eq!(kind("NEWLIST"), Some(Kind::Value));
    assert_eq!(kind("SHELLSTATUS"), Some(Kind::Value));
}

#[test]
fn mapput_has_its_arguments_in_order() {
    let mapput = find("MAPPUT").expect("MAPPUT");

    assert_eq!(mapput.forms[0].syntax, "MAPPUT map, key$, value");
    assert_eq!(mapput.forms[0].args, ["map", "key$", "value"]);
}

/// A short program for each of these names gives the output that shows that
/// the parser and the executor know the name.
#[test]
fn the_parser_knows_13_extension_names() {
    let samples: &[(&str, &[&str], &str)] = &[
        ("NEWLIST", &["10 L = NEWLIST", "20 PRINT LISTLEN(L)"], "0"),
        (
            "LISTADD",
            &[
                "10 L = NEWLIST",
                "20 LISTADD L, 7",
                "30 PRINT LISTGET(L, 0)",
            ],
            "7",
        ),
        (
            "LISTGET$",
            &[
                "10 L = NEWLIST",
                "20 LISTADD L, \"ab\"",
                "30 PRINT LISTGET$(L, 0)",
            ],
            "ab",
        ),
        (
            "MAPPUT",
            &[
                "10 M = NEWMAP",
                "20 MAPPUT M, \"k\", 3",
                "30 PRINT MAPGET(M, \"k\"); \" \"; MAPLEN(M)",
            ],
            "3 1",
        ),
        (
            "EACH",
            &[
                "10 L = NEWLIST",
                "20 LISTADD L, 1: LISTADD L, 2",
                "30 FOR EACH V IN L: PRINT V;: NEXT",
            ],
            "1         2",
        ),
        ("UPPER$", &["10 PRINT UPPER$(\"ab\")"], "AB"),
        ("LOWER$", &["10 PRINT LOWER$(\"AB\")"], "ab"),
        ("JSONVALID", &["10 PRINT JSONVALID(\"[1]\")"], "-1"),
        (
            "JSONGET$",
            &["10 PRINT JSONGET$(\"{\"\"a\"\":\"\"b\"\"}\", \"a\")"],
            "b",
        ),
        (
            "TOJSON$",
            &["10 L = JSONTOLIST(\"[1,2]\")", "20 PRINT TOJSON$(L)"],
            "[1,2]",
        ),
        ("NOTE", &["10 PRINT NOTE(\"C4\")"], "52"),
        (
            "MATDET",
            &[
                "10 DIM A(1, 1)",
                "20 A() = 1, 2, 3, 4",
                "30 PRINT MATDET(A())",
            ],
            "-2",
        ),
        (
            "MATTRANSPOSE",
            &[
                "10 DIM A(1, 1), B(1, 1)",
                "20 A() = 1, 2, 3, 4",
                "30 MATTRANSPOSE B(), A()",
                "40 PRINT B(0, 1)",
            ],
            "3",
        ),
    ];

    for (name, lines, expected) in samples {
        assert!(EXTENSION_NAMES.contains(name), "{name} is not in the list");

        let (result, output) = run_with_limit(lines);

        assert_eq!(result, Ok(()), "{name}");
        assert_eq!(output.trim(), *expected, "{name}");
    }
}
