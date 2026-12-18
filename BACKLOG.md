# Backlog

## Post-quantum key exchange for the network connections

Since 26.12.3 both TLS clients use rustls's `aws-lc-rs` provider: `tsa::install_provider`
runs in `run()` before the updater plugin exists, and the updater installs `ring`'s only when
no default is there. Left:

- `ring` out of the tree, which needs an updater that does not ask for its `ring` feature
  (2.14.1 does; 3.0 is alpha). `BUILD.md` step 1 allows a new updater only in a release that
  runs step 12 on it before the tag.

## Mutation rows for the WebView2 crash handler

`scripts/mutation_rows/rust/r15_webview.py` has ten rows for `webview_lost.rs` and
`webview_env.rs`, all Windows-only; on 2026-12-16 the Windows test machine killed all ten
with the test named for each. Left:

- record the result with the next release's mutations.
