//! The worker's half of signing: the revision a signature goes into.
//!
//! ## What this writes, and what it leaves for somebody else
//!
//! Phase 6 step 2 (`docs/PLAN.md` §9) splits signing across the process
//! boundary on purpose. **This half parses the document and holds no key**; the
//! app process holds the key --- or rather asks the OS, which holds it --- and
//! never parses the document. What crosses between them is bytes and numbers:
//! the incremental update this module builds, where its reserved `/Contents`
//! hole sits, the `/ByteRange` around it, and the SHA-256 of the bytes that
//! range covers. `sign_cms.rs` is the other half and recomputes that digest
//! over the bytes it will actually write before it believes this one.
//!
//! The revision is an **approval signature**, which [`Notes::lock`] makes one
//! that locks the document (see *The lock* below), and nothing else:
//!
//! - a signature dictionary, `/SubFilter /ETSI.CAdES.detached`, with the
//!   signing time in `/M` (PAdES B-B puts it there rather than in a signed
//!   attribute), a `/ByteRange` of fixed-width placeholders and a `/Contents`
//!   hex string of [`RESERVED`] zero bytes --- and, when the reader gave them,
//!   `/Reason` and `/Location` as text strings ([`text_string`]), inside the
//!   range like everything else in the dictionary;
//! - a widget --- `/F 132` (print and locked) --- that is also the field,
//!   named `SignatureN` for the first `N` no top-level field already uses.
//!   [`prepare`] makes it **invisible**: a zero rectangle on the first page.
//!   [`prepare_visible`] puts it where the reader placed it, on that page, with
//!   an `/AP /N` appearance ([`appearance`]) written into this same revision,
//!   so the appearance is covered by the signature it shows;
//! - that widget added to the page's `/Annots` and to the form's `/Fields`, and
//!   `/SigFlags` given bits 1 and 2 (signatures exist, append only).
//!
//! Only those objects change. A page whose `/Annots` is its own object has the
//! array rewritten and not the page, the same rule `save::append_update` keeps
//! for a mark, and for the same reason: an earlier signature's difference
//! analysis reads every rewritten object as a change it must account for.
//!
//! ## The lock
//!
//! With [`Notes::lock`] the signature says that nothing may change after it.
//! PDF 32000-2 §12.7.5.5 and §12.8.2.4 give an approval signature two places to
//! say so, and both are written, as Acrobat's *Lock document after signing*
//! and pyHanko's `doc_mdp_update_value` write them:
//!
//! - the field gains `/Lock << /Type /SigFieldLock /Action /All /P 1 >>`;
//! - the signature dictionary gains a `/Reference` holding one `/FieldMDP`
//!   transform over the catalog, whose parameters repeat `/Action /All` and
//!   `/P 1`.
//!
//! `/Action /All` locks every form field and `/P 1` is the DocMDP level *no
//! changes*, so annotations and page content are covered as well. **No reader
//! is prevented from writing to the file by this**: what it does is make every
//! validator that reads the lock report a later change as one the signer did
//! not permit. Validation data and document timestamps are not changes in that
//! sense (§12.8.2.2.2), so [`prepare_document_timestamp`] still builds on a
//! locked document; a further signature is refused, here and by them.
//!
//! A certification is a different statement by a different signature, and a
//! lock is not written into a certified document: see [`build`].
//!
//! ## Refused, each with the reason in its message
//!
//! - **An encrypted document.** `lopdf` encrypts every string it appends with
//!   the document's key, and a signature's `/Contents` is the one string PDF
//!   32000-1 §7.6.2 says is *not* encrypted. Signing one would write a value no
//!   reader can decode. Whether an encrypted document can be signed correctly is
//!   a question for a writer that can leave that string alone; this one cannot.
//! - **A certification that permits no changes** (DocMDP `/P 1`). Any further
//!   revision breaks it, and a second signature is a further revision.
//! - **A document a signature has locked** against any change, for the same
//!   reason.
//! - **A field that asks what this does not do** (an `/SV` with a constraint
//!   marked required, a `/Lock` that cannot be read, or a `/Lock` in a
//!   certified document), when the signature goes into a field the document
//!   already has. A `/Lock` that can be read is honoured: the signature
//!   repeats it as a `/FieldMDP` transform. [`asked_of_the_signer`] says what
//!   each asks and why signing without doing it is the wrong answer.
//! - **A placeholder that is not where it was put.** The two holes are found in
//!   the serialised update by their bytes, and exactly one of each must be
//!   there. A cloned page dictionary is the document's own bytes, and a string
//!   in it could spell a placeholder; that is a refusal, never a guess.

use lopdf::{
    dictionary, Dictionary, Document, IncrementalDocument, Object, ObjectId, StringFormat,
};
use sha2::{Digest as _, Sha256};

use crate::encoding::{resolve, MAX_DECODE};
use crate::pagetree::ordered_pages;

pub mod appearance;
pub use appearance::{parts, Options, Part, Visible, MAX_NOTE_CHARS};

/// The bytes of DER the `/Contents` hole holds: **32 KiB**, 65,536 hex digits.
///
/// Chosen before any signature exists, because the hole's size is fixed the
/// moment the revision is serialised, and chosen so that Phase 6 step 3 needs no
/// second format. What fills it:
///
/// - step 2's CMS --- signed attributes, one signature value, the signer's
///   certificate and whatever intermediates the OS returns. Measured by
///   `sign_cms.rs`'s tests at about 1.3 KiB for an RSA-2048 self-signed
///   certificate; a real chain of three 4096-bit certificates is under 6 KiB;
/// - step 3's RFC 3161 token, an unsigned attribute added later, which carries
///   the TSA's own certificate chain: typically 3 to 8 KiB.
///
/// So step 2 refuses a CMS larger than [`STEP_TWO_LIMIT`], half of this, and
/// the other half is kept for the token. Acrobat and pyHanko reserve between
/// 8 and 32 KiB by default; the cost of the upper end is 64 KB of zeros per
/// signature in the file.
pub const RESERVED: usize = 32 * 1024;

/// The largest CMS step 2 may write, leaving the rest of [`RESERVED`] free for
/// the timestamp token step 3 adds.
pub const STEP_TWO_LIMIT: usize = RESERVED / 2;

/// What each `/ByteRange` number is written as before the offsets are known.
///
/// Ten digits each, thirty together, and the real numbers are written into the
/// same width with spaces after them. What has to fit is the three together,
/// so offsets of eleven or twelve digits still do; a file would have to pass
/// tens of terabytes before they did not, and [`fill_range`] refuses rather
/// than overflowing into the bytes after it.
const PLACEHOLDER: i64 = 9_999_999_999;

/// The `/ByteRange` exactly as `lopdf` serialises it with placeholders.
const RANGE_TEXT: &[u8] = b"/ByteRange[0 9999999999 9999999999 9999999999]";

/// Signatures exist (bit 1) and the document is append-only (bit 2).
const SIG_FLAGS: i64 = 3;

/// The DocMDP level a lock leaves the document at: 1, no changes.
const LOCKED: i64 = 1;

