# Ecosystem status: iced on mobile, winit, wgpu, tooling

Web research done 2026-12-25. ⚠ means the claim comes from a search summary
or a secondary source and is not verified.

## Upstream iced position

- iced#302 (2020, "out of scope"): "no plans to officially support mobile".
  https://github.com/iced-rs/iced/issues/302
- iced#891 (Android tracking, 2021): "out of scope for now".
  https://github.com/iced-rs/iced/issues/891
- PR #3099 "Fix the build on Android" (Nov 2025, closed unmerged), hecrj:
  "I have no interest in maintaining anything related to Android or iOS."
  https://github.com/iced-rs/iced/pull/3099
- **Consequence: the fork carries all mobile code.** Design for low rebase
  cost: keep it additive, cfg-gated, and in new modules or crates where
  possible.

Historic blockers from #891 and #302: hardcoded swapchain format,
suspend/resume, Android redraw, font-kit, DPI, touch-as-mouse, soft
keyboard not opening, no drag scroll. Several are probably fixed on
current master (font-kit is gone, scrollable has touch scrolling), but
this hasn't been checked item by item.

## Community iced mobile forks (2026)

| Project | Approach | Notable | Limits |
|---|---|---|---|
| [Santuzius/iced_android](https://github.com/Santuzius/iced_android) | iced 0.14 fork plus an android-activity fork (`process-lifetime-0.6`); a Java `NativeActivity` subclass `IcedActivity`, built with Gradle | soft keyboard with autocorrect/password, long-press cut/copy/paste, fling, clipboard, insets (bars, cutout, keyboard), dark mode, back gesture, rotation, `/system/fonts`, Twemoji | no selection handles; `mouse_area::on_press` fires on touch-down; emulator-tested only |
| [patricksmithlaravel/iced_mobile](https://github.com/patricksmithlaravel/iced_mobile/pull/1) | an iced fork with a small Java dex embedded in `iced_winit` and loaded at runtime (no Java in the app); NativeActivity API 26+; vendored winit with iOS `set_ime_purpose`; `icm` CLI | Android composition, secure entry, grapheme deletion | keyboard only sees text since last reset; Enter is the only action key; no autofill; iOS is key input only (no predictions/CJK); untested on phones |
| [Leinnan/iced_mobile](https://github.com/Leinnan/iced_mobile) | `mobile_run`, cargo-apk, example Xcode project | iOS `cargo check` passes once four `conversion.rs` cfgs are extended to iOS (per [giga-grabber#55](https://github.com/chanderlud/giga-grabber/issues/55)) | 2 commits, test library |

What these forks needed in practice:

- activity-lifetime handling, so the process survives activity re-creation
- a Java shim for IME, clipboard, insets and back
- touch arms in widgets
- a clipboard replacement
- iOS cfgs
- a separate mobile crate
- `rustls-platform-verifier` init on Android
- content-URI file pickers

## winit

- Stable is **0.30.13** (2026-03-02). 0.31 is still beta: **beta.5 2026-12-08**.
  https://crates.io/api/v1/crates/winit/versions
- 0.30 Android: android-activity 0.6, with NativeActivity or GameActivity
  chosen by feature. The app is a `cdylib` with `android_main(AndroidApp)`,
  and the `AndroidApp` is passed through
  `EventLoopBuilderExtAndroid::with_android_app`. Use winit's
  re-export of android-activity, because two versions break the build.
  https://docs.rs/winit/0.30.13/winit/platform/android/index.html
- 0.30 iOS: UIKit through objc2. Integrate as a static lib with an
  `extern "C"` start function called from the Xcode `main`. Lifecycle:
  didBecomeActive→`resumed`, willResignActive→`suspended`,
  willTerminate→`LoopExiting`.
  https://docs.rs/winit/0.30.13/winit/platform/ios/index.html
- 0.31 changes that matter here
  (https://github.com/rust-windowing/winit/releases/tag/v0.31.0-beta.1):
  - `can_create_surfaces`/`destroy_surfaces` are split out. `resumed`/`suspended`
    now fire only on mobile and web.
  - `Window::safe_area()`. Per-platform status is unverified.
  - IME rework: `request_ime_update`, `Ime::DeleteSurrounding`, `ImeHints`,
    more `ImePurpose` values. The old setters are deprecated.
  - `WindowEvent::Touch` is removed in favour of unified pointer events
    (`PointerKind::Touch`, `FingerId`). This breaks iced's conversion code.
- Android IME upstream: no complete story. The android-activity PR #214
  (GameActivity IME) was still in progress in early 2026 ⚠.
  NativeActivity has no built-in IME.
  https://github.com/rust-mobile/android-activity/pull/214

## wgpu

- On Android, create the surface on resume and drop it on suspend
  (https://wgpu.rs/doc/wgpu/documentation/platforms/android/index.html).
  wgpu's example framework and egui-wgpu both recreate the surface on `Lost`.
- Backends: Vulkan with a GLES fallback on Android, Metal on iOS ⚠ (no
  primary source found).
- Known reports: CreateSurfaceError with GameActivity
  (gfx-rs/wgpu discussion #5215).

## Tooling (2026)

| Tool | Status |
|---|---|
| cargo-ndk | Maintained. Builds `.so` into `jniLibs` for a Gradle project. android-activity recommends Gradle plus cargo-ndk. |
| cargo-apk | No deprecation on the repo, but suited to NativeActivity only. A fork, `cargo-apk2`, released 1.3.7 in Apr 2026. |
| xbuild | **Unmaintained**. Don't use. |
| cargo-mobile2 | Maintained for Tauri only, with "very limited resources". |
| Xcode | Hand-written project, or generated (xcodegen / cargo-mobile2 templates). |

Rust targets (Tier 2):

- `aarch64-linux-android`, `x86_64-linux-android`, `armv7-linux-androideabi`
- `aarch64-apple-ios`, `aarch64-apple-ios-sim`

The Rust iOS minimum is 10.0. Community Android forks test on API 26+.

## Platform services

- Clipboard: arboard documents no Android/iOS support. Needs JNI
  `ClipboardManager` and `UIPasteboard`.
- Fonts: Android `/system/fonts` (the iced_android fork loads it itself).
  On iOS, the sandbox blocks directory scans, so use CoreText enumeration
  (see rust-fontconfig `mobile_ios.rs`) or embed fonts.
- URLs: Android intent / `UIApplication.openURL`.
- File pickers: Android returns content URIs.
- Accessibility: `accesskit_android` exists (GameActivity only). There is
  no iOS adapter. Out of scope for now.

## Open questions

1. winit 0.31 beta.5: are `safe_area()` and the IME rework implemented on
   Android and iOS?
2. The diff between `iced-rs/winit` rev 48116469 and winit 0.30.13.
3. fontdb/cosmic-text system font loading on Android and iOS.
4. Whether the forced `max_non_sampler_bindings = 2048` holds on GLES and
   low-end Vulkan devices.
5. Whether softbuffer supports android/ios, which decides if vello_cpu can be
   the fallback there.
