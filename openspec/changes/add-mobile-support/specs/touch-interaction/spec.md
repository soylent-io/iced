# Spec Delta

## Purpose

Makes iced's built-in widgets usable with fingers on touch screens,
covering focus, caret, selection and hover behaviour that touch input
currently lacks.

## ADDED Requirements

### Requirement: Tap focuses text fields
Tapping a `text_input` or `text_editor` SHALL focus it and place the caret at
the tapped position, as a mouse click does.

#### Scenario: Tap into an empty field
- **WHEN** the user taps an unfocused `text_input`
- **THEN** the field gains focus and its caret is shown

#### Scenario: Tap inside existing text
- **WHEN** the user taps between two characters of a focused field's text
- **THEN** the caret moves between those characters

### Requirement: Tapping outside unfocuses
Tapping outside a focused text field SHALL unfocus it.

#### Scenario: Tap elsewhere
- **WHEN** a text field is focused and the user taps an area outside it
- **THEN** the field loses focus

### Requirement: No hover after lift
After the last finger lifts, the shell SHALL report no cursor position, so
that widgets do not remain in a hovered state.

#### Scenario: Button after tap
- **WHEN** the user taps a button and lifts the finger
- **THEN** the button is drawn in its normal (not hovered) state

### Requirement: Long-press selects text
A long press on text in a text field SHALL select the word under the finger and
offer cut, copy, paste and select-all actions for the selection. Read-only
fields omit cut and paste.

#### Scenario: Copy a word
- **WHEN** the user long-presses a word in a `text_input` and chooses copy
- **THEN** the word is placed on the system clipboard

#### Scenario: Paste into empty field
- **WHEN** the user long-presses an empty focused field and chooses paste
- **THEN** the clipboard text is inserted at the caret

### Requirement: Press fires on lift for taps
Widgets that act on a press SHALL fire on finger lift when the finger has not
moved beyond a small slop distance. A drag SHALL scroll an enclosing
scrollable instead of activating the widget.

#### Scenario: Scroll over a button
- **WHEN** the user starts a drag on a button inside a `scrollable` and moves beyond the slop distance
- **THEN** the content scrolls and the button's press message is not produced
