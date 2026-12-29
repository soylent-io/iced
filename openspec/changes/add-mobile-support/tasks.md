# Tasks

Two milestones. **M1 (groups 1–8)** delivers iOS. **M2 (groups 9–15)** delivers
Android on top of it. Platform-neutral work (core APIs, touch, shell
lifecycle) lands in M1.

Build hosts:

- iOS checks and builds go through `acola acola-builder-macos -- …`. It is an
  Intel iMac, so simulator builds use `x86_64-apple-ios`.
- `xcodebuild` and simulator runs need Xcode installed there.
- Desktop builds and tests go through `acola acola-builder-linux -- …`.
- Android cross-builds go there too if the builder has the NDK, and otherwise
  run on the Mac.
- Signing and device runs stay on the Mac.

# M1: iOS

## 1. Build for iOS

- [x] 1.1 Add `mobile/REBASE.md`, listing every shared file the mobile work touches and the rebase routine. Verify the file exists and is linked from `openspec/reference/iced-internals.md`.
- [x] 1.2 Relax the x11/wayland `compile_error!` in `src/lib.rs` to exclude android and ios. Verify `cargo check -p iced --target x86_64-apple-ios` gets past that error.
- [x] 1.3 Gate `arboard` (and its feature forwards) to desktop targets. Add a stub mobile clipboard returning `State::Unavailable`. Verify the iOS check passes the clipboard module.
- [x] 1.4 Gate `vello_cpu`/softbuffer and the x11/wayland dlopen features out of `iced_renderer` on android and ios, so `renderer` resolves to wgpu only. Verify `cargo tree --target aarch64-apple-ios -i softbuffer` and `-i wayland-backend` are empty.
- [x] 1.5 Extend the `conversion.rs` and `window/settings` cfg arms for android and ios. Add `core/src/window/settings/mobile.rs` with `edge_to_edge`. Verify `cargo check -p iced` passes for `aarch64-apple-ios`, `aarch64-apple-ios-sim` and `x86_64-apple-ios` with default features.
- [x] 1.6 Verify desktop is unchanged: `cargo test --workspace` and `cargo lint` pass, and `Cargo.lock` gains no desktop-target packages.

## 2. iOS packaging

- [x] 2.1 Create the `mobile/demo` host crate with one feature per example (`counter`, `todos`, `multitouch`, `scrollable`, `tour`): one `[[bin]]` per example built from its own `main.rs` for iOS, and a `build.rs` wrapper for the Android `cdylib` (D11). Verify `cargo check -p iced_mobile_demo --features counter --target x86_64-apple-ios` passes.
- [ ] 2.2 Add `mobile/ios/project.yml` (XcodeGen) plus a cargo build script that bundles the `demo` binary. Verify `xcodebuild` builds for the simulator on acola-builder-macos, and that `xcrun simctl launch` starts the app, with iced's startup line in `simctl spawn booted log`. The simulator `xcodebuild` passes in CI (`mobile.yml`, run 52104046632); `simctl launch` is still pending.
- [x] 2.3 Check whether the current iOS SDK refuses non-UIScene launches. If it does, fork `iced-rs/winit` at rev `48116469` to `soylent-io/winit` `iced-mobile`, add a scene delegate following winit PR #4888, point the workspace dependency at it, and add a scene manifest to `Info.plist`. Verify launch on the simulator with the current Xcode. The iOS 26 SDK only logs a fault; the iOS 27 SDK refuses. soylent-io/winit `mobile` observes the scene notifications as #4888 does (no delegate), and the demo's `Info.plist` has the manifest. Verified with Xcode 26.5 on the iPhone 17e simulator (iOS 26.5).
- [ ] 2.4 Document iOS in `docs/mobile.md`: prerequisites (Xcode, rustup targets, XcodeGen), build and run commands, and the device checklist. Verify the documented commands for `counter` run as written.

## 3. Lifecycle and renderer

- [ ] 3.1 Defer `Control::CreateWindow` until the first `resumed` on mobile. Ignore further opens with a warning. Verify that `counter` shows its window on the iOS simulator. This is the first rendered frame.
- [ ] 3.2 Find which pipeline needs `max_non_sampler_bindings = 2048`, and add the third limits attempt with `adapter.limits()`. Verify `counter` renders on the simulator's Metal adapter, and that desktop `cargo test` still passes.
- [ ] 3.3 Implement `suspended`: pause rendering, send `window::Event::Suspended`, drop surfaces, and keep the compositor. On `resumed`, recreate and configure surfaces, send `Resumed`, and redraw. Verify that counter at 5, backgrounded and foregrounded, still shows 5, with no wgpu errors in the log.
- [ ] 3.4 Disable exit on `Destroyed`/`CloseRequested` on mobile. Verify the app survives an app-switcher round trip.
- [ ] 3.5 Verify that rotation re-lays out within one frame, with counter keeping its value (`simctl` rotate or the device menu).
- [ ] 3.6 Handle device loss: the device-lost flag triggers compositor, surface and redraw rebuilds. Add `Compositor::trim()` on `memory_warning`. Verify that a simulated memory warning keeps rendering correct, and that a forced device loss (test hook) recovers with the same state.

