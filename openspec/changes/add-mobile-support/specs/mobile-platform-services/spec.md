# Spec Delta

## Purpose

Provides the platform services iced relies on, clipboard and system fonts,
on Android and iOS, matching their desktop behaviour.

## ADDED Requirements

### Requirement: Clipboard read and write
On Android and iOS, iced's clipboard read and write operations SHALL use the
system clipboard for plain text.

#### Scenario: Copy in iced, paste elsewhere
- **WHEN** an iced app writes "abc" to the clipboard
- **THEN** pasting in another app yields "abc"

#### Scenario: Paste from elsewhere
- **WHEN** another app has copied "xyz" and the iced app reads the clipboard
- **THEN** the read returns "xyz"

#### Scenario: Empty clipboard
- **WHEN** the clipboard is empty or holds no text
- **THEN** the read returns no text, without error

### Requirement: System fonts are available
On Android and iOS, the platform's system fonts SHALL be available for text
rendering, and the default sans-serif, serif and monospace families SHALL map to
the platform's standard families.

#### Scenario: Default font
- **WHEN** an app renders text with the default font on Android
- **THEN** it is drawn in the system sans-serif family (for example Roboto), not a fallback

#### Scenario: Non-Latin text
- **WHEN** an app renders Chinese, Arabic and emoji text without bundling fonts
- **THEN** every character is drawn with a system font that covers it, with no missing-glyph boxes

### Requirement: Platform theme
On Android and iOS, the shell SHALL report the system light or dark mode to the
application and SHALL notify it when the mode changes.

#### Scenario: Toggle dark mode
- **WHEN** the user switches the system to dark mode while the app runs
- **THEN** the application receives the new system theme, and the default theme follows it
