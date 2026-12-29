//! JNI glue to `IcedHelper.java`.
#![allow(unsafe_code)]
// Host checks don't load the helper.
#![cfg_attr(not(target_os = "android"), allow(dead_code))]

use super::ime;
use super::{Event, push};
use crate::platform::ime::Edit;

use crate::core::window;
use crate::core::{Color, Padding};

use jni::errors::LogErrorAndDefault;
use jni::objects::{JClass, JObject, JString, JValue};
use jni::refs::Global;
use jni::sys::jint;
use jni::{Env, EnvUnowned, JavaVM, NativeMethod, jni_sig, jni_str};

use std::ffi::c_void;
use std::sync::{Arc, Mutex, PoisonError};

/// The helper dex, built by `build.rs`.
#[cfg(target_os = "android")]
const DEX: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/iced_helper_dex/classes.dex"));

// Host checks of this module have no dex.
#[cfg(not(target_os = "android"))]
const DEX: &[u8] = &[];

const CLASS: &str = "rs.iced.android.IcedHelper";

/// An `IcedHelper` attached to an activity.
pub struct Helper {
    vm: JavaVM,
    object: Global<JObject<'static>>,
}

static HELPER: Mutex<Option<Arc<Helper>>> = Mutex::new(None);

/// Loads the helper into the given activity, unless one is loaded: the
/// activity only changes across event loops, and [`detach`] runs between them.
/// Returns whether it loaded a new one.
///
/// # Safety
/// `vm` and `activity` must be a valid `JavaVM` and a global reference to the
/// activity, which outlives the helper.
pub unsafe fn attach(vm: *mut c_void, activity: *mut c_void) -> bool {
    let mut helper = HELPER.lock().unwrap_or_else(PoisonError::into_inner);

    if helper.is_some() {
        return false;
    }

    // SAFETY: the caller passes a valid `JavaVM`.
    let vm = unsafe { JavaVM::from_raw(vm.cast()) };

    let object = vm.attach_current_thread(|env| -> jni::errors::Result<_> {
        // SAFETY: the caller passes a valid reference to the activity.
        let activity = unsafe { JObject::from_raw(env, activity.cast()) };
        let object = load(env, &activity);

        // The reference is borrowed: don't delete it.
        let _ = activity.into_raw();

        catch(env, object)
    });

    match object {
        Ok(object) => {
            log::info!("Loaded {CLASS}");

            *helper = Some(Arc::new(Helper { vm, object }));

            true
        }
        Err(error) => {
            log::error!("Failed to load {CLASS}: {error}");

            false
        }
    }
}

/// Drops the helper, once its activity's event loop has ended.
pub fn detach() {
    *HELPER.lock().unwrap_or_else(PoisonError::into_inner) = None;
}

/// Runs `f` with the helper, if loaded, on the current thread.
pub fn with<T>(
    f: impl FnOnce(&mut Env<'_>, &JObject<'static>) -> jni::errors::Result<T>,
) -> Option<T> {
    let helper = HELPER
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()?;

    let result = helper.vm.attach_current_thread(|env| {
        let result = f(env, helper.object.as_obj());

        catch(env, result)
    });

    result
        .inspect_err(|error| log::error!("{CLASS} call failed: {error}"))
        .ok()
}

/// Clears a pending Java exception, turning it into the error.
fn catch<T>(env: &mut Env<'_>, result: jni::errors::Result<T>) -> jni::errors::Result<T> {
    env.exception_catch().and(result)
}

fn load<'local>(
    env: &mut Env<'local>,
    activity: &JObject<'_>,
) -> jni::errors::Result<Global<JObject<'static>>> {
    let parent = env
        .call_method(
            activity,
            jni_str!("getClassLoader"),
            jni_sig!("()Ljava/lang/ClassLoader;"),
            &[],
        )?
        .l()?;

    let bytes = env.byte_array_from_slice(DEX)?;

    let buffer = env
        .call_static_method(
            jni_str!("java/nio/ByteBuffer"),
            jni_str!("wrap"),
            jni_sig!("([B)Ljava/nio/ByteBuffer;"),
            &[JValue::Object(&bytes)],
        )?
        .l()?;

    let loader = env.new_object(
        jni_str!("dalvik/system/InMemoryDexClassLoader"),
        jni_sig!("(Ljava/nio/ByteBuffer;Ljava/lang/ClassLoader;)V"),
        &[JValue::Object(&buffer), JValue::Object(&parent)],
    )?;

    let name = env.new_string(CLASS)?;

    let class = env
        .call_method(
            &loader,
            jni_str!("loadClass"),
            jni_sig!("(Ljava/lang/String;)Ljava/lang/Class;"),
            &[JValue::Object(&name)],
        )?
        .l()?;

    let class = env.cast_local::<JClass<'_>>(class)?;

    // SAFETY: each function matches its signature, with a class parameter
    // for the static native methods.
    unsafe {
        env.register_native_methods(
            &class,
            &[
                NativeMethod::from_raw_parts(
                    jni_str!("nativeReplace"),
                    jni_str!("(IILjava/lang/String;)V"),
                    native_replace as *mut c_void,
                ),
                NativeMethod::from_raw_parts(
                    jni_str!("nativePreedit"),
                    jni_str!("(Ljava/lang/String;II)V"),
                    native_preedit as *mut c_void,
                ),
                NativeMethod::from_raw_parts(
                    jni_str!("nativeKey"),
                    jni_str!("(I)Z"),
                    native_key as *mut c_void,
                ),
                NativeMethod::from_raw_parts(
                    jni_str!("nativeDismissed"),
                    jni_str!("()V"),
                    native_dismissed as *mut c_void,
                ),
                NativeMethod::from_raw_parts(
                    jni_str!("nativeInsets"),
                    jni_str!("(IIIII)V"),
                    native_insets as *mut c_void,
                ),
            ],
        )?;
    }

    let helper = env.new_object(
        &class,
        jni_sig!("(Landroid/app/Activity;)V"),
        &[JValue::Object(activity)],
    )?;

    env.new_global_ref(helper)
}

