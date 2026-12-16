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

## Reopening after an update on the Mac signing host

From 2026-12-12 to 2026-12-14 `update_check_mac.py` ended 11 of 12 on the Mac signing host:
the update installed and *the document is open again* failed (26.12.4, 26.12.5). The window
checks there failed in the same days, on the tagged 26.12.3 tree too. The check now prints
the two halves apart, *the new process holds the document* and *the new process offers
Close tab*, so it has 13 checks; `--control no-press` still fails exactly its 8 aimed checks.

Measured on 2026-12-16 on that host, over ssh, with the same release images:

- 26.12.2 to 26.12.5 passed 13 of 13, the first launch offered the update. 26.12.2 to
  26.12.3 cannot be run any more: the script and the old copy both read the newest
  `latest.json`, so the old copy is always offered the latest release;
- 26.12.4 to 26.12.5, the pair that failed on 2026-12-14, passed 13 of 13;
- so the same binaries that failed now pass: the code is cleared, the machine was the cause.

What changed on the host. macOS 27.3 was installed on 2026-12-14 with a restart at 21:40,
after the failing runs; the session that failed had been logged in since 2026-11-15. The
26.12.3 check passed 12 of 12 on 2026-12-11 around 19:00, after that day's Homebrew upgrade
(14:20, Python 3.15.2 to 3.15.3 among others) and a reinstall of the remote-desktop agent
(14:25), so neither alone explains it. Between that pass and the first failing run on
2026-12-12 around 19:40, the power log shows Chrome capturing the screen twice (21:35,
21:55), a Universal Control connection (22:30), a remote-desktop session (2026-12-12
15:13 to 15:15) and a LaunchAgent written at 15:07. The display never slept, the screen saver
is off (`idleTime 0`) and the session is unlocked. What occluded the page is not known: no
window list from the failing days survives. On 2026-12-16 the window checks passed 19 of 19
there as well, so the cause is recorded as state of the long-running login session that the
restart cleared. `update_check_mac.py` now hides every visible app for the run, as
`run_on_mac.py` does, and shows each again afterwards; the 26.12.4 to 26.12.5 run with it
passed 13 of 13 and left the same six apps visible. Left:

- when a reopen or a window check fails there again, list every on-screen window with its
  owner and bounds (`CGWindowListCopyWindowInfo`, which includes agents that are not
  visible apps) before anything else is restarted.

## Mutation rows for the WebView2 crash handler

`scripts/mutation_rows/rust/r15_webview.py` has ten rows for `webview_lost.rs` and
`webview_env.rs`, all Windows-only; on 2026-12-16 the Windows test machine killed all ten
with the test named for each. Left:

- record the result with the next release's mutations.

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
