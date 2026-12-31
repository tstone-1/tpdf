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

- Drag the window between two monitors of different scale, on Windows and on macOS: the page
  turns sharp by itself, and the zoom and the place stay.

## High priority - patch zbus for the Linux second launch

Both lockfiles still have 5.19.0. The fixes for
[RUSTSEC-2026-0724](https://rustsec.org/advisories/RUSTSEC-2026-0724.html) and
[RUSTSEC-2026-0740](https://rustsec.org/advisories/RUSTSEC-2026-0740.html)
are available together on the 5.x line. A failure to forward PDFs in tpdf has
not been reproduced. Allow 30-60 minutes including checks.

- [ ] Update only `zbus` to 5.19.2 or a later patched 5.x in `src-tauri/Cargo.lock`
  and `src-tauri/fuzz/Cargo.lock`. Use the security update procedure in BUILD.md.
- [ ] Remove the 0724 exception and its comment from `.cargo/audit.toml`.
- [ ] Keep 0740 visible to the audit.
- [ ] Regenerate the notices with `python scripts/third_party_notices.py` and include
  any changes to `THIRD-PARTY-NOTICES.md`.
- [ ] Run `python scripts/check_cargo_audit.py --self-test`, then run the same
  script with both lockfile paths and check the audit workflow.
- [ ] On Linux, open several PDFs in succession through the file manager, including
  paths with spaces and Unicode. Check each document in the existing instance,
  then quit and reopen.

## zbus 6 migration

Check tauri-apps/plugins-workspace#3759 at each release. When the single-instance
plugin supports a patched 6.x release (6.10.0 or later), revisit the separate
unmaintained-crate exceptions for `zvariant`, `zbus_names` and `zvariant_derive`.
Keep them while the audit still reports them.