## 4. Touch interaction

- [x] 4.1 Clear `cursor_position` when the last finger lifts or is lost in `window/state.rs`. Verify with an `iced_test` case: a button is not hovered after a simulated tap.
- [x] 4.2 Add touch arms to `text_input` for focus, caret placement, unfocus on a tap outside, and drag-select when focused. Verify with `iced_test` tap scenarios from the touch-interaction spec.
- [x] 4.3 Do the same for `text_editor`. Verify with `iced_test` tap and caret scenarios.
- [x] 4.4 Audit tap vs. drag in `button`, `mouse_area`, `checkbox`, `toggler` and `pick_list` inside `scrollable`, and fix the slop handling. Verify with an `iced_test` case: a drag past the slop scrolls and produces no press message.
- [ ] 4.5 Add long-press word selection and the iced-drawn cut/copy/paste/select-all overlay. Verify with `iced_test` (long-press plus copy puts the word on the test clipboard), then manually on the iOS simulator with `todos`.
  - Done: implementation and the `iced_test` cases (`widget/tests/touch.rs`). Pending: the simulator check with `todos`, after lane A's packaging.

## 5. Text input

- [ ] 5.1 Add the core API: `Surrounding`, the new `Purpose` variants and `input_method::Event::DeleteSurrounding`. Fill and handle them in `text_input` and `text_editor`, and map them to `ImePurpose::Normal` on desktop. Verify with `iced_test` (`DeleteSurrounding` edits the value), and confirm desktop IME is unchanged with macOS Japanese input on the `todos` example.
  - Done: core API, `text_input`/`text_editor` handling, desktop mapping and the `iced_test` cases (`widget/tests/input_method.rs`). Pending: the manual macOS Japanese IME check on `todos`.
- [ ] 5.2 Add iOS step 1: `IcedTextInputView` (UIKeyInput plus marked text, traits from purpose, first responder on enable), with callbacks through `EventLoopProxy`. Verify on the simulator with `todos`: typing, Japanese composition, a secure field, the number pad, and the return key submitting.
  - Done: `IcedTextInputView` in `winit/src/platform/ios/` (marked text as preedit, traits from purpose, first responder on enable), edits woken through the runtime's proxy and drained in `AboutToWait`; `Edit`, `Composer` and the event queue (`Session`) shared with Android in `platform/ime.rs`. Host tests of the marked-text model; iOS clippy for all three targets. Pending: the simulator checks, which need Xcode on acola-builder-macos.
- [ ] 5.3 Add iOS step 2: full `UITextInput` positions and ranges backed by `surrounding`. Verify that autocorrect and suggestion replacement work on the simulator, and that a caret moved by tap is reflected in the next autocorrect.
  - Done: the view's `Document` holds iced's surrounding text with the marked text spliced in; `replaceRange:withText:` becomes `DeleteSurrounding` plus `Commit`; UIKit caret moves outside the marked text are dropped, as on Android (core has no select event); iced's caret and text changes reach UIKit through the input delegate. Host tests of the model. Pending: the simulator checks, which need Xcode on acola-builder-macos.
