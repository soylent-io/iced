# How other toolkits do mobile

Source-level research done 2026-12-25 on shallow clones of each project's
master. Versions are from crates.io unless noted.

| Project | Android windowing | iOS windowing | Renderer | Mobile text input | Status |
|---|---|---|---|---|---|
| iced PR #631 (2020) | none | winit (2020); widgets are native UIKit views | UIKit, no GPU | native UIKit fields | closed unmerged 2021-08-12 |
| Slint 1.19 | own backend on android-activity 0.5/0.6 (no winit) | winit 0.31.0-beta.5 plus an in-tree `ios` module | Skia | Android: JNI `InputConnection` (NativeActivity) or GameTextInput; iOS: winit `UIKeyInput` | officially supported |
| egui/eframe 0.38 | winit 0.30.13 | winit 0.30.13 (undocumented) | wgpu 30 / glow | Android: no soft keyboard from egui; iOS: `UIKeyInput` | Android documented, iOS not |
| Dioxus 0.7 webview | tao + wry, Kotlin `WryActivity` | tao + WKWebView | system webview | the OS handles it | "first-class" |
| Dioxus native (Blitz) | winit 0.31-beta.5 + android-activity | winit 0.31-beta.5 | Vello on wgpu 30 | winit `ImeRequest` (inherits winit's gaps) | experimental |
| Tauri 2.13 | tao 0.38 + wry, Kotlin activity | tao (objc2, UIScene) + WKWebView | system webview | the OS handles it | shipping |

## iced PR #631

- simlay's "iOS support". hecrj closed it with: *"keep mobile out of the scope
  of the project … the best path forward would be to maintain a fork"*.
- Its architecture was a new `iced_ios` crate whose widgets were native UIKit
  views (UIButton and so on) through bindgen `uikit-sys`. It had no shared
  renderer and no Android support. The author called it "a demonstration for
  how much work it is".
- **Lesson:** don't build native-widget backends. Today's iced can reuse
  `iced_wgpu` and every widget unchanged, so only the shell and platform
  services are new work.

## Slint: the most complete GPU-rendered reference

- **Android backend** (`internal/backends/android-activity/`, about 3k lines)
  does not use winit. It polls `AndroidApp::poll_events` directly.
  - `InitWindow` creates the Skia surface. `TerminateWindow` calls
    `renderer.suspend()`. `LowMemory` frees GPU resources. UI state lives
    in the item tree and survives surface loss.
  - **IME, NativeActivity:** `SlintAndroidJavaHelper.java` is compiled to
    `classes.dex` in `build.rs`, embedded with `include_bytes!`, and loaded
    with `InMemoryDexClassLoader`. It contains a `SlintInputView` with
    `onCreateInputConnection`, a `SlintInputConnection extends
    BaseInputConnection`, and an Editable with composing spans. It supports
    surrounding text, selection, the composing region, and selection-handle
    views. The app ships no Java code.
  - **IME, GameActivity:** `TextInputState` with `set_text_input_state` and
    `InputEvent::TextEvent`.
  - Insets come from JNI `WindowInsets` (systemBars plus an IME
    `WindowInsetsAnimation` callback). Scale is `density/160`.
  - Clipboard goes through JNI `ClipboardManager`. URLs use the `webbrowser`
    crate.
- **iOS:**
  - **Windowing:** the winit backend.
  - **Insets and keyboard:** `safe_area()`. The keyboard frame comes from
    `UIKeyboardWill*Notification` observers in Slint's own code, and is
    exposed as `virtual-keyboard-position`/`virtual-keyboard-size`.
  - **Services:** `UIPasteboard` for the clipboard, `UIFont` for fonts.
  - **Scene lifecycle:** requires the `SlintWindowSceneDelegate` scene
    manifest. iOS 27 needs UIScene, see winit PR #4888.
  - **Known gaps:** CJK IME on iOS doesn't work (#14032), and tapping outside
    a field doesn't dismiss the keyboard (#14195).
- **Build:**
  - Android uses Gradle or cargo-apk/cargo-ndk.
  - iOS uses XcodeGen `project.yml` plus a cargo build script, so Rust's
    `fn main()` is the app executable.

## egui / eframe

- **Entry point:** `android_main(app)` → `NativeOptions { android_app }` →
  `with_android_app`. eframe forwards its `android-native-activity` and
  `android-game-activity` features to winit.
- **Lifecycle:** `suspended` calls `drop_window`, which runs
  `painter.set_window(None)` and drops the surface. `resumed` recreates the
  window and surface. The wgpu instance, adapter and device stay alive.
  State is saved on suspend.
- **Soft keyboard:** it calls `set_ime_allowed`, but issues #5590 and #3890
  report that the Android keyboard doesn't open. Mobile IME (#2893) is open.
- **Safe area:** iOS reads `UIWindow.safeAreaInsets` through
  objc2-ui-kit. Android insets are missing (#7748, blocked on winit #3910).
- **Clipboard and persistence:** arboard is cfg'd out on android/ios, so
  there is no clipboard on mobile. The storage directory is `None` on mobile.
- **iOS:** the pump/`run_and_return` APIs are cfg'd out. iOS is not
  documented.
- **Accessibility:** AccessKit only works with GameActivity.

## Dioxus

- **Webview path:**
  - **Entry:** tao/wry `android_binding!` JNI trampolines (package fixed to
    `dev.dioxus.main`). A Kotlin `WryActivity` calls `start_app`, which
    `dlsym`s the user's `main`.
  - **Text input:** the webview owns it.
- **`dx` CLI:**
  - **Project generation:** it generates the Gradle project and chooses the
    activity class from the crates it detects (tao → `WryActivity`,
    android-activity → `NativeActivity`/`GameActivity`).
  - **Hot reload:** `subsecond` binary patching works on Android and the
    iOS simulator. iOS devices don't work because of code signing.
- **Native path (Blitz):**
  - **Lifecycle:** `can_create_surfaces` calls a non-blocking async
    `view.resume()`. `destroy_surfaces` calls `view.suspend()`.
  - **iOS redraw workaround:** a redraw requested inside a window event is
    ignored on iOS, so it is deferred.
  - **Safe area:** uses winit `safe_area()`.
  - **Accessibility:** `accesskit_xplat` taking `AndroidApp`.

## Tauri 2

- **Entry point:** `#[tauri::mobile_entry_point]` generates `start_app` and
  `android_binding!` JNI exports. iOS has a `main.mm` that calls
  `ffi::start_app()`.
- **Activity:** `TauriActivity extends WryActivity` (AppCompat). Back
  navigation is handled in Kotlin with `OnBackPressedCallback`.
- **Mobile plugin system:**
  - **Structure:** a Rust crate plus a Kotlin `Plugin` and a Swift Package.
  - **Calls:** `register_android_plugin`/`register_ios_plugin`, then
    `run_mobile_plugin("method", args)` over JSON IPC.
  - **Coverage:** official plugins provide clipboard, dialog, opener, fs and
    permissions.
- **Build:** cargo-mobile2 generates Gradle (compileSdk 37) and XcodeGen
  projects. It is maintained for Tauri only. Its winit, egui and wgpu
  templates are stale.

## Entry-point shapes

| | Android | iOS |
|---|---|---|
| winit-based (Slint, egui, Blitz) | `#[unsafe(no_mangle)] fn android_main(app: AndroidApp)` in a `cdylib`, NativeActivity or GameActivity | plain `fn main()` as the executable; `EventLoop::run` calls `UIApplicationMain` |
| tao-based (Tauri, Dioxus webview) | Kotlin activity calls JNI trampolines that call `start_app` | `main.mm` calls the staticlib's `start_app` |

NativeActivity needs no Java but has no AppCompat and weak IME. GameActivity
needs Gradle and the games-activity AAR, and provides GameTextInput.

## Takeaways for iced

1. Reuse the renderer and widgets. Only the shell and platform services are
   new (the lesson from #631).
2. Use the winit-based entry shape, matching Slint, egui and Blitz.
3. Drop the surface on destroy and recreate it on create, while keeping the
   instance, adapter and device. That's the egui and Slint pattern. Have a
   full-rebuild path for device loss.
4. Text input has to be built beside winit. Slint's embedded-dex
   `InputConnection` (NativeActivity, no app Java) is the proven Android
   design. iOS needs a `UITextInput`-conforming responder; that's open winit
   PR #4836, which Slint doesn't have yet either.
5. Insets and keyboard frame: on Android use JNI `WindowInsets`. On iOS use
   winit `safe_area()` (0.31) or read `safeAreaInsets` yourself (0.30),
   plus keyboard notifications.
6. Platform services (clipboard, URL, fonts): small cfg'd modules using
   JNI or objc2. Tauri's plugin system is overkill at this stage.
