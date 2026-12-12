# Backlog

The first section lists agreed work. Review proposals below await a decision.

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

## Review recommendations, 2026-12-12

Value ranks the expected benefit against the work involved, from 5 (highest)
to 1 (lowest). The round numbers identify where each recommendation arose.
Completed changes are listed separately to keep the open list actionable.

### For decision

| Value | Round | Scope | Recommendation and payoff |
|---|---|---|---|
| 5/5 | 2 | Medium | Classify each window phase as part of the release run or a separate probe. Check the classification against the dispatcher and `scripts/window_checks.py`. Give each separate probe a reason and fixture requirement. This catches omissions without starting interactive signing on an unattended run. |
| 4/5 | 1, 2 | Medium | Put the text-edit page, source, replacement, nearby text and geometry together in typed rows in `src/lib/opencheck/editing.ts`. Keep special actions explicit. Adding a fixture currently requires tracing several independent chains of conditions. |
| 3/5 | 2 | Medium | Exercise generated completions in installed shells alongside the Bash probe in `src-tauri/src/cli/completions.rs`. Start with a shared option on two commands. Checking registry rows alone cannot tell whether the shell offers the option. |
| 2/5 | 2 | Small | Share the two test-only `NoStore` implementations in the timestamp and long-term CLI tests. Fail immediately on unexpected identity or image access. Keep the two command adapters separate. |

### Addressed during the review

| Value | Round | Change |
|---|---|---|
| 5/5 | 1, 2 | Require observable transitions and complete results. The window checks now verify the turn, sidebar transfer, departure and return, both viewer identities, and whole-page text after save or undo. |
| 5/5 | 2 | Verify the private authority's trust standing in both the writing command and the independent reader. Strict verification still has to reject the untrusted timestamp. |
| 5/5 | 2 | Check the entire signing output directory for cancelled writes and staging files, following the recognition check's approach. |
| 4/5 | 1, 2 | Set phase budgets for cold OCR, allow the watchdog to report before parent cleanup and check deadlines and overrides in the launcher tests. |
| 2/5 | 2 | Align launch, wrapping and release-check descriptions with the actual phases. Document the standalone timestamp request in the privacy section. |