- [ ] 5.4 Handle keyboard dismissal by the user, which unfocuses the field, and the iPad hardware keyboard (Cmd+V). Verify both scenarios from the mobile-text-input spec on the simulator.
  - Done: the view's `resignFirstResponder` reports a dismissal by the user, which unfocuses the field (since 5.2); hardware keys that UIKit's text input ignores (arrows, Home/End, Page Up/Down, Delete, Escape, Tab, F1–F12, and any key with Cmd or Ctrl, Cmd as iced's command modifier) become iced key presses, and the view implements no `paste:`, so Cmd+V reaches iced. Host tests of the key mapping. Pending: the simulator checks, which need Xcode on acola-builder-macos; held keys don't repeat, as UIKit sends no repeats to `pressesBegan`.

## 6. Safe area

- [ ] 6.1 Verify what winit 0.30 iOS reports for `inner_size` vs. the view bounds and the Metal layer size. Make the surface cover the full view. Verify that a full-screen colored background reaches all edges on an iPhone simulator.
  - Done: winit 0.30 iOS reports `inner_size` as the safe-area rect, while its `Resized` events, the view frame and wgpu's Metal layer (which tracks the view bounds) use the full window bounds. winit also takes the iOS window frame from `inner_size`, so iced no longer sets it there and the window covers the screen; the initial viewport uses `outer_size`, so the surface gets the full view size from the start. Pending: the simulator check, which needs Xcode.
- [x] 6.2 Add the core API: `window::Insets`, `window::Event::InsetsChanged` and `window::insets(id)`, all zero on desktop. Verify with a desktop `iced_test` case that the insets are zero.
  - Done: `Insets::ZERO` in the winit shell (a per-window field for the platforms to set) and in the `iced_test` emulator. `insets_are_zero_on_desktop` in `test/src/emulator.rs` runs `window::insets` through the emulator; the winit shell starts every window at zero.
- [ ] 6.3 Add iOS insets from `safeAreaInsets` and the keyboard frame notifications. Verify that the `events` example logs non-zero insets on the iPhone simulator in portrait and landscape, plus a keyboard inset on focus.
  - Done: `winit/src/platform/ios/insets.rs` reads `safeAreaInsets` of winit's view on every event-loop pass, and the end frame of `UIKeyboardWillChangeFrameNotification` (observed from startup, also posted on hide), which wakes the loop when it changes. The keyboard inset is the part of the view's bottom a docked keyboard covers; floating and undocked keyboards count as zero. Both go through `Window::set_physical_insets`, as on Android. `cargo clippy -D warnings` passes for the three iOS targets. Pending: the `events` example on the simulator.
- [ ] 6.4 Lay out the root content inside the safe area minus the keyboard inset by default, with the `edge_to_edge` opt-out. Verify that `tour` has no widgets under the bars or home indicator, with the background reaching the edges.
  - Done: on Android and iOS, unless `edge_to_edge` is set, the shell wraps each window's view in `SafeArea` (`iced_runtime::window`, hidden from the docs), which fills the window and lays out the content inside `Insets::padding` (the safe area, with the bottom raised above the keyboard). A changed padding rebuilds that window's user interface before the events reach it; the clear color still fills the surface. `iced_test` cases in `widget/tests/safe_area.rs` lay out a top and a bottom field under synthetic notch and keyboard insets. Pending: `tour` on the simulator and emulator.
- [ ] 6.5 Add the `focusable::ensure_visible` operation, run after keyboard inset changes. Verify that a text field at the bottom of `todos` stays visible when the keyboard opens.
  - Done: `focusable::ensure_visible(viewport)` finds the focused widget and the scrollables around it, then scrolls each, innermost first, so the widget shows inside them and the outermost inside `viewport`. The shell runs it when a window's insets change with the keyboard shown, with the window minus `Insets::padding` as the viewport. For `edge_to_edge` apps it sees the layout from before they handle `InsetsChanged`. Scrollables move through the new `Scrollable::translate_to`, which honors their anchor. `iced_test` cases in `widget/tests/safe_area.rs`: a field at the bottom of a scrollable, nested scrollables, a bottom-anchored scrollable, edge to edge, and no focus. Pending: `todos` on the simulator and emulator.

## 7. Platform services

- [ ] 7.1 Add iOS clipboard through `UIPasteboard` on the main thread. Verify a round trip between iced and another app on the simulator, and that an empty clipboard reads as none.
  - Done: plain text through `UIPasteboard.generalPasteboard`, called on the event loop (main) thread without the per-call thread; an empty pasteboard reads as `ContentNotAvailable`. Android and iOS share one text-only `Clipboard` in `winit/src/clipboard.rs`. Pending: the simulator round trip (no Xcode on the build host).
- [ ] 7.2 Add iOS system fonts through CoreText URL enumeration, and choose default family names. Record the names in `graphics/src/text.rs` comments. Verify that the `text` example renders CJK, Arabic and emoji without boxes on the simulator.
  - Done: cosmic-text runs fontdb's Apple directory scan, which the sandbox may block; the font files that the scan missed are loaded after it, from the `kCTFontURLAttribute` of each descriptor of `CTFontCollectionCreateFromAvailableFonts`. Difference from D10: `CTFontManagerCopyAvailableFontURLs` is macOS-only (`CT_UNAVAILABLE(ios)`). The defaults are Helvetica Neue, Times New Roman and Menlo (SF has private, release-specific family names). cosmic-text gates its Apple fallback lists on `target_os = "macos"`, so iOS gets the Linux ones and CJK, Arabic and emoji depend on its scan of all faces; a `target_vendor = "apple"` gate in cosmic-text would fix that. Pending: the `text` example on the simulator (where the scan may also pick up the host Mac's fonts).
