//! `tpdf` on the command line: sign, verify, list signing identities, describe
//! a document, read its text, list its form fields and fill them, and redact.
//!
//! ## The same security model as the application, not a lighter one
//!
//! This is the application's signing and verifying with the window taken away,
//! and each half keeps the authority it has there and nothing more:
//!
//! - **The document is parsed only in a worker**, spawned by
//!   [`crate::save::InWorker`] exactly as the application spawns the one that
//!   reads a signed file back: this executable re-exec'd with
//!   `worker::WORKER_ARGV`, sandboxed by `sandbox_init` on macOS and contained by
//!   a low-integrity token in a job object on Windows. So this binary is also
//!   the worker, which is why [`main`] answers that marker before anything else
//!   --- `docs/TRAPS.md`, *A probe that spawns a worker is also the worker*.
//!   Nothing in this process maps PDFium or hands a document to `lopdf`.
//! - **The key never leaves the OS.** Signing is `sign_cms::finish` over a
//!   [`sign_cms::Key`](crate::sign_cms::Key) the OS store holds (`keystore.rs`),
//!   and the prompt the OS may show --- keychain access, a smart card's PIN ---
//!   is the only interaction there is. Unattended use relies on the reader
//!   having answered macOS's prompt with *Always Allow*; nothing here works
//!   around what the OS decides.
//! - **Every signed file goes through the application's writer**
//!   (`save::write_signed`), after `sign_cms::finish` has refused anything
//!   `integrity::check` does not call intact, and a fresh worker then reads the
//!   written file back; success is reported only when it finds the new
//!   signature intact. A filled file is written by the application's save
//!   (`save::write_copy`) and read back the same way (`cli/fill.rs`).
//!
//! ## Adding a command
//!
//! One module and one line. A command is a type that implements
//! [`Subcommand`], parsed by a function the module registers as a
//! [`Registered`] --- its name, its usage lines and its summary --- and the
//! registration is appended to [`COMMANDS`], which is all the dispatch, the
//! usage text and `help` read. What the modules share lives here and is not to
//! be restated in one: [`Env`] (the key store, the library directory and the
//! clock), [`Env::worker`] (a document is parsed only through it), [`opened`]
//! (the input's handle and length), [`say`] and [`json`] (one write each), and
//! [`Exit`] and [`Failure`] (the exit-code contract). `identities.rs` is the
//! smallest example; `sign.rs` the largest. A command that writes a copy of a
//! document hands its writer and its read-back to `pages::publish_copy`, which
//! is the order they are run in and the only place it is written. Plain output
//! that quotes the document goes through [`say`], or [`printable`] when a
//! command writes several lines at once.
//!
//! ## Exit codes
//!
//! [`Exit`] is the list of record, and `README.md` repeats it for readers:
//! 0 done; 1 the command ran and its answer is not the plain one: `verify
//! --strict` found a document with no signature or one that is not intact and
//! trusted, `redact` wrote a copy it could not prove clean, `sign` wrote a copy
//! whose new signature was not checked again, `hidden` found text a page does
//! not show, `search` found nothing, `compare` found the words differ or left
//! some uncompared, or `comments` could not read every annotation in full; 2
//! the command line is malformed; 3 tpdf refused (the identity, the document,
//! the output) or the OS did; 4 tpdf itself failed. Errors go to stderr, one
//! sentence each. With `--json`, stdout carries exactly one JSON document
//! whatever the exit code: the command's report, or, when the command failed
//! before writing one, a `report::Failed` naming the error (`verify` writes its
//! report on 3 and 4 too, since other documents in the same run may have been
//! read). Two refusals come before the command line is read and write no JSON:
//! an argument that is not valid Unicode (exit 2) and an executable whose
//! install location cannot be worked out (exit 4), both in [`main`].
//!
//! A report that could not be written to stdout is not a finished command: the
//! process ends 3, as for any output the OS refused, with one line on stderr.
//! A reader that closed the pipe early (`| head`) is the exception, and ends
//! the run quietly with the command's own exit code ([`run`]).

mod addtext;
pub mod args;
mod compare;
pub mod completions;
mod compress;
mod edit;
pub mod explorer;
pub mod fields;
pub mod fill;
mod form;
mod hidden;
pub mod identities;
mod images;
pub mod info;
pub mod long_term;
mod ocr;
mod pages;
pub mod path;
mod print;
mod protect;
pub mod redact;
pub mod regions;
mod render;
pub mod report;
pub mod search;
pub mod sign;
pub mod text;
mod timestamp;
pub mod verify;
// The sentences are the window's too (`longterm` refuses in them), so the
// module lives at the crate root and is named here for the commands.
pub use crate::words;

use std::io::Write;
use std::path::{Path, PathBuf};

use crate::save::InWorker;
use crate::save_outside::Declined;
use crate::sign_cms::Key;

