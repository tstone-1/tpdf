# Backlog

## Post-quantum key exchange for the network connections

Since 26.12.3 both TLS clients use rustls's `aws-lc-rs` provider: `tsa::install_provider`
runs in `run()` before the updater plugin exists, and the updater installs `ring`'s only when
no default is there. Left:

- `ring` out of the tree, which needs an updater that does not ask for its `ring` feature
  (2.14.1 does; 3.0 is alpha). `BUILD.md` step 1 allows a new updater only in a release that
  runs step 12 on it before the tag.

## Session save on Windows gives up while another thread reads the file

`Session::save` replaces the session file with tempfile's `persist` and retries OS errors 5
and 32 for about 126 ms in total. On Windows `persist` can be refused for longer than that
while another thread has the file open: 625 ms was measured in another application. That save
is then lost and the previous session file stays whole.
`concurrent_saves_publish_complete_records` failed once this way during the 26.12.6 release.
`window_placement.rs` uses `persist` too, without a retry. Left:

- Replace through `std::fs::rename`, which was refused 0 times in the same measurement, and
  keep the retry as a second layer.
- First make every reader of the session file treat NotFound on a file that should exist as
  "try again later". A reader can get it while the rename runs, and a session read as empty
  and then saved would overwrite the stored one.
- Prove it on Windows with 1000 or more runs of the test, and a control with `persist` put
  back that must fail.
