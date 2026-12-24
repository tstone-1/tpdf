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

## Retry an interrupted download in the PDFium build

`download()` in `scripts/build_pdfium.py` makes one attempt. The Windows job of
[2026-12-20](https://github.com/tstone-1/tpdf/actions/runs/50627201201) failed with
`WinError 10054` while fetching the SDK. Add a small, bounded number of attempts, each starting
from an empty file, and test a reset in the middle of a download. A digest mismatch stays fatal
and is not retried.
