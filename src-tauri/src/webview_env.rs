//! Removes the WebView2 settings tpdf would otherwise inherit from the program that started it.
//!
//! WebView2's loader reads a family of `WEBVIEW2_*` environment variables when the
//! web view is created, and they override what Tauri asks for. A program that opens
//! a document in tpdf passes its whole environment on, so whatever it set for its
//! own web view reaches tpdf's: on 2026-12-14 a program's end-to-end check handed
//! tpdf its `WEBVIEW2_USER_DATA_FOLDER`, and then ended every WebView2 process of
//! that folder, tpdf's included (`webview_lost.rs`, `docs/TRAPS.md`).
//!
//! The variables Microsoft documents for `CreateCoreWebView2EnvironmentWithOptions`,
//! and why none of them is for tpdf to take from another program:
//!
//! - `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS`: browser switches. With
//!   `--remote-debugging-port` in it, any local process can drive the page, and
//!   through it every Tauri command. Measured on the Windows test machine,
//!   2026-12-16: an inherited port served tpdf's page on 127.0.0.1.
//! - `WEBVIEW2_USER_DATA_FOLDER`: the profile, settings included. Inherited, tpdf
//!   reads default settings and writes its own into the other program's folder.
//! - `WEBVIEW2_BROWSER_EXECUTABLE_FOLDER`: which WebView2 runtime runs the page,
//!   so another program could choose an old or modified one.
//! - `WEBVIEW2_CHANNEL_SEARCH_KIND`, `WEBVIEW2_RELEASE_CHANNELS` and the older
//!   `WEBVIEW2_RELEASE_CHANNEL_PREFERENCE`: prefer or allow a preview channel
//!   (Beta, Dev, Canary) over the stable runtime.
//! - `WEBVIEW2_WAIT_FOR_SCRIPT_DEBUGGER`: the page pauses at launch until a
//!   debugger resumes it, so tpdf would open a window that never draws.
//! - `WEBVIEW2_PIPE_FOR_SCRIPT_DEBUGGER`: announces each new web view on a named
//!   pipe for a debugger to attach to.
//!
//! So every variable with the prefix goes, the documented ones and any added
//! later, compared without regard to case because Windows names are. The one
//! documented variable without the prefix, `COREWEBVIEW2_MAX_INSTANCES`, only
//! moves the point at which WebView2 refuses to start for lack of disk space,
//! and stays.
//!
//! Values set by Windows policy are not touched: they are registry values under
//! `Software\Policies\Microsoft\Edge\WebView2`, which the loader reads when the
//! variable is absent. That is the administrator's decision, not a program's.
//!
//! A checks build keeps the variables (`main.rs`, the `checks` feature): two
//! window checks set them on purpose (`webview_lost_check.py`, `tabs_check.py`).

use std::ffi::{OsStr, OsString};
use std::sync::OnceLock;

/// What every variable WebView2 reads from the environment begins with.
const PREFIX: &str = "WEBVIEW2_";

/// The names removed at startup, kept for the log, which does not exist yet then.
static REMOVED: OnceLock<Vec<String>> = OnceLock::new();

/// Whether this environment variable is a WebView2 setting tpdf does not inherit.
fn inherited_setting(name: &OsStr) -> bool {
    name.to_str()
        .and_then(|name| name.get(..PREFIX.len()))
        .is_some_and(|start| start.eq_ignore_ascii_case(PREFIX))
}

/// Removes every inherited WebView2 setting from this process's environment.
///
/// # Safety
///
/// No other thread may exist: changing the environment while another thread
/// reads it is undefined behaviour on Windows as elsewhere, which is why edition
/// 2024 makes `remove_var` itself unsafe. Call it first thing in `main`.
pub unsafe fn remove_inherited() {
    let names: Vec<OsString> = std::env::vars_os()
        .map(|(name, _)| name)
        .filter(|name| inherited_setting(name))
        .collect();
    for name in &names {
        std::env::remove_var(name);
    }
    let _ = REMOVED.set(
        names
            .iter()
            .map(|name| name.to_string_lossy().into_owned())
            .collect(),
    );
}

/// Writes which settings were removed to the log; called once the log exists.
pub fn note_removed() {
    if let Some(names) = REMOVED.get().filter(|names| !names.is_empty()) {
        crate::diag::note(&format!(
            "[webview] ignored the inherited {}",
            names.join(", ")
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_documented_webview2_variable_is_removed() {
        for name in [
            "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
            "WEBVIEW2_USER_DATA_FOLDER",
            "WEBVIEW2_BROWSER_EXECUTABLE_FOLDER",
            "WEBVIEW2_CHANNEL_SEARCH_KIND",
            "WEBVIEW2_RELEASE_CHANNELS",
            "WEBVIEW2_RELEASE_CHANNEL_PREFERENCE",
            "WEBVIEW2_WAIT_FOR_SCRIPT_DEBUGGER",
            "WEBVIEW2_PIPE_FOR_SCRIPT_DEBUGGER",
        ] {
            assert!(inherited_setting(OsStr::new(name)), "{name}");
        }
    }

    #[test]
    fn a_name_in_another_case_is_the_same_variable() {
        // Windows looks environment names up without regard to case, so the
        // loader reads this one as `WEBVIEW2_USER_DATA_FOLDER`.
        assert!(inherited_setting(OsStr::new("webview2_user_data_folder")));
        assert!(inherited_setting(OsStr::new(
            "WebView2_Additional_Browser_Arguments"
        )));
    }

    #[test]
    fn the_webview2_variables_leave_the_environment_and_the_rest_stay() {
        // Changing the environment from a test is sound here, and only here: on
        // Windows `std::env` calls `GetEnvironmentVariableW` and
        // `SetEnvironmentVariableW`, which serialise on the process's own lock,
        // and this module exists only on Windows. Names of their own, so no
        // other test reads them.
        let gone = "WEBVIEW2_TPDF_TEST_ONLY";
        let lower = "webview2_tpdf_test_lower";
        let kept = "TPDF_WEBVIEW2_TEST_KEPT";
        std::env::set_var(gone, "1");
        std::env::set_var(lower, "1");
        std::env::set_var(kept, "1");
        assert!(
            std::env::var_os(gone).is_some(),
            "control: the variable was set"
        );
        // SAFETY: see above; nothing in this crate holds a pointer into the
        // environment across this call.
        unsafe { remove_inherited() };
        assert_eq!(std::env::var_os(gone), None);
        assert_eq!(std::env::var_os(lower), None);
        assert!(std::env::var_os(kept).is_some());
        std::env::remove_var(kept);
    }

    #[test]
    fn other_variables_stay() {
        for name in [
            "COREWEBVIEW2_MAX_INSTANCES",
            "WEBVIEW2",
            "WEBVIEW_USER_DATA_FOLDER",
            "TPDF_LOG_FILE",
            "PATH",
            "",
            "WEBVIEW",
            // A prefix length that ends inside a character.
            "WEBVIEW2\u{e9}X",
        ] {
            assert!(!inherited_setting(OsStr::new(name)), "{name:?}");
        }
    }
}
