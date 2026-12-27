# iced on mobile

The `mobile` branch of soylent-io/iced runs iced applications on iOS and
Android. Upstream iced has declined mobile support (#302, #891, PR #3099), so
this fork carries it.

- How to build and run: [docs/mobile.md](docs/mobile.md)
- How to rebase onto upstream: [mobile/REBASE.md](mobile/REBASE.md)
- The plan, specs and design: [openspec/changes/add-mobile-support/](openspec/changes/add-mobile-support/)
- Research behind it: [openspec/reference/](openspec/reference/)

## Goals

- **Same code on all platforms.** A desktop iced application runs on iOS
  unchanged (`fn main()` is the entry point) and on Android with one line
  (`android_main!`). Every built-in widget and the wgpu renderer are reused;
  there are no native-widget backends.
- **Survive the mobile lifecycle.** Render surfaces are dropped on suspend
  and recreated on resume, keeping application state and the GPU device.
  Activity destruction is never treated as an application exit.
- **Touch first.** Tap to focus, caret placement, long-press selection with
  cut/copy/paste, hover cleared when a finger lifts.
- **Real text input.** The soft keyboard follows field focus. IME
  composition, surrounding text and input purpose (password, number, ...)
  work on both platforms, through a layer beside winit until winit gains
  mobile IME.
- **Safe area.** Applications get safe-area and keyboard insets; the focused
  field stays visible above the keyboard.
- **Platform services.** Clipboard, system fonts and system light/dark theme.
- **Cheap to carry.** Mobile code is additive and cfg-gated in new files;
  shared files get small hooks. Desktop and web behaviour don't change, and
  `mobile` rebases onto upstream master regularly.

Not goals: native platform widgets, a plugin system, a project generator CLI,
or hot reload.

## Why not native widgets

Native widgets are the platform's own controls: on iOS the UIKit views
`UIButton`, `UITextField`, `UITableView`, `UISwitch` and so on. iced draws
every widget itself on the GPU instead, and this fork keeps it that way.

- **What native would give:** the exact platform look and feel, the system
  text loupe and selection handles, built-in accessibility (VoiceOver,
  TalkBack) and autofill.
- **What it would cost:** a UIKit and an Android version of every iced
  widget, kept in step with upstream. Applications would no longer run
  unchanged on desktop and mobile.
- **Why it doesn't fit iced:** custom widgets, `canvas`, theming and layout
  all assume iced draws everything. Native views bring their own layout and
  drawing. PR #631 tried native UIKit widgets in 2020 and was abandoned.

The part where native matters most is covered: text input goes through a
hidden `UITextInput` view on iOS and an `InputConnection` on Android, so the
system keyboard, IME and dictation work. A single native view (a date
picker, a map) can be embedded beside the iced surface when one is needed.
Accessibility and system selection handles remain gaps.

## Status

All code for iOS (M1) and Android (M2) is on `mobile`, and
`.github/workflows/mobile.yml` lints both and builds the demo apps on every
push. Simulator, emulator and device checks are still pending, as is the
first upstream rebase. [tasks.md](openspec/changes/add-mobile-support/tasks.md)
tracks each task.

## Comparison

How other Rust toolkits do mobile, from source-level research on each
project's master in December 2026 (details in
[framework-comparison.md](openspec/reference/framework-comparison.md)).

| | **iced (this fork)** | iced PR #631 (2020) | Slint 1.19 | egui/eframe 0.38 | Dioxus 0.7 webview | Dioxus native (Blitz) | Tauri 2.13 |
|---|---|---|---|---|---|---|---|
| **Android windowing** | winit 0.30 + android-activity (NativeActivity) | none | own backend on android-activity, no winit | winit 0.30 | tao + wry, Kotlin activity | winit 0.31-beta + android-activity | tao + wry, Kotlin activity |
| **iOS windowing** | winit 0.30 | winit (2020) | winit 0.31-beta + own `ios` module | winit 0.30 | tao + WKWebView | winit 0.31-beta | tao (UIScene) + WKWebView |
| **Entry point** | Android `android_main!`; iOS plain `fn main()` | `fn main()` | `android_main`; iOS `fn main()` | `android_main`; iOS `fn main()` | JNI trampolines; `main.mm` | `android_main`; iOS `fn main()` | `#[mobile_entry_point]`; `main.mm` |
| **Renderer** | wgpu (Metal, Vulkan, GL ES fallback) | UIKit, no GPU | Skia | wgpu / glow | system webview | Vello on wgpu | system webview |
| **Widgets** | all iced widgets, unchanged | native UIKit views | Slint widgets | egui widgets | HTML | HTML/CSS in Blitz | HTML |
| **Lifecycle** | drop surface on suspend, keep device and state | n/a | renderer suspend, free GPU on low memory | drop window and surface, keep device | OS/webview | async suspend/resume | OS/webview |
| **Android text input** | embedded-dex `InputConnection`, no app Java | none | embedded-dex `InputConnection` or GameTextInput | keyboard doesn't open (#5590) | the OS | winit `ImeRequest` (winit's gaps) | the OS |
| **iOS text input** | own `UITextInput` view with marked text (CJK untested) | native UIKit fields | winit `UIKeyInput`, no CJK IME (#14032) | `UIKeyInput` | the OS | winit `ImeRequest` | the OS |
| **Safe area / keyboard** | Android JNI `WindowInsets`; iOS `safeAreaInsets` + keyboard frame; focused field kept visible | n/a | Android JNI `WindowInsets`; iOS `safe_area()` + keyboard notifications | iOS only; Android missing (#7748) | webview | winit `safe_area()` | webview |
| **Clipboard** | JNI `ClipboardManager`; `UIPasteboard` | n/a | JNI `ClipboardManager`; `UIPasteboard` | none on mobile | webview | not researched | plugin |
| **Packaging** | Gradle + cargo-ndk; XcodeGen | — | Gradle or cargo-apk/ndk; XcodeGen | not researched | `dx` CLI | `dx` CLI | cargo-mobile2 |
| **Status** | code complete, device checks pending | closed unmerged | officially supported | Android documented, iOS not | "first-class" | experimental | shipping |
