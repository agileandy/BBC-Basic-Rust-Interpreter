//! The names that the program makes, for the code helper (issue #238): each
//! `DEF PROC` and `DEF FN` with its argument names, and each variable that
//! the program sets. The scan reads only the text. It does not run or parse
//! the program, so it also works on a program with faults.

use super::catalogue;

/// A procedure or a function of the program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Def {
    /// The name with its prefix, for example `PROCdraw` or `FNarea`.
    pub name: String,
    /// The argument names in order, with no `RETURN`. An array argument
    /// keeps its brackets, for example `a()`.
    pub args: Vec<String>,
}

impl Def {
    /// The DEF form of the name, for example `PROCdraw(x, y)`, or only the
    /// name if it has no arguments.
    pub fn syntax(&self) -> String {
        if self.args.is_empty() {
            self.name.clone()
        } else {
            format!("{}({})", self.name, self.args.join(", "))
        }
    }
}

/// The names of the program. Each list is in name order, with no
/// duplicates. Each name keeps its case and its suffix: `$`, `%` or `#`,
/// then `(` for an array or `{` for a structure.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProgramNames {
    pub procs: Vec<Def>,
    pub fns: Vec<Def>,
    pub vars: Vec<String>,
}

impl ProgramNames {
    /// The procedure or the function with the name `name`, with attention
    /// to case.
    pub fn def(&self, name: &str) -> Option<&Def> {
        self.procs
            .iter()
            .chain(&self.fns)
            .find(|def| def.name == name)
    }
}

/// The names in the lines of a program. Text in a string, in a `REM`, in a
/// `DATA` statement or in a star command gives no name.
pub fn scan(lines: &[String]) -> ProgramNames {
    let mut names = ProgramNames::default();
    for line in lines {
        Line::new(line.as_bytes(), &mut names).statements();
    }
    for defs in [&mut names.procs, &mut names.fns] {
        // A stable sort keeps the first DEF of a name
        defs.sort_by(|a, b| a.name.cmp(&b.name));
        defs.dedup_by(|a, b| a.name == b.name);
    }
    names.vars.sort();
    names.vars.dedup();
    names
}

/// The scan of one line. All the syntax characters are ASCII, so the scan
/// uses the bytes. A byte of a character that is not ASCII is no name byte.
struct Line<'t, 'n> {
    text: &'t [u8],
    i: usize,
    names: &'n mut ProgramNames,
}

impl<'t, 'n> Line<'t, 'n> {
    fn new(text: &'t [u8], names: &'n mut ProgramNames) -> Self {
        let digits = text.iter().take_while(|b| b.is_ascii_digit()).count();
        Line {
            text,
            i: digits,
            names,
        }
    }

    fn peek(&self) -> Option<u8> {
        self.text.get(self.i).copied()
    }

    fn skip_spaces(&mut self) {
        while self.peek() == Some(b' ') {
            self.i += 1;
        }
    }

    fn rest_starts_with(&self, word: &str) -> bool {
        self.text[self.i..].starts_with(word.as_bytes())
    }

