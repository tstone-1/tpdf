# Backlog

## If the macOS window check fails again

Before restarting, capture the owners and bounds of the visible windows to
identify anything covering the test window. The same releases passed all 13
checks on 16 December, so collect this evidence only if the failure recurs.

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

- Repeat the two-monitor check on macOS. Move the window back and forth between displays
  of different scale. Check the same lines of text, zoom and sharpness. Windows results
  are in `docs/TRAPS.md` under "An emulated scale factor changes the ratio and tells the page nothing".

## zbus 6 migration

Check tauri-apps/plugins-workspace#3759 at each release. When the single-instance
plugin supports a patched 6.x release (6.10.0 or later), revisit the separate
unmaintained-crate exceptions for `zvariant`, `zbus_names` and `zvariant_derive`.
Keep them while the audit still reports them.