/// The application's identifier, which names the saved signature image's
/// store. `tauri.conf.json`'s `identifier`; a test holds the two equal.
pub const IDENTIFIER: &str = "com.timostein.tpdf";

/// How the process ends. The numbers are the stable contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Exit {
    /// Done.
    Ok = 0,
    /// `verify --strict`: a document with no signature, or a signature that is
    /// not both intact and trusted. `redact`: the copy was written and could
    /// not be proved clean; the file is kept and every reason is reported.
    /// `hidden`: text was found that a page does not show. `sign`: the copy
    /// was written and its new signature, intact when it was made, was not
    /// checked again in the file because the document's signatures together
    /// are past the hashing budget. `search`: every document was read and
    /// nothing matched. `compare`: the words differ, or words beside a page
    /// with no text on the other side were not compared. `comments`: some
    /// annotations could not be read in full.
    ///
    /// The module's *Exit codes* and [`usage`] say the same list; a test holds
    /// the three to the same commands.
    Strict = 1,
    /// The command line is malformed.
    Usage = 2,
    /// tpdf, or the OS, refused: an identity that is unknown, ambiguous or
    /// cannot sign; a document that cannot be signed or read; an output that
    /// already exists; a key the OS would not use; a report the OS would not
    /// let it write to standard output; for `compare`, a document with no
    /// text on any page.
    Refused = 3,
    /// tpdf's own failure: a worker that died or did not answer, a store that
    /// could not be searched, a written file whose read-back disagreed.
    Internal = 4,
}

impl Exit {
    /// The process exit code.
    #[must_use]
    pub fn code(self) -> i32 {
        self as i32
    }
}

/// A command that did not finish, and how the process should end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    /// The exit code.
    pub exit: Exit,
    /// One sentence for stderr.
    pub message: String,
}

impl Failure {
    fn new(exit: Exit, message: impl Into<String>) -> Self {
        Failure {
            exit,
            message: message.into(),
        }
    }
}

impl From<Declined> for Failure {
    fn from(declined: Declined) -> Self {
        match declined {
            Declined::Refused(why) | Declined::Locked(why) => Failure::new(Exit::Refused, why),
            Declined::Failed(why) => Failure::new(Exit::Internal, why),
        }
    }
}

/// A certificate with a key behind it, as a [`Store`] lists it.
pub struct Held {
    /// The certificate, DER.
    pub certificate: Vec<u8>,
    /// What the OS chain API returned above it, DER.
    pub chain: Vec<Vec<u8>>,
    /// A registered file containing this key, when signing reads one.
    pub key_file: Option<std::path::PathBuf>,
    /// Asks whoever holds the key to sign one digest.
    pub key: Box<dyn Key>,
}

/// Where identities and the saved signature image come from.
///
/// **The seam the tests sign through**, and the only one: [`OsStore`] is the
/// shipped implementation and asks the keychain or the certificate store; a
/// test supplies synthetic identities with software or ephemeral native keys,
/// and never touches either store. Everything else --- the workers, the writer, the read-back
/// --- is the path a reader's command takes.
pub trait Store {
    /// Every certificate with a key behind it, unfiltered.
    ///
    /// # Errors
    ///
    /// The store could not be searched.
    fn identities(&self) -> Result<Vec<Held>, String>;

    /// The reader's saved visual signature, when one is saved.
    ///
    /// # Errors
    ///
    /// The protected store could not be read.
    fn saved_image(&self) -> Result<Option<crate::signature::Image>, String>;
}

/// The reader's own OS store: `keystore.rs` and `signature_store.rs`.
pub struct OsStore;

impl Store for OsStore {
    fn identities(&self) -> Result<Vec<Held>, String> {
        Ok(crate::keystore::identities()?
            .into_iter()
            .map(|identity| Held {
                certificate: identity.certificate.clone(),
                chain: identity.chain.clone(),
                key_file: identity.key_file().map(std::path::Path::to_owned),
                key: Box::new(identity),
            })
            .collect())
    }

    fn saved_image(&self) -> Result<Option<crate::signature::Image>, String> {
        // The store the application writes (`commands::session::signature_store`):
        // the Keychain item `<identifier>.signature` on macOS, DPAPI ciphertext in
        // the application's local data directory on Windows.
        let service = format!("{IDENTIFIER}.signature");
        let path = local_data_dir()
            .unwrap_or_default()
            .join(IDENTIFIER)
            .join("signature.bin");
        crate::signature_store::perform(&service, &path, crate::signature_store::Action::Load)
    }
}

/// `%LOCALAPPDATA%` on Windows, which Tauri's `app_local_data_dir` is under.
/// Unused on macOS, where the image is a Keychain item and has no path.
fn local_data_dir() -> Option<PathBuf> {
    if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("HOME").map(|home| PathBuf::from(home).join("Library/Application Support"))
    }
}

