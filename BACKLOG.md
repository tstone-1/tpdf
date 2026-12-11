# Backlog

Planned work that is decided in principle and not yet done.

## Post-quantum key exchange for the network connections

Since 26.12.3 both TLS clients use rustls's `aws-lc-rs` provider: `tsa::install_provider`
runs in `run()` before the updater plugin exists, and the updater installs `ring`'s only when
no default is there. Left:

- the AWS-LC C build proven on all four release targets (macOS arm64, Windows x64, Linux x64
  and ARM64) by a green `ci.yml` and the release workflow; only Windows x64 was built locally;
- `ring` out of the tree, which needs an updater that does not ask for its `ring` feature
  (2.14.1 does; 3.0 is alpha). `BUILD.md` step 1 allows a new updater only in a release that
  runs step 12 on it before the tag.

## The descriptor check of `backend-probe` on a document with text, on Windows

`backend-probe testdata/text-heavy.pdf` fails *closing gives back every descriptor opening
took* on the Windows desktop, with PDFium 8195 and 8154 alike (2026-12-10); the 8154 record
of 2026-11-20 had it passing there. It is not a leak: four open/close pairs in one process
read 133, 132, 133, 132 handles after each close, while `vector-heavy.pdf` reads 131 every
time. One handle is present at some settled samples and absent at others when the document
has text, and the check's exact equality reports whichever state the last sample caught.
Wanted: name that handle (its type, and what creates it on an open of a text document),
then either make `settled_descriptors` wait for it or change the code that holds it. Until
then the check is red on this machine for a reason it was not written to find.
