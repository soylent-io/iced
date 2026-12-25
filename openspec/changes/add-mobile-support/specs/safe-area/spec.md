# Spec Delta

## Purpose

Lets iced applications keep content clear of system bars, display cutouts,
rounded corners and the on-screen keyboard on mobile devices.

## ADDED Requirements

### Requirement: Safe-area insets are reported
The shell SHALL give the application the window's safe-area insets (top,
right, bottom, left, in logical pixels) and SHALL notify it when they change.
On platforms without such insets they SHALL be zero.

#### Scenario: Notch on iPhone
- **WHEN** an app starts in portrait on an iPhone with a notch
- **THEN** the reported top inset is non-zero and equals the system's safe-area top inset

#### Scenario: Rotation changes insets
- **WHEN** the device rotates to landscape
- **THEN** the application is notified of the new insets before the next frame is drawn

#### Scenario: Desktop
- **WHEN** an app runs on Linux, macOS, Windows or wasm
- **THEN** all insets are zero

### Requirement: Keyboard inset is reported
The shell SHALL report the area covered by the on-screen keyboard as a separate
bottom inset, and SHALL notify the application when the keyboard appears,
changes height, or hides.

#### Scenario: Keyboard opens
- **WHEN** focusing a text field opens the on-screen keyboard
- **THEN** the application is notified of a keyboard inset equal to the keyboard's height over the window

### Requirement: Window draws edge to edge
On mobile, the window SHALL cover the whole screen, including the areas behind
system bars. The application's root content SHALL be laid out inside the safe
area by default.

#### Scenario: Default layout
- **WHEN** an unmodified example runs on a phone with a status bar and gesture bar
- **THEN** none of its widgets are drawn under the status bar or gesture bar, while its background colour fills the whole screen

#### Scenario: Opt out
- **WHEN** an application opts out of the default safe-area layout
- **THEN** its root content receives the full window size, and it can read the insets to place content itself

### Requirement: Focused field stays visible
When the on-screen keyboard would cover the focused text field, the content
SHALL be laid out so that the field stays visible above the keyboard.

#### Scenario: Field near the bottom
- **WHEN** a text field at the bottom of the screen gains focus and the keyboard opens
- **THEN** the field is fully visible above the keyboard