/// What a run needs from outside the command line.
pub struct Env<'a> {
    /// Identities and the saved image.
    pub store: &'a dyn Store,
    /// Where `libpdfium` is, for the workers.
    pub library_dir: PathBuf,
    /// Seconds since the epoch: the signing time, and the moment a
    /// certificate's validity is judged at.
    pub now: u64,
    /// The name the program was run as, for the usage text.
    pub program: String,
    /// The roots a timestamp authority's chain must end at before `sign
    /// --long-term` fetches anything for it: `Anchors::System` in the tool,
    /// a test's own roots in a test, so no test touches the reader's store.
    pub anchors: crate::trust::Anchors<'a>,
}

/// Where the application's resources are, from where this executable sits.
///
/// The bundle's layout, not a search: `tpdf.app/Contents/MacOS/tpdf-cli` beside
/// `Contents/Resources` on macOS, the install directory itself on Windows, and
/// on Linux [`linux_resources`], which is where Tauri's resource directory is
/// on each. The executable path is canonicalised first, because on macOS the
/// tool is reached through the link in `/usr/local/bin` and `current_exe`
/// answers with the path it was run by.
#[must_use]
pub fn resource_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
    let dir = exe.parent()?;
    if cfg!(target_os = "macos") {
        Some(dir.parent()?.join("Resources"))
    } else if cfg!(target_os = "linux") {
        Some(linux_resources(dir))
    } else {
        Some(dir.to_path_buf())
    }
}

/// Tauri's Linux resource directory for an executable in `exe_dir`:
/// `../lib/tpdf` when it exists, which is where the deb (`/usr/bin` and
/// `/usr/lib/tpdf`) and the AppImage (`$APPDIR/usr/...`) put the resources,
/// and otherwise the folder itself, as for a checks build in `target/release`.
///
/// Until 2026-10-14 the folder itself was all there was, and the deb's
/// `/usr/bin/tpdf-cli` looked for `/usr/bin/libpdfium.so`, so the installed
/// tool could read no document.
#[must_use]
pub fn linux_resources(exe_dir: &Path) -> PathBuf {
    let bundled = exe_dir.join("../lib/tpdf");
    bundled
        .canonicalize()
        .unwrap_or_else(|_| exe_dir.to_path_buf())
}

/// The command-line tool's `main`. Returns the process exit code.
#[must_use]
pub fn main() -> i32 {
    let argv: Vec<String> = match std::env::args_os()
        .map(|arg| arg.into_string())
        .collect::<Result<Vec<_>, _>>()
    {
        Ok(argv) => argv,
        Err(arg) => {
            let _ = writeln!(
                std::io::stderr(),
                "tpdf: an argument is not valid Unicode ({arg:?}), and tpdf reads paths as text"
            );
            return Exit::Usage.code();
        }
    };
    // Before anything else: this process may be one of its own workers. It
    // never returns from here. The OCR worker first, as `lib.rs`'s `run` orders
    // them: `redact`'s gate spawns one, and a child that found no marker here
    // would fall into this parser and exit --- `ocr_worker::child_main_if_asked`
    // records the day that read as an engine that crashed.
    crate::ocr_worker::child_main_if_asked(&argv);
    if crate::worker::asks_for_the_worker(&argv) {
        crate::worker_child::main(&argv);
    }
    let program = argv
        .first()
        .and_then(|p| Path::new(p).file_stem())
        .map_or_else(|| "tpdf".to_string(), |s| s.to_string_lossy().into_owned());
    // Where the engine is, from where this executable sits, or nowhere. The
    // shared search answers `.` when it is given no resource directory, and a
    // worker would then load a `libpdfium` from whatever directory the tool was
    // started in --- for a command-line tool, the reader's own folder, which may
    // be a download directory (release audit, 2026-09-27). `current_exe`
    // failing is rare; searching the working directory when it does is not an
    // answer this tool gives.
    let Some(resources) = resource_dir() else {
        let _ = writeln!(
            std::io::stderr(),
            "tpdf: could not work out where tpdf is installed, so it will not look for its engine anywhere else"
        );
        return Exit::Internal.code();
    };
    // Linux signs through PKCS#11, where tpdf asks for a token's PIN itself.
    #[cfg(target_os = "linux")]
    crate::pin_prompt::install_terminal();
    let env = Env {
        store: &OsStore,
        library_dir: crate::library_dir_among(Some(resources)),
        now: now(),
        program,
        anchors: crate::trust::Anchors::System,
    };
    let stdout = std::io::stdout();
    // Stderr unlocked, so it is taken per write. Held for the whole command, as
    // it was until 2026-10-15, it deadlocked the first `diag::note` made from
    // another thread: on Linux the pool's prewarm thread notes the Landlock
    // version before the first worker, waited on this lock for ever, and every
    // command that opened a document through the pool hung until its 120 s
    // deadline. `docs/TRAPS.md` has the entry.
    run(&argv[1..], &env, &mut stdout.lock(), &mut std::io::stderr())
}