- [ ] 7.3 Add the iOS system theme from `userInterfaceStyle` on resume and on trait change. Verify that toggling dark mode while `tour` runs switches the default theme.
  - Done: each resume reads `userInterfaceStyle` from the window's view controller, so app overrides apply (from the main screen before the window exists); the window's view controller reports changes through `registerForTraitChanges:withHandler:` (iOS 17+; earlier versions see changes on resume only), ignored in the background, where iOS renders snapshots in both styles. Changes feed `NotifyTheme` through `platform::resumed` and `platform::window_created`, hooks shared with Android. winit has no iOS theme. Pending: toggling dark mode in `tour` on the simulator.

## 8. M1 integration

- [x] 8.1 Add the macOS job to `.github/workflows/mobile.yml` (iOS `cargo check` for all three targets, plus the simulator `xcodebuild`). Verify it passes on the `mobile` branch in soylent-io/iced.
- [ ] 8.2 Rebase `mobile` onto current `iced-rs/iced` master and update `mobile/REBASE.md`. Verify desktop CI and the iOS job both pass.
- [ ] 8.3 Run the `docs/mobile.md` iOS checklist (`counter`, `todos`, `multitouch`, `scrollable`, `tour`) on the simulator and, when available, an iPhone. Record the results.

# M2: Android

## 9. Build for Android

- [x] 9.1 Add the target-specific `android-native-activity` feature on the current winit dependency in `winit/Cargo.toml`. The `soylent-io/winit` fork is created at the first winit patch (2.3 or 11.2). Verify that `cargo tree -p iced_winit --target aarch64-linux-android -i android-activity` shows `native-activity`, and that the desktop `cargo tree` is unchanged.
- [x] 9.2 Verify `cargo check -p iced` passes for `aarch64-linux-android` and `x86_64-linux-android` with default features, fixing any Android-only cfg gaps that M1's gates missed.

## 10. Android entry and packaging

- [ ] 10.1 Add `platform::android::set_app` and the app slot. Wire `with_android_app` into the event loop build. Add `Error::MissingAndroidApp`. Re-export `AndroidApp` and add the `iced::android_main!` macro. Verify with a unit test that `run` without an app returns `MissingAndroidApp`.
- [x] 10.2 Add the `cdylib` lib to `mobile/demo`, with a build script that wraps the enabled example's `main.rs` (D11), and `android_main!`. Verify `cargo check -p iced_mobile_demo --features counter` passes for both Android targets.
- [ ] 10.3 Add `mobile/android/`: a Gradle project with no Java, a NativeActivity manifest with the D5 `configChanges`, and `build.sh <example>` (cargo-ndk plus `installDebug`). Verify `./mobile/android/build.sh counter` installs on an API 34 emulator, and that `counter` renders.
- [ ] 10.4 Document Android in `docs/mobile.md` (NDK r27+, SDK build-tools, targets, commands). Verify the documented commands run as written.

## 11. Android lifecycle and renderer

- [ ] 11.1 Add the GL fallback when Vulkan adapter creation fails. Verify that `WGPU_BACKEND=gl` on the emulator renders `counter`.
- [ ] 11.2 Measure activity destruction (Back to finish, then relaunch from the launcher). If `android_main` hangs or the app crashes, add the process-lifetime patch to the winit fork. Verify relaunch after Back works, and record the behaviour in `docs/mobile.md`.
- [ ] 11.3 Verify that rotation and dark-mode toggles arrive as `ConfigChanged` with the D5 manifest. Counter keeps its value, and Home plus reopen keeps the same PID (`adb shell pidof`).
- [ ] 11.4 Verify that `adb shell am send-trim-memory <pkg> RUNNING_CRITICAL` triggers `trim()` and rendering stays correct.
  - Done: NativeActivity forwards only `onLowMemory`, so the helper turns `onTrimMemory` at the running levels (`RUNNING_LOW` to `RUNNING_CRITICAL`) into `onLowMemory`, which winit reports as `MemoryWarning`. Pending: the emulator check.

## 12. Android text input

