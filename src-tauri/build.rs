fn main() {
    // The Tauri CLI exports the deprecated STATIC_VCRUNTIME env var on every
    // desktop build, and tauri-build >= 2.7 prints a deprecation warning
    // whenever that variable is set. The static VC runtime only applies to
    // MSVC targets (this project builds x86_64-pc-windows-gnu), so drop the
    // variable here and let tauri-build fall back to
    // build.windows.staticVCRuntime in tauri.conf.json (unset by default).
    std::env::remove_var("STATIC_VCRUNTIME");
    tauri_build::build();
}