/// Seconds since the epoch, now.
fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Runs one command line, writing to `out` and `err`. Returns the exit code.
pub fn run(args: &[String], env: &Env<'_>, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let wants_json = args::wants_json(args);
    let mut output = Counted {
        inner: out,
        bytes: 0,
        failed: None,
    };
    let code = run_counted(args, env, &mut output, err, wants_json);
    let _ = output.flush();
    match output.failed {
        None => code,
        // The reader stopped reading (`tpdf text a.pdf | head`): what it took
        // is what it asked for, and a line on stderr would only be noise in a
        // pipeline that is working as written.
        Some(e) if e.kind() == std::io::ErrorKind::BrokenPipe => code,
        // A run that already failed keeps its own code and its own sentence.
        Some(_) if code > Exit::Strict.code() => code,
        // The report did not reach its reader: a full disk under `> out.txt`,
        // a closed console. Exit 0 would say the file holds the answer, so it
        // ends as any output the OS refused does.
        Some(e) => {
            say(
                err,
                &format!(
                    "{}: the report could not be written to standard output: {e}",
                    env.program
                ),
            );
            Exit::Refused.code()
        }
    }
}

/// [`run`], writing through the [`Counted`] that remembers a failed write.
fn run_counted(
    args: &[String],
    env: &Env<'_>,
    out: &mut Counted<'_>,
    err: &mut dyn Write,
    wants_json: bool,
) -> i32 {
    let line = match args::parse(args) {
        Ok(line) => line,
        Err(why) => {
            if wants_json {
                failure_json(out, args, &Failure::new(Exit::Usage, &why));
            }
            say(err, &format!("{}: {why}", env.program));
            say(
                err,
                &format!(
                    "Run `{0} help` for the commands, or `{0} help <command>` for one.",
                    env.program
                ),
            );
            return Exit::Usage.code();
        }
    };
    let result = match line {
        args::Line::Help => {
            if wants_json {
                json(
                    out,
                    &report::Help {
                        schema: report::SCHEMA,
                        command: "help".into(),
                        version: env!("CARGO_PKG_VERSION").into(),
                        commands: COMMANDS
                            .iter()
                            .map(|c| report::Command {
                                name: c.name.into(),
                                usage: c.usage.into(),
                                summary: c.summary.into(),
                            })
                            .collect(),
                    },
                );
            } else {
                say(out, &usage(&env.program));
            }
            Ok(Exit::Ok)
        }
        args::Line::HelpFor(command) => {
            if wants_json {
                json(
                    out,
                    &report::Help {
                        schema: report::SCHEMA,
                        command: "help".into(),
                        version: env!("CARGO_PKG_VERSION").into(),
                        commands: vec![report::Command {
                            name: command.name.into(),
                            usage: command.usage.into(),
                            summary: command.summary.into(),
                        }],
                    },
                );
            } else {
                say(out, &usage_for(&env.program, command));
            }
            Ok(Exit::Ok)
        }
        args::Line::Version => {
            say(out, &format!("tpdf {}", env!("CARGO_PKG_VERSION")));
            Ok(Exit::Ok)
        }
        args::Line::Run(command) => command.run(env, out, err),
    };
    match result {
        Ok(exit) => exit.code(),
        Err(failure) => {
            // Some commands already returned a detailed report (including fill's
            // field errors). Never append a second JSON document to that report.
            if wants_json && out.bytes == 0 {
                failure_json(out, args, &failure);
            }
            say(err, &format!("{}: {}", env.program, failure.message));
            failure.exit.code()
        }
    }
}

/// Standard output as every command writes it: how much was written, and the
/// first write that failed.
///
/// **The failure is kept here, not at each write.** A command writes its
/// report through [`say`], [`json`] or straight to `out`, and a write that
/// fails half way through a report leaves nothing more worth writing; what has
/// to happen is that the run does not then end 0. Holding the first error where
/// every write passes, rather than in each command, is what makes that true of
/// a command added later too.
struct Counted<'a> {
    inner: &'a mut dyn Write,
    bytes: usize,
    failed: Option<std::io::Error>,
}

impl Counted<'_> {
    /// `result`, with its error kept as the first failure if there was none.
    fn noted<T>(&mut self, result: std::io::Result<T>) -> std::io::Result<T> {
        if let Err(e) = &result {
            // Interrupted is asked again by `write_all`, and is no failure.
            if self.failed.is_none() && e.kind() != std::io::ErrorKind::Interrupted {
                self.failed = Some(std::io::Error::new(e.kind(), e.to_string()));
            }
        }
        result
    }
}

