//! The list of suggestions of the code helper (issue #236): the keywords
//! and the names of the program (issue #238) that start with the word in
//! progress, the selection, and the drawing of the list below or above the
//! cursor.

use super::catalogue::{self, Entry, Kind};
use super::context::{context, Position};
use super::program_names::{Def, ProgramNames};
use crate::ui::theme;
use ratatui::layout::Rect;
use ratatui::style::Modifier;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph};
use ratatui::Frame;

/// The largest count of list rows on the screen. PgUp and PgDn move the
/// selection by this count.
pub const ROWS: usize = 8;

/// The word length that opens the list when the user types.
pub const TYPED: usize = 2;
/// The word length that keeps an open list open after a typed character.
pub const OPEN: usize = 1;
/// The word length for Ctrl-Space: the list opens with no word.
pub const ANY: usize = 0;

/// One row of the list: a keyword of the catalogue, or a name of the
/// program (issue #238).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    Keyword(&'static Entry),
    Proc(Def),
    Fn(Def),
    Var(String),
}

impl Item {
    pub fn name(&self) -> &str {
        match self {
            Item::Keyword(entry) => entry.name,
            Item::Proc(def) | Item::Fn(def) => &def.name,
            Item::Var(name) => name,
        }
    }

    /// The short tag of the kind of the item.
    pub fn tag(&self) -> &'static str {
        match self {
            Item::Keyword(entry) => tag(entry),
            Item::Proc(_) => "proc",
            Item::Fn(_) => "fn",
            Item::Var(_) => "var",
        }
    }

    /// The text of the line below the rows for the selected item.
    fn detail(&self) -> String {
        match self {
            Item::Keyword(entry) => format!(
                "{}  {}",
                entry.forms.first().map_or(entry.name, |form| form.syntax),
                entry.summary
            ),
            Item::Proc(def) | Item::Fn(def) => def.syntax(),
            Item::Var(_) => "variable".to_string(),
        }
    }

    /// The text that replaces the word in progress: the name, and `(` for a
    /// function whose first form has `(` directly after the name, or for a
    /// procedure or a function of the program with arguments. The name of
    /// an array already has its `(`.
    fn replacement(&self) -> String {
        match self {
            Item::Keyword(entry) => {
                let bracket = entry.kind == Kind::Function
                    && entry
                        .forms
                        .first()
                        .and_then(|form| form.syntax.strip_prefix(entry.name))
                        .is_some_and(|rest| rest.starts_with('('));
                if bracket {
                    format!("{}(", entry.name)
                } else {
                    entry.name.to_string()
                }
            }
            Item::Proc(def) | Item::Fn(def) if !def.args.is_empty() => format!("{}(", def.name),
            item => item.name().to_string(),
        }
    }
}

/// The list of suggestions while it shows.
#[derive(Debug, Clone)]
pub struct Suggestions {
    items: Vec<Item>,
    selected: usize,
    /// The index of the first item on the screen
    top: usize,
    /// True after Up, Down, PgUp or PgDn
    moved: bool,
    /// The character index of the first character of the word in progress
    word_start: usize,
}

impl Suggestions {
    /// The list for the cursor at the character index `col` of `line`, or
    /// `None` if no list shows. The word in progress must have `min_len`
    /// characters or more. Only `ANY` permits no word.
    pub fn open(line: &str, col: usize, min_len: usize) -> Option<Suggestions> {
        Self::open_with_names(line, col, min_len, &ProgramNames::default())
    }

    /// The list as `open` gives it, with the matching names of the program
    /// also (issue #238). At a statement start the keywords come first, then
    /// the variables. In an expression the variables and the functions of
    /// the program come first, then the keywords. After `PROC` or `FN` the
    /// list shows only the procedures or the functions.
    pub fn open_with_names(
        line: &str,
        col: usize,
        min_len: usize,
        names: &ProgramNames,
    ) -> Option<Suggestions> {
        let found = context(line, col);
        let position = found.position;
        let keywords = match position {
            Position::StatementStart | Position::Expression => true,
            Position::ProcName | Position::FnName => false,
            _ => return None,
        };
        let (word, word_start) = match found.word {
            Some(word) => (word.text, word.start),
            None if min_len == ANY => (String::new(), col.min(line.chars().count())),
            None => return None,
        };
        if word.chars().count() < min_len {
            return None;
        }
        let keywords = if keywords {
            matches(&word, position)
        } else {
            Vec::new()
        };
        // A word that is equal to the first keyword is complete: Tab and
        // Enter keep their usual work after it
        if keywords
            .first()
            .is_some_and(|first| first.name.eq_ignore_ascii_case(&word))
        {
            return None;
        }
        let own = program_matches(&word, position, names);
        let keywords = keywords.into_iter().map(Item::Keyword);
        let items: Vec<Item> = if position == Position::StatementStart {
            keywords.chain(own).collect()
        } else {
            own.into_iter().chain(keywords).collect()
        };
        if items.is_empty() {
            return None;
        }
        Some(Suggestions {
            items,
            selected: 0,
            top: 0,
            moved: false,
            word_start,
        })
    }

