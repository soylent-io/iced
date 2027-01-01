# Rebasing `mobile`

The `mobile` branch of soylent-io/iced carries Android and iOS support on top
of `iced-rs/iced` master. Mobile code lives in new, cfg-gated files. Shared
files only get small hooks, listed below, so that rebases stay cheap.

## Routine

Rebase at least every two weeks:

1. `git fetch upstream && git rebase upstream/master` on `mobile`.
2. Resolve conflicts in the shared files below, keeping each hook as small
   as it is described here.
3. Check the mobile targets on acola-builder-macos:
   `acola acola-builder-macos -- cargo check -p iced --target <target>` for
   `x86_64-apple-ios`, `aarch64-apple-ios` and `aarch64-apple-ios-sim`.
   Check `aarch64-linux-android` and `x86_64-linux-android` wherever the
   Android targets are installed.
4. Check desktop on acola-builder-linux: `cargo test --workspace` and
   `cargo lint`.
5. Update this file if a hook moved, grew or was added, and record the
   rebase below.
6. Push `mobile` with `--force-with-lease` and check that the desktop
   workflows and `.github/workflows/mobile.yml` pass.

Rebasing rewrites `mobile`, so every rebase force-pushes it. Release tags
(`v*`, such as `v26.12.0-rc0`) keep the old commits reachable: never move or
delete an existing tag. Apps pin a tag, not the branch.

## Last rebase

