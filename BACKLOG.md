# Backlog

Planned work that is decided in principle and not yet done.

## Post-quantum key exchange for the network connections

rustls 0.23.48 (2026-12) deprecated `rustls::crypto::ring::default_provider`: `ring` has no
post-quantum key exchange. tpdf's two TLS clients, the timestamp authority in `tsa.rs` and
the updater through `reqwest`, both use that provider, and `tsa.rs` allows the deprecation
in `ring_provider()` for 26.12.2. The move is to rustls's `aws-lc-rs` provider, for tpdf and
the updater together. It needs, in its own change:

- the licence of `aws-lc-rs` and `aws-lc-sys` checked against the licensing constraint over
  the whole tree (`cargo metadata`), and the notices regenerated;
- a C build of AWS-LC on all four release targets (macOS arm64, Windows x64, Linux x64 and
  ARM64), in CI and in the release workflow;
- the updater's features moved off `ring`, which `BUILD.md` step 1 allows only in a release
  that runs step 12 on the new updater before the tag;
- `docs/THREAT-MODEL.md` §T9 and §T10 read again, since they describe these connections.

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