/// The revision a signature goes into, before anybody has signed it.
///
/// **Crosses the worker boundary**, and like `save::Update` it carries only
/// what the builder built and what it says it built against. The app process
/// checks every number here against the bytes it holds before it signs.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Unsigned {
    /// The update section: the new objects, a cross-reference and a trailer,
    /// with the `/ByteRange` already filled in and `/Contents` all zeros.
    pub update: Vec<u8>,
    /// How long the document this was built against was. The update's offsets
    /// are measured from it.
    pub built_against: usize,
    /// `/ByteRange` as written: `[0, hole, hole_end, rest]`, in file offsets.
    pub range: [u64; 4],
    /// SHA-256 over the two pieces the range covers.
    pub digest: Vec<u8>,
    /// The new field's name, for the report after signing.
    pub field: String,
    /// Whether the revision locks the document ([`Notes::lock`]), so the
    /// read-back of the written file knows to look for the lock.
    pub locked: bool,
}

/// Builds the revision a signature goes into.
///
/// `signed_at` is seconds since the epoch, supplied by the caller so the
/// worker's clock is not the one the document records.
///
/// # Errors
///
/// The document cannot be parsed strictly; it is encrypted; a certification
/// forbids any change; it has no page; the form or a page's `/Annots` is a shape
/// a signature field cannot be added to; or a placeholder is not exactly once
/// where it was written.
pub fn prepare(
    original: Vec<u8>,
    signed_at: u64,
    password: Option<&str>,
) -> Result<Unsigned, String> {
    build(original, signed_at, password, None, &Details::default())
}

/// [`prepare`], with the widget placed where the reader put it and an
/// appearance drawn in it.
///
/// **The invisible path is untouched by this**: `prepare` is `build` with no
/// appearance, and `the_invisible_revision_is_byte_for_byte_what_it_was` pins
/// its output to the bytes it wrote before this existed.
///
/// # Errors
///
/// Everything [`prepare`] refuses; and [`appearance::check`] and
/// [`appearance::place`]'s refusals --- a name that cannot be drawn honestly, a
/// damaged image, a rectangle off its page or too small --- and a page the
/// document does not have. The name is checked before the document is parsed.
pub fn prepare_visible(
    original: Vec<u8>,
    signed_at: u64,
    password: Option<&str>,
    visible: &Visible,
) -> Result<Unsigned, String> {
    appearance::check(visible)?;
    let details = Details {
        reason: visible.options.reason().map(str::to_string),
        location: visible.options.location().map(str::to_string),
        contact: None,
        document_timestamp: false,
        field: None,
        lock: false,
    };
    build(original, signed_at, password, Some(visible), &details)
}

/// What a signing says about itself in the signature dictionary, apart from
/// anything drawn: `sign --reason`, `--location` and `--contact`.
///
/// **Crosses the worker boundary** inside `Request::PrepareSignature`. Text
/// for a dictionary, which carries any Unicode, so none of it is held to what
/// the page can draw; [`prepare_noted`] bounds its length and refuses a
/// control character.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Notes {
    /// `/Reason` for an invisible signature. A visible one's is
    /// [`Options::reason`], which is also what it draws, and this is not read.
    pub reason: String,
    /// `/Location`, on the same terms.
    pub location: String,
    /// `/ContactInfo`: how to reach the signer. Never drawn.
    pub contact: String,
    /// The full name of an empty signature field the document already has,
    /// to sign that one. Empty for a field of the signature's own, which is
    /// what a document with no place for it gets.
    ///
    /// With a field named, a visible signature is drawn in the field's
    /// rectangle on the field's page, and [`Visible::page`] and
    /// [`Visible::rect`] are not read.
    pub field: String,
    /// Whether the signature locks the document against any later change:
    /// the module note's *The lock*.
    pub lock: bool,
}

/// [`prepare`] or [`prepare_visible`], with what `notes` adds to the
/// signature dictionary.
///
/// With no note this is exactly one of those two: the same bytes.
///
/// # Errors
///
/// Everything those refuse; and a note longer than [`MAX_NOTE_CHARS`] or
/// holding a control character.
pub fn prepare_noted(
    original: Vec<u8>,
    signed_at: u64,
    password: Option<&str>,
    visible: Option<&Visible>,
    notes: &Notes,
) -> Result<Unsigned, String> {
    let note = |what: &str, text: &str| -> Result<Option<String>, String> {
        let text = text.trim();
        if text.chars().count() > MAX_NOTE_CHARS {
            return Err(said!(
                "the {what} is longer than the {MAX_NOTE_CHARS} characters a signature carries"
            ));
        }
        if text.chars().any(char::is_control) {
            return Err(said!(
                "the {what} has a control character in it, which a signature does not carry"
            ));
        }
        Ok(Some(text.to_string()).filter(|text| !text.is_empty()))
    };
    let contact = note("contact", &notes.contact)?;
    let field = Some(notes.field.clone()).filter(|name| !name.is_empty());
    let details = match visible {
        Some(visible) => {
            appearance::check(visible)?;
            Details {
                reason: visible.options.reason().map(str::to_string),
                location: visible.options.location().map(str::to_string),
                contact,
                document_timestamp: false,
                field,
                lock: notes.lock,
            }
        }
        None => Details {
            reason: note("reason", &notes.reason)?,
            location: note("location", &notes.location)?,
            contact,
            document_timestamp: false,
            field,
            lock: notes.lock,
        },
    };
    build(original, signed_at, password, visible, &details)
}

/// A document timestamp's revision (PDF 2.0 §12.8.5, PAdES B-LTA's archive
/// timestamp): an invisible field whose `/V` is a `/DocTimeStamp` with
/// `/SubFilter /ETSI.RFC3161`. [`Unsigned::digest`] is the SHA-256 the
/// timestamp authority is asked to stamp, and the token it answers is the whole
/// of `/Contents` (`sign_cms::seal_document_timestamp`).
///
/// # Errors
///
/// Everything [`prepare`] refuses, for the same reasons.
pub fn prepare_document_timestamp(
    original: Vec<u8>,
    password: Option<&str>,
) -> Result<Unsigned, String> {
    let details = Details {
        document_timestamp: true,
        ..Details::default()
    };
    build(original, 0, password, None, &details)
}

/// What the signature dictionary says beyond what signing requires.
///
/// Separate from [`Visible`] because it is about the *dictionary*, which can
/// carry any Unicode, where [`Visible`] is about the page, which draws Latin-1
/// only. A visible signature fills the reason and location from what it draws,
/// which [`appearance::check`] has already held to that; an invisible one fills
/// them from [`Notes`]. The dictionary itself is written for any text
/// (`a_reason_and_location_are_text_strings_inside_the_range`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Details {
    reason: Option<String>,
    location: Option<String>,
    /// `/ContactInfo`.
    contact: Option<String>,
    /// A document timestamp (`/Type /DocTimeStamp`, `/SubFilter
    /// /ETSI.RFC3161`, no `/M`) rather than a signature: its `/Contents` is a
    /// timestamp token over the range, and nobody's key signs it.
    document_timestamp: bool,
    /// [`Notes::field`], when it names one.
    field: Option<String>,
    /// [`Notes::lock`].
    lock: bool,
}