/// Calls `IcedHelper.update`.
pub fn update(request: &ime::Request, applied: u64, typed: bool) {
    let _ = with(|env, helper| {
        let text = match &request.text {
            Some(text) => env.new_string(text)?,
            None => JString::null(),
        };

        env.call_method(
            helper,
            jni_str!("update"),
            jni_sig!("(ZIILjava/lang/String;IIJZ)V"),
            &[
                JValue::Bool(request.enabled),
                JValue::Int(request.input_type),
                JValue::Int(request.ime_options),
                JValue::Object(&text),
                JValue::Int(request.selection.start),
                JValue::Int(request.selection.end),
                JValue::Long(applied as i64),
                JValue::Bool(typed),
            ],
        )?
        .v()
    });
}

/// Calls `IcedHelper.setSystemBars`.
///
/// Without a `color`, the bars keep theirs.
pub fn set_system_bars(light: bool, color: Option<Color>) -> Option<()> {
    let color = color.map_or(0, |color| {
        let [r, g, b, a] = color.into_rgba8();

        i32::from_be_bytes([a, r, g, b])
    });

    with(|env, helper| {
        env.call_method(
            helper,
            jni_str!("setSystemBars"),
            jni_sig!("(ZI)V"),
            &[JValue::Bool(light), JValue::Int(color)],
        )?
        .v()
    })
}

/// Calls `IcedHelper.getClipboardText`. Blocks on the system service.
pub fn clipboard_text() -> Option<Option<String>> {
    with(|env, helper| {
        let text = env
            .call_method(
                helper,
                jni_str!("getClipboardText"),
                jni_sig!("()Ljava/lang/String;"),
                &[],
            )?
            .l()?;

        if text.is_null() {
            return Ok(None);
        }

        let text = env.cast_local::<JString<'_>>(text)?;

        text.try_to_string(env).map(Some)
    })
}

/// Calls `IcedHelper.setClipboardText`. Blocks on the system service.
pub fn set_clipboard_text(text: &str) -> Option<()> {
    with(|env, helper| {
        let text = env.new_string(text)?;

        env.call_method(
            helper,
            jni_str!("setClipboardText"),
            jni_sig!("(Ljava/lang/String;)V"),
            &[JValue::Object(&text)],
        )?
        .v()
    })
}

/// Calls `IcedHelper.fontScale` and `IcedHelper.densityDpi`.
pub fn configuration() -> Option<(f32, i32)> {
    with(|env, helper| {
        let font_scale = env
            .call_method(helper, jni_str!("fontScale"), jni_sig!("()F"), &[])?
            .f()?;

        let density = env
            .call_method(helper, jni_str!("densityDpi"), jni_sig!("()I"), &[])?
            .i()?;

        Ok((font_scale, density))
    })
}

/// Calls `IcedHelper.back`.
pub fn back() {
    let _ = with(|env, helper| {
        env.call_method(helper, jni_str!("back"), jni_sig!("()V"), &[])?
            .v()
    });
}

fn bytes(length: jint) -> usize {
    usize::try_from(length).unwrap_or_default()
}

extern "system" fn native_replace<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    before: jint,
    after: jint,
    text: JString<'local>,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        let text = if text.is_null() {
            None
        } else {
            Some(text.try_to_string(env)?)
        };

        push(Event::Edit(Edit::Replace {
            before: bytes(before),
            after: bytes(after),
            text,
        }));

        Ok(())
    })
    .resolve::<LogErrorAndDefault>();
}

extern "system" fn native_preedit<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    text: JString<'local>,
    start: jint,
    end: jint,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        push(Event::Edit(Edit::Preedit {
            text: text.try_to_string(env)?,
            selection: bytes(start)..bytes(end),
        }));

        Ok(())
    })
    .resolve::<LogErrorAndDefault>();
}

extern "system" fn native_key<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
    code: jint,
) -> jni::sys::jboolean {
    let Some(key) = ime::key(code) else {
        return false;
    };

    push(Event::Edit(Edit::Key(key)));

    true
}

extern "system" fn native_dismissed<'local>(_env: EnvUnowned<'local>, _class: JClass<'local>) {
    push(Event::Dismissed);
}

extern "system" fn native_insets<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
    top: jint,
    right: jint,
    bottom: jint,
    left: jint,
    keyboard: jint,
) {
    push(Event::Insets(window::Insets {
        safe_area: Padding {
            top: top as f32,
            right: right as f32,
            bottom: bottom as f32,
            left: left as f32,
        },
        keyboard: keyboard as f32,
    }));
}
