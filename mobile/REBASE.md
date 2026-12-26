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
5. Update this file if a hook moved, grew or was added.
6. Push `mobile` with `--force-with-lease`.

## Mobile-only files

- `mobile/`: this file, the `demo` host crate, the iOS XcodeGen project and
  the Android Gradle project.
- `docs/mobile.md`
- `winit/src/platform/`: lifecycle and, later, IME, insets and services.
- `core/src/window/settings/mobile.rs`

## Hooks in shared files

| File | Hook |
|---|---|
| `Cargo.toml` | `mobile/demo` workspace member. |
| `src/lib.rs` | The x11/wayland `compile_error!` excludes android and ios; the `android` module and `android_main!`. |
| `src/error.rs`, `winit/src/error.rs` | `Error::MissingAndroidApp`. |
| `renderer/Cargo.toml` | `iced_vello_cpu` is a target-specific dependency, absent on android and ios. |
| `renderer/src/lib.rs` | Renderer selection requires `vello-cpu` *and* a non-mobile target. Convert any new upstream `feature = "vello-cpu"` check the same way. |
| `renderer/src/fallback.rs` | `Compositor::is_lost` forwarding. |
| `graphics/src/compositor.rs` | `Compositor::is_lost`, `false` by default. |
| `wgpu/src/window/compositor.rs` | Third device-limits attempt with `adapter.limits()`, device-lost flag, `lose_device` test hook; `request` split into adapter selection and `with_adapter`, with the Android OpenGL ES fallback. |
| `winit/Cargo.toml` | `arboard` is absent on android and ios; winit's `android-native-activity` on android. |
| `winit/src/clipboard.rs` | The unavailable stub also serves android and ios. |
| `winit/src/conversion.rs` | Key text and key-without-modifiers arms treat android and ios like wasm. |
| `core/src/window/settings.rs` | `settings/mobile.rs` module for android and ios. |
| `core/src/window/event.rs` | `Event::Suspended` and `Event::Resumed`. |
| `winit/src/window.rs` | `Window::surface` is an `Option`, `Window::is_suspended`; `release_surface` and `restore_surface`. |
| `winit/src/lib.rs` | `pub use platform::android`; `platform::configure_event_loop` before the event loop is built; `platform::Lifecycle` in `Runner` (`next_control`, `resumed`, `suspended`, `memory_warning`); `Suspended`, `Resumed` and `MemoryWarning` arms in `run_instance`; device-loss check before redraw; new renderers on `MemoryWarning`; no exit on `Destroyed`, and `exit_on_close_request` off, when `platform::IS_MOBILE`; optional surfaces in redraw and present-error recovery; `backend::Action::Configure` drops surfaces before creating the compositor, restores the unsuspended ones and redraws. |