/// An empty signature field of the document, as [`build`] signs it.
struct Target {
    /// The field, which takes `/V`.
    field: ObjectId,
    /// Its one widget, which takes the appearance. The same object as the
    /// field when they are written as one.
    widget: ObjectId,
    page: ObjectId,
    /// The widget's rectangle, in the page's own space.
    rect: [f64; 4],
    display_rect: [f32; 4],
    flags: i64,
    /// What the field's own `/Lock` asks the signature to lock.
    lock: Option<FieldLock>,
}

/// The empty signature field called `name`.
///
/// Read through `forms::scan`, which is what lists a document's fields
/// everywhere else, so a form it refuses is one this refuses.
fn empty_field(document: &Document, pages: &[ObjectId], name: &str) -> Result<Target, String> {
    let form = crate::forms::scan(document)
        .map_err(|why| said!("this document's form could not be read: {why}"))?;
    let found: Vec<_> = form.widgets.iter().filter(|w| w.name == name).collect();
    let [widget] = found.as_slice() else {
        return Err(if found.is_empty() {
            said!("this document has no field called `{name}`")
        } else {
            said!(
                "`{name}` is shown in {count} places, and a signature goes in one",
                count = found.len()
            )
        });
    };
    match widget.control {
        crate::forms::Control::Signature { signed: false } => {}
        crate::forms::Control::Signature { signed: true } => {
            return Err(said!("`{name}` already holds a signature"))
        }
        crate::forms::Control::Unsupported
            if crate::forms::inherited(document, widget.object, b"FT")
                .and_then(|value| value.as_name().ok())
                == Some(b"Sig") =>
        {
            return Err(said!("This signature field contains an unreadable value"));
        }
        _ => return Err(said!("`{name}` is not a signature field")),
    }
    if crate::forms::integer(document, widget.object, b"Ff") & 1 != 0 {
        return Err(said!("`{name}` is read-only, so it cannot be signed"));
    }
    let lock = asked_of_the_signer(document, (widget.widget.0, widget.widget.1), name)?;
    let page = *pages
        .get(widget.page as usize)
        .ok_or_else(|| said!("the page the signature field is on is not in this document"))?;
    Ok(Target {
        field: (widget.object.0, widget.object.1),
        widget: (widget.widget.0, widget.widget.1),
        page,
        rect: widget.rect,
        display_rect: widget.display_rect,
        flags: document
            .get_dictionary(widget.widget)
            .map(|w| crate::forms::annotation_flags(document, w))
            .map_err(|e| e.to_string())?,
        lock,
    })
}

/// The most fields a field's `/Lock` may name for this writer to repeat it.
///
/// A bound on hostile input, not a limit any form reaches: the list is copied
/// into the signature dictionary, and a form names the fields it has.
const MAX_LOCKED_FIELDS: usize = 4096;

/// The longest field name a `/Lock` may list, in bytes, on the same terms.
const MAX_LOCKED_NAME: usize = 4096;

/// What a signature field's own `/Lock` asks its signer to lock (PDF 32000-1
/// §12.7.4.5, Table 233; PDF 32000-2 §12.7.5.5): every field, the fields it
/// names, or every field but those, and the DocMDP level it leaves the
/// document at when it gives one.
///
/// Acrobat's form editor writes one when the author ticks *Mark as read-only*
/// for the fields a signature is to freeze, and a review form with
/// `/Action /All` was what made this more than a refusal (2026-11-02).
#[derive(Debug, Clone, PartialEq)]
struct FieldLock {
    /// `All`, `Include` or `Exclude`.
    action: &'static str,
    /// The names it lists, as hex text strings with the bytes the form wrote.
    /// Empty for `All`, which lists none.
    fields: Vec<Object>,
    /// `/P`, 1 to 3, when the lock gives a level.
    level: Option<i64>,
}

impl FieldLock {
    /// The statement inside the signature dictionary, where the signature
    /// covers it: a `/FieldMDP` transform over the catalog repeating the lock,
    /// as pyHanko's `fieldmdp_reference_dictionary` writes it for a field's
    /// lock, and in the order [`lock_reference`] writes its own.
    fn reference(&self, root: ObjectId) -> Object {
        let mut params = dictionary! {
            "Type" => "TransformParams",
            "Action" => Object::Name(self.action.as_bytes().to_vec()),
        };
        if self.action != "All" {
            params.set("Fields", Object::Array(self.fields.clone()));
        }
        params.set("V", "1.2");
        if let Some(level) = self.level {
            params.set("P", level);
        }
        Object::Array(vec![Object::Dictionary(dictionary! {
            "Type" => "SigRef",
            "TransformMethod" => "FieldMDP",
            "TransformParams" => params,
            "Data" => root,
        })])
    }
}

/// Enforces a signed field selection, including descendants of each named field.
pub(crate) fn permit_field(
    document: &Document,
    field: &Dictionary,
    signature: &Dictionary,
    name: &str,
) -> Result<(), String> {
    let unreadable = || said!("An earlier signature has a field lock that tpdf cannot read.");
    let check = |params: &Object| {
        let lock = field_lock_of(document, resolve(document, params)).ok_or_else(unreadable)?;
        let listed = lock.fields.iter().any(|field| {
            let Object::String(raw, _) = field else {
                return false;
            };
            let parent = crate::annots::decode_text_string(raw);
            name == parent
                || name
                    .strip_prefix(&parent)
                    .is_some_and(|suffix| suffix.starts_with('.'))
        });
        if lock.action == "All" || (lock.action == "Include") == listed {
            return Err(said!("An earlier signature locked the field {name}."));
        }
        Ok(())
    };
    if let Ok(lock) = field.get(b"Lock") {
        if !matches!(resolve(document, lock), Object::Null) {
            check(lock)?;
        }
    }
    if let Ok(refs) = signature.get(b"Reference") {
        let refs = resolve(document, refs)
            .as_array()
            .map_err(|_| unreadable())?;
        if refs.len() > MAX_LOCKED_FIELDS {
            return Err(unreadable());
        }
        for entry in refs {
            let reference = resolve(document, entry)
                .as_dict()
                .map_err(|_| unreadable())?;
            let method = reference
                .get(b"TransformMethod")
                .map_err(|_| unreadable())?;
            if resolve(document, method)
                .as_name()
                .map_err(|_| unreadable())?
                == b"FieldMDP"
            {
                check(
                    reference
                        .get(b"TransformParams")
                        .map_err(|_| unreadable())?,
                )?;
            }
        }
    }
    Ok(())
}

