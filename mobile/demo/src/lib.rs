//! The Android entry point of the example picked by its feature (see `build.rs`).
macro_rules! example {
    ($feature:literal, $name:ident) => {
        #[cfg(feature = $feature)]
        #[allow(missing_docs)]
        pub mod $name {
            include!(concat!(env!("OUT_DIR"), "/", $feature, ".rs"));
        }

        #[cfg(feature = $feature)]
        iced::android_main!($name::main);
    };
}

example!("counter", counter);
example!("todos", todos);
example!("multitouch", multitouch);
example!("scrollable", scrollable);
example!("tour", tour);
example!("pick_list", pick_list);
