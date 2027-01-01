# Mobile

This fork of iced runs on iOS and Android.

Applications need no mobile-specific code on iOS: the `fn main()` of a desktop
application is the app's entry point. Android needs one line, the
`android_main!` entry point. On mobile, iced renders with wgpu (Metal on iOS,
Vulkan or OpenGL ES on Android), presents a single full-screen window, and
keeps the application running across backgrounding.

## Text size

Text without its own size follows the text size of the system: Dynamic Type
on iOS and the font size on Android, also when it changes while the app
runs. iced scales the default text size (`Settings::text_size` or
`font::set_defaults`), so widgets that size themselves by their text grow
with it. Text with an explicit `size` keeps it; an application that wants
it to follow too scales it itself.

On Android, the display size setting changes the scale factor, as a display
change does on desktop.

## iOS

### Prerequisites

- Xcode (not just the Command Line Tools), with an iOS simulator runtime.
- The Rust iOS targets:

  ```bash
  rustup target add aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios
  ```

  The simulator target is `aarch64-apple-ios-sim` on Apple silicon and
  `x86_64-apple-ios` on Intel Macs.
- [XcodeGen](https://github.com/yonaskolb/XcodeGen): `brew install xcodegen`.

### Check

```bash
cargo check -p iced --target aarch64-apple-ios-sim
```

### Build and run an example

The examples `counter`, `todos`, `multitouch`, `scrollable`, `tour` and
`pick_list` run
unchanged through the `mobile/demo` host crate, one binary per example:

```bash
cargo build -p iced_mobile_demo --bin demo-counter --features counter --target aarch64-apple-ios-sim
```

To run one on the simulator, generate the Xcode project, build it with the
example in `ICED_EXAMPLE`, then install and launch the app:

```bash
xcodegen generate --spec mobile/ios/project.yml
```

```bash
xcodebuild -project mobile/ios/IcedDemo.xcodeproj -scheme IcedDemo -sdk iphonesimulator -configuration Debug -derivedDataPath target/xcode ICED_EXAMPLE=counter build
```

```bash
xcrun simctl boot "iPhone 16"
```

```bash
xcrun simctl install booted target/xcode/Build/Products/Debug-iphonesimulator/IcedDemo.app
```

```bash
xcrun simctl launch --console booted rs.iced.demo
```

The build phase (`mobile/ios/build-rust.sh`) runs cargo for the simulator's
architecture and installs the binary as the app's executable. For a device,
open `mobile/ios/IcedDemo.xcodeproj` in Xcode, choose a signing team, and run
on the connected iPhone.

Logs go to the system log:

```bash
xcrun simctl spawn booted log stream --predicate 'process == "IcedDemo"'
```

### Scene life cycle

Apps built with the iOS 27 SDK (Xcode 27) must use UIKit's scene life cycle,
or they fail to launch. An app opts in with a `UIApplicationSceneManifest`
in its `Info.plist`, as the demo's `mobile/ios/project.yml` does:

```xml
<key>UIApplicationSceneManifest</key>
<dict>
    <key>UIApplicationSupportsMultipleScenes</key>
    <false/>
    <key>UISceneConfigurations</key>
    <dict>
        <key>UIWindowSceneSessionRoleApplication</key>
        <array>
            <dict>
                <key>UISceneConfigurationName</key>
                <string>Default</string>
            </dict>
        </array>
    </dict>
</dict>
```

- No scene delegate is needed: winit observes the scene notifications and
  puts its window in the app's scene. An app that wants scene callbacks of
  its own (URLs through `scene:openURLContexts:`, user activities) names
  its `UIWindowSceneDelegate` class in `UISceneDelegateClassName`, next to
  `UISceneConfigurationName`. It must not create a window, and the manifest
  must not name a `UISceneStoryboardFile`, as Xcode's template does: either
  window would cover iced's.
- iced shows one window, so `UIApplicationSupportsMultipleScenes` stays
  false.
- The manifest is optional with the iOS 26 SDK, which only logs "`UIScene`
  lifecycle will soon be required" without it. Scenes need iOS 13, so the
  deployment target of iOS 15 is unaffected.

### Lifecycle

- The window is created once iOS has resumed the app.
- Backgrounding the app sends `window::Event::Suspended` and drops the render
  surface. The GPU device, caches and application state are kept.
  Foregrounding recreates the surface and sends `window::Event::Resumed`.
- Closing the window, or the system destroying it, never exits the app. iOS
  ends the process.
- `window::open` after the first window logs a warning and does nothing.
- A memory warning replaces the renderers, releasing their image atlases and
  buffers. They are rebuilt on the next frame.
- A lost GPU device is recreated on the next redraw.

### Device checklist

Run on the simulator and, when available, an iPhone. Record the results below.

- [ ] `counter`: the window renders; tapping changes the value.
- [ ] `counter`: at 5, background and foreground the app; it still shows 5.
- [ ] `counter`: app-switcher round trip; the app survives.
- [ ] `counter`: rotate the device; it re-lays out within a frame, keeping
      its value.
- [ ] `counter`: Debug → Simulate Memory Warning; it keeps rendering.
- [ ] `todos`: renders, scrolls, checkboxes toggle.
- [ ] `multitouch`: one circle per finger.
- [ ] `scrollable`: touch scrolling works.
- [ ] `tour`: every page renders.

### Known limitations

- The `tour` example loads `ferris.png` from the example's source directory,
  which does not exist on the device, so the image page shows no image.
- Caret moves that UIKit makes outside a composition are dropped.
- Hardware keys reach iced only while a text field is focused. Keys do not
  repeat, and Shift+Enter arrives as Enter.
- The number pad has no minus or return key.
- cosmic-text uses its Linux font fallback lists on iOS, not the Apple ones.

## Android

### Prerequisites

- The Android SDK with build-tools and platform 35, and `ANDROID_HOME` set.
- The NDK r27 or newer, with `ANDROID_NDK_HOME` set.
- The Rust Android targets:

  ```bash
  rustup target add aarch64-linux-android x86_64-linux-android
  ```

- [cargo-ndk](https://github.com/bbqsrc/cargo-ndk): `cargo install cargo-ndk`.
- Gradle 8.9 or newer, or a wrapper made once with `gradle wrapper` in
  `mobile/android`.
- For the emulator, an x86_64 (or arm64 on Apple silicon) system image of
  API 34.

### Entry point

The application's library is a `cdylib` whose `android_main` runs the usual
`main`:

```rust
fn main() -> iced::Result {
    iced::run(update, view)
}

iced::android_main!(main);
```

The macro expands to nothing on other platforms, so the same crate still
builds for desktop.

### Check

```bash
cargo check -p iced --target aarch64-linux-android
```

### Build and run an example

The `mobile/demo` library wraps the example picked by its feature.
`mobile/android/build.sh` builds it with cargo-ndk and installs the app on
the connected device or emulator:

```bash
./mobile/android/build.sh counter
```

A second argument replaces the Gradle task: `assembleDebug` builds the APK
without a device.

```bash
adb shell am start -n rs.iced.demo/android.app.NativeActivity
```

Logs go to logcat:

```bash
adb logcat --pid "$(adb shell pidof rs.iced.demo)"
```

### Lifecycle

- The manifest declares `configChanges` for rotation, dark mode, font scale
  and the like, so they arrive as configuration changes instead of
  re-creating the activity.
- Home sends `window::Event::Suspended` and drops the surface, as on iOS;
  reopening the app recreates it.
- Low memory (`onLowMemory`) releases the caches, as a memory warning does
  on iOS.
- If the Vulkan surface or device cannot be set up, iced falls back to
  OpenGL ES.
- If Android destroys the activity while the process lives (Back,
  `finish()` or a recreation), the event loop ends and `main` returns. A relaunched activity calls
  `android_main` again, which starts the application anew: its state is not
  kept.

### Back

Back reaches the app as a `KeyPressed` of `Named::BrowserBack`, after the
keyboard: with the keyboard up, the first Back only closes it.

- An open `pick_list` takes Back and closes.
- A `back_handler` with `on_back` around the view turns Back into a message,
  for example to go up a level of navigation:

  ```rust
  back_handler(content)
      .on_back_maybe((state.screens.len() > 1).then_some(Message::Up))
  ```

- If no widget captures it, iced calls the activity's `onBackPressed`:
  Android finishes the activity, or moves the task to the back on
  Android 12+. A `keyboard::listen` subscription still sees the press, but it
  can't keep the app from leaving.

Android 16 turns on predictive back for apps that target SDK 36. Then the
system handles Back itself and the app never sees it. An app that targets
SDK 36 and uses Back keeps it off with
`android:enableOnBackInvokedCallback="false"` on its `<application>`.

### Device checklist

Run on the emulator and, when available, a physical device. Record the
results below.

- [ ] `counter`: the window renders; tapping changes the value.
- [ ] `counter`: at 5, Home and reopen; it still shows 5, with the same PID
      (`adb shell pidof rs.iced.demo`).
- [ ] `counter`: rotate and toggle dark mode; it keeps its value.
- [ ] `tour`: start in dark mode, then toggle dark mode in quick settings
      while it runs; the theme follows both times.
- [ ] `tour`: status and navigation bar icons are dark on the light theme
      and light on the dark theme, also after a toggle.
- [ ] `counter`: Back, then relaunch from the launcher; it starts.
- [ ] `counter`: with the developer option "Don't keep activities", Home and
      reopen; no ANR, and it starts again with the same PID. On an emulator
      the option may only take effect after `adb root; adb shell stop;
      adb shell start`.
- [ ] `counter`: `adb shell am send-trim-memory rs.iced.demo RUNNING_CRITICAL`;
      it keeps rendering.
- [ ] `todos`, `multitouch`, `scrollable`, `tour`: as on iOS.
- [ ] `pick_list`, Back with nothing open: the app goes to the background
      (Android 12+) or closes, like any app.
- [ ] `pick_list`, open the list and press Back: only the list closes; the
      next Back leaves the app.
- [ ] `todos`, focus the field, then press Back: only the keyboard closes and
      the field loses focus; the next Back leaves the app.

### Emoji

iced draws bitmap (CBDT) and COLRv0 color fonts, but not COLRv1. Android 13
and 14 have a bitmap emoji font beside the COLRv1 one; Android 15+ ships its
emoji only as COLRv1. iced skips emoji fonts it can't draw, which would
claim emoji and symbols and draw nothing.

The `android-emoji` feature bundles Mozilla's
[Twemoji](https://github.com/mozilla/twemoji-colr) font (COLRv0, 1.5 MB)
and loads it only when the system has no emoji font iced can draw:

```toml
iced = { ..., features = ["android-emoji"] }
```

The font is Apache-2.0; its art is CC-BY 4.0 and requires credit. An app
with the feature must show "Twemoji by Twitter, CC-BY 4.0" with a link to
the license (https://creativecommons.org/licenses/by/4.0/), e.g. on an About
screen. See `mobile/twemoji/LICENSE.md`. The font lives in the `iced_twemoji`
crate, which only the feature pulls in. Without it, emoji on
Android 15+ show in black and white where the symbol fonts have them, and as
boxes elsewhere.

### Known limitations

- `tour` shows no image, as on iOS.
- No predictive back animation: the app doesn't opt in to
  `OnBackInvokedCallback`.
- Caret moves that the input method makes outside a composition are dropped.
- The OpenGL ES fallback covers only a missing surface format or a failed
  device request.