/// Reads what the field's author asked of its signer, and refuses what this
/// writer does not do.
///
/// PDF 32000-1 §12.7.4.5 gives a signature field two entries for that:
///
/// - `/Lock` names fields the signature is to lock. A signer honours it by
///   writing a `/FieldMDP` transform into the signature's `/Reference`, which
///   [`build`] does from what this returns: the signature then states the
///   lock, under its own coverage, and a validator that reads it reports a
///   later change to a locked field as one the signer did not permit. A lock
///   this cannot read is refused rather than half-repeated: an action other
///   than the three, a list that is not one of text strings, or a level
///   outside 1 to 3. **The fields are not made read-only here**, as pyHanko
///   does not; the lock is the transform, and every reader that enforces it
///   reads it there. Until 2026-11-02 every `/Lock` was refused.
/// - `/SV`, the seed value, constrains the signature itself: the filter, the
///   digest, the certificate, the reasons allowed, whether a timestamp is
///   required. Its `/Ff` says which of them are **required**; with none set
///   they are the author's preferences and a signer may ignore them. Nothing
///   here checks a signing against them, so a seed value with any required is
///   refused whole, and not read constraint by constraint.
///
/// Read from the widget up through `/Parent`, which covers a field written
/// apart from its widget. Neither entry is inheritable by the specification;
/// an ancestor carrying one is read too, which is the direction to be wrong
/// in. A `null` is no entry.
fn asked_of_the_signer(
    document: &Document,
    widget: ObjectId,
    name: &str,
) -> Result<Option<FieldLock>, String> {
    let asked = |key: &[u8]| {
        crate::forms::inherited(document, widget, key)
            .map(|o| resolve(document, o))
            .filter(|o| !matches!(o, Object::Null))
    };
    let lock = match asked(b"Lock") {
        None => None,
        Some(lock) => Some(field_lock_of(document, lock).ok_or_else(|| {
            said!(
                "`{name}` asks its signer to lock fields of the form in a way tpdf cannot \
                 read, so it does not sign this field"
            )
        })?),
    };
    if let Some(seed) = asked(b"SV") {
        // A seed value that is not a dictionary cannot be read for what it
        // requires, so it is taken to require something.
        let required_flags = |object: &Object| {
            object.as_dict().map_or(true, |dict| {
                dict.get(b"Ff")
                    .ok()
                    .map(|flags| resolve(document, flags))
                    .is_some_and(|flags| flags.as_i64().ok() != Some(0))
            })
        };
        let required = required_flags(seed)
            || seed.as_dict().is_ok_and(|dict| {
                [b"TimeStamp".as_slice(), b"Cert"].iter().any(|key| {
                    dict.get(key)
                        .ok()
                        .map(|value| resolve(document, value))
                        .filter(|value| !matches!(value, Object::Null))
                        .is_some_and(required_flags)
                })
            });
        if required {
            return Err(said!(
                "`{name}` sets requirements its signature has to meet, which tpdf does not \
                 check, so it does not sign this field"
            ));
        }
    }
    Ok(lock)
}

/// A `/Lock` dictionary as [`FieldLock`], or `None` for one that cannot be
/// repeated as written: see [`asked_of_the_signer`].
fn field_lock_of(document: &Document, lock: &Object) -> Option<FieldLock> {
    let lock = lock.as_dict().ok()?;
    let action = match resolve(document, lock.get(b"Action").ok()?)
        .as_name()
        .ok()?
    {
        b"All" => "All",
        b"Include" => "Include",
        b"Exclude" => "Exclude",
        _ => return None,
    };
    let fields = if action == "All" {
        Vec::new()
    } else {
        let listed = resolve(document, lock.get(b"Fields").ok()?)
            .as_array()
            .ok()?;
        if listed.len() > MAX_LOCKED_FIELDS {
            return None;
        }
        listed
            .iter()
            .map(|entry| match resolve(document, entry) {
                Object::String(bytes, _) if bytes.len() <= MAX_LOCKED_NAME => {
                    Some(Object::String(bytes.clone(), StringFormat::Hexadecimal))
                }
                _ => None,
            })
            .collect::<Option<Vec<_>>>()?
    };
    let level = match lock.get(b"P").ok().map(|p| resolve(document, p)) {
        None | Some(Object::Null) => None,
        Some(Object::Integer(level)) if (1..=3).contains(level) => Some(*level),
        Some(_) => return None,
    };
    Some(FieldLock {
        action,
        fields,
        level,
    })
}

/// A visible signature's appearance, drawn before anything is signed.
///
/// **Crosses the worker boundary** as `Reply::SignaturePreview` and reaches the
/// frontend unchanged from `sign_preview`. A picture and its size: nothing in
/// it is a fact about the reader's document.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Preview {
    /// The appearance as PNG, [`PREVIEW_SCALE`] pixels a point.
    pub png: Vec<u8>,
    /// Its width in pixels.
    pub width: u32,
    /// Its height in pixels.
    pub height: u32,
}

/// How many pixels a point a preview is drawn at: two, so it is sharp on a
/// high-density screen at the size the panel shows it.
pub const PREVIEW_SCALE: f32 = 2.0;

/// Largest raster side in points at the default preview scale.
///
/// Larger fields retain their layout dimensions and render at a lower scale.
pub const PREVIEW_RASTER_SIDE: f32 = 720.0;

/// Maximum physical dimension of a PDF page (default user space times UserUnit).
const PREVIEW_MAX_SIDE: f32 = 14_400.0 * 75_000.0;

/// A document holding only `visible`'s appearance, built by the code that signs.
///
/// **The preview is the signing, on a page the size of the rectangle.** A blank
/// page exactly `visible.rect`'s size is made, and [`prepare_visible`] --- the
/// function the worker runs to sign --- is run over it with the rectangle
/// covering that page. The answer is that page followed by the revision it
/// built, empty hole and all, which PDFium renders like any other file. So the
/// checks, the words, the layout and the form are the ones a signing runs, not
/// a second copy of them; and since the form is drawn at the origin
/// (`appearance.rs`, module note), its stream is byte for byte the one written
/// wherever the reader later places a rectangle of this size on an upright page.
///
/// `visible.page` and the rectangle's position are ignored; only its size is
/// read.
///
/// # Errors
///
/// The size is not a finite number between [`appearance::MIN_SIDE`] and
/// the maximum physical PDF page dimension, or [`prepare_visible`] refuses --- the
/// refusal the signing would give, said before anything is signed.
pub fn preview(signed_at: u64, visible: &Visible) -> Result<Vec<u8>, String> {
    let [left, top, right, bottom] = visible.rect;
    let (width, height) = (right - left, bottom - top);
    let sized = |side: f32| {
        side.is_finite() && f64::from(side) >= appearance::MIN_SIDE && side <= PREVIEW_MAX_SIDE
    };
    if !sized(width) || !sized(height) {
        return Err(said!(
            "a signature preview is between {least} and {PREVIEW_MAX_SIDE} points a side",
            least = appearance::MIN_SIDE
        ));
    }
    let mut blank = Document::with_version("1.7");
    let pages = blank.new_object_id();
    let page = blank.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages,
        "MediaBox" => vec![0.into(), 0.into(), Object::from(width), Object::from(height)],
    });
    blank.objects.insert(
        pages,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => vec![page.into()],
            "Count" => 1,
        }),
    );
    let catalog = blank.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages });
    blank.trailer.set("Root", catalog);
    let mut bytes = Vec::new();
    blank
        .save_to(&mut bytes)
        .map_err(|e| said!("could not build the preview's page: {e}"))?;
    let whole = Visible {
        page: 0,
        rect: [0.0, 0.0, width, height],
        ..visible.clone()
    };
    let unsigned = prepare_visible(bytes.clone(), signed_at, None, &whole)?;
    bytes.extend_from_slice(&unsigned.update);
    Ok(bytes)
}

