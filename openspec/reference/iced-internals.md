# iced internals relevant to mobile

Snapshot of upstream `master` at 1778a675d (0.15.0-dev), taken 2026-12-25.
Line numbers are approximate (`~`) where the code moves often.

The shared files the mobile work touches, and the rebase routine, are listed
in [`mobile/REBASE.md`](../../mobile/REBASE.md).

## Workspace

- Edition 2024, MSRV 1.93 (`Cargo.toml:176-186`).
- winit: git dep `iced-rs/winit` rev `48116469`, reported as 0.30.13,
  `default-features = false, features = ["rwh_06"]`. No
  `android-native-activity` / `android-game-activity` feature is enabled
  anywhere. Without one, android-activity hits `compile_error!`
  (android-activity-0.6.1 `src/lib.rs:342-352`).
- wgpu 30 (lock 30.0.1). `iced_wgpu` default enables `wgpu/default`.
- cosmic-text: git dep `hecrj/cosmic-text` (0.19), fontdb 0.24.
- Software renderer is `iced_vello_cpu` (softbuffer 0.4). tiny-skia is gone.
  `renderer/src/fallback.rs` falls back from wgpu to vello_cpu.
- Default root features include `x11`, `wayland`, `wayland-dlopen`,
  `linux-theme-detection`, `thread-pool`.

### Build blockers on android/ios

| Where | Problem |
|---|---|
| `src/lib.rs:486-496` | `compile_error!` when `target_family = "unix"`, not macOS, and neither `x11` nor `wayland` is enabled. This also matches Android and iOS. |
| `winit/Cargo.toml` | `arboard` is pulled in for every non-wasm target. arboard documents Linux/macOS/Windows only. |
| `winit/src/conversion.rs` | cfg blocks for linux/bsd/windows/macos/wasm only. The Leinnan/iced_mobile report says four gates need `target_os = "ios"`. |
| `core/src/window/settings.rs` | Android/iOS fall through to `settings/other.rs`, which is a unit `PlatformSpecific`. That's fine, but there is nowhere to put mobile settings. |
| root features | `x11`/`wayland` defaults forward to softbuffer and arboard dlopen features. A mobile build needs `default-features = false`. |

## Shell (`winit/src/lib.rs`)

- `run()` builds `EventLoop::with_user_event().build()` (~87). There is no
  `with_android_app` hook, so an `AndroidApp` can't be passed in.
- `Runner` implements `ApplicationHandler<Action<Message>>`: `resumed`,
  `new_events`, `window_event`, `user_event`, `received_url`,
  `about_to_wait`. **`suspended` is not implemented.**
- `resumed` only reads the system theme (~172).
- The initial `window::open` is queued in `run()` (107-118) and processed
  on `new_events(StartCause::Init)`, which comes **before `resumed`**.
  `create_window` there fails on Android, where the native window
  only exists after resume.
- On the first `WindowCreated`, the compositor is created with
  `runtime.block_on(Compositor::new(..))` (~601). That blocks the main
  thread. One compositor is shared by all windows.
- `window_manager.insert` creates and configures the surface.
  `create_surface(..).expect("Create surface")`
  (`wgpu/src/window/compositor.rs:~300`).
- Surface recreation happens only on present errors `Lost`/`Outdated`/`Other`,
  throttled to once per second (~985-1010). Nothing drops the surface on
  suspend or rebinds it to a new native window on resume.
- Exit fires when the last window is `Destroyed` and the app is not a
  daemon (~1100-1112). On Android, the activity being destroyed must not
  look like the user exiting.
- Existing platform special-casing: wasm (canvas, `spawn_app`,
  `spawn_local`), Windows resize/move, macOS window positioning and
  Cmd+Q, Linux `mundy` theme. None for android/ios.

## Renderer

- wgpu instance: `Backends::all()` by default, overridable by env
  (`compositor.rs:52-62`, ~387-407). Has no platform cfg.
- Surface format: sRGB when gamma correction is on, otherwise non-sRGB.
  Alpha mode is `PreMultiplied` if available, else `Auto`.
