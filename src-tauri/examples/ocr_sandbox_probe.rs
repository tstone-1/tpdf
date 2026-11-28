//! What is left of a process once the OCR profile is in force?
//!
//! ```text
//! cargo run --release --manifest-path src-tauri/Cargo.toml --example ocr-sandbox-probe -- \
//!     testdata/text-base14.pdf --lib vendor/pdfium/lib
//! ```
//!
//! The original comparison on 2026-07-31 motivated a separate OCR profile. This
//! probe measures the shipped profiles, including file writes and network access.
//! See `docs/build/running.md` for subsequent measurements on macOS.
//!
//! Three rungs, each in a re-exec'd child that renders a page **before** the profile comes
//! down --- the parser worker maps PDFium first too, and sandboxing before the render would
//! measure a different program. Each then tries three things and prints what happened:
//!
//! | rung | writes a file | reaches the listener | runs Vision |
//! |---|---|---|---|
//! | `bare` --- the control | must succeed | must succeed | must read |
//! | `ocr` --- `OCR_SANDBOX_PROFILE` | must be denied | must be denied | must still read |
//! | `parser` --- the render worker's | --- | --- | must **not** read |
//!
//! **The control rung is what makes the other two mean anything.** A machine where nothing
//! works reports a perfectly contained ladder, and a `ConnectionRefused` reads exactly like a
//! sandbox denial --- which is why the parent holds a real listener open and passes its port,
//! so that an unsandboxed rung connects rather than being refused.
//!
//! **Each rung also gets a home of its own that nothing has used** (`CFFIXED_USER_HOME`), and
//! the `ocr` rung crosses the boundary through `ocr_worker::enter_boundary`, the worker's own
//! function. Without the first, the `bare` rung filled Vision's on-disk model cache and the
//! `ocr` rung read a page on macOS 27 that every real worker failed on; without the second, the
//! probe measured its own copy of the worker's order. `docs/TRAPS.md` has both.

// Other platforms build a diagnostic entry point and exit with usage status 2.
#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("ocr-sandbox-probe measures the macOS sandbox profiles; macOS only");
    std::process::exit(2);
}

#[cfg(target_os = "macos")]
fn main() {
    imp::main();
}

#[cfg(target_os = "macos")]
#[path = "../src/probes/ocr_sandbox_probe.rs"]
mod imp;
