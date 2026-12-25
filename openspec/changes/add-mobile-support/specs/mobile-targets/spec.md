# Spec Delta

## Purpose

Lets iced applications be built for and started on Android and iOS, using
the same application code as on desktop.

## ADDED Requirements

### Requirement: Mobile targets build
The `iced` crate SHALL compile, with its default renderer and executor
features, for `aarch64-linux-android`, `x86_64-linux-android`,
`aarch64-apple-ios` and `aarch64-apple-ios-sim`, without any feature selected
by the application for the platform's windowing system.

#### Scenario: Android check
- **WHEN** `cargo check -p iced --target aarch64-linux-android` runs with default features
- **THEN** it succeeds without errors

#### Scenario: iOS check
- **WHEN** `cargo check -p iced --target aarch64-apple-ios-sim` runs with default features
- **THEN** it succeeds without errors

#### Scenario: Desktop unchanged
- **WHEN** iced is built for Linux, macOS, Windows or wasm32
- **THEN** the dependency set and features enabled are the same as before this change

### Requirement: Android entry point
On Android, iced SHALL provide an entry point that accepts the platform
application handle, and SHALL then run an application written as a
desktop `fn main() -> iced::Result` without changes.

#### Scenario: Run an unmodified example
- **GIVEN** an example whose `main` calls `iced::run`
- **WHEN** its library is built as an Android `cdylib` that uses the iced Android entry point to call that `main`
- **THEN** the app starts on a device and shows the example's first window

#### Scenario: Missing handle
- **WHEN** an application calls `iced::run` on Android without the entry point having supplied the application handle
- **THEN** `run` returns an error naming the missing Android entry point instead of panicking

### Requirement: iOS entry point
On iOS, an iced application's `fn main()` SHALL be usable as the app
executable's entry point, with no extra code.

#### Scenario: Run on the simulator
- **WHEN** an example is built for `aarch64-apple-ios-sim`, wrapped in the provided Xcode project, and launched
- **THEN** it shows the example's first window

### Requirement: Mobile renderer
On Android and iOS, iced SHALL render with the GPU renderer, using Metal on
iOS and Vulkan on Android with OpenGL ES as the fallback. It SHALL report an
error, not crash, when no backend is usable.

#### Scenario: Device without Vulkan
- **WHEN** the app runs on an Android device or emulator that has no usable Vulkan driver
- **THEN** it renders through OpenGL ES

#### Scenario: Low device limits
- **WHEN** the adapter does not meet iced's preferred binding limits
- **THEN** iced retries with the adapter's own limits before failing

### Requirement: Single window on mobile
On Android and iOS, iced SHALL present exactly one window, filling the screen.
Requests to open more windows SHALL be ignored with a logged warning and
SHALL NOT affect the existing window.

#### Scenario: Open a second window
- **WHEN** an application requests a second window on a mobile target
- **THEN** no window opens, a warning is logged, and the first window keeps running
