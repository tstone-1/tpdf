# Backlog

## Post-quantum key exchange for the network connections

Since 26.12.3 both TLS clients use rustls's `aws-lc-rs` provider: `tsa::install_provider`
runs in `run()` before the updater plugin exists, and the updater installs `ring`'s only when
no default is there. Left:

- `ring` out of the tree, which needs an updater that does not ask for its `ring` feature
  (2.14.1 does; 3.0 is alpha). `BUILD.md` step 1 allows a new updater only in a release that
  runs step 12 on it before the tag.

## Screen-reader check of the redaction report, open since 26.12.6

26.12.6 reworded the report after a redaction that is not verified, and no screen reader has
read it: the NVDA walk stopped before its first page announcement in three runs, on 26.12.5
too, each time with the desktop in use, and VoiceOver was not run
(`docs/build/release-records.md`). Left:

- Run `--nvda` on a free desktop, with 26.12.5 as the control, and `--voiceover` on a Mac
  (`BUILD.md` has both commands).
- Hear the report itself with both, which neither walk opens today: the verdict is announced,
  and each finding and each recovery action is read once. `src/lib/redactreview.test.ts`
  checks the text only.

## The page after a move between two monitors of different scale, open since 26.12.8

The viewer follows the scale factor since 26.12.8 (`src/lib/screenscale.ts`), and
`scripts/scale_check.py` holds the pixels on Windows while the scale of the one monitor changes
through 100, 125, 150 and 175 %. Left:

- Drag the window between two monitors of different scale, on Windows and on macOS: the page
  turns sharp by itself, and the zoom and the place stay.

## The screenshots script on Windows is only as sharp as the monitor

`scripts/screenshots.py` copies the screen on Windows. A capture over the debugging port
(`Page.captureScreenshot` with a device scale factor) gave 2656 px wide pictures without a
visible window (2026-12-26). The script also overwrites `testdata/demo.pdf`. Left:

- Decide whether the Windows pictures need that capture; the README's are the macOS ones.
