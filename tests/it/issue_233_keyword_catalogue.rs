//! Issue #233: the keyword catalogue of the code helper. Each keyword that the
//! interpreter runs has an entry with its syntax forms and a summary. Each
//! keyword that the tokenizer knows but the interpreter does not run is in
//! `not_listed()` with a reason.

use std::collections::HashSet;

use bbc_basic_interpreter::tokenizer::create_keyword_maps;
use bbc_basic_interpreter::ui::assist::catalogue::{entries, find, not_listed, Entry, Kind};

use crate::common::run_with_limit;

/// The keywords that are not tokens. The parser finds OF, WHEN, OTHERWISE,
/// ENDCASE and INSTALL by their place on the line (issues #107 and #185).
/// The executor finds SUMLEN by its name before `(` (issue #188). The
/// executor finds TOP by its name, as a value (issue #234).
const POSITION_KEYWORDS: &[&str] = &[
    "OF",
    "WHEN",
    "OTHERWISE",
    "ENDCASE",
    "INSTALL",
    "SUMLEN",
    "TOP",
];

/// The token names of the 4 tokenizer tables.
fn token_names() -> HashSet<String> {
    let (main, extended) = create_keyword_maps();
    main.into_keys().chain(extended.into_keys()).collect()
}

/// The keyword part of an entry name: the first word, with no `#` at its end.
/// `BGET#` gives `BGET` and `INPUT LINE` gives `INPUT`.
fn keyword_of(name: &str) -> &str {
    let first_word = name.split(' ').next().unwrap_or(name);
    first_word.strip_suffix('#').unwrap_or(first_word)
}

fn entry_keywords() -> HashSet<&'static str> {
    entries()
        .iter()
        .map(|entry| keyword_of(entry.name))
        .collect()
}

fn not_listed_names() -> HashSet<&'static str> {
    not_listed().iter().map(|(name, _)| *name).collect()
}

#[test]
fn each_token_name_is_in_the_catalogue_or_in_not_listed() {
    let listed = entry_keywords();
    let not_listed = not_listed_names();

    let mut missing: Vec<String> = token_names()
        .into_iter()
        .filter(|name| !listed.contains(name.as_str()) && !not_listed.contains(name.as_str()))
        .collect();
    missing.sort();

    assert_eq!(missing, Vec::<String>::new());
}

#[test]
fn no_name_is_in_the_catalogue_and_in_not_listed() {
    let listed = entry_keywords();

    let mut both: Vec<&str> = not_listed_names()
        .into_iter()
        .filter(|name| listed.contains(name))
        .collect();
    both.sort();

    assert_eq!(both, Vec::<&str>::new());
}

#[test]
fn each_entry_name_that_is_not_an_extension_is_known_to_the_tokenizer() {
    let tokens = token_names();

    // The extension names are not token names (issue #234)
    let unknown: Vec<&str> = entries()
        .iter()
        .filter(|entry| !entry.extension)
        .map(|entry| entry.name)
        .filter(|name| {
            let keyword = keyword_of(name);
            !tokens.contains(keyword) && !POSITION_KEYWORDS.contains(&keyword)
        })
        .collect();

    assert_eq!(unknown, Vec::<&str>::new());
}

#[test]
fn each_word_of_a_multi_word_name_is_a_token_name() {
    let tokens = token_names();

    for entry in entries() {
        for word in entry.name.split(' ').skip(1) {
            assert!(tokens.contains(word), "{}: {word}", entry.name);
        }
    }
}

#[test]
fn each_not_listed_name_is_a_token_name_with_a_reason() {
    let tokens = token_names();

    for (name, reason) in not_listed() {
        assert!(tokens.contains(*name), "{name} is not a token name");
        assert!(!reason.is_empty(), "{name} has no reason");
    }
}

#[test]
fn not_listed_has_no_duplicate_names() {
    let mut seen = HashSet::new();

    for (name, _) in not_listed() {
        assert!(seen.insert(*name), "duplicate name {name}");
    }
}

