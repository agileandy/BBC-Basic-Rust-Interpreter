//! The syntax line of the code helper (issue #237): the forms of the call at
//! the cursor, with the current argument highlighted, and the drawing of the
//! lines above or below the cursor. A `PROC` or `FN` call of the program
//! shows the arguments of its DEF (issue #238).

use super::catalogue::{self, Entry, Form};
use super::context::context;
use super::program_names::ProgramNames;
use crate::ui::theme;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph};
use ratatui::Frame;
use std::ops::Range;

/// The largest count of forms that show.
pub const MAX_FORMS: usize = 3;

/// One form that shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormLine {
    pub syntax: &'static str,
    /// The character range of the current argument name in `syntax`, or
    /// `None` if the form shows with no highlight.
    pub current: Option<Range<usize>>,
}

/// The syntax line of the call at the cursor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature {
    pub entry: &'static Entry,
    /// The character index of the first character of the keyword in the line.
    pub start: usize,
    /// The forms that show, in catalogue order. A summary line follows them.
    pub forms: Vec<FormLine>,
}

/// The syntax line for the cursor at the character index `col` of `line`, or
/// `None` if no line shows. A line shows for a call whose keyword has a
/// catalogue entry with one or more forms with arguments.
pub fn help(line: &str, col: usize) -> Option<Signature> {
    let call = context(line, col).call?;
    // A word is a keyword only in upper case (issue #86)
    let entry = catalogue::find(&call.keyword).filter(|entry| entry.name == call.keyword)?;
    let with_args = || entry.forms.iter().filter(|form| !form.args.is_empty());
    let mut forms: Vec<FormLine> = with_args()
        .filter(|form| form.args.len() > call.argument)
        .take(MAX_FORMS)
        .map(|form| FormLine {
            syntax: form.syntax,
            current: argument_range(entry.name, form, call.argument),
        })
        .collect();
    if forms.is_empty() {
        // Too many commas: the first form with the most names, no highlight
        let most = with_args().map(|form| form.args.len()).max()?;
        let longest = with_args().find(|form| form.args.len() == most)?;
        forms.push(FormLine {
            syntax: longest.syntax,
            current: None,
        });
    }
    Some(Signature {
        entry,
        start: call.start,
        forms,
    })
}

/// The character range of the argument `index` of `form`. The names are
/// found in order after the keyword `name`, each one as a full word, so that
/// a short name such as `x` does not match a part of another word.
fn argument_range(name: &str, form: &Form, index: usize) -> Option<Range<usize>> {
    let syntax = form.syntax;
    let mut from = syntax.find(name).map_or(0, |at| at + name.len());
    for (i, arg) in form.args.iter().enumerate() {
        let at = find_word(syntax, arg, from)?;
        if i == index {
            let start = syntax[..at].chars().count();
            return Some(start..start + arg.chars().count());
        }
        from = at + arg.len();
    }
    None
}

/// The byte index of the first `word` in `text` at or after `from`, with no
/// name character directly before or after it.
fn find_word(text: &str, word: &str, from: usize) -> Option<usize> {
    let mut search = from;
    while let Some(offset) = text[search..].find(word) {
        let at = search + offset;
        let end = at + word.len();
        let free_before = text[..at]
            .chars()
            .next_back()
            .is_none_or(|c| !is_name_char(c));
        let free_after = text[end..].chars().next().is_none_or(|c| !is_name_char(c));
        if free_before && free_after {
            return Some(at);
        }
        search = at + word.chars().next().map_or(1, char::len_utf8);
    }
    None
}

fn is_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

impl Signature {
    /// Draw the lines in `area`, above the screen row `cursor_y` if there is
    /// space, or else below it. `list` is the area of the list of
    /// suggestions while it shows: the lines go above or below it. The lines
    /// start at the column `keyword_x` if they fit, and they are clipped to
    /// the area.
    pub fn draw(
        &self,
        frame: &mut Frame,
        area: Rect,
        keyword_x: u16,
        cursor_y: u16,
        list: Option<Rect>,
    ) {
        let forms: Vec<(&str, Option<Range<usize>>)> = self
            .forms
            .iter()
            .map(|form| (form.syntax, form.current.clone()))
            .collect();
        draw_forms(
            frame,
            area,
            (keyword_x, cursor_y),
            list,
            &forms,
            self.entry.summary,
        );
    }
}

/// The syntax line of a procedure or a function of the program (issue #238).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefSignature {
    /// The DEF form, for example `PROCdraw(x, y)`.
    pub syntax: String,
    /// The character index of the first character of the name in the line.
    pub start: usize,
    /// The character range of the current argument name in `syntax`, or
    /// `None` after too many commas.
    pub current: Option<Range<usize>>,
    pub summary: &'static str,
}

/// The syntax line of the call at the cursor: of a keyword, or of a
/// procedure or a function of the program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Help {
    Keyword(Signature),
    Def(DefSignature),
}

