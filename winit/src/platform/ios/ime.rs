//! Text input between iced and UIKit.
//!
//! This part has no UIKit, so that it is tested on the host.
use crate::core::input_method::Surrounding;
use crate::core::keyboard::key;
use crate::platform::ime::{Edit, utf16_range};

use std::ops::Range;

/// The text that UIKit edits through `UITextInput`: iced's surrounding text,
/// with the marked text in place of its selection.
///
/// Positions are UTF-16 offsets, as in `NSString`. Edits apply here at once,
/// and [`Document::synced`] adopts iced's text once iced has taken them.
#[derive(Debug, Default)]
pub struct Document {
    text: Vec<u16>,
    selection: Range<usize>,
    marked: Option<Range<usize>>,
    // Whether `text` holds iced's surrounding text; else only the marked text.
    is_known: bool,
}

/// What [`Document::synced`] changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// Nothing.
    None,
    /// Only the selection.
    Selection,
    /// The text.
    Text,
}

impl Document {
    /// The length of the text.
    pub fn len(&self) -> usize {
        self.text.len()
    }

    /// Whether there is text to delete, as far as UIKit can tell.
    pub fn has_text(&self) -> bool {
        !self.is_known || !self.text.is_empty()
    }

    /// The selection, or the caret if empty.
    pub fn selection(&self) -> Range<usize> {
        self.selection.clone()
    }

    /// The range of the marked text, if any.
    pub fn marked(&self) -> Option<Range<usize>> {
        self.marked.clone()
    }

    /// The text in `range`, clamped to the text.
    pub fn text(&self, range: Range<usize>) -> &[u16] {
        &self.text[self.clamp(range)]
    }

    /// The document of iced's surrounding text, with the marked text in
    /// place of iced's selection, and what changed.
    pub fn synced(&self, surrounding: Option<&Surrounding>) -> (Self, Change) {
        let mut document = match surrounding {
            Some(Surrounding { text, selection }) => Self {
                text: text.encode_utf16().collect(),
                selection: utf16_range(text, selection.clone()),
                marked: None,
                is_known: true,
            },
            None => Self::default(),
        };

        if let Some(marked) = self.marked.clone() {
            let selection = self.selection.start - marked.start..self.selection.end - marked.start;

            document.mark(self.text[marked].iter().copied(), selection);
        }

        let change = if document.text != self.text
            || document.marked != self.marked
            || document.is_known != self.is_known
        {
            Change::Text
        } else if document.selection != self.selection {
            Change::Selection
        } else {
            Change::None
        };

        (document, change)
    }

    /// `insertText:` replaces the marked text or the selection, or presses
    /// Enter for a line break, as the return key sends.
    pub fn insert(&mut self, text: String) -> Vec<Edit> {
        if text == "\n" {
            if self.marked.is_some() {
                let _ = self.set_marked("", 0..0);
            }

            return vec![Edit::Key(key::Named::Enter)];
        }

        // iced replaces its selection, which the marked text stands for.
        if self.marked.is_some() {
            let _ = self.set_marked(&text, usize::MAX..usize::MAX);
            self.marked = None;

            return vec![Edit::commit(text)];
        }

        self.replace(self.selection(), &text)
    }

    /// `replaceRange:withText:` replaces `range`, committing any marked text
    /// first.
    pub fn replace(&mut self, range: Range<usize>, text: &str) -> Vec<Edit> {
        let mut edits: Vec<Edit> = self.unmark().into_iter().collect();

        if !self.is_known {
            edits.push(Edit::commit(text.to_owned()));
            return edits;
        }

        let range = self.clamp(range);
        let selection = self.selection();

        // iced only edits around its selection: replace the span that holds
        // both, keeping the text between them.
        let start = range.start.min(selection.start);
        let end = range.end.max(selection.end);

        let replacement: Vec<u16> = self.text[start..range.start]
            .iter()
            .copied()
            .chain(text.encode_utf16())
            .chain(self.text[range.end..end].iter().copied())
            .collect();

        let before = utf8_len(&self.text[start..selection.start]);
        let after = utf8_len(&self.text[selection.end..end]);
        let is_around = before > 0 || after > 0;

        // `DeleteSurrounding` keeps the selection: delete it first.
        if !selection.is_empty() && is_around {
            edits.push(Edit::commit(String::new()));
        }

        // An empty commit deletes the selection.
        let text = (!replacement.is_empty() || !selection.is_empty() && !is_around)
            .then(|| String::from_utf16_lossy(&replacement));

        if is_around || text.is_some() {
            edits.push(Edit::Replace {
                before,
                after,
                text,
            });
        }

        let caret = start + replacement.len();

        let _ = self.text.splice(start..end, replacement);
        self.selection = caret..caret;

        edits
    }

