//! The analysis of the text at the cursor for the code helper (issue #235):
//! the word in progress, the kind of position and the current call.

/// The kind of place that the cursor is at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Position {
    StatementStart,
    Expression,
    ProcName,
    FnName,
    String,
    Rem,
    Data,
    LineNumber,
    StarCommand,
}

/// The name characters directly before the cursor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Word {
    /// The character index of the first character of the word.
    pub start: usize,
    pub text: String,
}

/// The innermost call that the cursor is in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    /// The name with no `(`, for example `MID$`, `CIRCLE` or `PROCdraw`.
    pub keyword: String,
    /// The character index of the first character of the keyword.
    pub start: usize,
    /// The index of the current argument, from 0.
    pub argument: usize,
}

/// The analysis of the line at the cursor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Context {
    pub word: Option<Word>,
    pub position: Position,
    pub call: Option<Call>,
}

/// The context of the cursor at the character index `col` of `line`. A `col`
/// past the end of the line counts as the end of the line.
pub fn context(line: &str, col: usize) -> Context {
    let chars: Vec<char> = line.chars().collect();
    let col = col.min(chars.len());
    let word = word_before(&chars, col);
    let digits = chars.iter().take_while(|c| c.is_ascii_digit()).count();
    if digits > 0 && col <= digits {
        return Context {
            word,
            position: Position::LineNumber,
            call: None,
        };
    }
    let scan = Scan::run(&chars, digits, col);
    if let Some(position) = scan.rest_of_line {
        return Context {
            word,
            position,
            call: None,
        };
    }
    let position = match &word {
        Some(found) if found.text.starts_with("PROC") => Position::ProcName,
        Some(found) if found.text.starts_with("FN") => Position::FnName,
        _ if scan.at_start => Position::StatementStart,
        Some(found) if Some(found.start) == scan.first_word => Position::StatementStart,
        _ => Position::Expression,
    };
    let call = scan.open.into_iter().rev().find_map(|open| {
        open.keyword.map(|keyword| Call {
            keyword,
            start: open.start,
            argument: open.argument,
        })
    });
    Context {
        word,
        position,
        call,
    }
}

/// The word in progress: the name characters directly before `col`. A name
/// directly after a `.`, a digit or the `&` of a hex number is no word.
fn word_before(chars: &[char], col: usize) -> Option<Word> {
    let mut start = col;
    if start > 0 && matches!(chars[start - 1], '$' | '%' | '#') {
        start -= 1;
    }
    let end = start;
    while start > 0 && is_name_char(chars[start - 1]) {
        start -= 1;
    }
    while start < end && chars[start].is_ascii_digit() {
        start += 1;
    }
    if start == end || (start > 0 && matches!(chars[start - 1], '.' | '&' | '0'..='9')) {
        return None;
    }
    Some(Word {
        start,
        text: chars[start..col].iter().collect(),
    })
}

fn is_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// The state of the line at the cursor, from a scan of the statements.
struct Scan {
    /// The cursor is at the start of a statement, before its first word.
    at_start: bool,
    /// The column of the first word of the current statement.
    first_word: Option<usize>,
    /// The cursor is in a string, or in a `REM`, `DATA` or star command
    /// that continues to the end of the line.
    rest_of_line: Option<Position>,
    /// The open calls and brackets of the current statement, innermost last.
    open: Vec<Open>,
}

/// An open bracket, or the arguments of a statement call. `keyword` is
/// `None` for a plain bracket. A comma adds 1 to the argument of the
/// innermost item only.
struct Open {
    keyword: Option<String>,
    start: usize,
    argument: usize,
}

