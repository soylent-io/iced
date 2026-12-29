# Design

## Context

The current state of iced is in `openspec/reference/iced-internals.md`. In
summary:

- iced has no android or ios cfg anywhere.
- The shell opens the first window on `StartCause::Init`, which comes before
  `resumed`.
- The shell never drops surfaces.
- It exits when the last window is destroyed.
- `text_input` and `text_editor` have no touch handling.
- arboard and the x11/wayland `compile_error!` break mobile builds.

What winit and wgpu provide, and what they lack, is in
`openspec/reference/winit-wgpu-building-blocks.md`. The main gaps:

- No IME text on Android.
- No `UITextInput` on iOS.
- No Android insets.
- Activity destruction is ignored.

How other toolkits solved these: `openspec/reference/framework-comparison.md`.

Constraints:

- Upstream will not take any of this (proposal.md, Why). Every line
  is rebase cost on the `mobile` branch of soylent-io/iced, which tracks
  `iced-rs/iced` master.
- iced pins `iced-rs/winit` (0.30.13 API) and wgpu 30.

## Goals / Non-Goals

**Goals:**

- One application codebase runs on desktop, Android and iOS. The only
  mobile-specific code is a one-line Android entry macro.
- Mobile code sits in new cfg-gated modules. Edits to shared files are
  limited to small hooks.
- Every phase ends with something runnable on an emulator or simulator.

**Non-Goals:**

- Accessibility (AccessKit on mobile). iced has no AccessKit upstream yet.
- Native widgets (see D13), multiple windows, file pickers, share sheet, permissions,
  haptics, notifications, opening URLs.
- Hot reload and app-store publishing.
- Back-button policy beyond delivering the key event.
- A winit 0.31 migration. We follow upstream iced when it migrates.
- Getting any of this upstream.

## Decisions

### D1. Code layout: cfg-gated platform modules

New code goes in `winit/src/platform/{mod.rs,android/,ios/}`, behind
`#[cfg(target_os = …)]`. Shared files only call into
`platform::*` hooks:

- `lib.rs`: event loop build, the deferred first window, suspend/resume
- `window.rs`: IME requests
- `clipboard.rs`: backend selection
- `conversion.rs`: cfg arms

**Alternatives considered:**

- A separate `iced_mobile` crate wrapping `iced_winit`. Rejected: the
  lifecycle and IME changes must live inside `run_instance`, so a wrapper
  would need to fork the shell anyway.
- Slint's approach of an Android backend without winit. Rejected: it
  duplicates the whole shell.

### D2. winit: stay on the pinned 0.30 API, with a small soylent-io fork

Fork `iced-rs/winit` at rev `48116469` as `soylent-io/winit`, branch
`mobile`, when the first patch is needed. Done 2026-12-27 for the Android
activity destroy fix (ends the loop on `Destroy`, allows a new loop after
relaunch); iced's workspace dependency points at the fork by `rev`. The Android feature (task 9.1) needs no patch.

- Patches are allowed only where no workaround exists outside winit:
  activity re-creation (D5), the Android theme (D10: winit has no
  configuration event), and UIScene if the iOS 27 SDK requires it.
- `iced_winit` enables `android-native-activity` through a target-specific
  dependency entry.

**Alternatives considered:**

- winit 0.31-beta now (Slint and Blitz do this). That brings
  `can_create_surfaces`, `request_ime_update`, iOS `safe_area()` and the
  pending IME PRs. Rejected for now:
  - It rewrites iced's touch conversion (unified pointer events).
  - It diverges from upstream iced, which will make the same move later
    with its own choices.
  - The Android IME and insets gaps exist in 0.31 too, so we would still
    build D6 and D7.
  - Revisit when upstream iced moves.
- No winit fork at all. Kept as the goal: drop the fork if D5's manifest
  approach turns out to be enough.

### D3. Android activity: NativeActivity plus an embedded Java helper

This follows Slint's proven pattern (also used by patricksmithlaravel/iced_mobile).

- A small Java helper is compiled by `iced_winit/build.rs` with `javac` and
  `d8` from `$ANDROID_HOME` into a `.dex`, embedded with `include_bytes!`,
  and loaded with `InMemoryDexClassLoader` over JNI (`jni` + `ndk-context`).