impl Write for Counted<'_> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let written = self.inner.write(bytes);
        let n = self.noted(written)?;
        self.bytes += n;
        Ok(n)
    }

    /// The standard loop, with a write that takes nothing kept as a failure
    /// too: `Write::write_all` makes that error itself, past [`Counted::write`].
    fn write_all(&mut self, mut bytes: &[u8]) -> std::io::Result<()> {
        while !bytes.is_empty() {
            match self.write(bytes) {
                Ok(0) => {
                    return self.noted(Err(std::io::Error::from(std::io::ErrorKind::WriteZero)));
                }
                Ok(n) => bytes = &bytes[n..],
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        let flushed = self.inner.flush();
        self.noted(flushed)
    }
}

fn failure_json(out: &mut dyn Write, args: &[String], failure: &Failure) {
    json(
        out,
        &report::Failed {
            schema: report::SCHEMA,
            command: args.first().cloned().unwrap_or_default(),
            error: report::CommandError::from_failure(failure),
        },
    );
}

/// One command: what it was asked, and how it runs.
///
/// `Debug` so a parsed line can be shown in a test's failure message.
pub trait Subcommand: std::fmt::Debug {
    /// Runs it. Errors go back as a [`Failure`], which [`run`] prints and
    /// turns into the exit code; a command that has a result and a non-zero
    /// exit code at once (`verify --strict`) returns `Ok` with that code.
    ///
    /// # Errors
    ///
    /// Why the command did not finish, and the exit code that says so.
    fn run(&self, env: &Env<'_>, out: &mut dyn Write, err: &mut dyn Write)
        -> Result<Exit, Failure>;
}

/// A command as the dispatch, the usage text and `help` know it.
#[derive(Debug)]
pub struct Registered {
    /// The word that selects it.
    pub name: &'static str,
    /// Its synopsis after the program's name; later lines indented eight spaces.
    pub usage: &'static str,
    /// What it does, for `help`; later lines indented twelve spaces.
    pub summary: &'static str,
    /// Reads the arguments after the name. A refusal is exit code 2.
    pub parse: Parser,
}

/// A command's parser, as [`Registered`] holds it.
pub type Parser = fn(&[String]) -> Result<Box<dyn Subcommand>, String>;

/// Every command, in the order `help` lists them. Adding one is a module and a
/// line here.
pub const COMMANDS: &[Registered] = &[
    sign::COMMAND,
    verify::COMMAND,
    identities::COMMAND,
    info::COMMAND,
    text::COMMAND,
    search::COMMAND,
    compare::COMMAND,
    fields::COMMAND,
    fill::COMMAND,
    redact::COMMAND,
    pages::MERGE,
    pages::EXTRACT,
    pages::SPLIT,
    pages::ROTATE,
    pages::REVERSE,
    pages::CROP,
    edit::COMMAND,
    edit::COMMENTS,
    edit::TEXT_RUNS,
    render::COMMAND,
    print::COMMAND,
    ocr::COMMAND,
    compress::COMPRESS,
    form::COMMAND,
    protect::PROTECT,
    protect::UNPROTECT,
    addtext::PAGE_NUMBERS,
    addtext::WATERMARK,
    images::COMMAND,
    hidden::COMMAND,
    long_term::COMMAND,
    timestamp::COMMAND,
    path::COMMAND,
    explorer::COMMAND,
    completions::COMMAND,
];

impl Env<'_> {
    /// The worker every document is parsed in: `save::InWorker`, spawned as
    /// the application spawns it. **The only route to a document's contents**
    /// a command has --- a command that parsed one itself would be the defect
    /// this module's note is about.
    #[must_use]
    pub fn worker(&self) -> InWorker {
        InWorker::at(self.library_dir.clone())
    }
}

/// One line, written whole: `docs/TRAPS.md`, *`eprintln!` is not one write* ---
/// every worker shares this process's stderr.
///
/// Through [`printable`], because a line may quote the document: a title, a
/// field's name, a comment, the text of a run, a file's name. [`json`] writes
/// through here too and is not changed by it, since [`ascii_json`] leaves no
/// character outside ASCII and `serde_json` escapes every control character
/// inside a string.
///
/// The write's result is not returned: standard output is a [`Counted`], which
/// keeps the first failure for [`run`] to end the run by, and a line to stderr
/// that fails has nowhere left to say so.
fn say(to: &mut dyn Write, line: &str) {
    let line = printable(line);
    let mut text = String::with_capacity(line.len() + 1);
    text.push_str(&line);
    text.push('\n');
    let _ = to.write_all(text.as_bytes());
    let _ = to.flush();
}

/// `text` with every character a terminal acts on rather than shows replaced
/// by U+FFFD: the C0 controls but the newline and the tab, DEL, and the C1
/// controls U+0080 to U+009F.
///
/// A document chooses its own strings, and a text string stored as UTF-16 can
/// hold U+001B or U+009B, which begin the sequences that move a terminal's
/// cursor, retitle its window or rewrite what is already on the screen. Plain
/// output is read on a terminal; `--json` is not touched, and carries the
/// string as it is in the file, escaped.
pub(crate) fn printable(text: &str) -> std::borrow::Cow<'_, str> {
    // `char::is_control` is the category Cc: U+0000 to U+001F, U+007F, and
    // U+0080 to U+009F.
    let acted_on = |c: char| c.is_control() && c != '\n' && c != '\t';
    if !text.contains(acted_on) {
        return std::borrow::Cow::Borrowed(text);
    }
    text.chars()
        .map(|c| if acted_on(c) { '\u{fffd}' } else { c })
        .collect::<String>()
        .into()
}