    pub fn selected(&self) -> &Item {
        &self.items[self.selected]
    }

    /// True if the user moved the selection.
    pub fn moved(&self) -> bool {
        self.moved
    }

    pub fn word_start(&self) -> usize {
        self.word_start
    }

    /// Move the selection by `delta` rows, in the limits of the list.
    pub fn move_by(&mut self, delta: isize) {
        let last = self.items.len() - 1;
        self.selected = self.selected.saturating_add_signed(delta).min(last);
        self.moved = true;
        if self.selected < self.top {
            self.top = self.selected;
        } else if self.selected >= self.top + ROWS {
            self.top = self.selected + 1 - ROWS;
        }
    }

    /// The text that replaces the word in progress for the selected item.
    pub fn replacement(&self) -> String {
        self.selected().replacement()
    }

    /// Draw the list in `area`, below the screen row `cursor_y`, or above it
    /// if the area has no space below. The list starts at the column
    /// `word_x` if it fits, and it is clipped to the area. Return the area of
    /// the list, so that the syntax line can go next to it (issue #237).
    pub fn draw(&self, frame: &mut Frame, area: Rect, word_x: u16, cursor_y: u16) -> Rect {
        let shown = &self.items[self.top..self.items.len().min(self.top + ROWS)];
        let name_width = shown
            .iter()
            .map(|item| item.name().chars().count())
            .max()
            .unwrap_or(0);
        let detail = self.selected().detail();
        let row_width = name_width + 1 + 4;
        let width = row_width
            .max(detail.chars().count())
            .min(usize::from(area.width));

        let plain = theme::text();
        let mut lines: Vec<Line> = shown
            .iter()
            .enumerate()
            .map(|(offset, item)| {
                let name = format!("{:<name_width$} ", item.name());
                let tag = format!(
                    "{:<w$}",
                    item.tag(),
                    w = width.saturating_sub(name_width + 1)
                );
                if self.top + offset == self.selected {
                    let style = plain.add_modifier(Modifier::REVERSED);
                    Line::from(vec![Span::styled(name, style), Span::styled(tag, style)])
                } else {
                    Line::from(vec![
                        Span::styled(name, plain),
                        Span::styled(tag, theme::dim()),
                    ])
                }
            })
            .collect();
        lines.push(Line::from(Span::styled(
            format!("{:<width$}", detail),
            theme::info(),
        )));

        let height = lines.len() as u16;
        let width = width as u16;
        let y = if cursor_y + 1 + height <= area.bottom() || cursor_y < area.y + height {
            cursor_y + 1
        } else {
            cursor_y - height
        };
        let x = word_x.min(area.right().saturating_sub(width)).max(area.x);
        let rect = Rect::new(x, y, width, height).intersection(area);
        frame.render_widget(Clear, rect);
        frame.render_widget(Paragraph::new(lines).style(plain), rect);
        rect
    }
}

/// The short tag of the kind of an entry.
fn tag(entry: &Entry) -> &'static str {
    if entry.extension {
        return "ext";
    }
    match entry.kind {
        Kind::Statement => "stmt",
        Kind::Command => "cmd",
        Kind::Function => "fn",
        Kind::Value => "val",
        Kind::Operator => "op",
    }
}

/// The entries whose name starts with `word`, with no attention to case. At
/// a statement start the statements and the commands come first. In an
/// expression the functions, the values and the operators come first. Then
/// the entries are in name order.
pub fn matches(word: &str, position: Position) -> Vec<&'static Entry> {
    let mut items: Vec<&'static Entry> = catalogue::entries()
        .iter()
        .filter(|entry| starts_with_ignore_case(entry.name, word))
        .collect();
    let first = |entry: &Entry| match position {
        Position::StatementStart => matches!(entry.kind, Kind::Statement | Kind::Command),
        _ => matches!(entry.kind, Kind::Function | Kind::Value | Kind::Operator),
    };
    items.sort_by_key(|entry| (!first(entry), entry.name));
    items
}

