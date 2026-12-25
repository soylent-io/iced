# Do winit and wgpu provide the building blocks for mobile?

Short answer: **partly.** They cover windowing, the event loop, touch, the
surface lifecycle signals and GPU rendering on both platforms. They do
**not** cover text input/IME (beyond showing the keyboard), Android insets,
activity recreation, packaging or platform services. Every GPU toolkit that
ships on mobile (Slint) builds those itself.

Checked 2026-12-25 against winit master `367310141f` (0.31.0-beta.5),
winit 0.30.13 (iced's fork base) and wgpu 31.0.1. iced is on wgpu 30.

## Provided

### winit on Android (android-activity, NativeActivity or GameActivity)

- `android_main(AndroidApp)` plus `EventLoopBuilder::with_android_app`.
- Surface lifecycle:
  - 0.31: `can_create_surfaces`/`destroy_surfaces` map to
    `InitWindow`/`TerminateWindow`; `resumed`/`suspended` map to
    `Start`/`Stop`; `memory_warning` maps to `LowMemory`.
  - 0.30: `resumed`/`suspended` carry the surface meaning.
- Multi-touch with historical samples, key events, and Back mapped to
  `NamedKey::BrowserBack`.
- `scale_factor` derived from the density.
- Show/hide the soft keyboard: 0.30 `set_ime_allowed`, 0.31
  `request_ime_update(Enable/Disable)`.
- The `AndroidNdk` raw window handle for wgpu.
- `AndroidApp::vm_as_ptr()`/`activity_as_ptr()` for JNI.

### winit on iOS (UIKit through objc2)

- `fn main()` executable, with `EventLoop::run` calling `UIApplicationMain`.
- Lifecycle: didBecomeActive → `resumed`, willResignActive → `suspended`,
  memory warnings.
- `safe_area()` returns real `safeAreaInsets` (0.31). In 0.30, `inner_size`
  is the safe-area rect.
- Touch, plus pinch/rotate/double-tap/pan recognisers.
- `UIKeyInput`: `insertText`/`deleteBackward` arrive as key events. The
  first-responder toggle shows the keyboard.
- `WindowExtIOS`: status bar, home indicator, screen edges.

### wgpu

- Metal on iOS is first-class (`CAMetalLayer` from the UiKit handle).
- On Android, Vulkan is supported and GLES through EGL is downlevel. Both
  accept the `AndroidNdk` handle.
- `CurrentSurfaceTexture::{Suboptimal, Outdated, Lost, Occluded, Timeout}`.
  On `Lost`, recreate and configure the surface.
- Recent fixes cover Android Vulkan surface creation, the Android 16 emulator,
  the iOS simulator downlevel limits, and iOS <16 `configure`.

## Missing: the toolkit must build these

### Android (winit 0.31-beta.5, `winit-android/src/event_loop.rs`)

1. **IME text:** only show/hide works. There is no `Preedit`/`Commit`/
   `DeleteSurrounding`, `set_ime_purpose` and `set_ime_cursor_area` are
   empty, and there is no surrounding text. Composition (CJK),
   autocorrect and suggestions don't work.
   - Open PRs: winit #4837, #4736, #4801.
   - Issues: #1823 (open since 2020), #4126.
2. **Insets:** `safe_area()` returns zeros, and `InsetsChanged` and
   `ContentRectChanged` are `TODO`.
   - Tracking: #3910. Open PRs: #4506, #4528, #4739.
3. **Activity recreation:** `MainEvent::Destroy` is ignored and
   `android_main` never returns. Configuration changes can hang
   (#4303, #3325).
4. Resume/Pause handling is marked incorrect (#3897). `SaveState` is not
   forwarded.
5. **The scale-change check in `ConfigChanged` looks inverted.** It fires
   when the value is unchanged. This is from reading the code, not from a
   run. Don't rely on it.
6. Missing features: orientation control, Android dark mode (#3994), and a
   back-button policy.
7. **Platform services:** clipboard, URL, permissions, files and assets all
   need JNI or Kotlin glue.

### iOS (`winit-uikit`)

1. **No `UITextInput`:** without marked text there is no CJK composition,
   autocorrect or predictions. `request_ime_update(Update)` data is ignored.
   Open PR #4836.
2. **Keyboard frame:** not exposed (#4528). Observe
   `UIKeyboardWill*Notification` directly.
3. **Scene lifecycle:** the iOS 27 SDK requires a UIScene manifest. Open
   PRs #4888 and #4723.
4. **Redraw:** `request_redraw` inside a window event is ignored (Blitz
   defers it).
5. **Event loop:** `run` never returns, and `pump_app_events` and
   `run_app_on_demand` are unavailable.
6. **Platform services:** clipboard (`UIPasteboard`), `openURL`, haptics
   and pickers all need objc2.

### wgpu

1. **Surface lifetime:** wgpu doesn't manage it. Drop the surface on
   destroy and recreate it on create, keeping the instance, adapter and
   device.
2. **Device loss:** drivers can still lose the device. Keep a path that
   re-uploads atlases, textures and pipelines.
3. **One surface per window:** creating a second surface for the same
   Android window errors, so drop the old one first.
4. **Rotation:** pre-transform is always `IDENTITY`. Reconfigure on
   `Suboptimal`/`Outdated`.
5. **Driver bugs:** Mali and Adreno bugs are common. Prefer Vulkan, fall
   back to GLES, and test on real devices.
6. **iOS bugs:** CAMetalLayer accumulation (#3190) and a resize loop
   (#7876). egui saw an iOS startup crash after the wgpu 29 upgrade
   (#8052).
7. **Backgrounding:** on iOS, stop submitting GPU work when the app is
   not active.

### Neither provides

- packaging: Gradle, manifest, Xcode project, signing, `Info.plist`
- a JNI/`Context` helper
- keyboard insets
- orientation
- permissions, clipboard, pickers, share sheet, haptics
- mobile AccessKit wiring
- hot reload

## winit version choice

All the new mobile work (`can_create_surfaces`, `ImeRequest`, iOS
`safe_area`, and the open IME/insets PRs) targets **0.31**. Unified pointer
events replace `WindowEvent::Touch` there. iced pins `iced-rs/winit` at
0.30.13.

Moving to 0.31 ourselves would diverge from upstream iced and raise rebase
cost. Staying on 0.30 means hand-rolling iOS safe area and keeping
`resumed`/`suspended` semantics. See the change design for the decision.