/// JSON, pretty, as one write.
fn json(to: &mut dyn Write, value: &impl serde::Serialize) {
    match ascii_json(value) {
        Ok(text) => say(to, &text),
        Err(e) => say(to, &format!("{{\"error\":\"could not encode: {e}\"}}")),
    }
}

/// `value` as pretty JSON in which every character outside ASCII is a `\uXXXX`
/// escape, surrogate pairs above U+FFFF.
///
/// **Because a Windows script reads this through a code page.** PowerShell
/// decodes a program's output with `[Console]::OutputEncoding`, which is the
/// console's OEM code page --- 437 or 850, not UTF-8 --- so `$r = tpdf-cli verify
/// --json "Prüfung.pdf" | ConvertFrom-Json` gave back a `path` of `PrÃ¼fung.pdf`
/// that named no file (measured on a Windows desktop at the 26.9.21 release). An
/// escape is the same JSON string to every parser and has no bytes a code page
/// can misread. It is applied to the finished text, which is sound because
/// `serde_json` writes a character outside ASCII only inside a string literal,
/// where an escape means that character.
///
/// # Errors
///
/// Whatever `serde_json` cannot encode.
pub(crate) fn ascii_json(value: &impl serde::Serialize) -> serde_json::Result<String> {
    ascii_json_with_limit(value, usize::MAX)
}

