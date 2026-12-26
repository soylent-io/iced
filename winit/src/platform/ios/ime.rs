//! Text input between iced and UIKit.
//!
//! This part has no UIKit, so that it is tested on the host.
use crate::core::keyboard::key;
use crate::platform::ime::Edit;

use std::ops::Range;

/// The text that UIKit edits through `UITextInput`: the marked text, if any.
///
/// Positions are UTF-16 offsets, as in `NSString`.
#[derive(Debug, Default)]
pub struct Document {
    marked: Vec<u16>,
    selection: Range<usize>,
}

impl Document {
    /// The length of the text.
    pub fn len(&self) -> usize {
        self.marked.len()
    }

    /// The selection, or the caret if empty.
    pub fn selection(&self) -> Range<usize> {
        self.selection.clone()
    }

    /// The range of the marked text, if any.
    pub fn marked(&self) -> Option<Range<usize>> {
        (!self.marked.is_empty()).then_some(0..self.marked.len())
    }

    /// The text in `range`, clamped to the text.
    pub fn text(&self, range: Range<usize>) -> String {
        let end = range.end.min(self.len());

        String::from_utf16_lossy(&self.marked[range.start.min(end)..end])
    }

    /// `insertText:` replaces the marked text, or presses Enter for a line
    /// break, as the return key sends.
    pub fn insert(&mut self, text: String) -> Edit {
        self.clear();

        if text == "\n" {
            Edit::Key(key::Named::Enter)
        } else {
            Edit::commit(text)
        }
    }

    /// `setMarkedText:selectedRange:` replaces the marked text, with
    /// `selection` relative to it.
    pub fn set_marked(&mut self, text: &str, selection: Range<usize>) -> Edit {
        self.marked = text.encode_utf16().collect();
        self.selection = self.clamp(selection);

        self.preedit()
    }

    /// `setSelectedTextRange:` moves the selection within the marked text.
    pub fn select(&mut self, selection: Range<usize>) -> Option<Edit> {
        if self.marked.is_empty() {
            return None;
        }

        self.selection = self.clamp(selection);

        Some(self.preedit())
    }

    /// `unmarkText` commits the marked text.
    pub fn unmark(&mut self) -> Option<Edit> {
        let marked = std::mem::take(&mut self.marked);
        self.selection = 0..0;

        (!marked.is_empty()).then(|| Edit::commit(String::from_utf16_lossy(&marked)))
    }

    /// `deleteBackward` shortens the marked text, or presses Backspace.
    pub fn delete_backward(&mut self) -> Edit {
        if self.marked.is_empty() {
            return Edit::Key(key::Named::Backspace);
        }

        let Range { mut start, end } = self.selection.clone();

        if start == end {
            start = previous(&self.marked, start);
        }

        let _ = self.marked.drain(start..end);
        self.selection = start..start;

        self.preedit()
    }

    /// Forgets the text.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    fn preedit(&self) -> Edit {
        let Range { start, end } = self.selection.clone();
        let utf8_len = |units: &[u16]| {
            char::decode_utf16(units.iter().copied())
                .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER).len_utf8())
                .sum::<usize>()
        };

        Edit::Preedit {
            text: String::from_utf16_lossy(&self.marked),
            selection: utf8_len(&self.marked[..start])..utf8_len(&self.marked[..end]),
        }
    }

    fn clamp(&self, range: Range<usize>) -> Range<usize> {
        let end = range.end.min(self.len());

        range.start.min(end)..end
    }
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

        assert_eq!(
            document.unmark(),
            Some(Edit::Replace {
                before: 0,
                after: 0,
                text: Some("にほん".to_owned()),
            })
        );
        assert_eq!(document.marked(), None);
        assert_eq!(document.unmark(), None);
    }

    #[test]
    fn insert_replaces_marked_text() {
        let mut document = Document::default();
        let _ = document.set_marked("にほん", 3..3);

        assert_eq!(
            document.insert("日本".to_owned()),
            Edit::Replace {
                before: 0,
                after: 0,
                text: Some("日本".to_owned()),
            }
        );
        assert_eq!(document.len(), 0);
    }

    #[test]
    fn return_presses_enter() {
        assert_eq!(
            Document::default().insert("\n".to_owned()),
            Edit::Key(key::Named::Enter)
        );
    }

    #[test]
    fn delete_backward_shortens_marked_text() {
        let mut document = Document::default();
        let _ = document.set_marked("a😀", 3..3);

        assert_eq!(
            document.delete_backward(),
            Edit::Preedit {
                text: "a".to_owned(),
                selection: 1..1,
            }
        );
        assert_eq!(
            document.delete_backward(),
            Edit::Preedit {
                text: String::new(),
                selection: 0..0,
            }
        );
        assert_eq!(document.delete_backward(), Edit::Key(key::Named::Backspace));
    }

    #[test]
    fn selection_is_clamped() {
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