- The helper provides:
  - `IcedInputView`: a focusable `View` added over the NativeActivity
    content. It owns an `InputConnection` backed by an `Editable` that
    mirrors the focused field (D6).
  - An `OnApplyWindowInsetsListener` for systemBars, displayCutout and ime,
    plus a `WindowInsetsAnimation` callback for the keyboard (D7).
  - `ClipboardManager` access (D10).
- Apps ship no Java, and the manifest can keep `android:hasCode="false"`.

**Alternative considered: GameActivity.** It brings GameTextInput and
`accesskit_android`. Rejected for now:

- It needs Gradle plus the AAR in every app.
- GameTextInput gives less control than our own `InputConnection` (no
  `getTextBeforeCursor` hooks, Enter-only action handling).
- It is required only for accessibility, which is a non-goal.

### D4. Entry points

Android:

- `iced::android_main!(main)` expands to
  `#[unsafe(no_mangle)] fn android_main(app: iced::android::AndroidApp)`.
- The generated function stores `app` (`iced_winit::android::set_app`) and
  calls `main()`. A relaunched activity in the same process calls it again,
  replacing the stored `app`.
- `iced_winit::run` reads the stored `app` and passes it to
  `EventLoopBuilderExtAndroid::with_android_app`.
- If the `app` is missing, `run` returns a new
  `Error::MissingAndroidApp`.
- `AndroidApp` is re-exported from winit, so the app never depends on its
  own android-activity version (duplicate crates break builds).

iOS:

- Nothing is needed. winit's `EventLoop::run` calls `UIApplicationMain`, so
  the example's `fn main()` is the executable's `main`, as with Slint.

### D5. Lifecycle in the shell

Pending windows:

- On mobile, `Runner` keeps `Control::CreateWindow` requests in a pending
  queue until the first `resumed`.
- After that, a second open is ignored with a warning (single window).

Suspend:

- New `ApplicationHandler::suspended` handling for all platforms. It is a
  no-op on desktop, where winit 0.30 never sends it.
- On suspend, set `surfaces_paused` and send
  `window::Event::Suspended` to the program.
- Then drop every window's `surface`. The compositor keeps its instance,
  adapter, device and atlases, as eframe's `set_window(None)` does.
- Redraw requests are ignored while paused.

Resume:

- `compositor.create_surface` and `configure_surface` run at the current
  size, then `window::Event::Resumed` and `request_redraw`.
- The old surface must be dropped before the new one is created, because
  wgpu errors on two surfaces for one `ANativeWindow`.

Exit:

- On mobile, `WindowEvent::Destroyed` and `CloseRequested` do not trigger
  `Control::Exit`. The process ends when the OS kills it.

Activity re-creation:

- The Gradle template's manifest declares
  `android:configChanges="orientation|screenSize|screenLayout|smallestScreenSize|uiMode|density|fontScale|keyboard|keyboardHidden|navigation|locale|layoutDirection"`.
  With that, rotation, dark mode and similar changes arrive as
  `ConfigChanged` instead of re-creating the activity.
- If the activity is still destroyed while the process lives (back press
  followed by relaunch), adopt Santuzius's `process-lifetime` approach as a
  winit/android-activity patch in our fork. Task 11.2 decides this after
  measurement.

Device loss and memory:

- wgpu's device-lost callback sets a flag. On the next frame the compositor
  is rebuilt through the existing `backend::Action::Configure` path, then
  surfaces, then a redraw.
- `memory_warning` (Android `LowMemory`, iOS memory warning) calls a new
  `Compositor::trim()` that clears the glyph and image caches.

### D6. Text input layer beside winit

`InputMethod` in iced_core gains three things:

- `Enabled { …, surrounding: Option<Surrounding> }`, where
  `Surrounding { text: String, selection: Range<usize> }` is limited to
  about 1 KiB around the caret.
- New purposes: `Email`, `Number`, `Phone`, `Url`.
- A new event `input_method::Event::DeleteSurrounding { before, after }`.

`text_input` and `text_editor` fill `surrounding` and handle `DeleteSurrounding`.
On desktop the extra data is ignored, and new purposes map to winit
`ImePurpose::Normal`.