/// Encode directly into the final buffer. The pretty serializer writes ASCII syntax and
/// complete UTF-8 string fragments; escaping here avoids building a second full report.
pub(super) fn ascii_json_with_limit(
    value: &impl serde::Serialize,
    limit: usize,
) -> serde_json::Result<String> {
    struct Ascii {
        text: String,
        limit: usize,
    }
    impl Write for Ascii {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            let fragment = std::str::from_utf8(buf).map_err(std::io::Error::other)?;
            let literal = |c: char| c.is_ascii() && c != '\x7f';
            let ascii = fragment.is_ascii() && !buf.contains(&0x7f);
            let bytes = if ascii {
                buf.len()
            } else {
                fragment
                    .chars()
                    .map(|c| if literal(c) { 1 } else { 6 * c.len_utf16() })
                    .sum()
            };
            if bytes > self.limit - self.text.len() {
                return Err(std::io::ErrorKind::FileTooLarge.into());
            }
            if ascii {
                self.text.push_str(fragment);
            } else {
                use std::fmt::Write as _;
                for c in fragment.chars() {
                    if literal(c) {
                        self.text.push(c);
                    } else {
                        for unit in c.encode_utf16(&mut [0; 2]) {
                            write!(self.text, "\\u{unit:04x}").expect("writing into a String");
                        }
                    }
                }
            }
            Ok(buf.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut out = Ascii {
        text: String::new(),
        limit,
    };
    serde_json::to_writer_pretty(&mut out, value)?;
    Ok(out.text)
}

/// The usage text, from [`COMMANDS`].
#[must_use]
pub fn usage(program: &str) -> String {
    let mut text = format!(
        "tpdf {} --- sign, verify, describe, read, fill and redact PDF documents from the command line\n\nUsage:\n",
        env!("CARGO_PKG_VERSION")
    );
    for command in COMMANDS {
        text.push_str(&format!("  {program} {}\n", command.usage));
    }
    text.push_str(&format!("  {program} help | --version\n\n"));
    for command in COMMANDS {
        text.push_str(&format!("{:<12}{}\n", command.name, command.summary));
    }
    text.push_str(
        "\nExit codes: 0 done; 1 verify --strict found a signature that is not intact\n\
         and trusted, no signature, or pages rewritten after the last signature;\n\
         or redact wrote a copy it could not prove clean, or sign wrote a copy whose new signature was not checked again,\n\
         or hidden found text a page does not show, or search found nothing, or\n\
         compare found the words differ or left some uncompared, or comments could\n\
         not read every annotation in full; 2 the command line is malformed;\n\
         3 refused (identity, document, answers, output, or the OS); 4 tpdf failed.",
    );
    text
}

/// One command's help: what it does, then its synopsis.
#[must_use]
pub fn usage_for(program: &str, command: &Registered) -> String {
    // A summary's later lines are indented to sit under the first in the full
    // list's column; here they start at the margin.
    let summary: Vec<&str> = command.summary.lines().map(str::trim_start).collect();
    format!(
        "{program} {} --- {}\n\nUsage:\n  {program} {}\n\nRun `{program} help` for every command and the exit codes.",
        command.name,
        summary.join("\n"),
        command.usage
    )
}

/// Opens the document a reading command was given, where `-` is standard input.
///
/// `tpdf text - < report.pdf`, and `curl ... | tpdf search - --text invoice`:
/// the commands that only read take a document from a pipe. The commands that
/// write do not --- each of them compares its output with its input by path,
/// and refuses to overwrite one with the other, which has no meaning for a
/// stream --- so they call [`opened`] and answer `-` as a file of that name.
///
/// After `--` every word is a file's name, this one too: the parsers hand such
/// a `-` over as [`args::operand`] writes it, which is not this path.
///
/// A worker reads a document through a file handle, never through this
/// process, so the stream is spooled to a file nothing else can name and that
/// is gone when the handle closes.
///
/// # Errors
///
/// The sentence to print: nothing on standard input, or a spool that failed.
pub(crate) fn opened_or_stdin(path: &Path) -> Result<(std::fs::File, usize), String> {
    if path != Path::new("-") {
        return opened(path);
    }
    spooled(&mut std::io::stdin().lock())
}

/// `from`, copied to a file with no name, and its length.
fn spooled(from: &mut dyn std::io::Read) -> Result<(std::fs::File, usize), String> {
    use std::io::{Seek, SeekFrom};
    let mut file = unnamed_file().map_err(|e| {
        format!("could not make a temporary file for the document on standard input: {e}")
    })?;
    let len = std::io::copy(from, &mut file)
        .map_err(|e| format!("could not read the document on standard input: {e}"))?;
    if len == 0 {
        return Err(
            "standard input is empty --- `-` reads the document from a pipe, once, so it \
             cannot be given twice"
                .into(),
        );
    }
    file.seek(SeekFrom::Start(0))
        .map_err(|e| format!("could not rewind the document read from standard input: {e}"))?;
    let len = usize::try_from(len).map_err(|_| "standard input is too large".to_string())?;
    Ok((file, len))
}

/// A read-write file in the temporary directory that the OS removes when the
/// last handle closes.
///
/// On Unix no path leads to it once this returns: it is unlinked here. On
/// Windows, which cannot unlink an open file, its name stays in the folder
/// until the handle closes, and is then removed by the open's
/// `FILE_FLAG_DELETE_ON_CLOSE`.
fn unnamed_file() -> std::io::Result<std::fs::File> {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let mut options = std::fs::OpenOptions::new();
    options.read(true).write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        // The reader's own, whatever the umask: it is a copy of their document.
        options.mode(0o600);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_FLAG_DELETE_ON_CLOSE: Windows cannot unlink an open file, so
        // the removal is asked for at the open instead.
        options.share_mode(0).custom_flags(0x0400_0000);
    }
    // A counter and the process id, not the clock: two files made in the same
    // microsecond collide on a timestamp (`docs/TRAPS.md`), and `create_new`
    // turns a collision into an error rather than a shared file.
    let name = format!(
        "tpdf-stdin-{}-{}.pdf",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    );
    let path = std::env::temp_dir().join(&name);
    let file = match options.open(&path) {
        Ok(file) => file,
        // A low-integrity process may not write to the user's temporary
        // folder: `prevhost.exe` runs the Explorer preview handler at low
        // integrity, and `tpdf-cli` it starts inherits that (`shellext/`).
        // Windows gives such processes `LocalAppDataLow`, so the copy goes
        // there instead. Measured 2026-10-16: without this every preview
        // failed with "Access is denied".
        #[cfg(windows)]
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
            let low = low_integrity_temp().ok_or(e)?;
            std::fs::create_dir_all(&low)?;
            options.open(low.join(&name))?
        }
        Err(e) => return Err(e),
    };
    #[cfg(unix)]
    std::fs::remove_file(&path)?;
    Ok(file)
}

/// `LocalAppDataLow\Temp`, the folder a low-integrity process can write to.
#[cfg(windows)]
fn low_integrity_temp() -> Option<std::path::PathBuf> {
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::UI::Shell::{FOLDERID_LocalAppDataLow, SHGetKnownFolderPath};
    let mut raw: windows_sys::core::PWSTR = std::ptr::null_mut();
    // SAFETY: `raw` receives a string the shell allocates, freed below in
    // every case, as the function requires.
    let status = unsafe {
        SHGetKnownFolderPath(
            &FOLDERID_LocalAppDataLow,
            0,
            std::ptr::null_mut(),
            &raw mut raw,
        )
    };
    let path = (status == 0 && !raw.is_null()).then(|| {
        // SAFETY: a NUL-terminated wide string from the shell.
        let len = (0..).take_while(|&i| unsafe { *raw.add(i) } != 0).count();
        // SAFETY: `len` characters were just read.
        let wide = unsafe { std::slice::from_raw_parts(raw, len) };
        std::path::PathBuf::from(String::from_utf16_lossy(wide)).join("Temp")
    });
    // SAFETY: freed once; null is allowed.
    unsafe { CoTaskMemFree(raw.cast()) };
    path
}