- 2026-12-27: upstream base `1778a675d` (2026-12-11, "Update `cryoglyph`
  with atlas `grow` optimization"). Upstream master had not moved since
  `mobile` branched, so there were no conflicts.
  Desktop tests fail on beta only (rustc 1.102.0-beta.3: "overflow
  evaluating the requirement `…: Send`" at `wgpu/src/image/cache.rs:424`).
  Upstream master fails the same way, so that is a rustc beta regression,
  left alone here.

## Mobile-only files

- `mobile/`: this file, the `demo` host crate, the iOS XcodeGen project and
  the Android Gradle project.
- `docs/mobile.md`
- `winit/src/platform/`: lifecycle and, later, IME, insets and services.
- `core/src/window/settings/mobile.rs`

## Fork files used on desktop too

Touch support is not cfg-gated, so these new files build everywhere:

- `core/src/text/editor/gesture.rs`: touch gestures and the edit menu state of
  an editor.
- `widget/src/tap.rs`: `Tap`, a press that fires when the finger lifts.
- `widget/src/overlay/edit_menu.rs`: the cut/copy/paste/select-all menu.
- `core/src/text/editor/surrounding.rs`: surrounding text and
  `DeleteSurrounding` for input methods.
- `runtime/src/window/safe_area.rs`: `SafeArea`, the root of a window's
  content on mobile.
- `core/src/widget/operation/focusable/ensure_visible.rs`: the
  `focusable::ensure_visible` operation.
- `widget/src/back_handler.rs`: `BackHandler`, which turns Back into a
  message.

## Hooks in shared files

| File | Hook |
|---|---|
| `Cargo.toml` | `android-emoji` feature; `mobile/demo` and `mobile/twemoji` workspace members, `iced_twemoji` workspace dependency; the objc2 crates and `block2` for iOS; `winit` from soylent-io/winit (see "winit fork"). |
| `src/lib.rs` | The x11/wayland `compile_error!` excludes android and ios; the `android` module and `android_main!`. |
| `src/error.rs`, `winit/src/error.rs` | `Error::MissingAndroidApp`. |
| `renderer/Cargo.toml` | `iced_vello_cpu` is a target-specific dependency, absent on android and ios. `android-emoji` feature. |
| `graphics/Cargo.toml` | `android-emoji` feature, pulling in `iced_twemoji` (`mobile/twemoji`, the font and its license); `iced_twemoji` dev-dependency for the emoji font test. |
| `graphics/src/text.rs` | System fonts on Android (`android_fonts`, without emoji fonts iced can't draw, plus Twemoji with `android-emoji`) and iOS (`ios_system_fonts`); family defaults for both. |
| `renderer/src/lib.rs` | Renderer selection requires `vello-cpu` *and* a non-mobile target. Convert any new upstream `feature = "vello-cpu"` check the same way. |
| `renderer/src/fallback.rs` | `Compositor::is_lost` forwarding, as in `upstream/wgpu-device-loss` (take upstream's once merged). |
| `graphics/src/compositor.rs` | `Compositor::is_lost`, `false` by default, as in `upstream/wgpu-device-loss` (take upstream's once merged). |
| `wgpu/src/window/compositor.rs` | Limits fallback and device-lost flag as in `upstream/wgpu-limits-fallback` and `upstream/wgpu-device-loss` (take upstream's once merged); `lose_device` test hook; `request` split into adapter selection and `with_adapter`, with the Android OpenGL ES fallback. |
| `winit/Cargo.toml` | `arboard` is absent on android and ios; winit's `android-native-activity` on android; the objc2 crates on ios. |
| `winit/src/clipboard.rs` | The unavailable stub also serves android and ios. |
| `winit/src/conversion.rs` | Key text and key-without-modifiers arms treat android and ios like wasm. `ime_purpose` maps the new purposes to `Normal`. No `inner_size` on iOS, so the window covers the screen. `Rescaled` carries `platform::corrected`. |
| `core/src/input_method.rs` | `Surrounding`, the `Email`/`Number`/`Phone`/`Url` purposes and `Event::DeleteSurrounding`. |
| `core/src/window/settings.rs` | `settings/mobile.rs` module for android and ios. |
| `runtime/src/window.rs` | `safe_area` module. |
| `core/src/widget/operation/focusable.rs` | `ensure_visible` module. |
| `core/src/window/event.rs` | `Event::Suspended` and `Event::Resumed`. |
| `winit/src/window.rs` | `Window::surface` is an `Option`, `Window::is_suspended`; `release_surface` and `restore_surface`. `..` in the `InputMethod::Enabled` pattern. `has_safe_area` and `Window::content_padding`. `enable_ime` returns early on android and ios. `position` converts with `platform::scale_factor`. |
| `winit/src/lib.rs` | `pub use platform::android`; `platform::configure_event_loop` before the event loop is built; `platform::Lifecycle` in `Runner` (`next_control`, `resumed`, `suspended`, `memory_warning`); `Suspended`, `Resumed` and `MemoryWarning` arms in `run_instance`; device-loss recovery as in `upstream/wgpu-device-loss`, except that `recreate_compositor` drops surfaces before creating the compositor and restores the unsuspended ones (unless the old compositor is lost); new renderers on `MemoryWarning`; no exit on `Destroyed`, and `exit_on_close_request` off, when `platform::IS_MOBILE`; optional surfaces in redraw and present-error recovery; `Configure` redraws every window. `clear_lifted_cursor` after an event batch. `platform::exited` after `run_app`. On Android, `platform::android::back` after each window's user interface update, before the events are broadcast. On iOS, `platform::ios::keyboard_changes` redraws, and each `AboutToWait` sets the window's insets from `platform::ios::insets`. `has_safe_area` in `Event::WindowCreated` (from `platform::has_safe_area`); `build_user_interface` takes the window and wraps the view in `SafeArea` when `Window::content_padding` is set; a changed padding rebuilds the window's user interface in `AboutToWait`, and an insets change with the keyboard shown runs `focusable::ensure_visible` through `platform::operate`. iOS text input: `platform::ios::wakes` redraws, `platform::ios::request_input_method` after a redraw, and `platform::ios::drain` in `AboutToWait`; Android and iOS drains give one `dismissed` window, unfocused once. In `Event::WindowCreated`, a window without a winit theme (iOS) keeps `system_theme` instead of resetting it to `Mode::None`; Android's `signals` became `wakes`. On Android, `platform::android::update_system_bars` with the background before each present, and a `RedrawRequested` window event first runs the `AboutToWait` handling if `Lifecycle` noted input or an action since the last one, so input comes before the frame. The default text size goes through `platform::text_size` at start and in `font::Action::SetDefaults`; `AboutToWait` runs `SetDefaults` again when `platform::text_size_changed`. The first `WindowCreated` applies a pending `text_size_changed`. `Opened`, `GetScaleFactor` and `GetPosition` use `platform::scale_factor`. On iOS, a redraw `At` a time requested while drawing sets a `WaitUntil` control flow, since `AboutToWait` came before. |
| `winit/src/window/state.rs` | `Fingers` tracking; `clear_lifted_cursor`. The initial viewport uses `platform::surface_size`. The window scale comes from `platform::scale_factor`, and from `platform::rescaled` on `ScaleFactorChanged`. |
| `core/src/touch.rs` | `TAP_SLOP` and `LONG_PRESS`. |
| `core/src/text/editor.rs` | `gesture` module; touch and menu fields in `State`; the touch arm calls `State::touch`; `long_press` first in `RedrawRequested`; the menu closes on mouse press, key press and `unfocus`; `Update::Capture`. `surrounding` module, the `DeleteSurrounding` arm and `surrounding` in `input_method`. |
| `core/src/text/input.rs` | The nested `apply` is the module-level `apply_update`, with `Update::Capture`; `apply` and the edit menu methods. Secure inputs report `Purpose::Secure` without surrounding text, count `DeleteSurrounding` in the real value and keep its cursor in step. |
| `widget/src/text_input.rs`, `widget/src/text_editor.rs` | `overlay` shows the edit menu; `menu_pressed` in `State`; `publish` / `apply_update` are module-level. `TextInput::purpose`. |
| `widget/src/checkbox.rs`, `widget/src/toggler.rs` | `State` holds the paragraph and a `Tap`; presses go through `Tap::press`. |
| `widget/src/pick_list.rs`, `widget/src/overlay/menu.rs`, `widget/src/mouse_area.rs` | A `Tap` makes touch fire on lift. In `pick_list.rs`, Escape and BrowserBack close an open list, as in branch `pick-list-escape` (take upstream's once merged). |
| `widget/src/scrollable.rs` | `Interaction::TouchPending`: a press the content captured scrolls past `TAP_SLOP` and the content gets `FingerLost`; content under an uncaptured touch scroll gets it once it moves past `TAP_SLOP` (`TouchScrolling::origin`). Fling: `Trail`, `Fling` and the `FLING_*` constants; a touch on a fling stops it; `now()` with a test clock (`scrollable/tests.rs`). `State::direction`, set in `operate`, and `translate_to`. |
| `widget/src/tooltip.rs` | `State::Pressed` and `Open::finger`: a long press opens the tooltip until the finger lifts; the content then gets `FingerLost` instead of the lift. |
| `core/src/widget/operation/scrollable.rs` | `Scrollable::translate_to`. |
| `widget/src/lib.rs`, `widget/src/overlay.rs` | `tap`, `edit_menu` and `back_handler` modules. |
| `widget/src/helpers.rs` | `back_handler`. |
| `test/src/simulator.rs` | Finger helpers, a test clipboard and `input_method`. |

## Temporary fixes for upstream

Drop each one once upstream has its own fix.

| File | Fix |
|---|---|
| `vello_cpu/src/layer.rs` | No `.as_slice()` before `.iter()` in `Item::Group`; clippy 1.101 flags it. |
| `wgpu/src/layer.rs` | `#[allow(clippy::default_constructed_unit_structs)]` on the image batch, a unit struct without the `image` feature (iOS builds). |
| `.github/workflows/test.yml` | `fail-fast: false`, so a failing beta job doesn't cancel stable and 1.93. |
| `graphics`, `vello_cpu`, `wgpu` `src/text.rs`, `Cargo.toml` | Stem darkening on Apple targets, as in `upstream/text-stem-darkening`; `cryoglyph` from soylent-io/cryoglyph `feature/text-gamma`. Take upstream's once merged. |

## winit fork

`winit` comes from the `mobile` branch of soylent-io/winit, pinned by `rev`
in `Cargo.toml`. The branch is iced-rs/winit `2026-10-02` (`48116469`, the
rev upstream iced pins) plus Android and iOS commits. Desktop builds the
same code as upstream.

- The event loop ends on `MainEvent::Destroy` and a new one can be built
  once it is dropped. Without it, a destroyed activity hangs in `onDestroy`
  (ANR) and a relaunch fails with `RecreationAttempt`.
- `Window::theme` and `ActiveEventLoop::system_theme` read the night mode
  of the configuration, and `ConfigChanged` sends `ThemeChanged` when it
  changes. Without it, iced sees no Android theme (winit 0.30 turns
  `ConfigChanged` into a `ScaleFactorChanged` only).
- The night mode is read from the activity's `Resources` (JNI): the
  `AConfiguration` android-activity reloads on `ConfigChanged` keeps the
  night mode the activity was created with, so a live switch was missed.
- A pending redraw waits up to 8 ms after a key, 100 ms per burst, under
  NativeActivity: Android sends the next key only once the last is handled,
  so drawing between keys ran a burst at one key per frame and keys went
  stale after 10 s. A key held by the IME (`pre_dispatch`) holds the redraw
  up to 50 ms, and once keys come within a frame the waits scale with the
  last frame time, so slow frames and CPU starvation still drain a burst.
- On iOS, with a `UIApplicationSceneManifest` in `Info.plist`, windows are
  created in the connected window scene, and windows without one join the
  next scene that connects. Same design as winit PR #4888 (observes scene
  notifications, no delegate).

When upstream iced moves to a new iced-rs/winit rev:

1. Tag the tip of soylent-io/winit `mobile` (so revs pinned by iced tags
   stay fetchable), then rebase `mobile` onto the new rev and force-push it.
2. Set the new `rev` in `Cargo.toml` and run `cargo fetch`, which changes
   only the `winit` and `dpi` lines of `Cargo.lock` (`cargo update -p winit`
   also moves unrelated crates such as `windows-sys`).
3. Drop the fork (back to the iced-rs/winit URL) once iced-rs/winit has the
   fix.
