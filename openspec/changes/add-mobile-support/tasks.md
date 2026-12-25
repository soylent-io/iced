# Tasks

Build hosts: Android cross-builds go through `acola acola-builder-linux -- …`
if the builder has the NDK, and otherwise run on the Mac. iOS checks and
builds go through `acola acola-builder-macos -- …` (an Intel iMac, so
simulator builds use `x86_64-apple-ios`). `xcodebuild` and simulator runs
need Xcode installed there. Signing and device runs stay on the Mac.

## 1. Fork setup

- [ ] 1.1 Fork `iced-rs/winit` to `soylent-io/winit`, with branch `iced-mobile` at rev `48116469`. Verify with `git -C <winit> log -1` that it shows that rev.
- [ ] 1.2 Point the workspace `winit` dependency at `soylent-io/winit` `iced-mobile`. Add a target-specific `android-native-activity` feature in `winit/Cargo.toml`. Verify that `cargo tree -p iced_winit --target aarch64-linux-android -i android-activity` shows the `native-activity` feature, and that the desktop `cargo tree` is unchanged.
- [ ] 1.3 Add `mobile/REBASE.md`, listing every shared file the mobile work touches and the rebase routine. Verify the file exists and is linked from `openspec/reference/iced-internals.md`.

## 2. Mobile targets build

- [ ] 2.1 Relax the x11/wayland `compile_error!` in `src/lib.rs` to exclude android and ios. Verify `cargo check -p iced --target aarch64-linux-android` gets past that error.
- [ ] 2.2 Gate `arboard` (and its feature forwards) to desktop targets. Add a stub mobile clipboard returning `State::Unavailable`. Verify the Android check passes the clipboard module.
- [ ] 2.3 Gate `vello_cpu`/softbuffer out of `iced_renderer` on android and ios, so `renderer` resolves to wgpu only. Verify `cargo tree --target aarch64-apple-ios -i softbuffer` is empty.
- [ ] 2.4 Extend the `conversion.rs` and `window/settings` cfg arms for android and ios. Add `core/src/window/settings/mobile.rs` with `edge_to_edge`. Verify `cargo check -p iced` passes for `aarch64-linux-android`, `x86_64-linux-android`, `aarch64-apple-ios`, `aarch64-apple-ios-sim` and `x86_64-apple-ios` with default features.
- [ ] 2.5 Verify desktop is unchanged: `cargo test --workspace` and `cargo lint` pass on the Mac, and `Cargo.lock` gains no desktop-target packages.

## 3. Entry points and packaging