`winit/src/window.rs` `request_input_method` delegates to `platform::ime` on
mobile. Platform callbacks are sent to the event loop through
`EventLoopProxy` as a new internal `Action`, then converted to
`input_method::Event`s, plus synthesized Enter and Backspace key events
where those are the only fit.

Android, through `IcedInputView`:

- `commitText`, `setComposingText`, `finishComposingText`,
  `deleteSurroundingText` and `performEditorAction` are forwarded.
- The `Editable` and selection are updated from `surrounding` on every
  request, and `InputMethodManager.updateSelection` is called.
- `EditorInfo` comes from the purpose: `TYPE_TEXT_VARIATION_PASSWORD` plus
  `IME_FLAG_NO_PERSONALIZED_LEARNING` for passwords, and `IME_ACTION_DONE`
  or `IME_ACTION_GO` when the field has submit.
- `show_soft_input`/`hide_soft_input` are tied to enable/disable.

iOS, through a new `IcedTextInputView`:

- It is a `UIView` subclass made with objc2 `define_class!` that conforms to
  `UITextInput`.
- It is added as a hidden subview of winit's view and becomes first
  responder on enable.
- Marked text becomes `Preedit`, `insertText` becomes `Commit`, and
  `deleteBackward` becomes `DeleteSurrounding{1,0}` (or Backspace when there
  is no surrounding text).
- `UITextInputTraits` come from the purpose: `secureTextEntry`,
  `keyboardType`, `returnKeyType`.
- Text and selection queries are answered from `surrounding`. A
  `UITextInput` implementation is large, so ship in two steps:
  1. `UIKeyInput` plus marked text.
  2. Full positions and ranges for autocorrect.

Preedit stays drawn by iced (existing `draw_preedit`).

**Alternative considered: carry winit PRs #4836 (iOS) and #4837/#4736
(Android).** Rejected:

- They target 0.31.
- They are unmerged and still change.
- Neither covers surrounding text on NativeActivity.

### D7. Insets and edge-to-edge layout

- New `iced_core::window::Insets { safe_area: Padding, keyboard: f32 }`.
- New `window::Event::InsetsChanged(Insets)`.
- New runtime task `window::insets(id)`.
- These are zero on desktop and web.

Sources:

- Android: the helper's insets listener (D3).
- iOS: `safeAreaInsets` of winit's root view through objc2, read on
  `safeAreaInsetsDidChange`/`Resized`, plus `UIKeyboardWillChangeFrame`
  notifications, as Slint does.
- iOS winit 0.30 reports `inner_size` as the safe-area rect. iced must use
  the full view bounds for the surface, and use insets for layout. Task 6.1
  verifies this.

Default layout:

- On mobile the shell lays out the root `Element` inside the safe area,
  shrinking the bottom by the keyboard inset. The theme background still
  fills the surface.
- New `window::Settings.platform_specific.edge_to_edge: bool`, in a new
  `core/src/window/settings/mobile.rs`, opts out.

Focused field visibility:

- After a keyboard inset change, the shell runs a new widget operation
  `focusable::ensure_visible`. It finds the focused widget's bounds and
  scrolls enclosing `scrollable`s to reveal them.

### D8. Touch in widgets

- `text_input` and `text_editor` gain `Event::Touch` arms that reuse the
  existing click logic: focus, caret placement, unfocus on a tap outside,
  and drag-select once focused.
- Long press is a `FingerPressed` held 500 ms within an 8 dp slop, timed
  with `shell.request_redraw_at`. It selects the word and opens an
  iced-drawn overlay menu (cut, copy, paste, select all).
- Native menus (Android `ActionMode`, iOS `UIEditMenuInteraction`) are
  deferred.
- `window/state.rs` clears `cursor_position` when the last finger lifts or
  is lost. This applies on every platform: desktop touchscreens have the
  same stuck-hover bug.
- Tap vs. drag: audit `button`, `mouse_area`, `checkbox`, `toggler` and
  `pick_list` inside `scrollable`, so a drag past the slop scrolls and
  doesn't fire. Test with `iced_test` simulated touch on the host.

### D9. Renderer on mobile

- Only wgpu is used on mobile. vello_cpu/softbuffer are cfg'd out of
  `iced_renderer` for android and ios.
- Backends: wgpu's per-target defaults (Vulkan plus GLES on Android, Metal on
  iOS), with GL as the explicit fallback when Vulkan adapter
  creation fails.
