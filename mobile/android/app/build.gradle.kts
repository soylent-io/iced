// The app has no Java or Kotlin: NativeActivity loads the Rust library that
// `build.sh` puts into `src/main/jniLibs`.
plugins {
    id("com.android.application")
}

android {
    namespace = "rs.iced.demo"
    compileSdk = 35

    defaultConfig {
        applicationId = "rs.iced.demo"
        // InMemoryDexClassLoader, used by iced's embedded Java helper
        minSdk = 26
        targetSdk = 35
        versionCode = 1
        versionName = "0.1.0"
    }
}
