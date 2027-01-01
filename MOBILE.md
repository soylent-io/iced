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
  Closing a window never exits the application. On Android, a destroyed
  activity ends the event loop; a relaunch starts the application again in
  the same process. On Android, Back leaves the app unless a widget or a
  `back_handler` uses it.
- **Touch first.** Tap to focus, caret placement, long-press selection with
  cut/copy/paste, hover cleared when a finger lifts, inertial scrolling,
  tooltips on long press.
- **Real text input.** The soft keyboard follows field focus. IME
  composition, surrounding text and input purpose (password, number, ...)
  work on both platforms, through a layer beside winit until winit gains
  mobile IME.
- **Safe area.** Applications get safe-area and keyboard insets; the focused
  field stays visible above the keyboard.
- **Platform services.** Clipboard, system fonts, system light/dark theme and
  system text size.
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

Applications pin an annotated tag, `vYY.MM.N-rcN`, since `mobile` is rebased
and force-pushed. The current tag is `v26.12.0-rc1`. winit comes from
soylent-io/winit `mobile` (iced-rs/winit `2026-10-02` plus Android and iOS
commits), pinned by `rev`. An application that depends on winit directly must
use the same rev.

On iOS, winit 0.30 logs "processing non `RedrawRequested` event after the
main event loop: AboutToWait" at WARN on every loop turn. winit sends
`AboutToWait` after it enters its redraw phase (`handle_main_events_cleared`,
unchanged on upstream `v0.30.x`), whatever the app does. Apps that log at
info level filter the target `winit::platform_impl::ios::app_state` to
`error`, e.g. `RUST_LOG=info,winit::platform_impl::ios::app_state=error`.

## What stays in the fork

The fork's changes against upstream master, by area. Line counts are
approximate (added plus removed, tests included). New files rarely conflict
on a rebase; edits to shared upstream files do. The desktop-relevant parts
are upstream PRs (see below); the fork drops each one once it merges.