- Device limits: add a third attempt using `adapter.limits()` without the
  forced `max_non_sampler_bindings = 2048`. Task 3.2 first checks which
  pipeline needs 2048.

### D10. Clipboard, fonts, theme

- Clipboard:
  - arboard is cfg'd out on mobile.
  - Android uses the helper's `ClipboardManager` over JNI.
  - iOS uses `UIPasteboard.generalPasteboard` through objc2-ui-kit, called
    on the main thread. The existing per-call `std::thread` is skipped on
    iOS.
- Fonts:
  - Android: if fontdb's system scan misses them, explicitly
    `load_fonts_dir("/system/fonts")` and `/product/fonts`. Default families
    are Roboto, Noto Serif and Droid Sans Mono.
  - iOS: enumerate font files with `CTFontManagerCopyAvailableFontURLs`,
    because the sandbox blocks directory scans, and load them by path. The
    default family names are resolved by task 7.2.
  - Both go through the existing per-OS overrides in `graphics/src/text.rs`.
- Theme:
  - Android: `AndroidApp::config()` `uiModeNight`, reported by the winit
    fork (D2) as `system_theme`, `Window::theme` and `ThemeChanged`.
  - iOS: the root view controller's `traitCollection.userInterfaceStyle` on
    resume and on trait change.
  - Both feed the existing system-theme path in the shell.

### D11. Packaging and examples

Host crate:

- One host crate, `mobile/demo`. It has `[lib] crate-type = ["cdylib"]` for
  Android and `[[bin]]` for iOS.
- A cargo feature per example (`counter`, `todos`, `multitouch`,
  `scrollable`, `tour`) picks the example.
- A `#[path]` module cannot call the example's private `main`, and
  `include!` rejects its `//!` header. So:
  - iOS: one `[[bin]]` per example (`demo-<ex>`), whose `path` is the
    example's `main.rs`.
  - Android: the build script copies the enabled example's `main.rs` to
    `OUT_DIR` with `pub fn main`, the `//!` header as plain comments, and
    relative `include_*!` paths made absolute. The library `include!`s it
    in a module and calls `iced::android_main!(<ex>::main)`. Exactly one
    example feature may be enabled for Android.
- The examples stay untouched.

Android:

- `mobile/android/`: a minimal Gradle project (no Java sources) with the
  manifest from D5.
- `mobile/android/build.sh <example>` runs
  `cargo ndk -t arm64-v8a -t x86_64 --platform 26 -o app/src/main/jniLibs build -p iced_mobile_demo --lib --features <example>`,
  then `./gradlew installDebug`.

iOS:

- `mobile/ios/project.yml` (XcodeGen). Its pre-build script runs
  `cargo build --target aarch64-apple-ios[-sim] --bin demo --features <example>`
  and copies the binary into the bundle, like Slint's
  `build_for_ios_with_cargo.bash`.
- `Info.plist` has a UIScene manifest, which the iOS 27 SDK requires.

Tooling choice:

- cargo-ndk and Gradle are what android-activity recommends.
- xbuild is unmaintained.
- cargo-mobile2 is Tauri-only.
- cargo-apk works only for NativeActivity, and would not survive a future
  GameActivity switch.

### D12. Build hosts and CI

- New `.github/workflows/mobile.yml`:
  - Linux job: `cargo check -p iced` for both Android targets, plus a
    `cargo ndk` build of `mobile/demo` with NDK r27+.
  - macOS job: `cargo check -p iced` for both iOS targets, plus an
    `xcodebuild` simulator build.
  - Desktop jobs are unchanged.
- Local Android cross-builds run on `acola-builder-linux`, if it has (or is
  given) the NDK.
- iOS `cargo check` and `cargo build`, `xcodebuild` and headless simulator
  runs go to `acola-builder-macos`. It is an Intel iMac with the iOS Rust
  targets installed, and needs Xcode for the latter two. Its simulator needs
  `x86_64-apple-ios`. Signing and device runs stay on the Mac.

### D13. iced draws every widget; no native widgets

Native widgets are the platform's own controls (UIKit `UIButton`,
`UITextField`, `UITableView`; Android `View`s). The fork keeps iced's own
GPU-drawn widgets on mobile.