- [ ] 12.1 Add the Java helper (`IcedInputView`, `InputConnection`, `Editable`) and the `build.rs` `javac`/`d8` step with an `ANDROID_HOME` error message. Verify the `.dex` is embedded and the class loads at startup (logcat).
  - Done: `winit/src/platform/android/IcedHelper.java` (input view, `InputConnection`, `Editable`), the `javac`/`d8` step in `winit/build.rs` (Android targets only), and loading through `InMemoryDexClassLoader` with `RegisterNatives`. Checked on the host: `RUSTFLAGS="--cfg iced_check_android" cargo check -p iced_winit`, and `javac` against stubs of the Android API. `cargo ndk -t arm64-v8a -t x86_64 check -p iced_winit -p iced` passes on acola-builder-linux, building and embedding the dex (javac `--release 17`, d8 35). Pending: the logcat check on the emulator.
- [ ] 12.2 Wire Android IME: show/hide on enable/disable; commit, compose, delete-surrounding and editor-action callbacks through `EventLoopProxy`; `surrounding` sync via `runOnUiThread`; and `EditorInfo` from purpose and submit. Verify on the emulator with `todos`: Gboard typing, the autocorrect "teh " → "the ", Japanese composition, a password field without suggestions, the number keyboard, and the action key submitting.
  - Done: the bridge in `winit/src/platform/android/`, with host tests of the edit mapping (`ime.rs`) and of the resulting event sequences on `text_input` (`widget/tests/platform_ime.rs`). The helper ignores iced's state until iced has applied the edits it sent. Differences from D6: iced_core has no submit flag, so the action key is always `IME_ACTION_DONE` and sends Enter; caret moves requested by the input method are reverted, since iced has no API for them. Pending: the emulator checks.
- [ ] 12.3 Handle keyboard dismissal (unfocus) and the emulator's host keyboard. Verify both spec scenarios on the emulator.
  - Done: a keyboard hidden by the user (ime insets, API 30+) unfocuses the field; hardware keys reach iced through winit's key events. Pending: the emulator checks.

## 13. Android safe area

- [ ] 13.1 Add Android insets from the helper (systemBars, displayCutout, ime, with the inset animation). Verify that the `events` example logs non-zero status, nav and keyboard insets, updated on rotation and keyboard open.
  - Done: the helper reports systemBars plus displayCutout and the ime inset (API 30+; the system window insets before), on every frame of the keyboard animation. The shell stores them on the window, converts them with the current scale factor and sends `window::Event::InsetsChanged` when the result changes, also on a scale change; `window::insets` returns them. Pending: the `events` example on the emulator.
- [ ] 13.2 Verify that the default safe-area layout and `ensure_visible` from group 6 work on Android: `tour` has no widgets under the bars, and the bottom field of `todos` stays visible with the keyboard open.

## 14. Android platform services

- [ ] 14.1 Add Android clipboard through the helper's `ClipboardManager`. Verify a round trip with another app, and that an empty clipboard reads as none.
  - Done: plain text through the helper's `ClipboardManager` on a thread per call; an empty clipboard reads as `ContentNotAvailable`, as arboard does on desktop. arboard is gated out of Android and iOS. Pending: the emulator round trip.
- [ ] 14.2 Add Android system fonts (`/system/fonts`, `/product/fonts` if fontdb misses them) and default families. Verify that the `text` example renders Roboto plus CJK, Arabic and emoji without boxes.
  - Done: fontdb has no Android scan, so the font files of `/system/fonts` and `/product/fonts` are loaded with the built-in fonts; the defaults are Roboto, Noto Serif and Droid Sans Mono. Pending: an Android build and the `text` example on the emulator.
- [ ] 14.3 Add the Android system theme from `uiModeNight` on resume and `ConfigChanged`. Verify that toggling dark mode switches the default theme in `tour`.
  - Done: the winit fork (D2) reports `uiModeNight` from `AndroidApp::config()` as `system_theme` and `Window::theme`, and sends `ThemeChanged` on a `ConfigChanged` that changes it; the shell's desktop path takes it from there. Window creation no longer resets a known system theme when the window has none (iOS). Replaces the helper's `View.onConfigurationChanged` report. Pending: the emulator check.

## 15. M2 integration

- [x] 15.1 Add the Linux job to `.github/workflows/mobile.yml` (Android checks plus the cargo-ndk demo build). Verify it passes on `mobile`.
- [ ] 15.2 Rebase `mobile` onto current `iced-rs/iced` master. Verify desktop, iOS and Android CI all pass.
- [ ] 15.3 Run the Android checklist on the emulator and, when available, a physical device. Record the results in `docs/mobile.md`.

## Workflow follow-up

- Run `openspec validate add-mobile-support --strict` before review.
- Archive the change once group 15 is complete. Tag a fork release only when both milestones pass their checklists.