fn build(
    original: Vec<u8>,
    signed_at: u64,
    password: Option<&str>,
    visible: Option<&Visible>,
    details: &Details,
) -> Result<Unsigned, String> {
    let was = original.len();
    let prev = Document::load_mem_with_options(
        &original,
        lopdf::LoadOptions {
            // An update needs a real `/Prev`; recovery can reconstruct objects
            // with no table to chain to. `save::append_update` says the same.
            strict: true,
            max_decompressed_size: Some(MAX_DECODE),
            password: password.map(str::to_string),
            ..Default::default()
        },
    )
    .map_err(|e| said!("this document could not be parsed: {e}"))?;

    if prev.is_encrypted() || prev.was_encrypted() {
        return Err(said!(
            "tpdf cannot sign an encrypted document yet: the signature's value \
             would be encrypted with the document, and no reader could check it."
        ));
    }
    if certified_without_changes(&prev) {
        return Err(said!(
            "This document is certified with no changes permitted, so a further \
             signature would break its certification."
        ));
    }
    // A signature that locked the document said what a `/P 1` certification
    // says, and a further signature breaks it the same way. A document
    // timestamp is not a change in that sense (PDF 32000-2 §12.8.2.2.2), and is
    // what keeps a locked signature verifiable.
    if !details.document_timestamp && crate::docinfo::locked_for(&prev, details.field.as_deref())? {
        return Err(said!(
            "A signature locked this document with no changes permitted, so a further \
             signature would break that lock."
        ));
    }
    // A lock in a certified document is two signatures each stating what may
    // change. No reader has been measured on the pair, so it is not written.
    if details.lock && certification(&prev) > 0 {
        return Err(said!(
            "This document is certified, and its certification already says which \
             changes are permitted. tpdf does not add a second statement beside it: \
             sign it without locking."
        ));
    }
    // A *visible* signature after any certification: measured with pyHanko,
    // whose difference analysis reads the new widget as a change the
    // certification does not permit (`allow_new_visible_after_certify` is off
    // by default, stricter than Acrobat), and the same revision without an
    // appearance as form filling it does. `docs/TRAPS.md` has the measurement.
    //
    // **What was measured is a new field, and what is refused is wider**: a
    // visible signature drawn into an empty field the document already has
    // adds no widget --- it gives an existing one its appearance --- and no
    // reader has been measured on that. It is refused all the same, and says
    // so in its own words: an appearance a validator might read as a
    // violation of somebody's certification is the direction not to guess in.
    if visible.is_some() && certification(&prev) > 0 {
        return Err(if details.field.is_some() {
            said!(
                "This document is certified, and tpdf draws no visible signature on a \
                 certified document: one added as a new field is read by at least one widely \
                 used validator as a change the certification does not permit, and whether \
                 one drawn in a field the document already has is read the same way has not \
                 been measured. Sign the field without a visible appearance."
            )
        } else {
            said!(
                "This document is certified, and a visible signature added after a \
                 certification is read by at least one widely used validator as a change \
                 the certification does not permit. Sign it without a visible appearance --- \
                 an invisible signature is accepted."
            )
        });
    }

    let pages = ordered_pages(&prev);
    let first = *pages
        .first()
        .ok_or_else(|| said!("this document has no page to put a signature on"))?;
    let target = match &details.field {
        Some(name) => Some(empty_field(&prev, &pages, name)?),
        None => None,
    };
    crate::docinfo::check_signature_room(&prev, target.as_ref().map(|field| field.field))?;
    // The lock the field's author asked for, repeated in the signature. A
    // lock asked of the signer (`details.lock`) is every field at level 1,
    // which covers whatever the field asks, and is written instead.
    let asked = target
        .as_ref()
        .and_then(|target| target.lock.as_ref())
        .filter(|_| !details.lock);
    // The same pair as above, asked by the form rather than the signer, and
    // refused for the same reason.
    if asked.is_some() && certification(&prev) > 0 {
        return Err(said!(
            "This document is certified, and its signature field asks for a lock beside \
             the certification. No reader has been measured on the two together, so tpdf \
             does not sign this field."
        ));
    }
    // The page, its rectangle in page space and its turns, for a visible one.
    let placed = if let Some(visible) = visible {
        let page = if let Some(target) = &target {
            target.page
        } else {
            *pages
                .get(visible.page as usize)
                .ok_or_else(|| said!("the page chosen for the signature is not in this document"))?
        };
        let unit = crate::pagetree::user_unit(&prev, page)
            .ok_or_else(|| said!("the signature page has an invalid physical scale"))?;
        let shown = crate::pagetree::displayed_page(&prev, page);
        let rect = if let Some(target) = &target {
            if crate::forms::hidden(target.flags) {
                return Err(said!("This field is hidden"));
            }
            appearance::check_on_page(target.display_rect, shown.width, shown.height, unit)?;
            let [left, bottom, right, top] = target.rect;
            let (width, height) = ((right - left) * unit, (top - bottom) * unit);
            let least = appearance::MIN_SIDE;
            if width < least || height < least {
                return Err(said!(
                    "the field is {width} by {height} points, smaller than the {least} a side a \
                     visible signature is drawn in --- sign it without an appearance"
                ));
            }
            target.rect
        } else {
            appearance::place(visible, shown, unit)?
        };
        Some((page, rect, shown.turns, unit, visible))
    } else {
        None
    };
    let page = match (&target, placed) {
        (Some(target), _) => target.page,
        (None, placed) => placed.map_or(first, |(page, ..)| page),
    };
    let root = prev
        .trailer
        .get(b"Root")
        .and_then(Object::as_reference)
        .map_err(|_| said!("this document's catalog is not an object of its own"))?;
    let field = match &details.field {
        Some(name) => name.clone(),
        None => field_name(&prev)?,
    };
    let annots = annots_site(&prev, page)?;
    let form = form_site(&prev, root)?;

    let mut incremental = IncrementalDocument::create_from(original, prev);
    let at = std::time::UNIX_EPOCH + std::time::Duration::from_secs(signed_at);
    let date = crate::save::pdf_date(at);
    let reference = if details.document_timestamp {
        None
    } else if details.lock {
        Some(lock_reference(root))
    } else {
        asked.map(|lock| lock.reference(root))
    };
    let signature = incremental
        .new_document
        .add_object(signature_dictionary(&date, details, reference));
    let drawn = placed.map(|(_, rect, turns, unit, visible)| {
        let lines = appearance::words(&visible.name, &date, &visible.options);
        let form = appearance::stream(
            &mut incremental.new_document,
            [
                0.0,
                0.0,
                (rect[2] - rect[0]) * unit,
                (rect[3] - rect[1]) * unit,
            ],
            turns,
            &lines,
            visible.image.as_ref(),
        );
        (rect, form)
    });
    if let Some(target) = &target {
        // The field the document has: it takes the signature, and its widget
        // the appearance. Nothing is added to a page or to the form's list,
        // which already hold it.
        for id in [target.field, target.widget] {
            incremental
                .opt_clone_object_to_new_document(id)
                .map_err(|e| said!("could not bring the signature field across: {e}"))?;
        }
        incremental
            .new_document
            .get_dictionary_mut(target.field)
            .map_err(|e| e.to_string())?
            .set("V", Object::Reference(signature));
        if details.lock {
            // On the field, which is where a reader looks for it, and not on
            // a widget written apart from it.
            incremental
                .new_document
                .get_dictionary_mut(target.field)
                .map_err(|e| e.to_string())?
                .set("Lock", field_lock());
        }
        let widget = incremental
            .new_document
            .get_dictionary_mut(target.widget)
            .map_err(|e| e.to_string())?;
        // An invisible approval keeps the print behavior of the existing appearance.
        let flags = target.flags | 128;
        widget.set(
            "F",
            Object::Integer(if drawn.is_some() { flags | 4 } else { flags }),
        );
        if let Some((_, form)) = drawn {
            widget.set("AP", dictionary! { "N" => form });
        }
        add_to_form(&mut incremental, root, form, None)?;
    } else {
        let mut widget = widget(&field, signature, page);
        if details.lock {
            widget.set("Lock", field_lock());
        }
        if let Some((rect, form)) = drawn {
            widget.set("Rect", appearance::rect_object(rect));
            widget.set("AP", dictionary! { "N" => form });
        }
        let widget = incremental.new_document.add_object(widget);
        add_to_page(&mut incremental, page, annots, widget)?;
        add_to_form(&mut incremental, root, form, Some(widget))?;
    }

    let mut sink = crate::save::Tail {
        skip: was,
        seen: 0,
        tail: Vec::with_capacity(RESERVED * 2 + 4096),
    };
    // The form, the field list, a field and its widget are the document's
    // own objects, rewritten here; one `lopdf` would leave out is a refusal.
    crate::save::written_whole(&incremental)?;
    incremental
        .save_to(&mut sink)
        .map_err(|e| said!("could not build the signature's revision: {e}"))?;
    let mut update = sink.tail;

    let range = fill_range(&mut update, was)?;
    let digest = {
        let prior = incremental.get_prev_documents_bytes();
        covered_digest(prior, &update, range)
    };
    Ok(Unsigned {
        update,
        built_against: was,
        range,
        digest,
        field,
        // Level 1 from the field's own lock locks the document as `--lock`
        // does, and the read-back is to find it so.
        locked: !details.document_timestamp
            && (details.lock || asked.is_some_and(|lock| lock.level == Some(LOCKED))),
    })
}