- Native widgets would give the exact platform look, the system text loupe
  and selection handles, built-in VoiceOver/TalkBack, and autofill.
- They would cost a UIKit and an Android version of every widget, kept in
  step with upstream, and applications would no longer run unchanged on
  desktop and mobile.
- They don't fit iced: custom widgets, `canvas`, theming and layout assume
  iced draws everything, while native views bring their own layout and
  drawing. PR #631 tried native UIKit widgets in 2020 and was abandoned.
- Where native matters most, text input, D6 uses a hidden platform text
  view, so the system keyboard, IME and dictation work.
- A single native view (date picker, map) can later be embedded beside the
  iced surface if needed. Accessibility and system selection handles stay
  gaps.

## Risks / Trade-offs

- **Rebase cost.** Upstream iced moves fast; the shell is 1.9k lines and
  changes often.
  - Mitigation: D1's hook-only edits.
  - Mitigation: rebase onto upstream master at least every two weeks, with
    the mobile CI job.
  - Mitigation: keep shared-file diffs listed in `mobile/REBASE.md`.
- **Upstream winit 0.31 migration** will conflict with D2/D5 and the touch
  conversion. Mitigation: shape the lifecycle and IME layers like 0.31's
  model (`can_create_surfaces`/`destroy_surfaces`, `ImeRequest`), so the
  port is mostly mechanical.
- **JNI threading.**
  - `InputConnection` callbacks run on the Android UI thread, while iced
    runs on the `android_main` thread.
  - Mitigation: all callbacks only enqueue and wake the loop through
    `EventLoopProxy`.
  - Mitigation: `surrounding` updates are posted to the UI thread with
    `runOnUiThread`. Never block across threads, or ANRs follow.
- **The iOS `UITextInput` surface is large.**
  - Mitigation: ship the two-step plan in D6.
  - Mitigation: use Zed's gpui-mobile `ios/text_input.rs` and Makepad's
    approach as references.
- **GPU drivers.**
  - Emulators and Mali/Adreno GLES may fail iced's limits or shaders
    (`SHADER_F16` is already optional).
  - Mitigation: D9's limits fallback.
  - Mitigation: test on at least one physical Android device per phase
    once one is available.
- **iOS 27 scene requirement.** winit 0.30 doesn't support UIScene, so our
  fork does, as winit PR #4888 does: it observes the scene notifications
  and needs no scene delegate.
- **The build-time `d8` dependency** makes Android builds need the SDK
  build-tools. That's acceptable, because Android packaging needs the SDK
  anyway. `build.rs` fails with a clear message naming `ANDROID_HOME`.
- **No hardware in the loop.** Emulator and simulator coverage misses IME
  vendor quirks (Samsung, Gboard, SwiftKey) and GPU bugs. Mitigation: the
  manual device checklist in `docs/mobile.md`, run before tagging.

## Migration Plan

- Delivery is in two milestones (see tasks.md):
  - **M1 iOS** (groups 1–8) lands the platform-neutral parts too: build
    gates, the shell lifecycle, core input and inset APIs, and touch.
  - **M2 Android** (groups 9–15) adds the Android entry point, Java helper
    and services on top.
  - M1 runs in parallel lanes on branches off `mobile`, which are merged
    back into `mobile`.
- Nothing migrates. Desktop and web builds keep their dependency and
  feature sets.
- The fork tracks upstream master (`0.15.0-dev`), not a release.
  Applications on released iced (for example 0.14) first move to upstream
  master's API; after that their desktop builds behave as on upstream
  master. Mobile needs the `wgpu` renderer, a single window (no `daemon`
  windows or tray), and cfg-gated replacements for desktop-only crates.
- Rollback means dropping the `mobile` branch commits.
- Releases follow the soylent rule: no intermediate tags until the whole
  feature works on both platforms.

## Open Questions

- ~~Does `acola-builder-linux` have an Android NDK?~~ Settled: it has NDK
  r30, cargo-ndk, Gradle and Android SDK 35.
- The exact iOS default font family names as fontdb sees them (for
  example `.SF UI Text` vs `System Font`). Settled in task 7.2.
- Whether activity re-creation still happens with the D5 manifest in
  practice (back press plus relaunch). If it does, task 11.2 adds the
  process-lifetime patch.