    /// The name at the cursor, or `None` if no name starts there: a letter
    /// or `_`, then letters, digits and `_`, then an optional `$`, `%` or
    /// `#`.
    fn name(&mut self) -> Option<&'t str> {
        let start = self.i;
        if !self
            .peek()
            .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
        {
            return None;
        }
        while self
            .peek()
            .is_some_and(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            self.i += 1;
        }
        if matches!(self.peek(), Some(b'$' | b'%' | b'#')) {
            self.i += 1;
        }
        // Only ASCII bytes are in the range
        let text: &'t [u8] = self.text;
        std::str::from_utf8(&text[start..self.i]).ok()
    }

    /// Scan each statement of the line.
    fn statements(&mut self) {
        loop {
            self.skip_spaces();
            if self.peek().is_none() || self.statement_start() {
                return;
            }
            self.statement_end();
        }
    }

    /// Scan the start of a statement. Return true if the rest of the line
    /// holds no names.
    fn statement_start(&mut self) -> bool {
        if self.peek() == Some(b'*')
            || self.rest_starts_with("REM")
            || self.rest_starts_with("DATA")
        {
            return true;
        }
        let Some(word) = self.name() else {
            return false;
        };
        match word {
            "DEF" => self.def(),
            "LET" | "FOR" => {
                self.skip_spaces();
                if let Some(name) = self.name() {
                    self.add_var(name, "");
                }
            }
            "DIM" | "LOCAL" | "PRIVATE" => self.name_list(),
            "INPUT" | "READ" => self.input_list(),
            // A statement can follow these words directly
            "THEN" | "ELSE" | "REPEAT" | "OTHERWISE" => return self.statement_start_after(),
            _ if is_keyword(word) || word.starts_with("PROC") || word.starts_with("FN") => {}
            _ => self.assignment(word),
        }
        false
    }

    fn statement_start_after(&mut self) -> bool {
        self.skip_spaces();
        self.peek().is_some() && self.statement_start()
    }

    /// Skip to the start of the next statement: after a `:`, or after a
    /// `THEN` or an `ELSE` outside a string.
    fn statement_end(&mut self) {
        while let Some(b) = self.peek() {
            match b {
                b'"' => self.skip_string(),
                b':' => {
                    self.i += 1;
                    return;
                }
                _ => match self.name() {
                    Some("THEN" | "ELSE") => return,
                    Some(_) => {}
                    None => self.i += 1,
                },
            }
        }
    }

    fn skip_string(&mut self) {
        self.i += 1;
        while let Some(b) = self.peek() {
            self.i += 1;
            if b == b'"' {
                // A doubled quote is one quote character in the string
                if self.peek() != Some(b'"') {
                    return;
                }
                self.i += 1;
            }
        }
    }

    /// Skip a bracket that opens at the cursor, with the brackets and the
    /// strings in it, to the end of the line at most.
    fn skip_bracket(&mut self) {
        let mut depth = 0usize;
        while let Some(b) = self.peek() {
            match b {
                b'"' => {
                    self.skip_string();
                    continue;
                }
                b'(' | b'{' => depth += 1,
                b')' | b'}' => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        self.i += 1;
                        return;
                    }
                }
                _ => {}
            }
            self.i += 1;
        }
    }

    /// `DEF PROCname(args)` or `DEF FNname(args)`.
    fn def(&mut self) {
        self.skip_spaces();
        let Some(name) = self.name() else {
            return;
        };
        let is_proc = name.len() > 4 && name.starts_with("PROC");
        let is_fn = name.len() > 2 && name.starts_with("FN");
        if !is_proc && !is_fn {
            return;
        }
        let mut args = Vec::new();
        self.skip_spaces();
        if self.peek() == Some(b'(') {
            self.i += 1;
            loop {
                self.skip_spaces();
                if self.rest_starts_with("RETURN") {
                    self.i += "RETURN".len();
                    self.skip_spaces();
                }
                let Some(arg) = self.name() else {
                    break;
                };
                if self.peek() == Some(b'(') {
                    self.add_var(arg, "(");
                    self.skip_bracket();
                    args.push(format!("{}()", arg));
                } else {
                    self.add_var(arg, "");
                    args.push(arg.to_string());
                }
                self.skip_spaces();
                if self.peek() != Some(b',') {
                    break;
                }
                self.i += 1;
            }
        }
        let def = Def {
            name: name.to_string(),
            args,
        };
        if is_proc {
            self.names.procs.push(def);
        } else {
            self.names.fns.push(def);
        }
    }

    /// The names of `DIM` and `LOCAL`, separated by commas: `a(10)` is an
    /// array, `p{x, y}` is a structure, and `block% 100` is a variable.
    fn name_list(&mut self) {
        loop {
            self.skip_spaces();
            let Some(name) = self.name() else {
                return;
            };
            match self.peek() {
                Some(b'(') => self.add_var(name, "("),
                Some(b'{') => self.add_var(name, "{"),
                _ if is_keyword(name) => {}
                _ => self.add_var(name, ""),
            }
            if !self.next_item() {
                return;
            }
        }
    }

    /// Skip to the item after the next comma outside the brackets. Return
    /// false at the end of the statement.
    fn next_item(&mut self) -> bool {
        while let Some(b) = self.peek() {
            match b {
                b'"' => self.skip_string(),
                b'(' | b'{' => self.skip_bracket(),
                b':' => return false,
                b',' => {
                    self.i += 1;
                    return true;
                }
                _ => self.i += 1,
            }
        }
        false
    }

    /// The variables of `INPUT` and `READ`: each name outside a bracket
    /// that is not a keyword. A channel `#f,` comes before them.
    fn input_list(&mut self) {
        self.skip_spaces();
        if self.peek() == Some(b'#') && !self.next_item() {
            return;
        }
        while let Some(b) = self.peek() {
            match b {
                b'"' => self.skip_string(),
                b'(' => self.skip_bracket(),
                b':' => return,
                _ => match self.name() {
                    Some(name) if is_keyword(name) => {}
                    Some(name) if self.peek() == Some(b'(') => self.add_var(name, "("),
                    Some(name) => self.add_var(name, ""),
                    None => self.i += 1,
                },
            }
        }
    }

    /// A statement that starts with the variable `name`: an assignment if
    /// `=`, or an operator and `=`, follows it or its index.
    fn assignment(&mut self, name: &str) {
        let bracket = match self.peek() {
            Some(b'(') => "(",
            Some(b'{') => "{",
            _ => "",
        };
        if !bracket.is_empty() {
            self.skip_bracket();
        }
        self.skip_spaces();
        if matches!(self.peek(), Some(b'+' | b'-' | b'*' | b'/')) {
            self.i += 1;
        }
        if self.peek() == Some(b'=') {
            self.add_var(name, bracket);
        }
    }

    fn add_var(&mut self, name: &str, bracket: &str) {
        self.names.vars.push(format!("{}{}", name, bracket));
    }
}

/// True if `name` is a keyword: a keyword is a keyword only in upper case
/// (issue #86).
fn is_keyword(name: &str) -> bool {
    let letters = name.strip_suffix(['$', '#']).unwrap_or(name);
    !letters.is_empty()
        && letters.bytes().all(|b| b.is_ascii_uppercase())
        && catalogue::find(name).is_some_and(|entry| entry.name == name)
}