/// Whether a DocMDP certification in the catalog permits no change at all.
fn certified_without_changes(document: &Document) -> bool {
    certification(document) == 1
}

/// The DocMDP level the catalog's certification grants, or zero when the
/// document is not certified.
pub(crate) fn certification(document: &Document) -> u8 {
    let Ok(catalog) = document.catalog() else {
        return 0;
    };
    let Some(signature) = catalog
        .get(b"Perms")
        .ok()
        .and_then(|perms| resolve(document, perms).as_dict().ok())
        .and_then(|perms| perms.get(b"DocMDP").ok())
        .and_then(|sig| resolve(document, sig).as_dict().ok())
    else {
        return 0;
    };
    crate::docinfo::certification_of(document, signature)
}

/// `SignatureN` for the smallest `N` no field of the form is already called.
///
/// The new field is added at the top level, so its fully qualified name is
/// its own `/T`, and two fields of one full name are one field to every
/// reader, which is what makes a collision a defect rather than a style.
///
/// **Asked of full names, not of the top level's `/T`.** A parent with no
/// `/T` adds nothing to its kids' names, so a `Signature1` under an unnamed
/// group *is* `Signature1`; until 2026-10-09 only the top-level fields were
/// read and such a document was given a second one.
/// [`crate::fields::one_part_names`] is the set, and says why a name of
/// several parts is not in it.
///
/// **Compared as every reader compares them: decoded.** A `/T` is a text
/// string, and `<FEFF005300690067...>` is `Signature1` in UTF-16BE. Before
/// that day the raw bytes were compared, so a document naming its field that
/// way was given a second `Signature1` as well.
///
/// # Errors
///
/// A form whose field tree is past what tpdf reads: the names it has cannot
/// all be known, so none is picked.
fn field_name(document: &Document) -> Result<String, String> {
    let taken = crate::fields::one_part_names(document)
        .map_err(|why| said!("{why}, and a new signature field needs a name none has"))?;
    Ok((1..)
        .map(|n| format!("Signature{n}"))
        .find(|name| !taken.contains(name))
        .expect("an unbounded range always has a free name"))
}

/// Where a page's `/Annots` is, which decides which object the widget changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Site {
    /// An object of its own: the array changes and the owner does not.
    Object(ObjectId),
    /// Written in the owner itself, so the owner changes.
    Inline,
    /// Not there: the owner gains one.
    Absent,
}

fn annots_site(document: &Document, page: ObjectId) -> Result<Site, String> {
    let dict = document
        .get_dictionary(page)
        .map_err(|_| said!("the page the signature goes on is not a dictionary"))?;
    array_site(
        document,
        dict,
        b"Annots",
        &said!("the annotation list of the page the signature goes on"),
    )
}

/// Where the form is, and where its `/Fields` is inside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Form {
    /// The form dictionary: its own object, in the catalog, or not there.
    at: Site,
    /// Its `/Fields`, the same three ways. `Absent` when the form is.
    fields: Site,
}

fn form_site(document: &Document, root: ObjectId) -> Result<Form, String> {
    let catalog = document
        .get_dictionary(root)
        .map_err(|_| said!("this document's catalog is not a dictionary"))?;
    let (at, dict) = match catalog.get(b"AcroForm") {
        Err(_) => {
            return Ok(Form {
                at: Site::Absent,
                fields: Site::Absent,
            })
        }
        Ok(Object::Reference(id)) => (
            Site::Object(*id),
            document
                .get_dictionary(*id)
                .map_err(|_| said!("this document's form is not a dictionary"))?,
        ),
        Ok(Object::Dictionary(dict)) => (Site::Inline, dict),
        Ok(_) => return Err(said!("this document's form is not a dictionary")),
    };
    let fields = array_site(
        document,
        dict,
        b"Fields",
        &said!("this document's list of form fields"),
    )?;
    Ok(Form { at, fields })
}

/// Where the array under `key` in `owner` is: its own object, inline, or absent.
fn array_site(
    document: &Document,
    owner: &Dictionary,
    key: &[u8],
    what: &str,
) -> Result<Site, String> {
    match owner.get(key) {
        Err(_) => Ok(Site::Absent),
        Ok(Object::Array(_)) => Ok(Site::Inline),
        Ok(Object::Reference(id)) => match document.get_object(*id) {
            Ok(Object::Array(_)) => Ok(Site::Object(*id)),
            _ => Err(said!("{what} is not an array")),
        },
        Ok(_) => Err(said!("{what} is not an array")),
    }
}

