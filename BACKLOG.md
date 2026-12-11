# Backlog

Planned work that is decided in principle and not yet done.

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