#[test]
fn the_entries_are_in_ascii_order_of_name_with_no_duplicates() {
    let names: Vec<&str> = entries().iter().map(|entry| entry.name).collect();

    for pair in names.windows(2) {
        assert!(pair[0] < pair[1], "{} is not before {}", pair[0], pair[1]);
    }
}

#[test]
fn each_summary_has_1_to_60_characters_on_one_line() {
    for entry in entries() {
        let length = entry.summary.chars().count();
        assert!((1..=60).contains(&length), "{}: {length}", entry.name);
        assert!(!entry.summary.contains('\n'), "{}", entry.name);
    }
}

#[test]
fn each_entry_has_a_form_and_each_form_starts_with_the_name() {
    for entry in entries() {
        assert!(!entry.forms.is_empty(), "{} has no form", entry.name);
        for form in entry.forms {
            // The user types EACH after FOR or NEXT, and IN after
            // FOR EACH v (issue #234)
            let syntax = match entry.name {
                "EACH" => form
                    .syntax
                    .strip_prefix("FOR ")
                    .or_else(|| form.syntax.strip_prefix("NEXT "))
                    .unwrap_or(form.syntax),
                "IN" => form
                    .syntax
                    .strip_prefix("FOR EACH v ")
                    .unwrap_or(form.syntax),
                _ => form.syntax,
            };
            assert!(
                syntax.starts_with(entry.name),
                "{}: {}",
                entry.name,
                form.syntax
            );
        }
    }
}

#[test]
fn each_argument_name_occurs_in_its_form_in_order() {
    for entry in entries() {
        for form in entry.forms {
            let mut rest = form.syntax;
            for arg in form.args {
                let at = rest
                    .find(arg)
                    .unwrap_or_else(|| panic!("{}: {arg} is not in its place", form.syntax));
                rest = &rest[at + arg.len()..];
            }
        }
    }
}

#[test]
fn a_form_with_2_or_more_arguments_has_a_comma_for_each_one_after_the_first() {
    for entry in entries() {
        for form in entry.forms {
            if form.args.len() >= 2 {
                let commas = form.syntax.matches(',').count();
                assert!(commas >= form.args.len() - 1, "{}", form.syntax);
            }
        }
    }
}

#[test]
fn each_entry_of_this_issue_is_not_an_extension() {
    let tokens = token_names();

    for entry in entries() {
        let keyword = keyword_of(entry.name);
        if tokens.contains(keyword) || POSITION_KEYWORDS.contains(&keyword) {
            assert!(!entry.extension, "{}", entry.name);
        }
    }
}

#[test]
fn find_is_case_insensitive() {
    let upper = find("PRINT").expect("PRINT is in the catalogue");
    let lower = find("print").expect("print finds PRINT");

    assert_eq!(upper.name, "PRINT");
    assert_eq!(lower, upper);
    assert_eq!(upper.kind, Kind::Statement);
}

#[test]
fn find_gives_none_for_an_unknown_name() {
    assert_eq!(find("NOSUCH"), None);
}

#[test]
fn find_gives_a_not_listed_keyword_as_none() {
    assert_eq!(find("TEMPO"), None);
    assert!(not_listed_names().contains("TEMPO"));
    assert!(not_listed_names().contains("CALL"));
    assert!(not_listed_names().contains("USR"));
}

#[test]
fn the_kinds_follow_the_plan() {
    let kind = |name: &str| find(name).map(|entry: &Entry| entry.kind);

    assert_eq!(kind("LIST"), Some(Kind::Command));
    assert_eq!(kind("RUN"), Some(Kind::Command));
    assert_eq!(kind("PI"), Some(Kind::Value));
    assert_eq!(kind("TIME"), Some(Kind::Value));
    assert_eq!(kind("TOP"), Some(Kind::Value));
    assert!(!find("TOP").is_some_and(|entry| entry.extension));
    assert_eq!(find("TIME$"), None);
    assert_eq!(kind("MOD"), Some(Kind::Operator));
    assert_eq!(kind("MID$"), Some(Kind::Function));
    assert_eq!(kind("CIRCLE"), Some(Kind::Statement));
}

