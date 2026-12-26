//! Compiles the Android helper (`IcedHelper.java`) to dex.
//!
//! Only Android targets run this step. It needs `javac` (from `JAVA_HOME` or
//! the `PATH`) and an Android SDK with a platform and build-tools.
use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

const HELPER: &str = "src/platform/android/IcedHelper.java";

/// Lowest API level of the helper: `InMemoryDexClassLoader` needs 26.
const MIN_API: &str = "26";

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rustc-check-cfg=cfg(iced_check_android)");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
        build_helper();
    }
}

fn build_helper() {
    println!("cargo::rerun-if-changed={HELPER}");
    println!("cargo::rerun-if-env-changed=ANDROID_HOME");
    println!("cargo::rerun-if-env-changed=ANDROID_SDK_ROOT");
    println!("cargo::rerun-if-env-changed=JAVA_HOME");

    let sdk = env::var_os("ANDROID_HOME")
        .or_else(|| env::var_os("ANDROID_SDK_ROOT"))
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            fail("set ANDROID_HOME to an Android SDK with a platform and build-tools")
        });

    let android_jar = latest(&sdk.join("platforms"), "android-", |dir| {
        let jar = dir.join("android.jar");
        jar.is_file().then_some(jar)
    })
    .unwrap_or_else(|| {
        fail(&format!(
            "no platforms/android-*/android.jar in ANDROID_HOME ({}); \
             install one with `sdkmanager \"platforms;android-35\"`",
            sdk.display()
        ))
    });

    let d8 = latest(&sdk.join("build-tools"), "", |dir| {
        let d8 = dir.join(if cfg!(windows) { "d8.bat" } else { "d8" });
        d8.is_file().then_some(d8)
    })
    .unwrap_or_else(|| {
        fail(&format!(
            "no build-tools/*/d8 in ANDROID_HOME ({}); \
             install them with `sdkmanager \"build-tools;35.0.0\"`",
            sdk.display()
        ))
    });

    let javac = env::var_os("JAVA_HOME")
        .map(|home| {
            PathBuf::from(home)
                .join("bin")
                .join(if cfg!(windows) { "javac.exe" } else { "javac" })
        })
        .unwrap_or_else(|| PathBuf::from("javac"));

    let out = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR"));
    let classes = out.join("iced_helper_classes");
    let dex = out.join("iced_helper_dex");

    // `java.rs` includes `iced_helper_dex/classes.dex`.
    for dir in [&classes, &dex] {
        let _ = std::fs::remove_dir_all(dir);
        std::fs::create_dir_all(dir).expect("Create output directory");
    }

    run(Command::new(&javac)
        .args(["--release", "17", "-Xlint:-options", "-classpath"])
        .arg(&android_jar)
        .arg("-d")
        .arg(&classes)
        .arg(HELPER));

    let mut class_files = Vec::new();
    collect_classes(&classes, &mut class_files);

    run(Command::new(&d8)
        .args(["--release", "--min-api", MIN_API, "--lib"])
        .arg(&android_jar)
        .arg("--output")
        .arg(&dex)
        .args(&class_files));
}

/// Returns the first match in the subdirectories of `dir` named
/// `<prefix><version>`, by descending version.
fn latest(dir: &Path, prefix: &str, find: impl Fn(&Path) -> Option<PathBuf>) -> Option<PathBuf> {
    let mut candidates: Vec<(Vec<u32>, PathBuf)> = std::fs::read_dir(dir)
        .ok()?
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            let name = path.file_name()?.to_str()?;
            let version = name
                .strip_prefix(prefix)?
                .split(['.', '-'])
                .map_while(|part| part.parse().ok())
                .collect::<Vec<u32>>();

            (!version.is_empty()).then_some((version, path))
        })
        .collect();

    candidates.sort();
    candidates.iter().rev().find_map(|(_, path)| find(path))
}

fn collect_classes(dir: &Path, classes: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("Read classes") {
        let path = entry.expect("Read classes").path();

        if path.is_dir() {
            collect_classes(&path, classes);
        } else if path
            .extension()
            .is_some_and(|extension| extension == "class")
        {
            classes.push(path);
        }
    }
}

fn run(command: &mut Command) {
    let status = command
        .status()
        .unwrap_or_else(|error| fail(&format!("failed to run {command:?}: {error}")));

    if !status.success() {
        fail(&format!("{command:?} failed with {status}"));
    }
}

fn fail(message: &str) -> ! {
    panic!("iced_winit Android helper: {message}");
}
