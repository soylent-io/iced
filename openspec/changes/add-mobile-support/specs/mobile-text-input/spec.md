# Spec Delta

## Purpose

Lets users type into iced text fields on Android and iOS through the
system on-screen keyboard and input methods, including composition,
suggestions and secure entry.

## ADDED Requirements

### Requirement: Keyboard follows focus
The on-screen keyboard SHALL appear when a text field gains focus and SHALL
hide when no text field has focus.

#### Scenario: Focus shows keyboard
- **WHEN** a `text_input` gains focus on a device without a hardware keyboard
- **THEN** the system on-screen keyboard is shown

#### Scenario: Unfocus hides keyboard
- **WHEN** the focused field loses focus and no other field takes it
- **THEN** the on-screen keyboard is hidden

#### Scenario: User dismisses keyboard
- **WHEN** the user dismisses the keyboard with a system gesture or button
- **THEN** the text field loses focus

### Requirement: Committed text reaches the field
Text the input method commits SHALL be inserted at the caret, replacing any
selection.

#### Scenario: Type a word
- **WHEN** the user types "hello" on the on-screen keyboard
- **THEN** the field's value becomes "hello" and the application receives the corresponding input messages

### Requirement: Composition is shown and committed
Composing (preedit) text from the input method SHALL be shown at the caret,
marked as composing, and SHALL be replaced by the committed text when
composition ends.

#### Scenario: Japanese input
- **WHEN** the user composes "にほん" with a Japanese keyboard and selects "日本"
- **THEN** the composing text is shown underlined during composition, and the field finally contains "日本"

### Requirement: Input method sees surrounding text
The input method SHALL be given the field's text around the caret and the
current selection, and its requests to replace or delete surrounding text
SHALL be applied to the field.

#### Scenario: Autocorrect
- **WHEN** the user types "teh " with autocorrect on
- **THEN** the field contains "the "

#### Scenario: Auto-capitalisation
- **WHEN** the field contains "Done." and the user types a space
- **THEN** the keyboard offers a capitalised next word

#### Scenario: Caret moved by tap
- **WHEN** the user taps to move the caret inside existing text
- **THEN** the input method's view of the selection is updated before the next keystroke

### Requirement: Input purpose selects the keyboard
The application SHALL be able to declare a field's purpose: normal, password,
email, number, phone or URL. The platform keyboard SHALL match it, and
password fields SHALL disable suggestions and learning.

#### Scenario: Password field
- **WHEN** a secure `text_input` is focused
- **THEN** the keyboard shows no suggestions and typed text is not added to the keyboard's dictionary

#### Scenario: Number field
- **WHEN** a field declared as number is focused
- **THEN** the numeric keyboard is shown

### Requirement: Action key submits
The keyboard's action key SHALL produce the field's submit message, if the
field has one, and SHALL otherwise insert a line break in a `text_editor`.

#### Scenario: Submit from keyboard
- **WHEN** a `text_input` with `on_submit` is focused and the user presses the keyboard's action key
- **THEN** the submit message is produced

### Requirement: Hardware keyboards still work
With a hardware keyboard attached, key events and shortcuts SHALL behave as on
desktop, and the on-screen keyboard SHALL follow the platform's hardware
keyboard policy.

#### Scenario: Paste shortcut on iPad
- **WHEN** an iPad with a hardware keyboard presses Cmd+V in a focused field
- **THEN** the clipboard text is pasted