| Area | Main files | Lines | Where it goes |
|---|---|---|---|
| Touch in widgets | `widget/src/{tap,text_input,text_editor,scrollable,checkbox,toggler,mouse_area,pick_list}.rs`, `overlay/edit_menu.rs`, `core/src/text/editor/gesture.rs`, `winit/src/window/state.rs`, touch tests | ~1,600 | upstream: [#3600](https://github.com/iced-rs/iced/pull/3600), [#3603](https://github.com/iced-rs/iced/pull/3603), then the stacked touch-text and touch-edit-menu |
| wgpu limits and device-loss fallback | `wgpu/src/window/compositor.rs`, `winit/src/lib.rs` (`recreate_compositor`) | ~150 | upstream: [#3599](https://github.com/iced-rs/iced/pull/3599), [#3602](https://github.com/iced-rs/iced/pull/3602); `mobile` carries copies, plus surface release before a new compositor |
| Clippy 1.101 fix | `vello_cpu/src/layer.rs` | 1 | upstream: [#3598](https://github.com/iced-rs/iced/pull/3598) |
| `fail-fast: false` in tests | `.github/workflows/test.yml` | 1 | stays until upstream's beta regression is fixed |
| Shell lifecycle and platform hooks | `winit/src/lib.rs`, `winit/src/window.rs`, `winit/src/clipboard.rs`, `winit/build.rs`, `winit/Cargo.toml` | ~750 | mostly stays in the fork (largest rebase hot spot); the platform-neutral lifecycle part is upstream [#3601](https://github.com/iced-rs/iced/pull/3601) |
| Text input and IME (surrounding text, input purpose) | `core/src/text/input.rs`, `core/src/text/editor/surrounding.rs`, `core/src/input_method.rs`, IME tests | ~850 | stays in the fork |
| Safe area and keyboard insets | `core/src/window/insets.rs`, `runtime/src/window/safe_area.rs`, `ensure_visible`, `Scrollable::translate_to`, tests | ~700 | stays in the fork |
| Build gates and renderer selection | `src/lib.rs`, `renderer/`, `Cargo.toml` | ~130 | stays in the fork |
| System font families | `graphics/src/text.rs` | ~100 | stays in the fork |
| iOS and Android platform code | `winit/src/platform/` (incl. `IcedHelper.java`) | ~4,700, new files | stays in the fork |
| winit: on Android, end the event loop on `Destroy` and allow a new one | soylent-io/winit `mobile` (a commit on iced-rs/winit `2026-10-02`), `Cargo.toml` | ~20 | upstream winit has the same fix in others' PRs ([#4739](https://github.com/rust-windowing/winit/pull/4739) for `v0.30.x`, [#4752](https://github.com/rust-windowing/winit/pull/4752) for master); we added our repro to [#4303](https://github.com/rust-windowing/winit/issues/4303) |
| winit: on Android, report the night mode as the theme | soylent-io/winit `mobile` (two commits on iced-rs/winit `2026-10-02`), `Cargo.toml` | ~70 | upstream winit: our PR [#4951](https://github.com/rust-windowing/winit/pull/4951) (supersedes the stalled #3995) |
| winit: on Android, let key bursts drain before redrawing | soylent-io/winit `mobile` (three commits on iced-rs/winit `2026-10-02`), `Cargo.toml` | ~120 | upstream winit: our PR [#4953](https://github.com/rust-windowing/winit/pull/4953) |
| winit: on iOS, the UIScene life cycle (needed by the iOS 27 SDK) | soylent-io/winit `mobile` (nine commits), `Cargo.toml`, the demo's `Info.plist` | ~500 | upstream winit: [#4888](https://github.com/rust-windowing/winit/pull/4888) for master has the same design |
| winit: on iOS, carry a redraw requested while drawing to the next iteration | soylent-io/winit `mobile` (three commits) | ~130 | upstream winit: PR not yet opened |
| winit: touch event times, and the samples batched into a move, on iOS and Android | soylent-io/winit `mobile` (five commits), `core/src/touch.rs`, `winit/src/conversion.rs` | ~180 | upstream winit: PR not yet opened; the `time` field of `touch::Event` waits on it |
| Escape and Back close an open `pick_list` | `widget/src/pick_list.rs`, `widget/tests/pick_list.rs` | ~90 | Escape: upstream PR queued (`upstream/pick-list-escape`); Back stays in the fork |
| Back: `back_handler` widget; on Android, an unused Back press calls `onBackPressed` | `widget/src/back_handler.rs`, `winit/src/platform/android/`, a hook in `winit/src/lib.rs`, tests | ~350 | `back_handler` could go upstream; the Android part stays in the fork |
| Keep the known system theme when a new window has none | `winit/src/lib.rs` | ~3 | upstream: fixes [#3540](https://github.com/iced-rs/iced/issues/3540) (X11 and Wayland lose the system theme); PR queued |
| Packaging, demo, CI, docs | `mobile/`, `.github/workflows/mobile.yml`, `docs/mobile.md` | ~600, new files | stays in the fork |

## Credits

Some mobile features follow [Santuzius/iced_android](https://github.com/Santuzius/iced_android)
and its iced fork (branch `android-0.14`), both MIT:

- tooltips on long press
- the system font scale and, on Android, the display size
- the bundled emoji font for Android 15+ (`android-emoji`)

## Upstream PRs

PRs to iced-rs/iced that would shrink the fork. They are framed for desktop
touchscreens and the web, since upstream doesn't take mobile code. Branches
live in soylent-io/iced; stacked ones open once their base merges. GitHub allows
us six open PRs on iced-rs/iced, so further ones wait for a slot.

| PR | Branch | Base | Status |
|---|---|---|---|
| Clear hover when the last finger lifts | `upstream/touch-hover` | `master` | [#3600](https://github.com/iced-rs/iced/pull/3600), open |
| Let touch drags scroll past buttons, checkboxes, togglers, radios, pick lists and menus | `upstream/touch-tap-slop` | `master` | [#3603](https://github.com/iced-rs/iced/pull/3603), open |
| `text_input` and `text_editor`: tap to focus, caret placement, drag-select, tap outside unfocuses | `upstream/touch-text` | `upstream/touch-tap-slop` | branch pushed (cb3931f0b), opens after #3603 |
| Long-press edit menu (cut, copy, paste, select all) | `upstream/touch-edit-menu` | `upstream/touch-text` | branch pushed (cf426b085), opens after touch-text |
| wgpu: fall back to the adapter's limits | `upstream/wgpu-limits-fallback` | `master` | [#3599](https://github.com/iced-rs/iced/pull/3599), open |
| wgpu: recover from a lost device | `upstream/wgpu-device-loss` | `master` | [#3602](https://github.com/iced-rs/iced/pull/3602), open |
| winit lifecycle: create windows in `resumed`, drop surfaces on `suspended`, `Suspended`/`Resumed` events | `upstream/winit-lifecycle` | `master` | [#3601](https://github.com/iced-rs/iced/pull/3601), open |
| Fix clippy 1.101 lints | `upstream/clippy-1.101` | `master` | [#3598](https://github.com/iced-rs/iced/pull/3598), open |
| Escape closes an open `pick_list` (Back stays in the fork) | `upstream/pick-list-escape` | `master` | branch pushed (098220e3d), waits for a free PR slot |
| Keep the known system theme when a new window has none (fixes #3540) | `upstream/keep-system-theme` | `master` | branch ready (b1edc1208), waits for a free PR slot |
| Darken glyph stems like native macOS text | `upstream/text-stem-darkening` | `master` | PR queued (e141efcd4), after the soylent-io/cryoglyph `feature/text-gamma` PR to iced-rs/cryoglyph |

winit, for the commits on soylent-io/winit `mobile`:

| Change | Upstream | Status |
|---|---|---|
| End the event loop on `Destroy`, allow a new one | others' PRs [#4739](https://github.com/rust-windowing/winit/pull/4739) (`v0.30.x`, same code as ours) and [#4752](https://github.com/rust-windowing/winit/pull/4752) (master); issue [#4303](https://github.com/rust-windowing/winit/issues/4303) | our repro posted on #4303; drop our commit once one merges and iced moves to it |
| Report the night mode as the theme, live | our PR [#4951](https://github.com/rust-windowing/winit/pull/4951) for master, superseding #3995 (its author handed it over) | open; drop our two theme commits once it merges and iced moves to it |
| Let key bursts drain before redrawing | our PR [#4953](https://github.com/rust-windowing/winit/pull/4953) for master | open; drop our three key-burst commits once it merges and iced moves to it |
| On iOS, support the UIScene life cycle | others' PR [#4888](https://github.com/rust-windowing/winit/pull/4888) for master, which ours follows | open; drop our nine iOS commits once iced moves to a winit with it |
| On iOS, carry a redraw requested while drawing to the next iteration | none yet | drop our three redraw commits once upstream has the fix and iced moves to it |
| `Touch::time`, and the samples batched into a move, on iOS and Android | none yet; the field breaks `Touch` literals, so upstream it would be a timestamp on master's pointer events | drop our five touch commits once upstream has it and iced moves to it |

The lifecycle PR also tests whether upstream is more open to mobile now. It
is correct winit usage on every platform and mentions no mobile platform. If
it merges, part of the fork's `winit/src/lib.rs` diff goes away, and a GitHub
discussion about small extension points for an out-of-tree mobile backend can
follow. The hooks for IME, insets, clipboard and the Android helper stay in
the fork either way.

Earlier upstream decisions on mobile: #302 and #891 (declined), PR #631
(native UIKit widgets, closed 2021) and PR #3099 (declined Nov 2025: "no
interest in maintaining anything related to Android or iOS").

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
