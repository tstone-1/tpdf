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

## The page stays soft after the scale factor of the screen changes, seen 2026-12-26

The viewer reads the scale factor once, when a document opens (`src/lib/viewer.ts`,
`dpr: window.devicePixelRatio || 1`), and nothing was found that reads it again. With an open
document, a change of the factor from 1 to 2 over the WebView2 debugging port left the page
drawn at factor 1 and stretched, while the toolbar was sharp. Seen on Windows 11 with a checks
build. Not tested: moving the window to a monitor with another scale, and macOS. Left:

- Reproduce it with two monitors of different scale, on Windows and on macOS.
- If it holds, draw the page again when the factor changes (a `matchMedia` listener on
  `resolution`), with a window check that changes the factor and measures the tile size.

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