/// Opens `path` and returns the handle and its length, refusing an empty file.
fn opened(path: &Path) -> Result<(std::fs::File, usize), String> {
    let file =
        std::fs::File::open(path).map_err(|e| format!("could not open {}: {e}", path.display()))?;
    let len = file
        .metadata()
        .map_err(|e| format!("could not measure {}: {e}", path.display()))?
        .len();
    if len == 0 {
        return Err(format!("{} is empty", path.display()));
    }
    let len = usize::try_from(len).map_err(|_| format!("{} is too large", path.display()))?;
    Ok((file, len))
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod form_tests;

#[cfg(test)]
mod redact_tests;

/// The three statements of what exit code 1 means, held to the code and to
/// each other.
#[cfg(test)]
mod exit_tests {
    use std::collections::BTreeSet;
    use std::path::PathBuf;

    /// The commands that end with [`super::Exit::Strict`], by the file that
    /// says so: `comments` is answered in `edit.rs`.
    const STRICT: &[(&str, &str)] = &[
        ("compare.rs", "compare"),
        ("edit.rs", "comments"),
        ("hidden.rs", "hidden"),
        ("redact.rs", "redact"),
        ("search.rs", "search"),
        ("sign.rs", "sign"),
        ("verify.rs", "verify"),
    ];

    /// The text from the first `start` to the first `end` after it.
    fn between<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
        let from = text
            .find(start)
            .unwrap_or_else(|| panic!("{start:?} is not there"));
        let rest = &text[from..];
        let to = rest
            .find(end)
            .unwrap_or_else(|| panic!("{end:?} does not follow {start:?}"));
        &rest[..to]
    }

    /// Every source file under `cli/` that returns `Exit::Strict` is one
    /// [`STRICT`] names, and the other way round, so a command that starts
    /// ending with 1 is a red test until the three lists name it.
    #[test]
    fn the_commands_that_exit_1_are_the_ones_the_code_says() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("src")
            .join("cli");
        let mut found = BTreeSet::new();
        for entry in std::fs::read_dir(&dir).expect("the cli folder") {
            let path = entry.expect("an entry").path();
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default()
                .to_string();
            if name.ends_with("tests.rs") || path.extension().is_none_or(|e| e != "rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path).expect("a source file");
            if text.contains("Exit::Strict") {
                found.insert(name);
            }
        }
        // The control: the folder was read, and the largest command is in it.
        assert!(found.contains("sign.rs"), "{found:?}");
        let named: BTreeSet<String> = STRICT.iter().map(|(file, _)| (*file).to_string()).collect();
        assert_eq!(found, named);
    }

    /// The module's *Exit codes*, `Exit::Strict`'s own note and the usage
    /// text each name every command of [`STRICT`] under exit code 1. Each is
    /// the first occurrence in this file, which is above this module.
    #[test]
    fn del_survives_ascii_json_and_counts_as_an_escape() {
        let word = "a\x7fb";
        let encoded = super::ascii_json_with_limit(&word, 10).unwrap();
        assert_eq!(encoded, r#""a\u007fb""#);
        assert_eq!(serde_json::from_str::<String>(&encoded).unwrap(), word);
        assert!(super::ascii_json_with_limit(&word, 9).is_err());
    }

    #[test]
    fn the_three_lists_of_exit_code_1_name_the_same_commands() {
        assert!(super::usage("tpdf").contains("pages rewritten after the last signature"));
        let source = include_str!("cli.rs");
        let module = between(source, "//! ## Exit codes", "the command line is malformed");
        let note = between(
            source,
            "    /// `verify --strict`: a document",
            "    Strict = 1,",
        );
        let usage = super::usage("tpdf");
        let usage = between(&usage, "Exit codes:", "the command line is malformed");
        for (where_, text) in [("module", module), ("Exit::Strict", note), ("usage", usage)] {
            for (_, command) in STRICT {
                assert!(
                    names(text, command),
                    "{where_} does not name {command}: {text}"
                );
            }
        }
        // The control for the word rule: `sign` inside `signature` is not `sign`.
        assert!(!names("a signature", "sign") && names("or sign wrote", "sign"));
    }

    /// Whether `text` has `word` as a word of its own, not inside a longer one.
    fn names(text: &str, word: &str) -> bool {
        text.match_indices(word).any(|(at, _)| {
            let before = text[..at].chars().next_back();
            let after = text[at + word.len()..].chars().next();
            !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
        })
    }
}
