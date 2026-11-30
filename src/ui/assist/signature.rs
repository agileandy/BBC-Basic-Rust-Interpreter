//! The syntax line of the code helper (issue #237): the forms of the call at
//! the cursor, with the current argument highlighted, and the drawing of the
//! lines above or below the cursor.

use super::catalogue::{self, Entry, Form};
use super::context::context;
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
        let plain = theme::text();
        let mark = plain.add_modifier(Modifier::REVERSED);
        let mut lines: Vec<Line> = self
            .forms
            .iter()
            .map(|form| form_line(form, plain, mark))
            .collect();
        lines.push(Line::from(Span::styled(self.entry.summary, theme::info())));
        let width = self
            .forms
            .iter()
            .map(|form| form.syntax.chars().count())
            .chain([self.entry.summary.chars().count()])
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
}

/// The line of one form, with the current argument in the style `mark`.
fn form_line(form: &FormLine, plain: Style, mark: Style) -> Line<'static> {
    let Some(range) = form.current.clone() else {
        return Line::from(Span::styled(form.syntax, plain));
    };
    let part = |skip: usize, take: usize| -> String {
        form.syntax.chars().skip(skip).take(take).collect()
    };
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