/// The names of the program that start with `word`, with no attention to
/// case, for the position `position`. A name that is equal to the word, with
/// attention to case, is left out, so that a new variable does not suggest
/// itself (issue #238).
pub fn program_matches(word: &str, position: Position, names: &ProgramNames) -> Vec<Item> {
    let fits = |name: &str| name != word && starts_with_ignore_case(name, word);
    let defs = |defs: &[Def], make: fn(Def) -> Item| -> Vec<Item> {
        defs.iter()
            .filter(|def| fits(&def.name))
            .cloned()
            .map(make)
            .collect()
    };
    let vars = || -> Vec<Item> {
        names
            .vars
            .iter()
            .filter(|name| fits(name))
            .cloned()
            .map(Item::Var)
            .collect()
    };
    match position {
        Position::ProcName => defs(&names.procs, Item::Proc),
        Position::FnName => defs(&names.fns, Item::Fn),
        Position::StatementStart => vars(),
        Position::Expression => {
            let mut items = vars();
            items.extend(defs(&names.fns, Item::Fn));
            items.sort_by(|a, b| a.name().cmp(b.name()));
            items
        }
        _ => Vec::new(),
    }
}

fn starts_with_ignore_case(name: &str, word: &str) -> bool {
    name.len() >= word.len()
        && name.is_char_boundary(word.len())
        && name[..word.len()].eq_ignore_ascii_case(word)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(items: &[&Entry]) -> Vec<&'static str> {
        items.iter().map(|entry| entry.name).collect()
    }

    #[test]
    fn statements_come_first_at_a_statement_start() {
        assert_eq!(
            names(&matches("co", Position::StatementStart)),
            ["COLOUR", "COS", "COUNT"]
        );
    }

    #[test]
    fn functions_come_first_in_an_expression() {
        assert_eq!(
            names(&matches("CO", Position::Expression)),
            ["COS", "COUNT", "COLOUR"]
        );
    }

    #[test]
    fn the_match_is_a_prefix_only() {
        assert_eq!(
            names(&matches("PRINT", Position::StatementStart)),
            ["PRINT", "PRINT#"]
        );
        assert!(matches("RINT", Position::StatementStart).is_empty());
    }

    #[test]
    fn the_list_opens_with_2_characters_when_the_user_types() {
        assert!(Suggestions::open("10 P", 4, TYPED).is_none());
        assert!(Suggestions::open("10 PR", 5, TYPED).is_some());
        assert!(Suggestions::open("10 X = CO", 9, TYPED).is_some());
    }

    #[test]
    fn ctrl_space_opens_the_list_with_no_word() {
        let list = Suggestions::open("10 ", 3, ANY).expect("a list");
        assert_eq!(list.word_start(), 3);
        assert!(Suggestions::open("10 ", 3, OPEN).is_none());
    }

    #[test]
    fn no_list_where_no_keyword_can_be() {
        for line in [
            "10 PRINT \"PRI",
            "10 REM PRI",
            "10 DATA PRI",
            "10 *PRI",
            "10 PROCPR",
            "10 X = FNPR",
            "12",
        ] {
            let col = line.chars().count();
            assert!(
                Suggestions::open(line, col, ANY).is_none(),
                "no list in {:?}",
                line
            );
        }
    }

    #[test]
    fn no_list_when_the_word_is_equal_to_the_first_name() {
        assert!(Suggestions::open("10 PRINT#", 9, TYPED).is_none());
        assert!(Suggestions::open("10 PRINT", 8, TYPED).is_none());
        assert!(Suggestions::open("40 end", 6, TYPED).is_none());
        assert!(Suggestions::open("40 ENDP", 7, TYPED).is_some());
    }

    #[test]
    fn no_list_with_no_match() {
        assert!(Suggestions::open("10 XYZ", 6, TYPED).is_none());
    }

    #[test]
    fn the_selection_stays_in_the_list_and_scrolls() {
        let mut list = Suggestions::open("10 ", 3, ANY).expect("a list");
        list.move_by(-1);
        assert_eq!(list.selected, 0);
        assert!(list.moved());
        list.move_by(ROWS as isize);
        assert_eq!((list.selected, list.top), (ROWS, 1));
        list.move_by(isize::MAX);
        assert_eq!(list.selected, list.items.len() - 1);
        list.move_by(-(ROWS as isize) - 1);
        assert_eq!(list.top, list.selected);
    }

    #[test]
    fn a_function_with_a_bracket_gets_the_bracket() {
        let list = Suggestions::open("10 X$ = LEF", 11, TYPED).expect("a list");
        assert_eq!(list.replacement(), "LEFT$(");
        let list = Suggestions::open("10 X = AB", 9, TYPED).expect("a list");
        assert_eq!(list.replacement(), "ABS");
        let list = Suggestions::open("10 PRI", 6, TYPED).expect("a list");
        assert_eq!(list.replacement(), "PRINT");
    }

    #[test]
    fn the_tags_name_the_kind() {
        let tag_of = |name| tag(catalogue::find(name).expect("an entry"));
        assert_eq!(tag_of("PRINT"), "stmt");
        assert_eq!(tag_of("LIST"), "cmd");
        assert_eq!(tag_of("ABS"), "fn");
        assert_eq!(tag_of("PI"), "val");
        assert_eq!(tag_of("MOD"), "op");
    }
}