    /// `setMarkedText:selectedRange:` replaces the marked text or the
    /// selection, with `selection` relative to the new marked text.
    pub fn set_marked(&mut self, text: &str, selection: Range<usize>) -> Edit {
        if let Some(marked) = self.marked.take() {
            let _ = self.text.drain(marked.clone());
            self.selection = marked.start..marked.start;
        }

        self.mark(text.encode_utf16(), selection);
        self.preedit()
    }

    /// Puts marked text in place of the selection, with `selection` relative
    /// to it.
    fn mark(&mut self, text: impl Iterator<Item = u16>, selection: Range<usize>) {
        let range = self.selection();
        let start = range.start;
        let length = self.text.len();

        let _ = self.text.splice(range.clone(), text);

        let end = start + self.text.len() + range.len() - length;
        let offset = |offset: usize| start.saturating_add(offset).min(end);

        self.marked = (end > start).then_some(start..end);
        self.selection = offset(selection.start)..offset(selection.end);
    }

    /// `unmarkText` commits the marked text.
    pub fn unmark(&mut self) -> Option<Edit> {
        let marked = self.marked.take()?;
        let text = String::from_utf16_lossy(&self.text[marked.clone()]);

        // iced's caret follows the committed text.
        self.selection = marked.end..marked.end;

        Some(Edit::commit(text))
    }

    /// `deleteBackward` shortens the marked text, or deletes the selection
    /// or the character before the caret.
    pub fn delete_backward(&mut self) -> Vec<Edit> {
        let Range { mut start, end } = self.selection();

        if let Some(marked) = self.marked.clone() {
            if start == end {
                start = previous(&self.text, start).max(marked.start);
            }

            let _ = self.text.drain(start..end);
            self.selection = start..start;

            let marked = marked.start..marked.end - (end - start);
            self.marked = (!marked.is_empty()).then_some(marked);

            return vec![self.preedit()];
        }

        if start == end {
            if !self.is_known || start == 0 {
                return vec![Edit::Key(key::Named::Backspace)];
            }

            start = previous(&self.text, start);
        }

        self.replace(start..end, "")
    }

    /// `setSelectedTextRange:` moves the selection within the marked text.
    ///
    /// iced cannot move its selection for the input method, so other
    /// selections are dropped: UIKit reads iced's selection back.
    pub fn select(&mut self, selection: Range<usize>) -> Option<Edit> {
        let marked = self.marked.clone()?;
        let selection = self.clamp(selection);

        self.selection = selection.start.clamp(marked.start, marked.end)
            ..selection.end.clamp(marked.start, marked.end);

        Some(self.preedit())
    }

    /// Forgets the text.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    fn preedit(&self) -> Edit {
        let marked = self
            .marked
            .clone()
            .unwrap_or(self.selection.start..self.selection.start);

        let offset = |position: usize| {
            utf8_len(&self.text[marked.start..position.clamp(marked.start, marked.end)])
        };

        Edit::Preedit {
            text: String::from_utf16_lossy(&self.text[marked.clone()]),
            selection: offset(self.selection.start)..offset(self.selection.end),
        }
    }

    fn clamp(&self, range: Range<usize>) -> Range<usize> {
        let end = range.end.min(self.len());

        range.start.min(end)..end
    }
}

/// The UTF-8 length of UTF-16 text, as `String::from_utf16_lossy` makes it.
fn utf8_len(text: &[u16]) -> usize {
    char::decode_utf16(text.iter().copied())
        .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER).len_utf8())
        .sum()
}