#[test]
fn a_multi_word_form_is_a_form_of_its_first_word() {
    let circle = find("CIRCLE").expect("CIRCLE");
    let on = find("ON").expect("ON");

    assert!(circle.forms.iter().any(|f| f.syntax.contains("FILL")));
    assert!(on.forms.iter().any(|f| f.syntax.starts_with("ON ERROR")));
    assert_eq!(find("ON ERROR"), None);
}

#[test]
fn mid_dollar_has_its_arguments_in_order() {
    let mid = find("MID$").expect("MID$");

    assert_eq!(mid.forms[0].syntax, "MID$(string$, start [, length])");
    assert_eq!(mid.forms[0].args, ["string$", "start", "length"]);
}

#[test]
fn the_array_functions_have_their_forms() {
    let sum = find("SUM").expect("SUM is in the catalogue");
    let sumlen = find("SUMLEN").expect("SUMLEN is in the catalogue");
    let modulus = find("MOD").expect("MOD is in the catalogue");

    assert_eq!(sum.kind, Kind::Function);
    assert_eq!(sum.forms[0].syntax, "SUM(array())");
    assert_eq!(sumlen.kind, Kind::Function);
    assert_eq!(sumlen.forms[0].syntax, "SUMLEN(array$())");
    assert!(modulus.forms.iter().any(|f| f.syntax == "MOD(array())"));
    assert!(!not_listed_names().contains("SUM"));
}

#[test]
fn the_array_function_forms_run() {
    let (result, output) = run_with_limit(&[
        "10 DIM A(2), A$(1)",
        "20 A() = 1, 2, 3",
        "30 A$(0) = \"ab\": A$(1) = \"c\"",
        "40 PRINT SUM(A()); \" \"; SUMLEN(A$()); \" \"; MOD(A()) ^ 2",
    ]);

    assert_eq!(result, Ok(()));
    assert_eq!(output.trim(), "6 3 14");
}

/// Put the value of each argument in the place of its name, and remove the
/// square brackets of the optional parts. A name must be a whole word.
fn fill_form(syntax: &str, args: &[&str], values: &[&str]) -> String {
    let is_word_char = |c: char| c.is_ascii_alphanumeric() || c == '$' || c == '%';
    let mut line = String::new();
    let mut word = String::new();
    for c in syntax.chars().chain(std::iter::once(' ')) {
        if is_word_char(c) {
            word.push(c);
            continue;
        }
        match args.iter().position(|arg| *arg == word) {
            Some(index) => line.push_str(values[index]),
            None => line.push_str(&word),
        }
        word.clear();
        if c != '[' && c != ']' {
            line.push(c);
        }
    }
    line.trim_end().to_string()
}

#[test]
fn fill_form_puts_each_value_in_the_place_of_its_name() {
    assert_eq!(
        fill_form(
            "CIRCLE [FILL] x, y, radius",
            &["x", "y", "radius"],
            &["1", "2", "3"]
        ),
        "CIRCLE FILL 1, 2, 3"
    );
}

#[test]
fn the_first_form_of_10_statements_runs_with_values() {
    let samples: &[(&str, &[&str])] = &[
        ("MODE", &["1"]),
        ("GCOL", &["0", "1"]),
        ("COLOUR", &["2"]),
        ("MOVE", &["100", "200"]),
        ("DRAW", &["300", "400"]),
        ("PLOT", &["69", "10", "20"]),
        ("CIRCLE", &["640", "512", "100"]),
        ("ELLIPSE", &["640", "512", "200", "100"]),
        ("RECTANGLE", &["10", "20", "30", "40"]),
        ("ORIGIN", &["10", "10"]),
    ];

    for (name, values) in samples {
        let entry = find(name).unwrap_or_else(|| panic!("{name} is in the catalogue"));
        assert_eq!(entry.kind, Kind::Statement, "{name}");
        let form = entry.forms[0];
        assert_eq!(form.args.len(), values.len(), "{}", form.syntax);
        let line = format!("10 {}", fill_form(form.syntax, form.args, values));

        let (result, _) = run_with_limit(&[line.as_str()]);

        assert_eq!(result, Ok(()), "{line}");
    }
}
