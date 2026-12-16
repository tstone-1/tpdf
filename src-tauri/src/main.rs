// Prevents an extra console window on Windows in release. Do not remove.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Every inherited `WEBVIEW2_*` variable goes before anything else runs, so the
    // program that started tpdf cannot choose its WebView2 folder, runtime or
    // browser switches (`webview_env.rs`). A checks build keeps them: two window
    // checks set them on purpose.
    #[cfg(all(windows, not(feature = "checks")))]
    // SAFETY: the first statement of `main`. No thread of tpdf's has started yet:
    // the Tauri runtime, the watchdog, the workers and the log all start inside
    // `run()`, and the Rust runtime starts none before `main`.
    unsafe {
        tpdf_lib::webview_env::remove_inherited();
    }
    tpdf_lib::run()
}
