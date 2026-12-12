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

## Copy a region on Windows after WebView2 159

On 2026-12-12, cutting 26.12.4, the three *marks on ...* window phases failed on the Windows
build machine in every run: *a region dragged out is copied* read `The region was not copied:
Failed to execute 'write' on 'Clipboard': Write permission denied.` The tagged 26.12.3 tree
failed the same check the same way in a control run, and it had passed 19 of 19 there on
2026-12-11. Between the two, that machine's WebView2 runtime moved from 158.0.4370.61 to
159.0.4402.55 (installed 2026-12-11 19:43). The message is not the *Document is not focused*
of the trap *A window check that copies to the clipboard fails when the window loses focus*,
and running the phases alone did not clear it. Left:

- whether a reader's real drag is still allowed to write, or only the check's synthetic drag
  is refused (`copyRegion` in `App.svelte` starts the write at the drag's end for the
  gesture);
- then either the copy or the check, and a trap entry for whichever it was.

The same day the Mac mini's window checks stopped at the first phase: `viewer_check.py` opened
its document (*document open complete* at about 1.4 s) and then printed nothing until its
840 s limit, twice on the 26.12.4 tree and once on the tagged 26.12.3 tree, which had passed
19 of 19 there on 2026-12-11. The session was not locked and no other tpdf was running; what
stops the page there is not known. That is the shape of the trap *A browser window left
covering the second Mac's screen made the open check hang on every tree*.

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