/// A PDF text string (PDF 32000-1 §7.9.2.2): PDFDocEncoding when every
/// character has a byte there, and UTF-16BE behind a byte-order mark otherwise.
///
/// **PDFDocEncoding is used only where it is Latin-1**: printable ASCII and
/// `U+00A1`--`U+00FF` less the soft hyphen, whose PDFDocEncoding byte is
/// undefined. Its other bytes --- `0x18`--`0x1F` and `0x80`--`0xA0` --- mean
/// typographic characters Latin-1 puts elsewhere, so encoding by code point
/// there would write a different character, and anything outside the safe set
/// goes to UTF-16 rather than to a table. `every_safe_character_reads_back`
/// enumerates the set through `annots::decode_text_string`, which reads through
/// `lopdf`'s own table.
///
/// **A string whose bytes would begin `FE FF` or `EF BB BF` is written as
/// UTF-16 too**: `þÿ` and `ï»¿` are Latin-1, and a reader seeing those bytes at
/// the start reads the rest as UTF-16 or UTF-8. Hexadecimal, so no byte of the
/// reader's text is a delimiter or can spell a placeholder [`fill_range`] looks
/// for.
fn text_string(text: &str) -> Object {
    let safe = |ch: char| {
        (' '..='~').contains(&ch) || (('\u{a1}'..='\u{ff}').contains(&ch) && ch != '\u{ad}')
    };
    let bytes: Option<Vec<u8>> = text
        .chars()
        .map(|ch| safe(ch).then_some(ch as u8))
        .collect();
    let bytes =
        bytes.filter(|b| !b.starts_with(&[0xFE, 0xFF]) && !b.starts_with(&[0xEF, 0xBB, 0xBF]));
    let bytes = bytes.unwrap_or_else(|| {
        let mut out = vec![0xFE, 0xFF];
        out.extend(text.encode_utf16().flat_map(u16::to_be_bytes));
        out
    });
    Object::String(bytes, StringFormat::Hexadecimal)
}

/// What a locking signature's field says: every field locked, and the
/// document left at DocMDP level 1, *no changes* (PDF 32000-2 §12.7.5.5).
fn field_lock() -> Dictionary {
    dictionary! {
        "Type" => "SigFieldLock",
        "Action" => "All",
        "P" => LOCKED,
    }
}

/// The same statement inside the signature dictionary, where the signature
/// covers it: a `/FieldMDP` transform over the catalog (§12.8.2.4).
///
/// No `/DigestMethod`: PDF 2.0 deprecates the transform's own digest, and
/// pyHanko, whose output this was held against, writes none.
fn lock_reference(root: ObjectId) -> Object {
    Object::Array(vec![Object::Dictionary(dictionary! {
        "Type" => "SigRef",
        "TransformMethod" => "FieldMDP",
        "TransformParams" => dictionary! {
            "Type" => "TransformParams",
            "Action" => "All",
            "V" => "1.2",
            "P" => LOCKED,
        },
        "Data" => root,
    })])
}

/// Whether the field and its approval carry the exact locking pair our writer adds.
pub(crate) fn has_approval_lock(
    field: &Dictionary,
    signature: Option<&Dictionary>,
    root: ObjectId,
) -> bool {
    field
        .get(b"Lock")
        .and_then(Object::as_dict)
        .is_ok_and(|lock| *lock == field_lock())
        && signature.is_some_and(|sig| {
            sig.get(b"Type").and_then(Object::as_name).ok() == Some(b"Sig")
                && sig.get(b"Reference").ok() == Some(&lock_reference(root))
        })
}

/// The signature dictionary with both holes still unfilled. `reference` is a
/// lock's `/Reference`, [`lock_reference`] or [`FieldLock::reference`], when
/// the signature states one.
fn signature_dictionary(date: &str, details: &Details, reference: Option<Object>) -> Dictionary {
    let mut sig = Dictionary::new();
    if details.document_timestamp {
        // No `/M`: the time is the token's, and a second, unchecked date
        // beside it would only be something to disagree with.
        sig.set("Type", Object::Name(b"DocTimeStamp".to_vec()));
        sig.set("Filter", Object::Name(b"Adobe.PPKLite".to_vec()));
        sig.set("SubFilter", Object::Name(b"ETSI.RFC3161".to_vec()));
    } else {
        sig.set("Type", Object::Name(b"Sig".to_vec()));
        sig.set("Filter", Object::Name(b"Adobe.PPKLite".to_vec()));
        sig.set("SubFilter", Object::Name(b"ETSI.CAdES.detached".to_vec()));
        sig.set(
            "M",
            Object::String(date.as_bytes().to_vec(), StringFormat::Literal),
        );
    }
    sig.set(
        "ByteRange",
        Object::Array(vec![
            Object::Integer(0),
            Object::Integer(PLACEHOLDER),
            Object::Integer(PLACEHOLDER),
            Object::Integer(PLACEHOLDER),
        ]),
    );
    sig.set(
        "Contents",
        Object::String(vec![0; RESERVED], StringFormat::Hexadecimal),
    );
    if let Some(reason) = &details.reason {
        sig.set("Reason", text_string(reason));
    }
    if let Some(location) = &details.location {
        sig.set("Location", text_string(location));
    }
    if let Some(contact) = &details.contact {
        sig.set("ContactInfo", text_string(contact));
    }
    if let Some(reference) = reference {
        sig.set("Reference", reference);
    }
    sig
}

/// The field and its one widget, merged, with no appearance and no area.
///
/// `/F 132` is Print (4) and Locked (128). A zero rectangle is how PDF 32000-1
/// §12.7.4.5 spells an invisible signature; [`prepare_visible`] replaces the
/// rectangle and adds `/AP`, and keeps the flags --- Print is what puts the
/// appearance on a printed copy, which is where a visible signature is most
/// often looked for.
fn widget(field: &str, signature: ObjectId, page: ObjectId) -> Dictionary {
    let mut widget = Dictionary::new();
    widget.set("Type", Object::Name(b"Annot".to_vec()));
    widget.set("Subtype", Object::Name(b"Widget".to_vec()));
    widget.set("FT", Object::Name(b"Sig".to_vec()));
    widget.set(
        "T",
        Object::String(field.as_bytes().to_vec(), StringFormat::Literal),
    );
    widget.set("V", Object::Reference(signature));
    widget.set("F", Object::Integer(132));
    widget.set(
        "Rect",
        Object::Array(vec![
            Object::Integer(0),
            Object::Integer(0),
            Object::Integer(0),
            Object::Integer(0),
        ]),
    );
    widget.set("P", Object::Reference(page));
    widget
}

/// Adds the widget to its page's `/Annots`, changing only what holds it.
fn add_to_page(
    incremental: &mut IncrementalDocument,
    page: ObjectId,
    site: Site,
    widget: ObjectId,
) -> Result<(), String> {
    let replacement = extended_array(incremental, site, widget)?;
    if matches!(replacement, Some(Object::Reference(_))) {
        return Ok(());
    }
    incremental
        .opt_clone_object_to_new_document(page)
        .map_err(|e| said!("could not bring the signature's page across: {e}"))?;
    let dict = incremental
        .new_document
        .get_dictionary_mut(page)
        .map_err(|e| e.to_string())?;
    if let Some(array) = replacement {
        dict.set("Annots", array);
        return Ok(());
    }
    push_under(dict, site, b"Annots", widget)
}

