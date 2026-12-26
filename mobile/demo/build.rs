//! Wraps each enabled example's `main.rs` for the Android library.
//!
//! A `#[path]` module cannot call the example's private `main`, and
//! `include!` rejects its `//!` header. So this copies the file to `OUT_DIR`
//! with `pub fn main`, the header as plain comments, and relative
//! `include_*!` paths made absolute.
use std::env;
use std::fs;
use std::path::Path;

fn main() {
    println!("cargo::rerun-if-changed=build.rs");

    let manifest_dir = env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR");
    let out_dir = env::var("OUT_DIR").expect("OUT_DIR");

    // Every feature of this crate is an example.
    let mut examples: Vec<_> = env::vars()
        .filter_map(|(key, _)| Some(key.strip_prefix("CARGO_FEATURE_")?.to_lowercase()))
        .collect();
    examples.sort();

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") && examples.len() != 1 {
        panic!("Enable exactly one example feature for Android, found {examples:?}");
    }

    for example in examples {
        let src = Path::new(&manifest_dir)
            .join("../../examples")
            .join(&example)
            .join("src")
            .canonicalize()
            .expect("Example directory");
        let main = src.join("main.rs");

        println!("cargo::rerun-if-changed={}", main.display());

        let source = fs::read_to_string(&main).expect("Read example");

        fs::write(
            Path::new(&out_dir).join(format!("{example}.rs")),
            wrap(&source, &src),
        )
        .expect("Write wrapped example");
    }
}

fn wrap(source: &str, src: &Path) -> String {
    let mut has_main = false;

    let mut wrapped: String = source
        .lines()
        .map(|line| {
            let line = if let Some(doc) = line.strip_prefix("//!") {
                format!("//{doc}")
            } else if let Some(rest) = line.strip_prefix("fn main()") {
                has_main = true;
                format!("pub fn main(){rest}")
            } else {
                line.to_owned()
            };

            line + "\n"
        })
        .collect();

    assert!(has_main, "No `fn main()` in {}", src.display());

    for include in ["include_bytes!(\"", "include_str!(\""] {
        wrapped = wrapped.replace(include, &format!("{include}{}/", src.display()));
    }

    wrapped
}
