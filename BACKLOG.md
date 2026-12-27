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

## The screenshots check reports five covered passages on Windows, seen 2026-12-26

On Windows 11 the screenshots check printed
`[FAIL] the sample letter's four covered passages are listed 5` in three runs of a checks build,
at scale factor 1 and 2, so `scripts/screenshots.py` probably exits 1 there. The cause was not
looked for: either the sample letter has five passages on Windows, or the check counts one
twice. Left:

- Run `scripts/screenshots.py` on Windows with `--out` and read which five passages are listed.
- The script copies the screen on Windows, so its pictures are only as sharp as the monitor.
  A capture over the debugging port (`Page.captureScreenshot` with a device scale factor) gave
  2656 px wide pictures without a visible window; it also overwrites `testdata/demo.pdf`.