- Device limits: tries `Limits::default()`, then `downlevel_defaults()`,
  both with `max_non_sampler_bindings = 2048` forced (~158-170).
  **Low-end mobile GPUs may fail both.** Verify on a Mali/Adreno GLES
  fallback.
- `configure_surface`: `desired_maximum_frame_latency: 1`, AutoVsync.
- vello_cpu uses softbuffer, which expects BGRA. softbuffer's support for
  android/ios is unverified.

## Input

- Touch: `WindowEvent::Touch` maps to `touch::Event::{FingerPressed, FingerMoved,
  FingerLifted, FingerLost}` (`conversion.rs:299, 520-536`). Force is
  dropped. There are no gestures.
- `window/state.rs:166-171`: touch also sets `cursor_position`. It is
  **never cleared on lift**, so hover state sticks after a tap.
- Widgets with touch arms: button, checkbox, radio, toggler, slider,
  vertical_slider, pick_list, overlay/menu, pane_grid, popover,
  mouse_area, scrollable (touch scrolling ~3027-3050),
  `core/src/text/editor.rs`.
- **`text_input` and `text_editor` have no touch handling.** Focus, caret
  placement and selection all come from mouse events.
- IME: `WindowEvent::Ime` maps to `input_method::Event::{Opened, Preedit, Commit,
  Closed}` (`conversion.rs:279-285`). Purpose: `Normal`,
  `Secure`→`Password`, `Terminal`.
- `winit/src/window.rs:320-405`: `request_input_method` calls
  `set_ime_allowed`, `set_ime_cursor_area` and `set_ime_purpose`. iced draws
  the preedit itself.
- In winit 0.30.13 on Android, `set_ime_allowed(true/false)` calls
  `show_soft_input`/`hide_soft_input` (`platform_impl/android/mod.rs:918-924`).
  So the keyboard toggle exists, but composition events from NativeActivity
  are unverified. iOS has `set_ime_allowed` (`platform_impl/ios/window.rs:374`).
- There is no keyboard-height or inset event.

## Window, scale, safe area

- iced has no safe-area, inset or orientation code.
- winit 0.30 on iOS reports `inner_size` as the safe-area rect
  (`platform_impl/ios/window.rs:159-191`). On Android, winit exposes
  `content_rect()`/`config()`, which iced doesn't use.
- Scale factor changes bump `surface_version` and reconfigure the surface
  on redraw (`window/state.rs:134-160`).

## Platform services

- Clipboard (`winit/src/clipboard.rs`): arboard plus a `std::thread` per
  read/write. Falls back to `State::Unavailable` if construction fails.
- Fonts (`graphics/src/text.rs:116-160`): `FontSystem::new_with_fonts`
  with embedded Iced-Icons and optional Fira Sans. It loads system fonts
  through fontdb. Family overrides exist for macOS and Windows only.
  How fontdb handles Android (a separate branch in its `load_system_fonts`)
  is untraced. On iOS the sandbox blocks directory scans, so fonts need
  CoreText enumeration or embedding.
- `rfd` is only used by `examples/editor` and `tester`.
- Threads: clipboard, sysinfo, `runtime/src/task.rs`, the wgpu image decode
  worker. Default executor is `thread-pool`. tokio and smol are optional.

## CI

- `test.yml`: ubuntu/windows/macos, stable/beta/1.93.
- `check.yml`: wasm checks.
- `build.yml`: linux/windows/macos plus aarch64/armv7 linux via `cross`
  (`Cross.toml`).
- No android/ios jobs. This Mac has no android/ios rustup targets installed.

## Smoke-test examples

- `counter`: minimal. Already has an `iced_test` simulator test.
- `todos`: text_input, checkbox, scrollable. Needs `directories`
  replaced with app-data paths, and `debug`/`time-travel` off.
- `multitouch`: canvas, per-finger touch.
- `scrollable`, `text`, `events`, `tour`.
- Every example is `fn main() -> iced::Result`. None is a `cdylib` or has
  an `android_main`.