/// The syntax line as `help` gives it, or else, for a `PROC` or `FN` call,
/// the line of its DEF in `names`. A name with no DEF, or a DEF with no
/// arguments, shows no line.
pub fn help_with_names(line: &str, col: usize, names: &ProgramNames) -> Option<Help> {
    if let Some(found) = help(line, col) {
        return Some(Help::Keyword(found));
    }
    let call = context(line, col).call?;
    // The DEF line of the name shows no line (issue #245)
    if follows_def(line, call.start) {
        return None;
    }
    let def = names
        .def(&call.keyword)
        .filter(|def| !def.args.is_empty())?;
    let current = def.args.get(call.argument).map(|arg| {
        let before: usize = def.args[..call.argument]
            .iter()
            .map(|arg| arg.chars().count() + ", ".len())
            .sum();
        let start = def.name.chars().count() + "(".len() + before;
        start..start + arg.chars().count()
    });
    let summary = if def.name.starts_with("PROC") {
        "A procedure of this program"
    } else {
        "A function of this program"
    };
    Some(Help::Def(DefSignature {
        syntax: def.syntax(),
        start: call.start,
        current,
        summary,
    }))
}

/// True if the word `DEF` is directly before the character index `start` of
/// `line`, with only spaces between them. A line number can come directly
/// before `DEF`.
fn follows_def(line: &str, start: usize) -> bool {
    let before: String = line.chars().take(start).collect();
    before
        .trim_end_matches(' ')
        .strip_suffix("DEF")
        .map(|rest| rest.trim_start_matches(|c: char| c.is_ascii_digit()))
        .is_some_and(|rest| rest.chars().next_back().is_none_or(|c| !is_name_char(c)))
}

impl Help {
    /// The character index of the first character of the name in the line.
    pub fn start(&self) -> usize {
        match self {
            Help::Keyword(found) => found.start,
            Help::Def(found) => found.start,
        }
    }

    /// Draw the lines as `Signature::draw` does.
    pub fn draw(
        &self,
        frame: &mut Frame,
        area: Rect,
        keyword_x: u16,
        cursor_y: u16,
        list: Option<Rect>,
    ) {
        match self {
            Help::Keyword(found) => found.draw(frame, area, keyword_x, cursor_y, list),
            Help::Def(found) => draw_forms(
                frame,
                area,
                (keyword_x, cursor_y),
                list,
                &[(&found.syntax, found.current.clone())],
                found.summary,
            ),
        }
    }
}

/// Draw the forms and the summary line, as `Signature::draw` tells. `at` is
/// the column of the keyword and the screen row of the cursor.
fn draw_forms(
    frame: &mut Frame,
    area: Rect,
    at: (u16, u16),
    list: Option<Rect>,
    forms: &[(&str, Option<Range<usize>>)],
    summary: &str,
) {
    let (keyword_x, cursor_y) = at;
    let plain = theme::text();
    let mark = plain.add_modifier(Modifier::REVERSED);
    let mut lines: Vec<Line> = forms
        .iter()
        .map(|(syntax, current)| form_line(syntax, current.clone(), plain, mark))
        .collect();
    lines.push(Line::from(Span::styled(summary.to_string(), theme::info())));
    let width = forms
        .iter()
        .map(|(syntax, _)| syntax.chars().count())
        .chain([summary.chars().count()])
        .max()
        .unwrap_or(0)
        .min(usize::from(area.width)) as u16;

    let height = lines.len() as u16;
    let (above_end, below_start) = match list {
        Some(rect) if rect.y < cursor_y => (rect.y, cursor_y + 1),
        Some(rect) => (cursor_y, rect.bottom()),
        None => (cursor_y, cursor_y + 1),
    };
    let y = if above_end >= area.y + height {
        above_end - height
    } else {
        below_start
    };
    let x = keyword_x
        .min(area.right().saturating_sub(width))
        .max(area.x);
    let rect = Rect::new(x, y, width, height).intersection(area);
    frame.render_widget(Clear, rect);
    frame.render_widget(Paragraph::new(lines).style(plain), rect);
}

/// The line of one form, with the current argument in the style `mark`.
fn form_line(
    syntax: &str,
    current: Option<Range<usize>>,
    plain: Style,
    mark: Style,
) -> Line<'static> {
    let Some(range) = current else {
        return Line::from(Span::styled(syntax.to_string(), plain));
    };
    let part =
        |skip: usize, take: usize| -> String { syntax.chars().skip(skip).take(take).collect() };
    Line::from(vec![
        Span::styled(part(0, range.start), plain),
        Span::styled(part(range.start, range.len()), mark),
        Span::styled(part(range.end, usize::MAX), plain),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_argument_name_is_in_its_form_in_order() {
        for entry in catalogue::entries() {
            for form in entry.forms {
                for index in 0..form.args.len() {
                    assert!(
                        argument_range(entry.name, form, index).is_some(),
                        "{:?} of {:?}",
                        form.args[index],
                        form.syntax
                    );
                }
            }
        }
    }

    #[test]
    fn a_short_name_does_not_match_a_part_of_a_word() {
        assert_eq!(find_word("FILL x, xy", "x", 0), Some(5));
        assert_eq!(find_word("max, x", "x", 0), Some(5));
        assert_eq!(find_word("max", "x", 0), None);
    }

    #[test]
    fn a_lower_case_name_is_no_keyword() {
        assert!(help("10 A$ = mid$(B$, ", 17).is_none());
    }
}
