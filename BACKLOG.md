# Backlog

## Post-quantum key exchange for the network connections

Since 26.12.3 both TLS clients use rustls's `aws-lc-rs` provider: `tsa::install_provider`
runs in `run()` before the updater plugin exists, and the updater installs `ring`'s only when
no default is there. Left:

- `ring` out of the tree, which needs an updater that does not ask for its `ring` feature
  (2.14.1 does; 3.0 is alpha). `BUILD.md` step 1 allows a new updater only in a release that
  runs step 12 on it before the tag.

## The page after a move between two monitors of different scale, open since 26.12.8

The viewer follows the scale factor since 26.12.8 (`src/lib/screenscale.ts`), and
`scripts/scale_check.py` holds the pixels on Windows while the scale of the one monitor changes
through 100, 125, 150 and 175 %. Left:

- Drag the window between two monitors of different scale, on Windows and on macOS: the page
  turns sharp by itself, and the zoom and the place stay.