/// The offset of the character before `offset`, keeping surrogate pairs whole.
fn previous(text: &[u16], offset: usize) -> usize {
    let offset = offset.saturating_sub(1);

    if offset > 0 && (0xDC00..0xE000).contains(&text[offset]) {
        offset - 1
    } else {
        offset
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn surrounding(text: &str, selection: Range<usize>) -> Surrounding {
        Surrounding {
            text: text.to_owned(),
            selection,
        }
    }

    fn document(text: &str, selection: Range<usize>) -> Document {
        Document::default()
            .synced(Some(&surrounding(text, selection)))
            .0
    }

    fn text(document: &Document) -> String {
        String::from_utf16_lossy(document.text(0..document.len()))
    }

    #[test]
    fn marked_text_becomes_preedit() {
        let mut document = Document::default();

        assert_eq!(
            document.set_marked("にほん", 3..3),
            Edit::Preedit {
                text: "にほん".to_owned(),
                selection: 9..9,
            }
        );
        assert_eq!(document.marked(), Some(0..3));

        assert_eq!(document.unmark(), Some(Edit::commit("にほん".to_owned())));
        assert_eq!(document.marked(), None);
        assert_eq!(document.unmark(), None);
    }

    #[test]
    fn marked_text_replaces_the_selection() {
        let mut document = document("ab", 1..2);
        let _ = document.set_marked("x", 1..1);

        assert_eq!(text(&document), "ax");
        assert_eq!(
            document.insert("日本".to_owned()),
            [Edit::commit("日本".to_owned())]
        );
        assert_eq!(text(&document), "a日本");
        assert_eq!(document.selection(), 3..3);
    }

    #[test]
    fn sync_keeps_marked_text() {
        let mut document = document("ab", 1..1);
        let _ = document.set_marked("にほん", 2..2);

        let (_, change) = document.synced(Some(&surrounding("ab", 1..1)));
        assert_eq!(change, Change::None);

        let (document, change) = document.synced(Some(&surrounding("xab", 2..2)));
        assert_eq!(change, Change::Text);
        assert_eq!(text(&document), "xaにほんb");
        assert_eq!(document.marked(), Some(2..5));
        assert_eq!(document.selection(), 4..4);
    }

    #[test]
    fn sync_reports_caret_moves() {
        let (document, change) = document("abc", 3..3).synced(Some(&surrounding("abc", 1..1)));

        assert_eq!(change, Change::Selection);
        assert_eq!(document.selection(), 1..1);
    }

    #[test]
    fn sync_converts_bytes_to_utf16() {
        assert_eq!(document("a😀日b", 5..8).selection(), 3..4);
    }

    #[test]
    fn autocorrect_replaces_the_word_before_the_caret() {
        let mut document = document("teh", 3..3);

        assert_eq!(
            document.replace(0..3, "the"),
            [Edit::Replace {
                before: 3,
                after: 0,
                text: Some("the".to_owned()),
            }]
        );
        assert_eq!(text(&document), "the");
        assert_eq!(document.selection(), 3..3);
    }

    #[test]
    fn replace_keeps_text_up_to_the_caret() {
        let mut document = document("teh cat", 7..7);

        assert_eq!(
            document.replace(0..3, "the"),
            [Edit::Replace {
                before: 7,
                after: 0,
                text: Some("the cat".to_owned()),
            }]
        );
        assert_eq!(text(&document), "the cat");
    }

    #[test]
    fn replace_deletes_the_selection_first() {
        let mut document = document("abcd", 2..3);

        assert_eq!(
            document.replace(0..1, "x"),
            [
                Edit::commit(String::new()),
                Edit::Replace {
                    before: 2,
                    after: 0,
                    text: Some("xbc".to_owned()),
                },
            ]
        );
        assert_eq!(text(&document), "xbcd");
        assert_eq!(document.selection(), 3..3);
    }

    #[test]
    fn replace_of_the_selection_commits() {
        let mut document = document("abc", 1..2);

        assert_eq!(document.replace(1..2, ""), [Edit::commit(String::new())]);
        assert_eq!(text(&document), "ac");
    }

    #[test]
    fn replace_without_surrounding_commits() {
        assert_eq!(
            Document::default().replace(0..0, "a"),
            [Edit::commit("a".to_owned())]
        );
    }

    #[test]
    fn return_presses_enter() {
        assert_eq!(
            Document::default().insert("\n".to_owned()),
            [Edit::Key(key::Named::Enter)]
        );
    }

    #[test]
    fn delete_backward_deletes_surrounding() {
        let mut document = document("a😀", 5..5);

        assert_eq!(
            document.delete_backward(),
            [Edit::Replace {
                before: 4,
                after: 0,
                text: None,
            }]
        );
        assert_eq!(text(&document), "a");
        assert_eq!(
            document.delete_backward(),
            [Edit::Replace {
                before: 1,
                after: 0,
                text: None,
            }]
        );
        assert_eq!(
            document.delete_backward(),
            [Edit::Key(key::Named::Backspace)]
        );
    }

    #[test]
    fn delete_backward_without_surrounding_presses_backspace() {
        assert_eq!(
            Document::default().delete_backward(),
            [Edit::Key(key::Named::Backspace)]
        );
    }

    #[test]
    fn delete_backward_shortens_marked_text() {
        let mut document = Document::default();
        let _ = document.set_marked("a😀", 3..3);

        assert_eq!(
            document.delete_backward(),
            [Edit::Preedit {
                text: "a".to_owned(),
                selection: 1..1,
            }]
        );
        assert_eq!(
            document.delete_backward(),
            [Edit::Preedit {
                text: String::new(),
                selection: 0..0,
            }]
        );
        assert_eq!(document.marked(), None);
        assert_eq!(
            document.delete_backward(),
            [Edit::Key(key::Named::Backspace)]
        );
    }

    #[test]
    fn select_moves_only_within_marked_text() {
        let mut document = document("abc", 3..3);
        assert_eq!(document.select(0..1), None);
        assert_eq!(document.selection(), 3..3);

        let _ = document.set_marked("xy", 2..2);
        assert_eq!(
            document.select(0..9),
            Some(Edit::Preedit {
                text: "xy".to_owned(),
                selection: 0..2,
            })
        );
    }

    #[test]
    fn marked_selection_is_clamped() {
        let mut document = Document::default();

        assert_eq!(
            document.set_marked("ab", 1..9),
            Edit::Preedit {
                text: "ab".to_owned(),
                selection: 1..2,
            }
        );
    }
}