- [ ] 3.1 Add `platform::android::set_app` and the `OnceLock`. Wire `with_android_app` into the event loop build. Add `Error::MissingAndroidApp`. Re-export `AndroidApp` and add the `iced::android_main!` macro. Verify with a unit test (host-compiled with a cfg shim) that `run` without an app returns `MissingAndroidApp`.
- [ ] 3.2 Create the `mobile/demo` host crate (`cdylib` lib with `android_main!`, plus a bin for iOS), with one feature per example (`counter`, `todos`, `multitouch`, `scrollable`, `tour`) using `#[path]` includes. Verify `cargo check -p iced_mobile_demo --features counter` passes on all four targets.
- [ ] 3.3 Add `mobile/android/`: a Gradle project with no Java, a NativeActivity manifest with the D5 `configChanges`, and `build.sh <example>` (cargo-ndk plus `installDebug`). Verify `./mobile/android/build.sh counter` installs on an API 34 emulator, and that the app process starts (`adb logcat` shows iced's startup log).
- [ ] 3.4 Add `mobile/ios/project.yml` (XcodeGen) plus a cargo build script that bundles the `demo` binary. Verify `xcodebuild -scheme demo -destination 'platform=iOS Simulator,name=iPhone 16'` builds and the app launches with `xcrun simctl launch`.
- [ ] 3.5 Check whether the current iOS SDK refuses non-UIScene launches. If it does, add a scene delegate to the winit fork and a scene manifest to `Info.plist`, following winit PR #4888. Verify launch on the simulator with the current Xcode.
- [ ] 3.6 Document the setup in `docs/mobile.md`: prerequisites (NDK r27+, SDK build-tools, Xcode, rustup targets), build and run commands, and the device checklist. Verify the documented commands for `counter` run as written on a clean shell.

## 4. Renderer and lifecycle

- [ ] 4.1 Defer `Control::CreateWindow` until the first `resumed` on mobile. Ignore further opens with a warning. Verify that `counter` shows its window on the Android emulator and the iOS simulator. This is the first rendered frame.
- [ ] 4.2 Find which pipeline needs `max_non_sampler_bindings = 2048`. Add the third limits attempt with `adapter.limits()`, plus a GL fallback when Vulkan adapter creation fails. Verify that `WGPU_BACKEND=gl` on the emulator renders `counter`, and that desktop `cargo test` still passes.
- [ ] 4.3 Implement `suspended`: pause rendering, send `window::Event::Suspended`, drop surfaces, and keep the compositor. On `resumed`, recreate and configure surfaces, send `Resumed`, and redraw. Verify that counter at 5, backgrounded and foregrounded, still shows 5 on both platforms, with no wgpu errors in the log.
- [ ] 4.4 Disable exit on `Destroyed`/`CloseRequested` on mobile. Verify that pressing Home and reopening from recents resumes the same process (same PID in `adb shell pidof`).
- [ ] 4.5 Verify that rotation and dark-mode toggles arrive as `ConfigChanged` with the D5 manifest. Counter keeps its value and the layout adapts within one frame.
- [ ] 4.6 Measure activity destruction (Back to finish, then relaunch from the launcher). If `android_main` hangs or the app crashes, add the process-lifetime patch to the winit fork. Verify that relaunch after Back shows the app again, either restarted cleanly or with state, and record which in `docs/mobile.md`.
- [ ] 4.7 Handle device loss: the device-lost flag triggers compositor, surface and redraw rebuilds. Add `Compositor::trim()` on `memory_warning`. Verify that `adb shell am send-trim-memory <pkg> RUNNING_CRITICAL` keeps rendering correct, and that a forced device loss (test hook) recovers with the same state.

## 5. Touch interaction

- [ ] 5.1 Clear `cursor_position` when the last finger lifts or is lost in `window/state.rs`. Verify with an `iced_test` case: a button is not hovered after a simulated tap.
- [ ] 5.2 Add touch arms to `text_input` for focus, caret placement, unfocus on a tap outside, and drag-select when focused. Verify with `iced_test` tap scenarios from the touch-interaction spec.
- [ ] 5.3 Do the same for `text_editor`. Verify with `iced_test` tap and caret scenarios.
- [ ] 5.4 Audit tap vs. drag in `button`, `mouse_area`, `checkbox`, `toggler` and `pick_list` inside `scrollable`, and fix the slop handling. Verify with an `iced_test` case: a drag past the slop scrolls and produces no press message.
- [ ] 5.5 Add long-press word selection and the iced-drawn cut/copy/paste/select-all overlay. Verify with `iced_test` (long-press plus copy puts the word on the test clipboard), then manually on the emulator with the `todos` example.

## 6. Mobile text input

- [ ] 6.1 Add the core API: `Surrounding`, the new `Purpose` variants and `input_method::Event::DeleteSurrounding`. Fill and handle them in `text_input` and `text_editor`, and map them to `ImePurpose::Normal` on desktop. Verify with `iced_test` (`DeleteSurrounding` edits the value), and confirm desktop IME is unchanged with macOS Japanese input on the `todos` example.
- [ ] 6.2 Add the Android Java helper (`IcedInputView`, `InputConnection`, `Editable`) and the `build.rs` `javac`/`d8` step with an `ANDROID_HOME` error message. Verify the `.dex` is embedded (its size is logged at build) and the class loads at startup (logcat).
- [ ] 6.3 Wire Android IME: show/hide on enable/disable; commit, compose, delete-surrounding and editor-action callbacks through `EventLoopProxy`; `surrounding` sync via `runOnUiThread`; and `EditorInfo` from purpose and submit. Verify on the emulator with `todos`: Gboard typing, the autocorrect "teh " → "the ", Japanese composition, a password field without suggestions, the number keyboard, and the action key submitting.
- [ ] 6.4 Add iOS step 1: `IcedTextInputView` (UIKeyInput plus marked text, traits from purpose, first responder on enable). Verify on the simulator with `todos`: typing, Japanese composition, a secure field, the number pad, and the return key submitting.
- [ ] 6.5 Add iOS step 2: full `UITextInput` positions and ranges backed by `surrounding`. Verify that autocorrect and suggestion replacement work on the simulator, and that a caret moved by tap is reflected in the next autocorrect.
- [ ] 6.6 Handle keyboard dismissal by the user, which unfocuses the field, and hardware keyboards (iPad simulator Cmd+V, Android emulator with a host keyboard). Verify both scenarios from the mobile-text-input spec.

## 7. Safe area

- [ ] 7.1 Verify what winit 0.30 iOS reports for `inner_size` vs. the view bounds and the Metal layer size. Make the surface cover the full view. Verify that a full-screen colored background reaches all edges on an iPhone 16 simulator.
- [ ] 7.2 Add the core API: `window::Insets`, `window::Event::InsetsChanged` and `window::insets(id)`, all zero on desktop. Verify with a desktop `iced_test` case that the insets are zero.
- [ ] 7.3 Add Android insets from the helper (systemBars, displayCutout, ime, with the inset animation). Verify that the `events` example logs non-zero status, nav and keyboard insets on the emulator, updated on rotation and keyboard open.
- [ ] 7.4 Add iOS insets from `safeAreaInsets` and the keyboard frame notifications. Verify the same logs on the iPhone simulator in portrait and landscape.
- [ ] 7.5 Lay out the root content inside the safe area minus the keyboard inset by default, with the `edge_to_edge` opt-out. Verify that `tour` has no widgets under the bars on either platform, with the background reaching the edges.
- [ ] 7.6 Add the `focusable::ensure_visible` operation, run after keyboard inset changes. Verify that a text field at the bottom of `todos` stays visible when the keyboard opens on both platforms.

## 8. Platform services

- [ ] 8.1 Add Android clipboard through the helper's `ClipboardManager`. Verify a round trip between iced and another app on the emulator, and that an empty clipboard reads as none.
- [ ] 8.2 Add iOS clipboard through `UIPasteboard` on the main thread. Verify the same round trip on the simulator.
- [ ] 8.3 Add Android system fonts (`/system/fonts`, `/product/fonts` if fontdb misses them) and default families. Verify that the `text` example renders Roboto plus CJK, Arabic and emoji without boxes on the emulator.
- [ ] 8.4 Add iOS system fonts through CoreText URL enumeration, and choose default family names. Record the names in `graphics/src/text.rs` comments. Verify the same rendering check on the simulator.
- [ ] 8.5 Add the system theme: Android `uiModeNight` on resume and `ConfigChanged`, iOS `userInterfaceStyle`. Verify that toggling dark mode while `tour` runs switches the default theme on both platforms.

## 9. Integration

- [ ] 9.1 Add `.github/workflows/mobile.yml` (Linux: Android checks plus the cargo-ndk demo build; macOS: iOS checks plus the simulator `xcodebuild`). Verify the workflow passes on the `mobile` branch in soylent-io/iced.
- [ ] 9.2 Rebase `mobile` onto current `iced-rs/iced` master and update `mobile/REBASE.md`. Verify desktop CI and mobile CI both pass after the rebase.
- [ ] 9.3 Run the `docs/mobile.md` device checklist (`counter`, `todos`, `multitouch`, `scrollable`, `tour`) on an Android emulator, the iOS simulator and, when available, one physical device per platform. Record the results in `docs/mobile.md`.

## Workflow follow-up

- Run `openspec validate add-mobile-support --strict` before review.
- Archive the change once group 9 is complete. Tag a fork release only when both platforms pass the checklist.
