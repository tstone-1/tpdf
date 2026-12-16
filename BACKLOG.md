# Backlog

The first section lists agreed work. Completed review recommendations follow.

## Post-quantum key exchange for the network connections

Since 26.12.3 both TLS clients use rustls's `aws-lc-rs` provider: `tsa::install_provider`
runs in `run()` before the updater plugin exists, and the updater installs `ring`'s only when
no default is there. Left:

- the AWS-LC C build proven by the release workflow at the next tag. `ci.yml` builds and
  tests it on all four targets (macOS arm64, Windows x64, Linux x64 and ARM64), green since
  `94847471`; the release builds differ in profile and, on Linux x64, in runner image;
- `ring` out of the tree, which needs an updater that does not ask for its `ring` feature
  (2.14.1 does; 3.0 is alpha). `BUILD.md` step 1 allows a new updater only in a release that
  runs step 12 on it before the tag.

## Inherited WebView2 settings on Windows

A program that opens a document in tpdf passes on its environment, and WebView2 honours
`WEBVIEW2_USER_DATA_FOLDER` over the folder Tauri names (`docs/TRAPS.md`, *A program that
opens a document in tpdf can hand it a WebView2 folder, and then end tpdf's WebView2*).
26.12.5 closes the window when that WebView2 is ended. Left:

- measure whether tpdf honours an inherited `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS`. A
  `--remote-debugging-port` in it would open the page, and through it the Tauri commands, to
  any local process. This is the part with a security cost, and it is unmeasured;
- remove both variables at startup in a normal Windows build, before the web view exists.
  A checks build keeps them: `webview_lost_check.py` and `tabs_check.py` set them on purpose;
- a check that starts tpdf with a foreign folder and holds three things: tpdf's own
  `EBWebView` folder is the one in use, the foreign folder is unchanged, and a `localStorage`
  setting survives a restart. Until then such a session reads default settings and writes
  them into the other program's folder, where a second Tauri app shares the
  `tauri.localhost` origin;
- a folder set by Windows policy is left alone. That is the administrator's decision.

## Window checks on a Windows machine somebody is using

The mark check stops with *The mark check's web view does not have focus* when tpdf's window
is not in the foreground (`docs/TRAPS.md`, *A window check that copies to the clipboard fails
when the window loses focus, and passes run alone*). 26.12.5's 16 of 19 was put down to a
person at the keyboard. On 2026-12-16 the same 16 of 19 came with nobody at TEENYWEENY: the
foreground was the desktop, and Windows' foreground lock kept tpdf's window from taking it.
`mark_check.py` now raises the window itself before the check, and the three phases passed.
A person working at the machine can still take the focus during a phase, and
`run_on_windows.py` sees the session as `Active` either way and goes on. Left:

- read the session's last input time inside the session, and wait or refuse before the
  focus-sensitive phases when it is recent;
- a focus refusal is its own outcome: an exit code and a `[BLOCKED]` line from
  `mark_check.py`, counted apart from failures in `window_checks.py`'s total.

## Reopening after an update on the Mac mini

Since 2026-12-11 `update_check_mac.py` ends 11 of 12 on the Mac mini: the update installs and
*the document is open again* fails (26.12.4, 26.12.5). It passed 12/12 over ssh for every
earlier release, the last one on 2026-12-11. The Mac mini's window checks began failing then
too, and the tagged 26.12.3 tree fails them the same way, so the machine changed. Left:

- re-run the 26.12.2 to 26.12.3 update there; a failure clears the code;
- `document_open()` reports its two halves apart: whether the process holds the file, and
  whether *Close tab* is enabled;
- find what changed on the Mac mini on 2026-12-11, together with the `viewer` phase's wait
  for WebKit's first frame.

## Mutation rows for the WebView2 crash handler

26.12.5 added `src-tauri/src/webview_lost.rs`, and no row in `scripts/mutation_rows/rust/`
aims at it: `mutate_rust.py --since v26.12.4` lists it under *no mutation aims at*. The
module is `#[cfg(windows)]`, so a Mac run cannot reach it even with rows. Left:

- rows for `page_lost`, which decides which `ProcessFailed` kinds close the window, and for
  `EXIT_CODE`, which harnesses read to tell this end from a crash;
- run them with `mutate_rust.py` on TEENYWEENY, and record the result with the next
  release's mutations.

## Review recommendations, 2026-12-12

Value ranks the expected benefit against the work involved, from 5 (highest)
to 1 (lowest). The round numbers identify where each recommendation arose.

### Completed after the review

| Value | Round | Scope | Change and payoff |
|---|---|---|---|
| 5/5 | 2 | Medium | The `diskrequests` gate checks each open-window phase against the driver and the release list. `scripts/window_checks.py --list-separate` names the other probes and their inputs. Interactive signing stays out of unattended runs. |
| 4/5 | 1, 2 | Medium | Typed fixture rows in `src/lib/opencheck/editing.ts` keep the text, geometry and page together. The W3C single-line check now requires an exact match. |
| 3/5 | 2 | Medium | Installed shells exercise the generated completions. Both verify and render must offer `--json`, and only verify may offer `--strict`. |
| 2/5 | 2 | Small | The timestamp and long-term tests share a `NoStore` that fails immediately if either command requests an identity or image. |

### Addressed during the review

| Value | Round | Change |
|---|---|---|
| 5/5 | 1, 2 | Require observable transitions and complete results. The window checks now verify the turn, sidebar transfer, departure and return, both viewer identities, and whole-page text after save or undo. |
| 5/5 | 2 | Verify the private authority's trust standing in both the writing command and the independent reader. Strict verification still has to reject the untrusted timestamp. |
| 5/5 | 2 | Check the entire signing output directory for cancelled writes and staging files, following the recognition check's approach. |
| 4/5 | 1, 2 | Set phase budgets for cold OCR, allow the watchdog to report before parent cleanup and check deadlines and overrides in the launcher tests. |
| 2/5 | 2 | Align launch, wrapping and release-check descriptions with the actual phases. Document the standalone timestamp request in the privacy section. |
