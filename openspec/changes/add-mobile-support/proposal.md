# Proposal

## Why

iced cannot build for or run on Android or iOS. Upstream has declined mobile
support three times: #302, #891, and PR #3099 in Nov 2025, where hecrj wrote
"no interest in maintaining anything related to Android or iOS". So the
soylent-io fork has to carry it.

winit and wgpu now provide the windowing, touch, surface lifecycle and GPU
backends. What iced lacks is the shell, input and platform layer on top:
`openspec/reference/winit-wgpu-building-blocks.md` lists the gaps, and
`openspec/reference/iced-internals.md` lists where they hit iced.

## What Changes

- **Build:**
  - Make the `iced` crate build for `aarch64-linux-android`,
    `x86_64-linux-android`, `aarch64-apple-ios` and `aarch64-apple-ios-sim`.
  - Gate out desktop-only dependencies on mobile: the x11/wayland
    `compile_error!`, arboard, and softbuffer dlopen.
- **Entry points:**
  - Android: an `android_main` entry that hands the `AndroidApp` to iced.
    Desktop `fn main()` code runs unchanged.
  - iOS: plain `fn main()`.
- **Lifecycle:**
  - The shell opens windows only once the platform allows surfaces.
  - It drops render surfaces on suspend and recreates them on resume,
    keeping application state and the GPU device.
  - It never treats activity destruction as an application exit.
- **Touch:**
  - Text fields gain tap-to-focus and caret placement.
  - Hover state clears when a finger lifts.
  - Long-press selection with a cut/copy/paste menu.
- **Text input:**
  - The soft keyboard opens and closes with text-field focus.
  - IME composition, surrounding text and input purpose (password, number,
    and so on) work on both platforms, through a layer beside winit. The
    upstream winit mobile IME PRs are unmerged.
- **Safe area:**
  - Applications receive safe-area and on-screen-keyboard insets and can lay
    out around them.
- **Platform services:**
  - Clipboard on Android and iOS.
  - System fonts with platform-appropriate default families.
  - System light/dark theme.
- **Examples:**
  - Mobile packaging for a set of examples: Gradle + cargo-ndk on Android,
    XcodeGen on iOS.
- **CI:**
  - `cargo check` jobs for all four targets.

All changes are additive and cfg-gated. Desktop and web behaviour do not
change, and nothing here is **BREAKING**.

## Capabilities

### New Capabilities

- `mobile-targets`: building iced for Android and iOS, the application entry
  points on each platform, and which renderer is used there.
- `mobile-lifecycle`: how the shell reacts to platform lifecycle events
  (surface create/destroy, suspend/resume, activity re-creation, low memory)
  without losing application state.
- `touch-interaction`: touch behaviour of the built-in widgets, beyond what
  already maps to mouse input: focus, caret, selection, hover reset.
- `mobile-text-input`: the soft keyboard and IME on Android and iOS: show/hide,
  composition, surrounding text, input purpose, action key.
- `safe-area`: exposing safe-area and keyboard insets to applications, and
  how layout responds to them.
- `mobile-platform-services`: clipboard, system fonts and system light/dark
  theme on Android and iOS.

### Modified Capabilities

None. `openspec/specs/` is empty, because no existing behaviour has been
specified yet.

## Impact

- **Crates:**
  - `iced` (features, `compile_error!` gates, `android_main` macro)
  - `iced_winit` (event loop, lifecycle, IME, insets, clipboard, new
    `platform/{android,ios}` modules)
  - `iced_core` (inset and input-purpose types)
  - `iced_widget` (text_input and text_editor touch handling)
  - `iced_wgpu` (device limit fallback)
  - `iced_graphics` (default font families)
- **Dependencies:**
  - `iced-rs/winit` at the pinned rev. A soylent-io fork is created only
    when a mobile patch to winit is needed (design D2).
  - New target-gated dependencies: `jni`, `ndk-context`, `objc2`,
    `objc2-ui-kit`, `objc2-foundation`.
  - An embedded Java helper `.dex`, built with `d8` at build time.
- **New directories:** `mobile/` with Android (Gradle) and iOS (XcodeGen)
  project templates, plus CI workflows for the mobile targets.
- **Rebase cost:** every upstream rebase must keep the cfg-gated mobile
  code compiling. The design keeps edits to shared files small.
- **Applications:** the fork tracks upstream master, so applications on an
  iced release must move to master's API first (design, Migration Plan).
  Overview and framework comparison: `MOBILE.md`.
- **Hardware:** physical-device testing needs an Android phone and an
  iPhone with a signing team.