impl Scan {
    /// Scan `chars` from `from` to `col`.
    fn run(chars: &[char], from: usize, col: usize) -> Scan {
        let mut scan = Scan {
            at_start: true,
            first_word: None,
            rest_of_line: None,
            open: Vec::new(),
        };
        let mut i = from;
        while i < col {
            let c = chars[i];
            if scan.at_start && c != ' ' {
                if let Some(position) = rest_of_line_statement(chars, i, col) {
                    scan.rest_of_line = Some(position);
                    return scan;
                }
            }
            if c == '"' {
                match string_end(chars, i, col) {
                    Some(end) => {
                        scan.at_start = false;
                        i = end;
                        continue;
                    }
                    None => {
                        scan.rest_of_line = Some(Position::String);
                        return scan;
                    }
                }
            }
            if c.is_ascii_alphabetic() || c == '_' {
                let start = i;
                i = name_end(chars, i, col);
                let name: String = chars[start..i].iter().collect();
                if i < col && chars[i] == '(' {
                    let named = is_keyword_name(&name)
                        || name.starts_with("PROC")
                        || name.starts_with("FN");
                    scan.at_start = false;
                    scan.open.push(Open {
                        keyword: named.then_some(name),
                        start,
                        argument: 0,
                    });
                    i += 1;
                    continue;
                }
                if scan.at_start {
                    scan.at_start = false;
                    scan.first_word = Some(start);
                    if is_keyword_name(&name) && is_statement_call(chars, i, col) {
                        scan.open.push(Open {
                            keyword: Some(name),
                            start,
                            argument: 0,
                        });
                    }
                } else if i < col && (name == "THEN" || name == "ELSE") {
                    scan.new_statement();
                }
                continue;
            }
            match c {
                ':' => scan.new_statement(),
                ' ' => {}
                _ => scan.at_start = false,
            }
            match c {
                '(' => scan.open.push(Open {
                    keyword: None,
                    start: i,
                    argument: 0,
                }),
                ')' => {
                    scan.open.pop();
                }
                ',' => {
                    if let Some(open) = scan.open.last_mut() {
                        open.argument += 1;
                    }
                }
                _ => {}
            }
            i += 1;
        }
        scan
    }

    fn new_statement(&mut self) {
        self.at_start = true;
        self.first_word = None;
        self.open.clear();
    }
}

/// An upper-case keyword name: letters, then an optional `$` or `#`.
fn is_keyword_name(name: &str) -> bool {
    let letters = name.strip_suffix(['$', '#']).unwrap_or(name);
    !letters.is_empty() && letters.chars().all(|c| c.is_ascii_uppercase())
}

/// The first word of a statement ends at `end` and starts a statement call:
/// a space follows it before `col`, and the next character that is not a
/// space is not `=`.
fn is_statement_call(chars: &[char], end: usize, col: usize) -> bool {
    end < col && chars[end] == ' ' && chars[end..].iter().find(|&&c| c != ' ') != Some(&'=')
}

/// The position for a statement at `start` that continues to the end of the
/// line: a star command, or a `REM` or `DATA` with the cursor after the
/// keyword.
fn rest_of_line_statement(chars: &[char], start: usize, col: usize) -> Option<Position> {
    if chars[start] == '*' {
        return Some(Position::StarCommand);
    }
    let starts_with = |keyword: &str| {
        let len = keyword.chars().count();
        col > start + len
            && chars[start..start + len]
                .iter()
                .copied()
                .eq(keyword.chars())
    };
    if starts_with("REM") {
        Some(Position::Rem)
    } else if starts_with("DATA") {
        Some(Position::Data)
    } else {
        None
    }
}

/// The index after the string that opens at `start`, or `None` if the string
/// is still open at `col`. A doubled quote `""` is one quote character.
fn string_end(chars: &[char], start: usize, col: usize) -> Option<usize> {
    let mut i = start + 1;
    while i < col {
        if chars[i] == '"' {
            if i + 1 < col && chars[i + 1] == '"' {
                i += 2;
                continue;
            }
            return Some(i + 1);
        }
        i += 1;
    }
    None
}

/// The index after the name that starts at `start`, no further than `col`.
fn name_end(chars: &[char], start: usize, col: usize) -> usize {
    let mut i = start;
    while i < col && is_name_char(chars[i]) {
        i += 1;
    }
    if i < col && matches!(chars[i], '$' | '%' | '#') {
        i += 1;
    }
    i
}
