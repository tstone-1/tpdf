"""Rust mutation rows: the two Windows modules about WebView2.

`webview_lost.rs` decides which `ProcessFailed` kinds close the window, and the
exit code a harness reads to tell that end from a crash. `webview_env.rs` removes
the `WEBVIEW2_*` variables tpdf would otherwise take from the program that started
it. Both modules are `#[cfg(windows)]`, so every row runs on Windows only.

Added 2026-12-16. One mutation of the same work needs a window and cannot be in
this table, which selects library tests: deleting the `remove_inherited()` call in
`main.rs`. `scripts/webview_env_check.py` on a normal build is what turns red for
it; the result is in `docs/TRAPS.md`, *A program that opens a document in tpdf can
hand it a WebView2 folder, and then end tpdf's WebView2*.
"""

from __future__ import annotations

from .base import Mutation

ROWS = [
    # --- webview_lost: which failures take the page -----------------------------------
    Mutation(
        "webview lost: the browser process ending kept the window",
        "src/webview_lost.rs",
        "    kind == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED\n        || kind",
        "    kind",
        "only_the_browser_and_the_page_renderer_take_the_page",
        only_on="windows",
    ),
    Mutation(
        "webview lost: the page renderer ending kept the window",
        "src/webview_lost.rs",
        "        || kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED\n",
        "\n",
        "only_the_browser_and_the_page_renderer_take_the_page",
        only_on="windows",
    ),
    Mutation(
        "webview lost: every failure closed the window",
        "src/webview_lost.rs",
        "    kind == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED\n        ||",
        "    true ||",
        "only_the_browser_and_the_page_renderer_take_the_page",
        only_on="windows",
    ),
    # --- webview_lost: the exit code a harness reads ----------------------------------
    Mutation(
        "webview lost: exit with the code of an ordinary error",
        "src/webview_lost.rs",
        "pub const EXIT_CODE: i32 = 3;",
        "pub const EXIT_CODE: i32 = 1;",
        "the_exit_code_is_not_one_a_normal_end_or_a_crash_gives",
        only_on="windows",
    ),
    Mutation(
        "webview lost: exit with a code the harness does not read",
        "src/webview_lost.rs",
        "pub const EXIT_CODE: i32 = 3;",
        "pub const EXIT_CODE: i32 = 4;",
        "the_exit_code_is_the_one_the_harness_reads",
        only_on="windows",
    ),
    # --- webview_env: which inherited variables go ------------------------------------
    Mutation(
        "webview env: no variable recognised",
        "src/webview_env.rs",
        "        .is_some_and(|start| start.eq_ignore_ascii_case(PREFIX))",
        "        .is_some_and(|_| false)",
        "every_documented_webview2_variable_is_removed",
        only_on="windows",
    ),
    Mutation(
        "webview env: every variable recognised",
        "src/webview_env.rs",
        "        .is_some_and(|start| start.eq_ignore_ascii_case(PREFIX))",
        "        .is_some_and(|_| true)",
        "other_variables_stay",
        only_on="windows",
    ),
    Mutation(
        "webview env: the prefix compared with its case",
        "src/webview_env.rs",
        "start.eq_ignore_ascii_case(PREFIX)",
        "start == PREFIX",
        "a_name_in_another_case_is_the_same_variable",
        only_on="windows",
    ),
    Mutation(
        "webview env: the prefix without its underscore",
        "src/webview_env.rs",
        'const PREFIX: &str = "WEBVIEW2_";',
        'const PREFIX: &str = "WEBVIEW2";',
        "other_variables_stay",
        only_on="windows",
    ),
    Mutation(
        "webview env: the recognised variables left in place",
        "src/webview_env.rs",
        "        std::env::remove_var(name);\n",
        "        let _ = name;\n",
        "the_webview2_variables_leave_the_environment_and_the_rest_stay",
        only_on="windows",
    ),
]
