//! Surrounding text for the input method of an [`Editor`].
use super::{Action, Edit, Editor, LineEnding, Motion, Update};
use crate::input_method;

use unicode_segmentation::UnicodeSegmentation;

/// Extra bytes read around a deletion, so the grapheme it ends in is whole.
const GRAPHEME_SLACK: usize = 32;

/// The text around the cursor of the [`Editor`], about
/// [`input_method::Surrounding::MAX_LEN`] bytes long.
pub(super) fn surrounding(editor: &impl Editor) -> Option<input_method::Surrounding> {
    let half = input_method::Surrounding::MAX_LEN / 2;

    window(editor, half, half, Some(input_method::Surrounding::MAX_LEN))
}

/// Turns a [`input_method::Event::DeleteSurrounding`] into edits.
pub(super) fn delete_surrounding<Message>(
    editor: &impl Editor,
    before: usize,
    after: usize,
) -> Option<Update<Message>> {
    let input_method::Surrounding { text, selection } = window(
        editor,
        before.saturating_add(GRAPHEME_SLACK),
        after.saturating_add(GRAPHEME_SLACK),
        None,
    )?;

    // The graphemes that hold the first `bytes` bytes
    fn count<'a>(graphemes: impl Iterator<Item = &'a str>, bytes: usize) -> usize {
        let mut total = 0;
        let mut count = 0;

        for grapheme in graphemes {
            if total >= bytes {
                break;
            }

            total += grapheme.len();
            count += 1;
        }

        count
    }

    let before = count(text[..selection.start].graphemes(true).rev(), before);
    let after = count(text[selection.end..].graphemes(true), after);
    let selected = text[selection].graphemes(true).count();

    let mut updates = Vec::new();

    if selected > 0 {
        updates.push(Update::Action(Action::Move(Motion::Left)));
    }

    updates.extend((0..before).map(|_| Update::Action(Action::Edit(Edit::Backspace))));
    updates.extend((0..selected).map(|_| Update::Action(Action::Move(Motion::Right))));
    updates.extend((0..after).map(|_| Update::Action(Action::Edit(Edit::Delete))));

    (!updates.is_empty()).then_some(Update::Sequence(updates))
}

/// The selection of the [`Editor`] with up to `before` bytes of text before
/// it and `after` bytes after it.
///
/// Returns `None` if the selection is longer than `max_selection` bytes.
fn window(
    editor: &impl Editor,
    before: usize,
    after: usize,
    max_selection: Option<usize>,
) -> Option<input_method::Surrounding> {
    let cursor = editor.cursor();
    let selection = cursor.selection.unwrap_or(cursor.position);
    let start = cursor.position.min(selection);
    let end = cursor.position.max(selection);

    // The text before the selection, gathered backwards
    let mut pieces = Vec::new();
    let mut length = 0;
    let mut line = start.line;
    let mut index = start.index;

    loop {
        let text = editor.line(line)?.text;
        let text = &text[..index.min(text.len())];
        let from =
            text.ceil_char_boundary(text.len().saturating_sub(before.saturating_sub(length)));

        length += text.len() - from;
        pieces.push(text[from..].to_owned());

        if length >= before || line == 0 {
            break;
        }

        line -= 1;
        index = usize::MAX;

        let ending = ending(editor.line(line)?.ending);
        length += ending.len();
        pieces.push(ending.to_owned());
    }

    let mut text: String = pieces.into_iter().rev().collect();
    let selection_start = text.len();

    // The selection
    for line in start.line..=end.line {
        let line_text = editor.line(line)?.text;
        let from = if line == start.line { start.index } else { 0 };
        let to = if line == end.line {
            end.index
        } else {
            line_text.len()
        };

        let piece = &line_text[from.min(line_text.len())..to.min(line_text.len())];

        if max_selection.is_some_and(|max| text.len() - selection_start + piece.len() > max) {
            return None;
        }

        text.push_str(piece);

        if line < end.line {
            text.push_str(ending(editor.line(line)?.ending));
        }
    }

    let selection_end = text.len();

    // The text after the selection
    let mut length = 0;
    let mut line = end.line;
    let mut index = end.index;

    loop {
        let current = editor.line(line)?;
        let rest = &current.text[index.min(current.text.len())..];
        let to = rest.floor_char_boundary(after.saturating_sub(length));

        length += to;
        text.push_str(&rest[..to]);

        if length >= after || line + 1 >= editor.line_count() {
            break;
        }

        let ending = ending(current.ending);
        length += ending.len();
        text.push_str(ending);

        line += 1;
        index = 0;
    }

    Some(input_method::Surrounding {
        text,
        selection: selection_start..selection_end,
    })
}

/// The line ending [`Editor::text`] uses between lines.
fn ending(ending: LineEnding) -> &'static str {
    if ending == LineEnding::None {
        LineEnding::default().as_str()
    } else {
        ending.as_str()
    }
}
