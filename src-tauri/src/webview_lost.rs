//! Ends tpdf when WebView2 loses the page, instead of leaving a black window.
//!
//! The page holds everything the window shows and the close button's handler:
//! `App.svelte` registers `onCloseRequested`, and with a listener present Tauri
//! waits for the page to close the window. When WebView2's browser or renderer
//! process ends, the page is gone, the window turns black, and the close button
//! waits for an answer that never comes, so only Task Manager could end tpdf.
//!
//! Measured on 2026-12-14: a program that opened its exported PDF in tpdf passed
//! on its own `WEBVIEW2_USER_DATA_FOLDER`, which WebView2 honours over the folder
//! Tauri names, and on finishing ended every WebView2 process of that folder,
//! tpdf's included. tpdf kept running with a black window and its render workers.
//!
//! WebView2 reports such an end as `ProcessFailed`. For the two kinds that take
//! the page with them, this tells the reader in a native message (the page cannot
//! show one) and exits with code [`EXIT_CODE`]. An explicit exit code passes
//! `lib.rs`'s `ExitRequested` arm without the unsaved-tab question, which is right
//! here: the page that would ask it, and the unsaved edits, are already gone.
//!
//! The other kinds (GPU, utility and frame processes, an unresponsive renderer)
//! are recovered by WebView2 itself or may recover, and are only logged.

use tauri::Manager;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_PROCESS_FAILED_KIND, COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED,
    COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED,
};
use webview2_com::ProcessFailedEventHandler;

/// The exit code after the page was lost; a harness tells this end from a crash by it.
pub const EXIT_CODE: i32 = 3;

/// What the reader is told before tpdf closes.
const MESSAGE: &str = "tpdf's window stopped working because its web view (Microsoft Edge \
                       WebView2) ended, and it has to close. Changes that were not saved are \
                       lost. Open the document again to continue.";

/// Whether a failure of this kind takes the page with it.
fn page_lost(kind: COREWEBVIEW2_PROCESS_FAILED_KIND) -> bool {
    kind == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED
        || kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED
}

/// Subscribes to `ProcessFailed` of this window's web view.
pub fn watch(window: &tauri::WebviewWindow) {
    let app = window.app_handle().clone();
    let subscribed = window.with_webview(move |platform| {
        // SAFETY: the controller is alive for this closure, which Tauri runs on
        // the window's thread, the thread WebView2 requires for these calls.
        let core = match unsafe { platform.controller().CoreWebView2() } {
            Ok(core) => core,
            Err(e) => {
                crate::diag::note(&format!("[webview] no CoreWebView2 to watch: {e}"));
                return;
            }
        };
        let handler = ProcessFailedEventHandler::create(Box::new(move |_sender, args| {
            let Some(args) = args else { return Ok(()) };
            let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
            // SAFETY: `args` is the live event argument of this callback.
            unsafe { args.ProcessFailedKind(&mut kind) }?;
            crate::diag::note(&format!("[webview] process failed, kind {}", kind.0));
            if page_lost(kind) {
                // Not from inside WebView2's callback: the message box runs a
                // message loop of its own, and WebView2 asks handlers to return.
                let app = app.clone();
                let _ = app.clone().run_on_main_thread(move || close(&app));
            }
            Ok(())
        }));
        let mut token = 0i64;
        // SAFETY: `core` and `handler` are valid; the token is written once.
        if let Err(e) = unsafe { core.add_ProcessFailed(&handler, &mut token) } {
            crate::diag::note(&format!("[webview] cannot watch for a lost page: {e}"));
        }
    });
    if let Err(e) = subscribed {
        crate::diag::note(&format!("[webview] cannot reach the web view: {e}"));
    }
}

fn close(app: &tauri::AppHandle) {
    use windows::core::HSTRING;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
    crate::diag::note("[webview] the page is lost; tpdf closes");
    let owner = app
        .get_webview_window("main")
        .and_then(|window| window.hwnd().ok())
        .map(|hwnd| HWND(hwnd.0));
    let text = HSTRING::from(MESSAGE);
    let caption = HSTRING::from("tpdf");
    // SAFETY: two wide strings that outlive the call; a null owner is allowed.
    let _ = unsafe { MessageBoxW(owner, &text, &caption, MB_OK | MB_ICONERROR) };
    app.exit(EXIT_CODE);
}

#[cfg(test)]
mod tests {
    use super::*;
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_PROCESS_FAILED_KIND_FRAME_RENDER_PROCESS_EXITED,
        COREWEBVIEW2_PROCESS_FAILED_KIND_GPU_PROCESS_EXITED,
        COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE,
        COREWEBVIEW2_PROCESS_FAILED_KIND_UTILITY_PROCESS_EXITED,
    };

    #[test]
    fn only_the_browser_and_the_page_renderer_take_the_page() {
        assert!(page_lost(
            COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED
        ));
        assert!(page_lost(
            COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED
        ));
        for recovered in [
            COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE,
            COREWEBVIEW2_PROCESS_FAILED_KIND_FRAME_RENDER_PROCESS_EXITED,
            COREWEBVIEW2_PROCESS_FAILED_KIND_GPU_PROCESS_EXITED,
            COREWEBVIEW2_PROCESS_FAILED_KIND_UTILITY_PROCESS_EXITED,
        ] {
            assert!(!page_lost(recovered), "kind {}", recovered.0);
        }
    }

    #[test]
    fn the_exit_code_is_not_one_a_normal_end_or_a_crash_gives() {
        // 0 is a normal exit, 1 an error a check reports, 101 a Rust panic, and a
        // crash on Windows ends with an NTSTATUS such as 0xC0000005, negative as
        // an `i32`. A harness tells this end from those by the code alone.
        for ordinary in [0, 1, 101] {
            assert_ne!(EXIT_CODE, ordinary);
        }
        assert_eq!(EXIT_CODE.signum(), 1, "a crash's code is negative");
    }

    #[test]
    fn the_exit_code_is_the_one_the_harness_reads() {
        // `webview_lost_check.py` requires this code after OK; a change here that
        // left it behind would turn that check red for the right end.
        let harness = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("..")
                .join("scripts")
                .join("webview_lost_check.py"),
        )
        .expect("scripts/webview_lost_check.py");
        let line = format!("\nEXIT_CODE = {EXIT_CODE}\n");
        assert!(
            harness.contains(&line),
            "no {line:?} in webview_lost_check.py"
        );
    }
}