/// Adds the widget to the form's `/Fields`, creating the form if there is none,
/// and sets the two `/SigFlags` bits. With no widget, for a field the form
/// already lists, it sets the bits and adds nothing.
fn add_to_form(
    incremental: &mut IncrementalDocument,
    root: ObjectId,
    form: Form,
    widget: Option<ObjectId>,
) -> Result<(), String> {
    // The existing flags, read from the previous revision, where an indirect
    // value still resolves.
    let flags = {
        let prev = incremental.get_prev_documents();
        let dict = match form.at {
            Site::Object(id) => prev.get_dictionary(id).ok(),
            Site::Inline => prev
                .get_dictionary(root)
                .ok()
                .and_then(|catalog| catalog.get(b"AcroForm").ok())
                .and_then(|form| form.as_dict().ok()),
            Site::Absent => None,
        };
        dict.and_then(|form| form.get(b"SigFlags").ok())
            .and_then(|flags| resolve(prev, flags).as_i64().ok())
            .unwrap_or(0)
    };

    let replacement = match widget {
        Some(id) => extended_array(incremental, form.fields, id)?,
        None => None,
    };

    let owner = match form.at {
        Site::Object(id) => id,
        Site::Inline | Site::Absent => root,
    };
    incremental
        .opt_clone_object_to_new_document(owner)
        .map_err(|e| said!("could not bring the form across: {e}"))?;
    let object = incremental
        .new_document
        .get_object_mut(owner)
        .map_err(|e| e.to_string())?;
    let owner = object.as_dict_mut().map_err(|e| e.to_string())?;
    let dict = match form.at {
        Site::Object(_) => owner,
        Site::Inline => owner
            .get_mut(b"AcroForm")
            .and_then(Object::as_dict_mut)
            .map_err(|e| e.to_string())?,
        Site::Absent => {
            owner.set("AcroForm", Dictionary::new());
            owner
                .get_mut(b"AcroForm")
                .and_then(Object::as_dict_mut)
                .map_err(|e| e.to_string())?
        }
    };
    if let Some(array) = replacement {
        dict.set("Fields", array);
    } else if let Some(widget) = widget {
        push_under(dict, form.fields, b"Fields", widget)?;
    }
    dict.set("SigFlags", Object::Integer(flags | SIG_FLAGS));
    Ok(())
}

fn uniquely_referenced(doc: &Document, id: ObjectId) -> bool {
    let mut seen = false;
    let mut pending = Vec::new();
    for root in doc
        .objects
        .values()
        .chain(doc.trailer.iter().map(|(_, value)| value))
    {
        pending.push(root);
        while let Some(object) = pending.pop() {
            match object {
                Object::Reference(target) if *target == id => {
                    if seen {
                        return false;
                    }
                    seen = true;
                }
                Object::Array(values) => pending.extend(values),
                Object::Dictionary(dict) => pending.extend(dict.iter().map(|(_, value)| value)),
                Object::Stream(stream) => {
                    pending.extend(stream.dict.iter().map(|(_, value)| value))
                }
                _ => (),
            }
        }
    }
    seen
}

/// An indirect list can serve several page and form owners. Give this owner
/// its own extended copy so a signature never alters another owner's list.
fn extended_array(
    incremental: &mut IncrementalDocument,
    site: Site,
    widget: ObjectId,
) -> Result<Option<Object>, String> {
    let Site::Object(id) = site else {
        return Ok(None);
    };
    let original = incremental.get_prev_documents();
    // Only modify an indirect array itself when its owner is unique. This keeps
    // an unrelated page dictionary out of a signed document's difference report.
    if matches!(original.objects.get(&id), Some(Object::Array(_)))
        && uniquely_referenced(original, id)
    {
        incremental
            .opt_clone_object_to_new_document(id)
            .map_err(|e| said!("could not bring the field list across: {e}"))?;
        incremental
            .new_document
            .get_object_mut(id)
            .and_then(Object::as_array_mut)
            .map_err(|e| e.to_string())?
            .push(Object::Reference(widget));
        return Ok(Some(Object::Reference(id)));
    }
    let mut entries = incremental
        .get_prev_documents()
        .get_object(id)
        .and_then(Object::as_array)
        .map_err(|e| e.to_string())?
        .clone();
    entries.push(Object::Reference(widget));
    Ok(Some(Object::Array(entries)))
}

/// Appends `widget` to the array under `key` in `dict`, or creates one holding
/// only it. `site` is [`Site::Inline`] or [`Site::Absent`].
fn push_under(
    dict: &mut Dictionary,
    site: Site,
    key: &[u8],
    widget: ObjectId,
) -> Result<(), String> {
    let reference = Object::Reference(widget);
    match site {
        Site::Inline => dict
            .get_mut(key)
            .and_then(Object::as_array_mut)
            .map(|array| array.push(reference))
            .map_err(|e| e.to_string()),
        Site::Absent | Site::Object(_) => {
            dict.set(key.to_vec(), Object::Array(vec![reference]));
            Ok(())
        }
    }
}

/// The one position of `needle` in `hay`, or `None` when it is absent or
/// occurs more than once.
fn only(hay: &[u8], needle: &[u8]) -> Option<usize> {
    let mut found = hay
        .windows(needle.len())
        .enumerate()
        .filter(|(_, window)| *window == needle)
        .map(|(at, _)| at);
    let first = found.next()?;
    found.next().is_none().then_some(first)
}

/// Finds both holes in the serialised update, writes the real `/ByteRange`
/// over its placeholder, and returns it.
///
/// `was` is the length of the file the update follows, so a position in the
/// update is `was` further along in the file.
fn fill_range(update: &mut [u8], was: usize) -> Result<[u64; 4], String> {
    let mut hole = Vec::with_capacity(RESERVED * 2 + 11);
    hole.extend_from_slice(b"/Contents<");
    hole.resize(hole.len() + RESERVED * 2, b'0');
    hole.push(b'>');
    let placed = |what: &str| {
        said!(
            "tpdf could not find the signature's {what} exactly once in the revision it \
             built, so it will not guess where to sign"
        )
    };
    let contents = only(update, &hole).ok_or_else(|| placed("value"))?;
    let range_at = only(update, RANGE_TEXT).ok_or_else(|| placed("byte range"))?;

    // `<` and `>` are part of the hole: the signature's value is the whole hex
    // string, delimiters included, which is what `integrity::covered` checks.
    let first = was + contents + b"/Contents".len();
    let second = first + RESERVED * 2 + 2;
    let end = was + update.len();
    let range = [0, first as u64, second as u64, (end - second) as u64];

    let width = RANGE_TEXT.len() - b"/ByteRange".len();
    let mut text = format!("[0 {} {} {}", range[1], range[2], range[3]).into_bytes();
    if text.len() + 1 > width {
        return Err(said!("this document is too large for tpdf to sign"));
    }
    text.resize(width - 1, b' ');
    text.push(b']');
    let at = range_at + b"/ByteRange".len();
    update[at..at + width].copy_from_slice(&text);
    Ok(range)
}

/// SHA-256 over the two pieces `range` covers, of `prior` followed by `update`.
///
/// Written against the two buffers rather than a joined copy, which on a
/// 300 MB document is 300 MB nobody needs.
fn covered_digest(prior: &[u8], update: &[u8], range: [u64; 4]) -> Vec<u8> {
    let was = prior.len();
    let (first, second) = (range[1] as usize, range[2] as usize);
    let mut hasher = Sha256::new();
    hasher.update(prior);
    hasher.update(&update[..first - was]);
    hasher.update(&update[second - was..]);
    hasher.finalize().to_vec()
}

#[cfg(test)]
mod tests;
