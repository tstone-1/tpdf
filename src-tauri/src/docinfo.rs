//! What a document says about itself --- its properties, its encryption, and
//! whether anybody signed it.
//!
//! ## The question a reader actually has
//!
//! Every other panel in this application is about the *content*: what is on the
//! pages, what a stranger wrote in the margin, where a cross-reference goes.
//! This one is about the *file*, and it exists because the questions it answers
//! were reachable only from a shell. Who produced this. When. Is it encrypted,
//! and what does that encryption forbid. Did anybody sign it, and does the
//! signature still cover the whole thing.
//!
//! Those are not idle questions for a document that arrives as a supplier's
//! compliance certificate, which is the case this was built against.
//!
//! ## Why `lopdf` and not PDFium, when PDFium can do it
//!
//! `fpdf_signature.h` is compiled into the vendored build --- all eight symbols
//! are exported, checked with `nm` rather than assumed --- so the signature half
//! of this could have gone through PDFium. It does not, for the reason
//! [`crate::annots`] gives at greater length: the object graph answers the whole
//! question in one parse the worker already knows how to do, and PDFium answers
//! only part of it. `FPDFSignatureObj_*` has no accessor for the signature
//! *field's* name or page, none for `/Location`, and nothing at all for the
//! `/Info` dictionary or the encryption dictionary --- so a PDFium
//! implementation would still need this parse and would then be a second
//! resolver disagreeing with it. That trap is recorded twice already.
//!
//! What PDFium's API is genuinely good for is a **differential**: two
//! independent readers of one file, compared. `signature-probe` implements that
//! comparison; see `docs/PLAN.md`.
//!
//! ## Encryption is readable without the password, and that is by design
//!
//! Every field this reports about encryption --- `/V`, `/R`, `/P`, `/Length` ---
//! is plaintext in the trailer's `/Encrypt` dictionary and has to be: a reader
//! needs them *before* it can decrypt anything. So the security summary is
//! always available, even for a document nothing here can open.
//!
//! The `/Info` strings are the opposite. On an encrypted document they are
//! ciphertext, and `lopdf` does not decrypt on load. [`scan`] asks it to decrypt
//! with the supplied password, or an empty user password when none was supplied.
//! The latter opens documents locked against editing but not reading. When
//! that fails the fields are **omitted and the omission is reported**, never
//! shown as the mojibake that decoding ciphertext as PDFDocEncoding produces.
//!
//! ## Nothing here says a signature is valid
//!
//! This fetches nothing and has no trust store of its own: whether the signer
//! chains to a root is the operating system's answer, asked by [`crate::trust`]
//! and reported beside the integrity verdict as [`Signature::trust`]; whether
//! the certificate was revoked is judged only from the revocation data the
//! document carries, by [`crate::revocation`], as [`Signature::revocation`].
//! `docs/TRAPS.md` is explicit that the UI must never imply more than that.
//!
//! What it reports is what the document *claims* --- the signer's name, reason
//! and date are strings the signer wrote, and are labelled as claimed --- plus
//! two things it checked. [`Signature::covers_whole_file`] needs no
//! cryptography and catches the common real failure: a document signed and
//! then appended to. [`Signature::integrity`], since 2026-09-26, is the one
//! field that is a verdict, and it is confined to its own type in
//! [`crate::integrity`], whose module note says exactly what each answer does
//! and does not claim --- above all, that "intact" is about the bytes and the
//! key, never about who holds the key. [`Signature::trust`], since 2026-09-27,
//! is the second, confined the same way to [`crate::trust`] and present only
//! on top of an intact or weak first. A signature's timestamp carries the
//! same two for its token and its authority since 2026-09-28
//! ([`Timestamp`]). Every other field stays a claim, and
//! `no_signature_field_may_carry_a_verdict` is still the compile error that
//! makes adding one a decision rather than a drift.

use lopdf::{Dictionary, Document, LoadOptions, Object};

use crate::annots::decode_text_string;
use crate::ber;
#[cfg(test)]
use crate::certificate::attribute_text;
use crate::certificate::MAX_VALUE_CHARS;
use crate::encoding::resolve;
use crate::fields;

use crate::encoding::MAX_DECODE;

// The certificate reading [`crate::integrity`], [`crate::trust`] and
// [`crate::revocation`] share with this module lives below all four, in
// [`crate::certificate`]. Re-exported under the names this module has always
// offered, so `docinfo::Certificate` and `docinfo::parse_certificate` remain
// paths; a verdict module names `crate::certificate` and never this one.
pub(crate) use crate::certificate::{
    certificate_date, certificates_of, common_name, distinguished_name, signer_certificate,
};
pub use crate::certificate::{parse_certificate, Certificate};

/// Most `/Info` entries reported. A document may carry arbitrary custom keys.
const MAX_FIELDS: usize = 64;

/// Most signature fields walked.
pub(crate) const MAX_SIGNATURES: usize = 32;

/// Most `/Fields` entries popped walking the form's field tree.
///
/// A bound on the work, not on the tree, and it is the one [`MAX_SIGNATURES`]
/// and the depth bound together do not give. Depth stops a chain; neither stops
/// *fan-out*, and a node whose `/Kids` names itself sixty-four times costs
/// 64^8 pops inside a bound of eight --- while `MAX_SIGNATURES` never fires,
/// because a group node carries no `/FT` and so emits no signature to count.
/// `links.rs`'s `MAX_TREE_NODES` bounds its own tree walk for exactly this
/// reason and in exactly this shape.
const MAX_FIELD_NODES: usize = 4_096;

/// The largest `/Contents` blob a certificate is parsed out of.
///
/// A real PKCS#7 blob is tens of kilobytes; the largest seen here is 184 KB, on
/// a document carrying a full chain and a timestamp. This bound exists because
/// the blob is attacker-chosen DER handed to a parser, and a document is free
/// to make it a megabyte of nesting. Exceeding it is reported through
/// [`Limits::certificates_unread`] rather than passed off as "no certificate".
pub(crate) const MAX_SIG_BLOB: usize = 1024 * 1024;

/// The `/Info` keys PDF 32000-1 §14.3.3 defines, in the order a reader wants.
///
/// Order is the point: a document's own dictionary order is arbitrary, and
/// listing Producer above Title because that is how the file happens to be laid
/// out reads as a bug. Anything not on this list is a custom key and follows.
const STANDARD: [&str; 8] = [
    "Title",
    "Author",
    "Subject",
    "Keywords",
    "Creator",
    "Producer",
    "CreationDate",
    "ModDate",
];

/// One line of the properties readout.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Field {
    /// The key, without its slash.
    pub name: String,
    /// The value, decoded and --- for the two date keys --- reformatted.
    pub value: String,
    /// Whether this key is one PDF 32000-1 defines, rather than the document's own.
    pub standard: bool,
}

/// What a document's encryption permits.
///
/// Named rather than a bit field, because `P = -60` is not something to put in
/// front of a reader, and because the mapping from bits to meanings **depends on
/// the revision** --- see [`permissions`].
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Permission {
    pub what: String,
    pub allowed: bool,
}

/// The document's encryption, read from the trailer.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Encryption {
    /// A reader-facing name for the algorithm: `RC4 40-bit`, `AES-256`.
    pub method: String,
    /// The standard security handler's revision, `/R`.
    pub revision: i64,
    /// Whether the reader got in without typing anything.
    ///
    /// True for a document encrypted against *editing* rather than reading ---
    /// the empty user password opens it, no prompt appears, and it is the
    /// commonest encrypted PDF there is. False when a password was supplied, and
    /// false when none opened it, which `Limits::locked` is the field for.
    ///
    /// **Nothing renders this**, and that is worth saying rather than leaving to
    /// be discovered: `properties.ts` declares it and the panel shows the method
    /// and the permissions. It was also unreachable in its `true` state until
    /// 2026-08-23 --- see `encryption_from_state` --- so a consumer added before
    /// then would have shown the wrong thing.
    pub opened_without_password: bool,
    /// What it permits, in a fixed order.
    pub permissions: Vec<Permission>,
}

/// What an appended revision changed, by the names the file itself uses.
///
/// **Not a verdict, and the wording is the guard.** Nothing here says a document
/// was tampered with, or that an append was legitimate. It says which objects
/// arrived and what the file calls them, which is a reading rather than a
/// judgement --- the same standing property every field in [`Signature`] has.
///
/// ## Why this exists
///
/// [`Signature::appended_bytes`] answers *when*: bytes were written after this
/// signature was made. It cannot answer *what*, and the two are not close.
/// Measured on a real DocuSign contract and on this repository's own two-signer
/// fixture, both of which append about nine kilobytes:
///
/// ```text
/// contract        15 added, 1 replaced   /DSS, /VRI, 7 streams; catalog gained /DSS
/// two-signers      5 added, 3 replaced   /Sig, /Annot/Widget, and a /Page changed
/// ```
///
/// The first is signature validation data --- an LTV addition, which every
/// signed PDF that is meant to verify years later carries. The second is a
/// second person signing, which changed a page to hold the new widget. Nine
/// kilobytes either way, and a reader shown only the size cannot tell them
/// apart.
///
/// ## How it is read, and why not by scanning the bytes
///
/// The document is parsed twice: once truncated to where the signature's range
/// ends, once whole. What the append did is the difference between the two
/// object tables. A byte scan over the appended range looks cheaper and is
/// wrong --- `docs/TRAPS.md` records that a grep sees nothing inside an object
/// stream, and a real appendix has one. It was also tried here, on the contract
/// above, and reported three objects as rewritten that the parser says were
/// never touched.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Appendix {
    /// Objects the appended revision defines that the signed revision did not.
    pub added: usize,
    /// Objects it defines differently from the signed revision.
    pub replaced: usize,
    /// Objects the signed revision had that the document no longer has.
    ///
    /// A later cross-reference section can mark an object free, and a reader
    /// then finds nothing where a page's content stream was. No object is
    /// written for that, so neither count above sees it: a page that lost
    /// what it draws read as an append that touched no page until
    /// 2026-10-09. Counted whichever form the section has, because readers
    /// differ on which they honour (`docinfo/freed.rs`). What the removed
    /// objects were called is not in `kinds`, which names what arrived.
    pub removed: usize,
    /// What the file calls them: `/Type`, with `/Subtype` where there is one.
    ///
    /// Sorted and de-duplicated, so the row is a set of kinds rather than a
    /// list of objects. An object with no `/Type` is named as such rather than
    /// dropped: a stream carrying a certificate has none, and silently omitting
    /// it would make an appendix of seven streams read as an appendix of two
    /// dictionaries.
    pub kinds: Vec<String>,
    /// Keys the catalog gained, which is where an LTV append announces itself.
    pub catalog_gained: Vec<String>,
    /// How many pages the append touched.
    ///
    /// The one count worth separating, because it is the difference between an
    /// append that changed what a reader sees and one that did not. A page is
    /// counted when its `/Page` object was added or replaced, and --- since
    /// 2026-10-05 --- when anything it draws from was: its content streams, its
    /// resources and what they name, its annotations and their fields, and
    /// what it inherits from the page tree above it. Before that a content
    /// stream written again under an untouched page object counted as no page
    /// at all, which is the append this count exists to show. A page that is
    /// no longer where it was in the document is counted too, and so is a
    /// page whose own object, or anything it drew from when it was signed,
    /// was removed (`removed`).
    ///
    /// **One change a page reaches is not counted: a signature put in a
    /// place the signed revision had empty for one** (`PageRead::signed_place`).
    /// The field and its widget are written again with the signature and its
    /// appearance, no page object is, and the widget is where and what the
    /// signed revision said. Until 2026-10-09 the page counted, through the
    /// `/Annots` entry it always had, and a form signed where it asked to be
    /// signed failed `verify --strict`. Anything else about that widget, and
    /// anything else the page reaches, still counts.
    ///
    /// Still a count and not a verdict: a page can be touched for reasons that
    /// change nothing on screen, and this does not claim otherwise. And what
    /// reaches no page is not in it --- the catalog's own entries, such as the
    /// form's defaults and the optional-content configuration.
    pub pages_touched: usize,
    /// The touched pages whose rewrite did one thing: list a new signature or
    /// timestamp field among the page's annotations.
    ///
    /// A field has to be listed in a page's `/Annots`, so signing or
    /// timestamping writes that list again --- the page object, or the array
    /// when the list is an object of its own --- and changes nothing the page
    /// draws. Without this a reader is told "1 page was rewritten" under a
    /// signature and takes it for a change to the page, which is the one
    /// thing they opened the row to rule out. A page is named here only when
    /// every part of that was proved: [`PageRead::listing`] for the page's own
    /// object, and `read_appendix` for what the page draws from --- no content
    /// stream, no resource however far down, no annotation it already had and
    /// nothing it inherits was added, changed or removed. What the new field
    /// brings, its appearance included, is the field's. Any other touched
    /// page is counted in `pages_touched` and nowhere else, so the two stay
    /// apart.
    pub pages_listing: Vec<PageListing>,
    /// Set when the appendix could not be read at all.
    ///
    /// The signed prefix has to parse on its own for the comparison to mean
    /// anything, and a document whose earlier revision is malformed is exactly
    /// the sort this must not lie about. An unreadable appendix is reported as
    /// unreadable; it is never reported as an empty one, because empty is the
    /// reassuring answer.
    pub unread: bool,
}

/// A page an append rewrote only to list a new field. See
/// [`Appendix::pages_listing`].
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PageListing {
    /// The page's number, counted from 1.
    pub page: u32,
    /// Whether every field it gained holds a document timestamp
    /// (`/SubFilter /ETSI.RFC3161`) rather than a signature.
    pub timestamp: bool,
}

/// One signature field, and what the document claims about it.
///
/// **No field here is a verdict.** See the module note.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Signature {
    /// The field's **fully qualified** name --- its ancestors' `/T` values and
    /// its own, joined with a period, as PDF 32000-1 §12.7.3.2 defines it and as
    /// Acrobat displays it. Empty when nothing in the chain is named.
    pub field: String,
    /// Whether the field carries a signature at all, or is an empty placeholder.
    pub signed: bool,
    /// `/Filter` --- the handler that wrote it, such as `Adobe.PPKLite`.
    pub handler: String,
    /// `/SubFilter` --- the encoding, such as `adbe.pkcs7.detached`.
    pub kind: String,
    /// `/Name`: who the signer says they are. Claimed, never checked.
    pub name: String,
    /// `/Reason`, as the signer wrote it.
    pub reason: String,
    /// `/Location`, as the signer wrote it.
    pub location: String,
    /// `/M`, the claimed signing time, reformatted.
    pub when: String,
    /// Whether `/ByteRange` reaches the file's last byte.
    ///
    /// The one thing in this struct that is checked rather than claimed, and it
    /// is false for a document that was signed and then appended to.
    pub covers_whole_file: bool,
    /// Whether `/ByteRange` begins at the file's first byte.
    ///
    /// [`Self::covers_whole_file`] is false both for a range that skips the
    /// head and for one followed by an append, and the panel says different
    /// things about the two (`coverageOf`). Until 2026-10-15 it told them
    /// apart by [`Self::appended_bytes`] alone, so a range that skipped the
    /// head *and* had an append read "everything up to the signature".
    pub starts_at_zero: bool,
    /// How many bytes the signature covers, and how many there are.
    pub covered_bytes: u64,
    /// The byte ranges and the excluded signature container passed structural validation.
    #[serde(default)]
    pub range_valid: bool,
    /// How many bytes sit **after** the last byte `/ByteRange` covers.
    ///
    /// This is the number a reader wants and `covered_bytes` cannot give them.
    /// `size - covered_bytes` is *not* the unprotected part: a detached
    /// signature leaves a hole for its own `/Contents` hex string, because a
    /// value cannot cover itself, and that hole is in every signed PDF ever
    /// written. On one real DocuSign contract it is **65,536 of the 74,637
    /// uncovered bytes**, so the total reads as an alarm about 73 KB of
    /// unprotected content when the part that was actually appended after
    /// signing is 9,101 bytes of validation data.
    ///
    /// Zero when the range ends at the last byte, which is the ordinary case
    /// for a document nobody has touched since it was signed.
    pub appended_bytes: u64,
    /// What that append actually contains, when there is one to read.
    ///
    /// `None` when nothing was appended. `Some` with
    /// [`Appendix::unread`] when there is an append this could not decompose ---
    /// which is a fact about tpdf, and never the same row as an empty appendix.
    pub appendix: Option<Appendix>,
    /// A DocMDP certification level, 1 to 3, when the signature carries one.
    ///
    /// 1 forbids every change, 2 permits filling in forms, 3 also permits
    /// annotating. `docs/TRAPS.md` records that this is **not** the
    /// discriminator it looks like --- a validator rejects edits the
    /// specification permits --- so it is reported and not acted on.
    pub certification: u8,
    /// The DocMDP level this signature's **lock** leaves the document at, 1
    /// to 3, or zero when it locks nothing of the document: [`lock_of`].
    ///
    /// A statement by an ordinary signature, where [`Self::certification`] is
    /// one by a certifying signature. Level 1 is what *lock the document
    /// after signing* writes.
    pub lock: u8,
    /// What the signing certificate says, when one could be read.
    ///
    /// `None` means either that the blob carried no certificate or that it
    /// could not be parsed; [`Limits::certificates_unread`] separates the two.
    pub certificate: Option<Certificate>,
    /// What a timestamp authority attested about when this signature existed.
    ///
    /// `None` is a signature with no RFC 3161 token, which is most of them ---
    /// 1 of 10 signed documents to hand carries one. A token that was present
    /// and would not parse is counted in [`Limits::timestamps_unread`] rather
    /// than reported as absent.
    pub timestamp: Option<Timestamp>,
    /// Whether the signature still covers the bytes it was made over.
    ///
    /// **The one verdict in this struct**, and a narrow one: see
    /// [`crate::integrity`] for exactly what each answer claims. `None` for a
    /// field nobody has signed, which has nothing to check.
    pub integrity: Option<crate::integrity::Integrity>,
    /// Whether the signer's certificate chains to a root this OS trusts.
    ///
    /// **The second verdict, and it rests on the first**: `Some` only when
    /// [`Signature::integrity`] is intact or weak, because for any other answer
    /// there is nothing to attribute to anybody. See [`crate::trust`] for the
    /// store it asks. **Judged at the time a timestamp attests** when the
    /// signature carries an intact token from an authority this computer
    /// trusts, and now otherwise (`docs/PLAN.md` §9, since 2026-09-28).
    pub trust: Option<crate::trust::Trust>,
    /// What the document's own revocation data says about the signer's
    /// certificate --- or, for a document timestamp, its authority's.
    ///
    /// **The third verdict**, and it rests where the second does: `Some`
    /// exactly when [`Signature::trust`] is. Nothing is fetched to reach it,
    /// so `none` --- a document carrying no revocation data --- is the
    /// ordinary answer and means *not checked*. See [`crate::revocation`].
    pub revocation: Option<crate::revocation::Revocation>,
    /// What the same data says about every certificate from the signer's up
    /// to its root, judged at the same moment, and which certificate decides
    /// the answer. `Some` exactly when [`Signature::revocation`] is; its
    /// first certificate is the signer's, with that answer. See
    /// [`crate::revocation::chain`]. Since 2026-09-28.
    pub revocation_chain: Option<crate::revocation::chain::Chain>,
    /// The PAdES baseline level this signature has the parts of, when it is a
    /// CAdES signature that holds. Set once every signature of the document
    /// has been read, because a level depends on the document timestamps made
    /// after it. See [`crate::pades`] for what this does and does not claim.
    #[serde(default)]
    pub pades: Option<crate::pades::Level>,
}

/// What [`crate::pades`] reads a level from. Each answer is a field handed
/// over as it stands; the rules about them are that module's.
impl crate::pades::Evidence for Signature {
    fn signed(&self) -> bool {
        self.signed
    }

    fn kind(&self) -> &str {
        &self.kind
    }

    fn integrity(&self) -> Option<&crate::integrity::Integrity> {
        self.integrity.as_ref()
    }

    fn appended_bytes(&self) -> u64 {
        self.appended_bytes
    }

    fn token(&self) -> Option<crate::pades::Token<'_>> {
        self.timestamp.as_ref().map(|token| crate::pades::Token {
            attested: token.attested,
            revocation_chain: token.revocation_chain.as_ref(),
        })
    }

    fn revocation_chain(&self) -> Option<&crate::revocation::chain::Chain> {
        self.revocation_chain.as_ref()
    }

    fn set_level(&mut self, level: Option<crate::pades::Level>) {
        self.pades = level;
    }
}

/// What a timestamp authority said about when a signature existed.
///
/// A signature's `/M` is whatever the signer's own computer clock read: free
/// text in the signature dictionary, written by the machine doing the signing.
/// An RFC 3161 token is a **different party's** statement, minted by a
/// timestamp authority and carried as an unsigned attribute on the signer.
/// That is the only reason this is worth reading separately --- the two answer
/// the same question from different places, and only one of them is anything
/// but the signer's own word.
///
/// **Checked since 2026-09-28, and [`Timestamp::when`] is still only the
/// token's word until [`Timestamp::attested`] says otherwise.** The worker
/// tests the token's own signature, its `messageDigest` against its `TSTInfo`,
/// its ESS binding to the authority's certificate, and its imprint against
/// what it is attached to --- [`crate::integrity::token`] --- and asks the OS
/// store about the authority with the timestamping purpose. The time is an
/// attested one only when that verdict is `intact` or `weak`; a broken token's
/// `genTime` is carried so the reader can see what it claimed, never shown as
/// attested. Since 2026-09-28 the authority's revocation is judged from the
/// document's own data ([`Timestamp::revocation`]), and an `intact` token from
/// a trusted, unrevoked authority is the moment the signer is judged at.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Timestamp {
    /// `genTime` from the token's `TSTInfo`, formatted as every date here is.
    ///
    /// **What the token states**, whatever its verdict. Read
    /// [`Timestamp::attested`] before treating it as a time anybody vouched for.
    pub when: String,
    /// The certificate the token itself is signed with --- the authority's.
    ///
    /// Read by the same [`parse_certificate`] the signer's certificate goes
    /// through, because a timestamp token **is** a CMS `SignedData`: the
    /// authority is its signer. No second implementation, which is what stops
    /// the two drifting into disagreeing about what a certificate says.
    pub authority: Option<Certificate>,
    /// Whether the token is sound and covers what it is attached to: the
    /// signature's value, or a document timestamp's signed range.
    ///
    /// `None` only from [`parse_timestamp_token`] on its own, which reads a
    /// token without anything to check it against; the scan always sets it.
    pub integrity: Option<crate::integrity::Integrity>,
    /// Whether the authority's certificate chains to a root this OS trusts,
    /// for timestamping. `Some` only beside an `intact` or `weak` verdict, by
    /// the rule [`Signature::trust`] follows.
    pub trust: Option<crate::trust::Trust>,
    /// Whether [`Timestamp::when`] is attested: the verdict is `intact` or
    /// `weak`. **Decided here, once, in the worker**, so the dialog and the
    /// command-line tool read one answer rather than each restating the rule.
    pub attested: bool,
    /// What the document's revocation data says about the authority's
    /// certificate, at the time the token states. `Some` exactly when
    /// [`Timestamp::trust`] is. Since 2026-09-28.
    pub revocation: Option<crate::revocation::Revocation>,
    /// The same, for every certificate from the authority's up to its root.
    /// `Some` exactly when [`Timestamp::revocation`] is. Since 2026-09-28.
    pub revocation_chain: Option<crate::revocation::chain::Chain>,
}

/// What could not be read, so nothing here is silently partial.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Limits {
    /// The document is encrypted and an empty user password did not open it.
    ///
    /// Nothing inside the object graph could be read --- not the `/Info` strings,
    /// not the signatures, not the structure tree --- because all of it is
    /// ciphertext. Everything reported alongside this flag is either from the
    /// trailer, which is plaintext by necessity, or from the raw bytes.
    pub locked: bool,
    /// `/Info` entries omitted because their value was unreadable or the count reached [`MAX_FIELDS`].
    pub fields_dropped: usize,
    /// Values shortened at [`MAX_VALUE_CHARS`].
    pub values_clipped: usize,
    /// Timestamp tokens present on a signature and not readable.
    ///
    /// Counted rather than swallowed, for the reason every other entry here is:
    /// a token dropped in silence reads as a signature nobody timestamped,
    /// which is the ordinary case and therefore the reassuring one.
    pub timestamps_unread: usize,
    /// Signature fields not walked, at [`MAX_SIGNATURES`] or [`MAX_FIELD_NODES`].
    ///
    /// One number for two bounds because they are one event to a reader: this
    /// scan declined to keep looking, so what it reports about signatures is
    /// incomplete. Which bound stopped it is a fact about the document's shape,
    /// not about what the reader can now trust.
    pub signatures_dropped: usize,
    /// `/Fields` entries that resolved to nothing usable.
    pub unreadable: usize,
    /// Signatures whose `/Contents` blob carried a certificate we could not read.
    ///
    /// Separate from a signature that simply has none, because the two want
    /// opposite readings: absent is a fact about the document, unread is a fact
    /// about tpdf, and reporting the second as the first would be tpdf agreeing
    /// with itself.
    pub certificates_unread: usize,
    /// Revocation data --- in the `/DSS`, or in a signature's CMS --- present
    /// and not readable: a stream that would not decode, a response that is
    /// not a successful basic one, anything over its size bound. Counted for
    /// the reason [`Limits::timestamps_unread`] is, and every revocation
    /// answer that would have been *good* or *none* beside it reads as not
    /// checked instead. Since 2026-09-28.
    pub revocation_unread: usize,
    /// Revocation data not read at a count bound ([`crate::revocation`]'s
    /// constants), with the same consequence.
    pub revocation_dropped: usize,
}

impl Limits {
    /// Whether anything was cut. The UI shows a notice on exactly this.
    #[must_use]
    pub fn any(&self) -> bool {
        self.locked
            || self.fields_dropped > 0
            || self.values_clipped > 0
            || self.signatures_dropped > 0
            || self.unreadable > 0
            || self.certificates_unread > 0
            || self.timestamps_unread > 0
            || self.revocation_unread > 0
            || self.revocation_dropped > 0
    }
}

/// Everything a document says about itself.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Properties {
    /// The PDF version, as `1.7` --- the catalog's `/Version` where it overrides
    /// the header, which is the only place a later version may be stated.
    pub version: String,
    /// The file's length in bytes.
    pub bytes: u64,
    /// How many pages, as PDFium counts them.
    pub pages: u32,
    /// How many revisions the file holds: one, plus one per incremental update.
    pub revisions: usize,
    /// The `/Info` dictionary, standard keys first.
    pub fields: Vec<Field>,
    /// The encryption, when there is any.
    pub encryption: Option<Encryption>,
    /// Every signature field, in the order the document lists them.
    pub signatures: Vec<Signature>,
    /// Whether the document carries a structure tree, so its reading order is
    /// its own rather than one this application inferred.
    ///
    /// `None` means the question could not be asked, which on a locked document
    /// is the true answer and `false` would not be.
    pub tagged: Option<bool>,
    /// Reason the page importer cannot preserve this catalog.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub import_refusal: Option<String>,
    /// `/Lang` from the catalog, when it states one.
    pub language: String,
    /// How many files are embedded in it, where that could be counted.
    pub attachments: Option<usize>,
    /// The embedded files themselves, in the document's order, for *Save an
    /// attachment* (`crate::attachments::list`). Defaulted so a reply written
    /// before the list existed still parses.
    #[serde(default)]
    pub embedded: Vec<crate::attachments::Embedded>,
    /// Document conformance claims from XMP and the early PDF/X Info keys.
    /// An Info-only result has zero packet bytes.
    pub xmp: Option<crate::xmp::Xmp>,
    /// What could not be read.
    pub limits: Limits,
    /// Time spent scanning, in milliseconds.
    pub scan_ms: f64,
}

/// Reads what a document says about itself.
///
/// # Errors
///
/// The bytes not parsing as a PDF, or a stream exceeding [`MAX_DECODE`]. A
/// failure is reported rather than answered with an empty readout, for the
/// reason [`crate::annots::scan`] gives: "this document states nothing" and
/// "this document could not be read" are different things to tell a reader.
///
/// **`password` is the reader's, when the document needed one, and it decides
/// whether this reads anything at all.** `lopdf` tries the empty password by
/// itself, so a permission-restricted document needs nothing here --- but one
/// behind a real password parses to a `Document` with **no objects in it**,
/// which loads cleanly and reports zero pages. Without the key that is
/// indistinguishable from a document that simply has none of what is being
/// looked for. See [`crate::progressive::RawDocument::password`].
pub fn scan(bytes: &[u8], page_count: u32, password: Option<&str>) -> Result<Properties, String> {
    scan_from(
        &crate::encoding::load(bytes, password)?,
        bytes,
        page_count,
        password,
    )
}

/// [`scan`] over a document somebody else parsed. See [`crate::annots::scan_from`].
///
/// **The encryption is still read from the document the load produced**, which
/// is what matters here and is unchanged: `lopdf` decrypts *at load*, so the
/// trailer entry is already gone by the time any of this runs and the state the
/// loader recorded is the only witness either way --- see `encryption_from_state`
/// below. A shared parse is the same document, decrypted by the same call.
///
/// # Errors
///
/// As [`scan`], less the parse it no longer does.
///
/// **Still takes the bytes**, alone among the five, and that is not an oversight
/// in the split: three of the things a reader sees here are not in the object
/// graph at all --- the file's size, how many revisions it carries, and the
/// appendix each signature does not cover, all of which are questions about the
/// byte stream. What the shared parse saves is the parse.
pub fn scan_from(
    document: &Document,
    bytes: &[u8],
    page_count: u32,
    password: Option<&str>,
) -> Result<Properties, String> {
    scan_judged(
        document,
        bytes,
        page_count,
        password,
        crate::trust::Anchors::System,
        now_seconds(),
    )
}

/// [`scan`] with the roots and the present a test chooses: the seam the
/// revocation and attested-moment tests reach the whole scan through, with
/// their own authorities as the only anchors and no keychain touched.
#[cfg(test)]
pub(crate) fn scan_at(
    bytes: &[u8],
    anchors: crate::trust::Anchors<'_>,
    now: u64,
) -> Result<Properties, String> {
    scan_judged(
        &crate::encoding::load(bytes, None)?,
        bytes,
        1,
        None,
        anchors,
        now,
    )
}

fn scan_judged(
    document: &Document,
    bytes: &[u8],
    page_count: u32,
    password: Option<&str>,
    anchors: crate::trust::Anchors<'_>,
    now: u64,
) -> Result<Properties, String> {
    let started = std::time::Instant::now();

    let mut limits = Limits::default();

    // Read the encryption before decrypting, because `lopdf::decrypt` clears the
    // trailer entry it reports on --- so asking afterwards answers "none" for a
    // document that is plainly encrypted.
    //
    // **Two routes, and which one answers says which document this is.** The
    // trailer is still there only for a document the load could *not*
    // authenticate; for every one it could --- including every empty-password
    // document, unprompted and encrypted --- the record `lopdf` kept is the only
    // thing left. See `encryption_from_state`.
    let encryption = read_encryption(document).or_else(|| encryption_from_state(document));

    // **Already decrypted, or still locked --- there is no third case, and the
    // `decrypt("")` that used to stand here was the second half of the same
    // mistake.** `lopdf` authenticates during the load, trying the empty
    // password and then whatever the reader supplied, and it clears
    // `is_encrypted` when it succeeds. So a document that reaches here still
    // reporting `is_encrypted` is one no password opened, and calling `decrypt`
    // on it can only fail; one that does not is already in the clear, and
    // calling `decrypt` on it returns `NotEncrypted` --- which the old code read
    // as "locked".
    let readable = !document.is_encrypted();
    limits.locked = !readable;

    let encryption = encryption.map(|mut e| {
        // What the reader is told is whether *they* had to type anything, which
        // is the question the panel is answering. A permission-restricted
        // document opened on the empty password answers yes here and always
        // did; what changed is that such a document now reports its encryption
        // at all.
        e.opened_without_password = readable && password.is_none();
        e
    });

    let fields = if readable {
        read_fields(document, &mut limits)
    } else {
        Vec::new()
    };
    let mut signatures = if readable {
        let mut budget = SignatureBudget::new(crate::integrity::MAX_HASHED);
        let judging = Judging::of(document, &mut limits, anchors, now);
        let mut signatures = read_signatures(
            document,
            bytes.len() as u64,
            bytes,
            &mut limits,
            &mut budget,
            &judging,
        );
        assign_pades(
            &mut signatures,
            document,
            bytes,
            password,
            &judging,
            &mut budget,
        );
        signatures
    } else {
        Vec::new()
    };
    // What each append contains, for the signatures that have one. Done here
    // rather than inside `read_signatures` because it needs the document's
    // *bytes* and its password, and that function is given neither -- it reads
    // the object graph, which is the parse this compares against.
    //
    // Only for a signature with an appendix, so a document nobody has touched
    // since it was signed pays nothing. `end` is recovered rather than carried:
    // `appended_bytes` is `size - end` by construction, so the subtraction is
    // exact and there is no second field to keep in step with the first.
    for signature in &mut signatures {
        if signature.appended_bytes == 0 {
            continue;
        }
        let end = (bytes.len() as u64).saturating_sub(signature.appended_bytes);
        signature.appendix = Some(read_appendix(bytes, end as usize, password));
    }

    let catalog = if readable {
        document.catalog().ok()
    } else {
        None
    };
    let (embedded, attachments) = catalog.map_or_else(
        || (Vec::new(), None),
        |_| crate::attachments::list_with_count(document),
    );
    let language = catalog
        .and_then(|c| c.get(b"Lang").ok())
        .and_then(|o| resolve(document, o).as_str().ok())
        .map(decode_text_string)
        .unwrap_or_default();

    Ok(Properties {
        version: version_of(document, bytes),
        bytes: bytes.len() as u64,
        pages: page_count,
        revisions: revisions_in(bytes),
        fields,
        encryption,
        signatures,
        import_refusal: crate::merge::check_import_catalog(document).err(),
        tagged: catalog.and_then(|c| {
            if !c.has(b"StructTreeRoot") {
                return Some(false);
            }
            match c.get_deref(b"StructTreeRoot", document) {
                Ok(Object::Dictionary(_)) => Some(true),
                Ok(Object::Null) => Some(false),
                _ => None,
            }
        }),
        language,
        attachments,
        embedded,
        xmp: catalog.and_then(|c| conformance(document, c)),
        limits,
        scan_ms: started.elapsed().as_secs_f64() * 1000.0,
    })
}

/// A `/Name` entry's value, or `""`.
///
/// Names are ASCII by construction in every key read here, so the lossy
/// conversion cannot lose anything --- but it is written once rather than at
/// each of the five call sites, which is what stops one of them differing.
fn name_of(document: &Document, dict: &Dictionary, key: &[u8]) -> String {
    dict.get(key)
        .ok()
        .and_then(|o| resolve(document, o).as_name().ok())
        .map(|name| String::from_utf8_lossy(name).into_owned())
        .unwrap_or_default()
}

/// One text string entry, decoded. Empty when the key is absent or is not a
/// string --- the same shape as [`name_of`], for the same reason.
fn text_of(document: &Document, dict: &Dictionary, key: &[u8]) -> String {
    dict.get(key)
        .ok()
        .and_then(|o| resolve(document, o).as_str().ok())
        .map(decode_text_string)
        .unwrap_or_default()
}

/// The version the document conforms to.
///
/// The header states one and the catalog's `/Version` may state a later one ---
/// PDF 32000-1 §7.5.2, which exists so an incremental update can raise the
/// version without rewriting the first line. The later of the two wins, and
/// "later" is a string comparison only because every version is `1.n` with a
/// single digit; a document claiming `2.0` sorts correctly under it anyway.
pub(crate) fn version_of(document: &Document, bytes: &[u8]) -> String {
    let header = if document.version.is_empty() {
        // `lopdf` fills this from the header, so an empty one means it could not
        // read the line. Take it from the bytes rather than reporting nothing.
        bytes
            .get(..9)
            .and_then(|head| head.strip_prefix(b"%PDF-"))
            .map(|rest| String::from_utf8_lossy(rest).trim().to_string())
            .unwrap_or_default()
    } else {
        document.version.clone()
    };

    let catalog = document
        .catalog()
        .ok()
        .map(|c| name_of(document, c, b"Version"))
        .unwrap_or_default();

    if catalog > header {
        catalog
    } else {
        header
    }
}

/// How many revisions the file holds.
///
/// [`crate::verify::revision_ends`]: an end-of-file marker that follows a
/// `startxref` and its offset. Until 2026-10-04 this counted the five bytes
/// `%%EOF` wherever they stood and said a stream holding them would inflate
/// it. One did: an uncompressed CMap ends with that PostScript comment, and a
/// real document of one revision with three such CMaps was shown as four.
/// Nothing decides anything on this number --- *was this appended to after
/// signing* is answered by [`Signature::covers_whole_file`] --- but a reader
/// is shown it.
fn revisions_in(bytes: &[u8]) -> usize {
    let Some((first_xref, original_length)) = freed::linearized_layout(bytes) else {
        return crate::verify::revision_ends(bytes);
    };
    let mut count = 0;
    let mut early_marker = false;
    let mut paired = false;
    for (offset, end) in crate::verify::revision_footers(bytes) {
        count += 1;
        if count == 1 {
            early_marker = end > first_xref && offset.iter().all(|&digit| digit == b'0');
        } else if count == 2 && early_marker && end <= original_length {
            let pointer = std::str::from_utf8(offset)
                .ok()
                .and_then(|s| s.parse::<usize>().ok());
            paired = pointer == Some(first_xref)
                && bytes[end..original_length]
                    .iter()
                    .all(u8::is_ascii_whitespace);
        }
    }
    count - usize::from(paired)
}

/// Reads what `lopdf` recorded when it decrypted the document.
///
/// **The other half of [`read_encryption`], and between them they cover every
/// encrypted document rather than only the locked ones.** The trailer route can
/// only answer while `/Encrypt` is still there, and `lopdf` strips it --- along
/// with the dictionary object --- the moment it authenticates. It tries the
/// empty password by itself, so *every* permission-restricted document, the
/// commonest encrypted PDF there is, arrived at that route with nothing left to
/// read and was reported as not encrypted at all. Measured 2026-08-23 on
/// `incr-encrypted-open.pdf`: AES-256, and the panel said nothing.
///
/// That also made [`Encryption::opened_without_password`] unreachable in its
/// `true` state --- the only path producing a value was the one where
/// authentication had *failed* --- which is a field documented as meaningful
/// with no reachable value, and `docs/TRAPS.md` has that family.
///
/// What survives the load is `Document::encryption_state`, which holds the
/// version, revision, key length, permission bits and crypt filters that the
/// dictionary carried. So this reports the same facts from the record `lopdf`
/// keeps rather than from the bytes it removed.
fn encryption_from_state(document: &Document) -> Option<Encryption> {
    let state = document.encryption_state.as_ref()?;
    let method = state
        .crypt_filters()
        .get(state.default_stream_filter())
        .map(|filter| String::from_utf8_lossy(filter.method()).into_owned())
        .unwrap_or_default();
    // `key_length` is in **bytes** where `/Length` is in bits, measured against
    // the fixtures rather than read off the field's name.
    let length = state.key_length().map_or(40, |bytes| (bytes * 8) as i64);

    Some(Encryption {
        method: named_method(state.version(), &method, length),
        revision: state.revision(),
        // As in `read_encryption`: the caller is the only place that knows.
        opened_without_password: false,
        // `bits()` is a `u64` with the same low bits the `/P` integer had, and
        // `permissions` only tests bits --- so the sign `/P` carries, which is
        // what sets bits 9 to 12 on a revision-2 document, is preserved by the
        // positions rather than by the value.
        permissions: permissions(state.revision(), state.permissions().bits() as i64),
    })
}

/// Reads the trailer's encryption dictionary.
///
/// **Must be called before [`Document::decrypt`]**, which removes the trailer
/// entry and the object it points at --- so the same call afterwards reports an
/// unencrypted document, which is the opposite of the truth. It is also too late
/// for any document the *load* authenticated, which is what
/// [`encryption_from_state`] is for.
fn read_encryption(document: &Document) -> Option<Encryption> {
    let entry = document.trailer.get(b"Encrypt").ok()?;
    let dict = resolve(document, entry).as_dict().ok()?;

    let number = |key: &[u8]| -> i64 {
        dict.get(key)
            .ok()
            .and_then(|o| resolve(document, o).as_i64().ok())
            .unwrap_or_default()
    };

    let v = number(b"V");
    let r = number(b"R");
    // §7.6.3.2: absent means 40, and it is stated in bits.
    let length = match number(b"Length") {
        0 => 40,
        other => other,
    };

    Some(Encryption {
        method: method_of(document, dict, v, length),
        revision: r,
        // Filled in by the caller, which is the only place that knows.
        opened_without_password: false,
        permissions: permissions(r, number(b"P")),
    })
}

/// A reader-facing name for the algorithm.
fn method_of(document: &Document, dict: &Dictionary, v: i64, length: i64) -> String {
    // §7.6.5: from V4 on, the algorithm is named by the crypt filter rather than
    // by `/V`, and `/Length` in the filter overrides the document's.
    let filter = dict
        .get(b"CF")
        .ok()
        .and_then(|o| resolve(document, o).as_dict().ok())
        .and_then(|cf| cf.get(b"StdCF").ok())
        .and_then(|o| resolve(document, o).as_dict().ok());
    let method = filter
        .map(|f| name_of(document, f, b"CFM"))
        .unwrap_or_default();

    named_method(v, &method, length)
}

/// The reader-facing name, from the three facts both routes can supply.
///
/// Shared rather than written twice, because the two routes read the same
/// document through different windows and a reader must not see the method
/// change depending on whether they typed a password.
fn named_method(v: i64, method: &str, length: i64) -> String {
    match (v, method) {
        (_, "AESV3") => "AES-256".to_string(),
        (_, "AESV2") => "AES-128".to_string(),
        (_, "None") => "none".to_string(),
        (5, _) => "AES-256".to_string(),
        (4, _) | (2, _) | (1, _) => format!("RC4 {length}-bit"),
        (other, _) => format!("unknown (/V {other})"),
    }
}

/// What the permission bits mean, which depends on the revision.
///
/// PDF 32000-1 Table 22 defines bits 9 to 12 only from revision 3 --- for
/// revision 2 they are reserved and set to 1, so reading them as permissions
/// would report every old document as permitting everything it actually
/// forbids. Under revision 2 each of those four questions is answered by the
/// coarser bit that does cover it, which is what every other reader does:
/// checked against `qpdf --show-encryption` on a real `R = 2, P = -60`
/// document, where all eight lines agree.
///
/// Bit numbers are as the specification writes them, so bit 3 is value 4.
fn permissions(revision: i64, p: i64) -> Vec<Permission> {
    let bit = |n: u32| -> bool { p & (1 << (n - 1)) != 0 };
    let old = revision < 3;

    let print = bit(3);
    let modify = bit(4);
    let extract = bit(5);
    let annotate = bit(6);

    let named = [
        ("Print", print),
        (
            "Print at high resolution",
            if old { print } else { bit(12) && print },
        ),
        ("Copy text and graphics", extract),
        (
            "Extract for accessibility",
            if old { extract } else { bit(10) },
        ),
        ("Change the content", modify),
        ("Add or change comments", annotate),
        ("Fill in form fields", annotate || (!old && bit(9))),
        ("Assemble pages", if old { modify } else { bit(11) }),
    ];

    named
        .into_iter()
        .map(|(what, allowed)| Permission {
            what: what.to_string(),
            allowed,
        })
        .collect()
}

/// The catalog's XMP packet, decoded.
///
/// A `/Metadata` stream is *usually* stored uncompressed --- the specification
/// wants a packet readable by a tool that does not parse PDF at all --- but a
/// filter is legal and Acrobat writes one, so this decompresses when it must.
/// A stream that will not decode is reported as an unread packet rather than as
/// an absent one, which is the same distinction [`crate::xmp::Xmp::unread`]
/// exists for one level down.
pub(crate) fn read_xmp(document: &Document, catalog: &Dictionary) -> Option<crate::xmp::Xmp> {
    let object = catalog.get(b"Metadata").ok()?;
    let unread = |bytes| crate::xmp::Xmp {
        bytes,
        unread: true,
        ..Default::default()
    };
    let Ok(stream) = resolve(document, object).as_stream() else {
        return Some(unread(0));
    };
    let stored = &stream.content;
    if stored.is_empty() {
        return Some(unread(0));
    }
    if !stream.dict.has(b"Filter") {
        return Some(crate::xmp::scan(stored));
    }
    let Ok(filters) = stream.filters() else {
        return Some(unread(stored.len()));
    };
    if filters.is_empty() {
        return Some(crate::xmp::scan(stored));
    }
    // A lone identity filter leaves the XML unchanged. A named crypt filter
    // may also have been applied when lopdf decrypted the document.
    if filters == [b"Crypt".as_slice()] {
        let params = stream
            .dict
            .get(b"DecodeParms")
            .ok()
            .map(|o| resolve(document, o));
        let params = match params {
            Some(Object::Array(items)) if items.len() == 1 => Some(resolve(document, &items[0])),
            other => other,
        };
        let name = match params {
            None | Some(Object::Null) => Some(b"Identity".as_slice()),
            Some(Object::Dictionary(dict)) if !dict.has(b"Name") => Some(b"Identity".as_slice()),
            Some(Object::Dictionary(dict)) => dict
                .get(b"Name")
                .ok()
                .and_then(|o| resolve(document, o).as_name().ok()),
            _ => None,
        };
        let already_decoded = name.is_some_and(|n| {
            n == b"Identity"
                || document.encryption_state.as_ref().is_some_and(|state| {
                    state.encrypt_metadata() && state.crypt_filters().contains_key(n)
                }) && stream
                    .dict
                    .get(b"DecodeParms")
                    .and_then(Object::as_dict)
                    .and_then(|dict| dict.get(b"Name"))
                    .and_then(Object::as_name)
                    .ok()
                    == Some(n)
        });
        return Some(if already_decoded {
            crate::xmp::scan(stored)
        } else {
            unread(stored.len())
        });
    }
    match stream.decompressed_content_with_limit(crate::xmp::MAX_PACKET) {
        Ok(packet) if !packet.is_empty() => Some(crate::xmp::scan(&packet)),
        _ => Some(unread(stored.len())),
    }
}

/// Combine XMP claims with the identification keys used by early PDF/X editions.
fn conformance(document: &Document, catalog: &Dictionary) -> Option<crate::xmp::Xmp> {
    let mut claims = read_xmp(document, catalog);
    if let Ok(info) = document
        .trailer
        .get_deref(b"Info", document)
        .and_then(Object::as_dict)
    {
        let text = |key: &[u8]| {
            info.get_deref(key, document)
                .and_then(Object::as_str)
                .ok()
                .filter(|bytes| bytes.len() <= 128)
                .map(decode_text_string)
        };
        let version = text(b"GTS_PDFXVersion");
        let level = text(b"GTS_PDFXConformance");
        let legacy = match (version.as_deref(), level.as_deref()) {
            (Some("PDF/X-1:2001"), Some("PDF/X-1a:2001")) => Some("PDF/X-1a:2001"),
            (
                value @ Some(
                    "PDF/X-1:2001" | "PDF/X-1a:2001" | "PDF/X-1a:2003" | "PDF/X-2:2003"
                    | "PDF/X-3:2002" | "PDF/X-3:2003",
                ),
                _,
            ) => value,
            _ => None,
        };
        if let Some(value) = legacy {
            let list = &mut claims.get_or_insert_with(Default::default).conformance;
            if !list.iter().any(|other| other == value) {
                list.push(value.to_owned());
                list.sort();
            }
        }
    }
    claims
}

/// Reads the `/Info` dictionary, standard keys first.
fn read_fields(document: &Document, limits: &mut Limits) -> Vec<Field> {
    let Some(dict) = document
        .trailer
        .get(b"Info")
        .ok()
        .and_then(|o| resolve(document, o).as_dict().ok())
    else {
        return Vec::new();
    };

    let mut fields: Vec<Field> = Vec::new();
    let mut seen: Vec<String> = Vec::new();

    let take = |name: String, object: &Object, fields: &mut Vec<Field>, limits: &mut Limits| {
        let raw = match resolve(document, object) {
            Object::String(bytes, _) => decode_text_string(bytes),
            Object::Name(bytes) => String::from_utf8_lossy(bytes).into_owned(),
            Object::Integer(n) => n.to_string(),
            Object::Real(n) => n.to_string(),
            Object::Boolean(b) => b.to_string(),
            // Anything else is not a value to show a reader. Reported rather
            // than skipped silently: an `/Info` entry that is an array is a
            // malformed document, and saying nothing looks like an absent key.
            _ => {
                limits.fields_dropped += 1;
                return;
            }
        };
        let standard = STANDARD.contains(&name.as_str());
        let value = if standard && (name == "CreationDate" || name == "ModDate") {
            format_date(&raw)
        } else {
            raw
        };
        if value.is_empty() {
            return;
        }
        fields.push(Field {
            name,
            value: clip(value, limits),
            standard,
        });
    };

    for key in STANDARD {
        if let Ok(object) = dict.get(key.as_bytes()) {
            seen.push(key.to_string());
            take(key.to_string(), object, &mut fields, limits);
        }
    }

    for (key, object) in dict.iter() {
        let name = String::from_utf8_lossy(key).into_owned();
        if seen.contains(&name) {
            continue;
        }
        if fields.len() >= MAX_FIELDS {
            limits.fields_dropped += 1;
            continue;
        }
        take(name, object, &mut fields, limits);
    }

    fields
}

/// Shortens a value that would otherwise fill the dialog, counting what it cut.
fn clip(value: String, limits: &mut Limits) -> String {
    if value.chars().count() <= MAX_VALUE_CHARS {
        return value;
    }
    limits.values_clipped += 1;
    value.chars().take(MAX_VALUE_CHARS).collect()
}

/// Reformats a PDF date into something a person reads.
///
/// The wire format is `D:YYYYMMDDHHmmSSOHH'mm'` (§7.9.4), where everything after
/// the year is optional and `O` is `+`, `-` or `Z`. Anything that does not parse
/// is returned **unchanged** rather than dropped: a date this cannot read is
/// still a date, and showing the raw string beats showing nothing.
struct PdfDate<'a> {
    digits: &'a str,
    zone: &'a str,
    offset_minutes: i32,
    utc_seconds: Option<u64>,
}

impl<'a> PdfDate<'a> {
    fn parse(raw: &'a str) -> Option<Self> {
        let body = raw.strip_prefix("D:").unwrap_or(raw);
        let (digits, zone) = body.split_at(body.bytes().take_while(u8::is_ascii_digit).count());
        if !matches!(digits.len(), 4 | 6 | 8 | 10 | 12 | 14) {
            return None;
        }
        let year: u16 = digits[..4].parse().ok()?;
        let part = |at, default| {
            digits
                .get(at..at + 2)
                .map_or(Some(default), |pair| pair.parse::<u8>().ok())
        };
        // The DER calendar starts at 1970. Earlier dates still display, using
        // the same leap-year pattern in a later 400-year Gregorian cycle.
        let calendar_year = if year < 1970 { 2000 + year % 400 } else { year };
        let local = der::DateTime::new(
            calendar_year,
            part(4, 1)?,
            part(6, 1)?,
            part(8, 0)?,
            part(10, 0)?,
            part(12, 0)?,
        )
        .ok()?;
        let offset_minutes = match zone {
            "" | "Z" | "Z00'00'" | "Z00'00" | "Z0000" => 0,
            _ => {
                let offset = zone.strip_prefix(['+', '-'])?;
                let hours = offset.get(..2)?;
                let rest = &offset[2..];
                let minutes = match rest {
                    "" | "'" => "00",
                    _ => {
                        let rest = rest.strip_prefix('\'').unwrap_or(rest);
                        rest.strip_suffix('\'').unwrap_or(rest)
                    }
                };
                if !hours.bytes().all(|b| b.is_ascii_digit())
                    || minutes.len() != 2
                    || !minutes.bytes().all(|b| b.is_ascii_digit())
                {
                    return None;
                }
                let h = hours.parse::<i32>().ok()?;
                let m = minutes.parse::<i32>().ok()?;
                if h >= 24 || m >= 60 {
                    return None;
                }
                (h * 60 + m) * if zone.starts_with('-') { -1 } else { 1 }
            }
        };
        let utc_seconds = (year >= 1970)
            .then(|| {
                local
                    .unix_duration()
                    .as_secs()
                    .checked_add_signed(-i64::from(offset_minutes) * 60)
            })
            .flatten();
        Some(Self {
            digits,
            zone,
            offset_minutes,
            utc_seconds,
        })
    }
}

fn format_date(raw: &str) -> String {
    let Some(date) = PdfDate::parse(raw) else {
        return raw.to_owned();
    };
    let digits = date.digits;
    let at = |from: usize, len: usize| digits.get(from..from + len);

    let mut out = digits[..4].to_string();
    if let Some(month) = at(4, 2) {
        out.push('-');
        out.push_str(month);
    }
    if let Some(day) = at(6, 2) {
        out.push('-');
        out.push_str(day);
    }
    if let Some(hour) = at(8, 2) {
        out.push(' ');
        out.push_str(hour);
        out.push(':');
        out.push_str(at(10, 2).unwrap_or("00"));
        if let Some(second) = at(12, 2) {
            out.push(':');
            out.push_str(second);
        }
    }

    if date.zone.starts_with('Z') {
        out.push_str(" UTC");
    } else if !date.zone.is_empty() {
        let minutes = date.offset_minutes.unsigned_abs();
        out.push_str(&format!(
            " {}{:02}:{:02}",
            &date.zone[..1],
            minutes / 60,
            minutes % 60
        ));
    }
    out
}

/// Reads every signature field the form declares.
///
/// The walk is bounded in all three directions a form can grow --- `/Fields` is
/// a tree, so it is hostile input of the same shape [`crate::outline`] bounds
/// its depth against; a document can declare more fields than anybody would
/// read; and it can make one node the parent of many, which neither of the
/// other two bounds touches. Depth is bounded at eight, emitted signatures at
/// [`MAX_SIGNATURES`], and popped entries at [`MAX_FIELD_NODES`]. All three
/// report through [`Limits`].
///
/// `size` is the file's length and `bytes` the file itself. They are separate
/// because the byte-range tests state a size with no file behind it; with
/// `bytes` empty every range fails [`crate::integrity::covered`], so what those
/// tests assert about coverage cannot be disturbed by the verdict. `budget` is
/// what remains of [`crate::integrity::MAX_HASHED`] for the whole document.
/// How far the walk over a form's signature fields goes.
fn signature_bounds() -> fields::Bounds {
    fields::Bounds {
        nodes: MAX_FIELD_NODES,
        depth: Some(8),
        dedup: false,
        names: true,
        order: fields::Order::Document,
    }
}

/// Historical revision checks share both allowances with the initial survey.
struct SignatureBudget {
    hashing: u64,
    coverage: usize,
}

impl SignatureBudget {
    fn new(hashing: u64) -> Self {
        Self {
            hashing,
            // Two hex digits per byte, with equal room for PDF whitespace or padding.
            coverage: 4 * MAX_SIG_BLOB * MAX_SIGNATURES,
        }
    }
}

fn read_signatures(
    document: &Document,
    size: u64,
    bytes: &[u8],
    limits: &mut Limits,
    budget: &mut SignatureBudget,
    judging: &Judging<'_>,
) -> Vec<Signature> {
    // The traversal is `fields.rs`; what stays here is what to do with a node.
    // The two are separated because the same tree is walked by `redact.rs` with
    // different bounds and a different question, and one bounded loop between
    // them is one place for a hostile `/Kids` to be refused.
    let bounds = signature_bounds();

    // The walk collects; the judging comes after, because an archive
    // timestamp judges what came before it (`archive_moment`), so the
    // document timestamps are read first, the one reaching furthest first,
    // and each signature is read knowing the moments those after it attest.
    // Owned: the walk lends each node for the length of one visit. A field
    // dictionary is a handful of references, so the copy is cheap.
    let mut found: Vec<(String, Dictionary)> = Vec::new();
    let cut = fields::walk(document, &bounds, |node| {
        let Some(field) = node.dict else {
            limits.unreadable += 1;
            return fields::Flow::Leaf;
        };

        if terminal_signature(document, field) {
            if found.len() < MAX_SIGNATURES {
                found.push((node.name, field.clone()));
            } else {
                limits.signatures_dropped += 1;
            }
        }
        fields::Flow::Descend
    });

    let reach: Vec<Option<(bool, u64)>> = found
        .iter()
        .map(|(_, field)| signed_reach(document, field))
        .collect();
    let mut order: Vec<usize> = (0..found.len()).collect();
    order.sort_by_key(|&at| match reach[at] {
        Some((true, end)) => (0, std::cmp::Reverse(end)),
        _ => (1, std::cmp::Reverse(0)),
    });
    let mut archives: Vec<Archive> = Vec::new();
    let mut read: Vec<Option<Signature>> = vec![None; found.len()];
    for at in order {
        let (name, field) = &found[at];
        let archive = reach[at].and_then(|(_, end)| archive_moment(&archives, end));
        let Some(signature) = read_signature(
            document,
            field,
            name.clone(),
            size,
            bytes,
            limits,
            budget,
            judging,
            archive,
        ) else {
            continue;
        };
        if let (Some((true, end)), Some(moment)) = (reach[at], archiving(&signature)) {
            archives.push(Archive { end, at: moment });
        }
        read[at] = Some(signature);
    }
    let out: Vec<Signature> = read.into_iter().flatten().collect();

    // What the walk itself could not do. Both are additions rather than
    // assignments: the closure above has already counted what it met, and these
    // are the two refusals only the walk can see.
    limits.signatures_dropped += cut.dropped;
    limits.unreadable += cut.too_deep + usize::from(cut.unreadable_root);

    out
}

/// A later document timestamp seals validation data only when the data was
/// already in its revision. The CMS of either signature is at the byte-range
/// hole the integrity check matched to it, so only the shared DSS can have
/// come from a subsequent revision. Read that DSS from the timestamp's prefix
/// and ask the same signature checks with it. Use the current field walk so
/// the indices and any later archive moments still refer to the same fields.
fn assign_pades(
    signatures: &mut [Signature],
    document: &Document,
    bytes: &[u8],
    password: Option<&str>,
    judging: &Judging<'_>,
    budget: &mut SignatureBudget,
) {
    let mut revisions = std::collections::BTreeMap::new();
    let mut current_dss = None;
    let count = signatures.len();
    crate::pades::assign_with_seals(signatures, |at, stamp_at, stamp| {
        if stamp.covers_whole_file {
            return true;
        }
        // At most one extra read per eligible timestamp, at most MAX_SIGNATURES
        // of those. Cache just the verdicts and share the document's hash budget.
        let proved: &mut Vec<bool> = revisions.entry(stamp_at).or_insert_with(|| {
            let Some(end) = (bytes.len() as u64).checked_sub(stamp.appended_bytes) else {
                return Vec::new();
            };
            // end fits usize because it is at most bytes.len().
            let Ok(prefix) = load_revision(&bytes[..end as usize], password) else {
                return Vec::new();
            };
            if prefix.is_encrypted() {
                return Vec::new();
            }
            let material = read_dss(&prefix);
            drop(prefix);
            // Unrelated appends often leave all validation inputs identical.
            // Compare the bounded DER and read limits before spending any more
            // of the document's hash budget. The per-signature CMS is already
            // tied to its original bytes by the integrity check.
            if material == *current_dss.get_or_insert_with(|| read_dss(document)) {
                return vec![true; count];
            }
            if budget.hashing == 0 {
                return Vec::new();
            }
            let historical = Judging::from_material(material, judging.anchors, judging.now);
            let mut limits = Limits::default();
            let reports = read_signatures(
                document,
                bytes.len() as u64,
                bytes,
                &mut limits,
                budget,
                &historical,
            );
            let Some(archive) = reports.get(stamp_at) else {
                return Vec::new();
            };
            let archive = std::slice::from_ref(archive);
            reports
                .iter()
                .map(|s| {
                    crate::pades::level_with_seals(s, archive, |_, _| true)
                        == Some(crate::pades::Level::Lta)
                })
                .collect()
        });
        proved.get(at) == Some(&true)
    });
}

/// Every signed signature field's `/Contents` --- the CMS, or for a document
/// timestamp the token, ended where its structure ends --- by the field's
/// full name, in the order [`read_signatures`] reports the fields, and the
/// `/DSS`'s certificates beside them.
///
/// **For adding long-term validation data to a document already signed**
/// (`sign_dss::survey`): the app process, which fetches, has to be told which
/// certificates to ask about, and they are in these values. Read by the walk
/// and the bounds the scan reads them by --- [`MAX_SIGNATURES`],
/// [`MAX_FIELD_NODES`], [`MAX_SIG_BLOB`] --- so a field the scan reports and
/// this does not is one of the two having been cut, which `complete` says: a
/// value that is absent, all zeros or over the bound is an empty entry and
/// `complete` false, and so is a walk that was cut.
pub(crate) struct Values {
    /// `(full name, value)` for each field with a `/V`; the value is empty
    /// when it could not be read.
    pub(crate) values: Vec<(String, Vec<u8>)>,
    /// The `/DSS`'s certificates, DER.
    pub(crate) store: Vec<Vec<u8>>,
    /// Whether every signed field was reached and its value read.
    pub(crate) complete: bool,
    /// Whether the scan's own reading of the `/DSS` left any of it out or
    /// could not read some of it: every revocation answer then reads as not
    /// checked, whatever is added.
    pub(crate) store_cut: bool,
}

/// [`Values`] of a parsed document.
pub(crate) fn signature_values(document: &Document) -> Values {
    let bounds = signature_bounds();
    let mut values = Vec::new();
    let mut complete = true;
    let cut = fields::walk(document, &bounds, |node| {
        let Some(field) = node.dict else {
            complete = false;
            return fields::Flow::Leaf;
        };
        if terminal_signature(document, field) {
            let sig = match signature_value(document, field) {
                Ok(Some(sig)) => sig,
                Ok(None) => return fields::Flow::Descend,
                Err(()) => {
                    complete = false;
                    return fields::Flow::Descend;
                }
            };
            // Only a signed value past the bound is one left out: a form
            // of exactly that many signatures and other fields after
            // them is whole.
            if values.len() >= MAX_SIGNATURES {
                complete = false;
                return fields::Flow::Leaf;
            }
            let mut unread = 0;
            let value = signature_contents(document, sig, MAX_SIG_BLOB, &mut unread);
            complete &= value.is_some();
            values.push((node.name, value.unwrap_or_default()));
        }
        fields::Flow::Descend
    });
    complete &= !cut.unreadable_root && cut.dropped == 0 && cut.too_deep == 0;
    let store = read_dss(document);
    Values {
        values,
        store_cut: store.dropped > 0 || store.unread > 0,
        store: store.certificates,
        complete,
    }
}

/// A moment an archive timestamp attests, and how far into the file its
/// signed range reaches: everything written before `end` existed at `at`.
#[derive(Clone, Copy, Debug)]
struct Archive {
    end: u64,
    at: u64,
}

/// Whether a signature field is a document timestamp, and where the signed
/// range its `/ByteRange` states ends --- `None` for an unsigned field, or a
/// range that does not start at the file's first byte, which covers nothing
/// before it and so can archive nothing.
fn signed_reach(document: &Document, field: &Dictionary) -> Option<(bool, u64)> {
    let sig = inherited(document, field, b"V").and_then(|o| resolve(document, o).as_dict().ok())?;
    let end = range_end(document, sig)?;
    Some((name_of(document, sig, b"SubFilter") == "ETSI.RFC3161", end))
}

/// Where the signed range a signature's `/ByteRange` states ends, or `None` for a
/// range that does not start at the file's first byte.
fn range_end(document: &Document, sig: &Dictionary) -> Option<u64> {
    let range = sig
        .get(b"ByteRange")
        .ok()
        .and_then(|o| resolve(document, o).as_array().ok())?;
    let numbers: Vec<i64> = range
        .iter()
        .map(|o| resolve(document, o).as_i64().ok())
        .collect::<Option<_>>()?;
    if numbers.len() < 2 || numbers.len() % 2 != 0 || numbers[0] != 0 {
        return None;
    }
    let last = numbers.chunks_exact(2).last()?;
    u64::try_from(last[0].checked_add(last[1])?).ok()
}

/// The moment the earliest archive timestamp covering a signed range that
/// ends at `end` attests: one whose own range reaches further, so it was made
/// over everything this range holds. The earliest, because each later one
/// protects the earlier, and what an archive proves is that the data existed
/// by then --- the first proof is the strongest statement (ETSI EN 319 102-1
/// §5.6.2 validates at the earliest proven time).
fn archive_moment(archives: &[Archive], end: u64) -> Option<u64> {
    archives
        .iter()
        .filter(|archive| archive.end > end)
        .map(|archive| archive.at)
        .min()
}

/// The moment a document timestamp attests for what it covers, when it may:
/// intact, its authority trusted now or at a later archive's moment, nothing on
/// its chain revoked, and its time inside its authority's certificate --- the
/// rule [`attested_moment`] applies to a signature's own token. `None` for
/// anything else.
fn archiving(signature: &Signature) -> Option<u64> {
    if signature.kind != "ETSI.RFC3161" {
        return None;
    }
    let stamp = signature.timestamp.as_ref()?;
    let at = utc_seconds(&stamp.when)?;
    let certificate = stamp.authority.as_ref()?;
    let intact = stamp
        .integrity
        .as_ref()
        .is_some_and(|i| i.verdict == crate::integrity::Verdict::Intact);
    let trusted = stamp.trust.as_ref().is_some_and(|t| {
        matches!(
            t.standing,
            crate::trust::Standing::Trusted | crate::trust::Standing::TrustedAtTimestamp
        )
    });
    let revoked = stamp
        .revocation_chain
        .as_ref()
        .is_some_and(|c| c.standing == crate::revocation::Status::Revoked);
    let from = utc_seconds(&certificate.from)?;
    let until = utc_seconds(&certificate.until)?;
    (intact && trusted && !revoked && (from..=until).contains(&at)).then_some(at)
}

/// A `YYYY-MM-DD HH:MM:SS UTC` date, as this module formats every date, in
/// seconds since the epoch.
fn utc_seconds(text: &str) -> Option<u64> {
    let digits: Vec<u32> = text
        .strip_suffix(" UTC")?
        .split(['-', ' ', ':'])
        .map(|part| part.parse().ok())
        .collect::<Option<_>>()?;
    let [year, month, day, hour, minute, second] = digits[..] else {
        return None;
    };
    let at = der::DateTime::new(
        u16::try_from(year).ok()?,
        u8::try_from(month).ok()?,
        u8::try_from(day).ok()?,
        u8::try_from(hour).ok()?,
        u8::try_from(minute).ok()?,
        u8::try_from(second).ok()?,
    )
    .ok()?;
    Some(at.unix_duration().as_secs())
}

/// Reads one signature field. `archive` is the moment an archive timestamp
/// later in the file attests for everything this signature's range holds, when
/// one does: the timestamp authorities in it are then judged at that moment
/// rather than now (PAdES B-LTA).
#[allow(clippy::too_many_arguments)]
fn read_signature(
    document: &Document,
    field: &Dictionary,
    name: String,
    size: u64,
    bytes: &[u8],
    limits: &mut Limits,
    budget: &mut SignatureBudget,
    judging: &Judging<'_>,
    archive: Option<u64>,
) -> Option<Signature> {
    let text = |dict: &Dictionary, key: &[u8]| -> String { text_of(document, dict, key) };
    let mut out = Signature {
        field: name,
        ..Signature::default()
    };

    // No `/V` is a signature *field* nobody has signed --- a form waiting for
    // one. Reported rather than dropped: "this document has an unsigned
    // signature field" is a fact about it, and an empty list would say the
    // opposite.
    let sig = match signature_value(document, field) {
        Ok(Some(value)) => value,
        Ok(None) => return Some(out),
        Err(()) => {
            limits.unreadable += 1;
            return None;
        }
    };

    out.signed = true;
    out.handler = name_of(document, sig, b"Filter");
    out.kind = name_of(document, sig, b"SubFilter");
    out.name = text(sig, b"Name");
    out.reason = text(sig, b"Reason");
    out.location = text(sig, b"Location");
    let claimed = text(sig, b"M");
    out.when = format_date(&claimed);

    // Every entry an integer, or nothing: the verdict must not be computed over
    // a range from which a non-integer was quietly dropped, which shifts every
    // pair after it. The byte counts below keep their older, lenient reading.
    let mut strict: Vec<i64> = Vec::new();
    if let Some(range) = sig
        .get(b"ByteRange")
        .ok()
        .and_then(|o| resolve(document, o).as_array().ok())
    {
        let numbers: Vec<i64> = range
            .iter()
            .filter_map(|o| resolve(document, o).as_i64().ok())
            .collect();
        if numbers.len() == range.len() {
            strict.clone_from(&numbers);
        }
        // Pairs of (offset, length). An odd count is malformed, and the last
        // half-pair is dropped rather than read as an offset with no length.
        // **Saturating, because these are the document's numbers and nothing
        // says they add up.** Three lengths of `i64::MAX` are a legal array and
        // a five-line file to write; `.sum()` on them overflows `u64`, which is
        // a panic under `cargo test`'s debug assertions and a wrapped total in
        // the shipped build --- a signature reported as covering eight bytes of
        // a 900-byte file. Saturating says "more than there is", which is what
        // the panel then compares against the file's size and refuses.
        out.covered_bytes = numbers
            .chunks_exact(2)
            .map(|pair| u64::try_from(pair[1]).unwrap_or_default())
            .fold(0_u64, u64::saturating_add);
        // Where the covered bytes stop. Everything past it was written after
        // this signature was made, which is the one part of `size -
        // covered_bytes` that is evidence of anything: the rest is the hole the
        // signature leaves for its own `/Contents`, and every detached
        // signature has one.
        let end = numbers
            .chunks_exact(2)
            .last()
            .map(|last| last[0].saturating_add(last[1]))
            .and_then(|end| u64::try_from(end).ok());
        out.appended_bytes = end.map_or(0, |end| size.saturating_sub(end));
        out.starts_at_zero = numbers.first() == Some(&0);
    }

    // A *document* timestamp is a signature whose `/Contents` is the token
    // itself rather than a CMS carrying one as an attribute --- PDF 2.0
    // §12.8.5, `/SubFilter /ETSI.RFC3161`. Its signer is the authority, so the
    // certificate read above is the TSA's; the timestamp is the whole point of
    // the field rather than an attribute on something else. So its trust is
    // asked with the timestamping purpose: an authority's certificate is
    // issued for that and nothing else, and judged for signing documents it
    // would read as issued for the wrong thing.
    let document_timestamp = out.kind == "ETSI.RFC3161";
    let purpose = purpose_of(&out.kind);

    out.certification = certification_of(document, sig);
    out.lock = lock_of(document, field, sig);
    out.certificate = read_certificate(document, sig, limits);
    // Coverage and the cryptographic verdict use the same validated byte range.
    let contents = sig
        .get(b"Contents")
        .ok()
        .and_then(|o| resolve(document, o).as_str().ok());
    let pieces = contents
        .ok_or(crate::integrity::Why::Range)
        .and_then(|raw| {
            crate::integrity::covered_bounded(bytes, &strict, raw, &mut budget.coverage)
        });
    out.range_valid = pieces.is_ok();
    out.covers_whole_file = out.range_valid && out.appended_bytes == 0;
    let blob = signature_contents(document, sig, MAX_SIG_BLOB, &mut limits.timestamps_unread);
    let budget = &mut budget.hashing;
    let integrity = match pieces {
        Err(crate::integrity::Why::Budget) => {
            crate::integrity::Integrity::unchecked(crate::integrity::Why::Budget)
        }
        range => crate::integrity::check_pieces(range.ok(), blob.as_deref(), &out.kind, budget),
    };

    // What this signature's own CMS carries toward revocation, and its
    // token's: the Adobe archival attribute, the `crls` sets, and both
    // certificate sets as candidate issuers. Beside the `/DSS`, which every
    // signature shares.
    let mut own = crate::revocation::Material::default();
    let mut token = None;
    let mut authority_chain = Vec::new();
    if let Some(blob) = &blob {
        own.extend(&crate::revocation::Material::of_cms(blob));
        if document_timestamp {
            token = Some(blob.clone());
        } else if let Some((timestamp, bytes, vouched)) = read_timestamp_token(
            blob,
            &mut limits.timestamps_unread,
            budget,
            judging,
            archive,
        ) {
            own.extend(&crate::revocation::Material::of_cms(&bytes));
            out.timestamp = Some(timestamp);
            token = Some(bytes);
            authority_chain = vouched;
        }
    }
    limits.revocation_dropped += own.dropped;
    let own = crate::revocation::Pool::new(&own);
    limits.revocation_unread += own.unread;
    let pools = [&judging.dss, &own];

    // Whose certificates each chain is judged over: the signer's, as its
    // `sid` names it, and the authority's --- and, as candidate issuers for
    // both, the signature's certificate set and its token's, beside the
    // pools' own. One population for every certificate on both chains, so a
    // certificate whose data checked out has its issuer on the walk too.
    let signer = blob.as_deref().and_then(identified);
    let authority = token.as_deref().and_then(identified);
    let mut population: Vec<x509_cert::Certificate> = Vec::new();
    for certificate in signer
        .iter()
        .chain(authority.iter())
        .flat_map(|(_, set)| set.iter())
    {
        if !population.contains(certificate) {
            population.push(certificate.clone());
        }
    }
    // Along the chain the store vouched for when it vouched, since the
    // population is the unsigned certificate sets (`revocation::chain`).
    let judged = |leaf: &x509_cert::Certificate,
                  vouched: &[Vec<u8>],
                  moment: crate::revocation::Moment,
                  budget: &mut u64| {
        let vouched: Vec<x509_cert::Certificate> = vouched
            .iter()
            .filter_map(|der| der::Decode::from_der(der).ok())
            .collect();
        if let Some(answer) = crate::revocation::chain::along(
            &vouched,
            &population,
            &pools,
            moment,
            judging.now,
            budget,
        ) {
            return answer;
        }
        let own = crate::revocation::judge(leaf, &population, &pools, moment, judging.now, budget);
        let chain = crate::revocation::chain::chain(
            leaf,
            &own,
            &population,
            &pools,
            moment,
            judging.now,
            budget,
        );
        (own, chain)
    };

    // The authority first, because whether the signer is judged at the time
    // it attests depends on it: on its token being intact, its standing
    // trusted, and neither its certificate nor any above it revoked, nor out
    // of its dates then.
    let stated = token.as_deref().and_then(gen_time_seconds);
    if !document_timestamp {
        if let (Some(timestamp), Some((leaf, _)), Some(stated)) =
            (out.timestamp.as_mut(), authority.as_ref(), stated)
        {
            if timestamp.trust.is_some() {
                let moment = crate::revocation::Moment {
                    basis: crate::revocation::Basis::Stated,
                    at: stated,
                };
                let (own, chain) = judged(leaf, &authority_chain, moment, budget);
                timestamp.revocation = Some(own);
                timestamp.revocation_chain = Some(chain);
            }
        }
    }
    let attested = if document_timestamp {
        None
    } else {
        out.timestamp
            .as_ref()
            .zip(token.as_deref())
            .zip(stated)
            .and_then(|((timestamp, token), at)| attested_moment(timestamp, token, at))
    };

    if attributable(&integrity) {
        let extra = &judging.dss_certificates;
        // A document timestamp's signer is judged at the moment a later
        // archive timestamp attests, as a token's authority is.
        let at = attested.or(archive.filter(|_| document_timestamp));
        let (trust, signer_chain) = match (&blob, at) {
            (None, _) => (
                crate::trust::Trust::unchecked(crate::trust::Doubt::Certificate),
                Vec::new(),
            ),
            (Some(blob), Some(at)) => {
                crate::trust::of_blob_at(blob, extra, purpose, at, judging.anchors)
            }
            (Some(blob), None) => {
                crate::trust::of_blob_vouching(blob, extra, purpose, judging.now, judging.anchors)
            }
        };
        out.trust = Some(trust);
        // The moment the signer's revocation is judged at: the attested one
        // when there is one; for a document timestamp, whose signer is the
        // authority, the time its token states; otherwise the signer's `/M`,
        // which is only their word, and failing that the present.
        let moment = match (attested, document_timestamp.then_some(stated).flatten()) {
            (Some(at), _) => crate::revocation::Moment {
                basis: crate::revocation::Basis::Attested,
                at,
            },
            (None, Some(at)) => crate::revocation::Moment {
                basis: crate::revocation::Basis::Stated,
                at,
            },
            (None, None) => match pdf_date_seconds(&claimed) {
                Some(at) => crate::revocation::Moment {
                    basis: crate::revocation::Basis::Claimed,
                    at,
                },
                None => crate::revocation::Moment {
                    basis: crate::revocation::Basis::Now,
                    at: judging.now,
                },
            },
        };
        if let Some((leaf, _)) = &signer {
            let (own, chain) = judged(leaf, &signer_chain, moment, budget);
            out.revocation = Some(own);
            out.revocation_chain = Some(chain);
        }
    }

    if document_timestamp {
        if let Some(blob) = &blob {
            out.timestamp = match parse_timestamp_token(blob) {
                // The field's own verdict and standing *are* the token's:
                // copied, not computed twice, so the range is hashed once.
                Some(timestamp) => Some(Timestamp {
                    attested: attributable(&integrity),
                    integrity: Some(integrity.clone()),
                    trust: out.trust.clone(),
                    revocation: out.revocation.clone(),
                    revocation_chain: out.revocation_chain.clone(),
                    ..timestamp
                }),
                None => {
                    limits.timestamps_unread += 1;
                    None
                }
            };
        }
    }
    out.integrity = Some(integrity);
    Some(out)
}

/// What a field's signer is trusted **for**: attesting a time for a document
/// timestamp, whose signer is the authority, and signing documents otherwise.
fn purpose_of(kind: &str) -> crate::trust::Purpose {
    if kind == "ETSI.RFC3161" {
        crate::trust::Purpose::Timestamping
    } else {
        crate::trust::Purpose::Documents
    }
}

/// What every signature in one document is judged with: the roots, the
/// present, and the document's own `/DSS` --- read once, parsed once, shared.
pub(crate) struct Judging<'a> {
    pub(crate) anchors: crate::trust::Anchors<'a>,
    pub(crate) now: u64,
    /// The `/DSS`'s revocation data, parsed.
    pub(crate) dss: crate::revocation::Pool,
    /// The `/DSS`'s certificates, DER: candidate issuers for the chain the OS
    /// builds, beside each signature's own set.
    pub(crate) dss_certificates: Vec<Vec<u8>>,
}

impl<'a> Judging<'a> {
    /// Reads the document's `/DSS`, counting into `limits` what it could not.
    pub(crate) fn of(
        document: &Document,
        limits: &mut Limits,
        anchors: crate::trust::Anchors<'a>,
        now: u64,
    ) -> Self {
        let material = read_dss(document);
        limits.revocation_dropped += material.dropped;
        let judging = Self::from_material(material, anchors, now);
        limits.revocation_unread += judging.dss.unread;
        judging
    }

    fn from_material(
        material: crate::revocation::Material,
        anchors: crate::trust::Anchors<'a>,
        now: u64,
    ) -> Self {
        Judging {
            anchors,
            now,
            dss: crate::revocation::Pool::new(&material),
            dss_certificates: material.certificates,
        }
    }
}

/// The catalog's `/DSS` (PDF 2.0 §12.8.4.3, ETSI EN 319 142-1 §5.4.2): its
/// `/Certs`, `/OCSPs` and `/CRLs` arrays of streams, and the same three under
/// each `/VRI` entry (`/Cert`, `/OCSP`, `/CRL`), which name streams the
/// top-level arrays usually hold as well --- duplicates are kept once.
///
/// **Bounded before anything is decoded**: each stream through
/// `decompressed_content_with_limit` at its kind's size bound, so a
/// 2 KB document declaring a gigabyte of revocation list costs nothing, and
/// the counts are [`crate::revocation::Material`]'s. A stream with a filter
/// that will not decode inside its bound is **unread**, never used raw ---
/// raw content is only what an unfiltered stream holds. Attacker-chosen
/// bytes, read in the worker like every other part of this scan.
///
/// **And the counts bound the decoding, not only what is kept** (2026-09-28).
/// An indirect object is decoded once whichever arrays name it, and at most
/// as many streams of each kind are decoded as `Material` keeps of that kind
/// --- one more is counted dropped without being decoded. Before, every item
/// was decoded and the counts applied afterwards, so an array naming one small
/// stream that inflates to 8 MiB a thousand times inflated 8 GB to keep one
/// list.
fn read_dss(document: &Document) -> crate::revocation::Material {
    read_dss_with(document, &mut dss_content)
}

/// One `/DSS` stream's content within `bound`: decoded when it has a filter,
/// as it is when it has none, `None` when it will not decode inside the bound.
pub(crate) fn dss_content(stream: &lopdf::Stream, bound: usize) -> Option<Vec<u8>> {
    if stream.dict.has(b"Filter") {
        stream.decompressed_content_with_limit(bound).ok()
    } else {
        (stream.content.len() <= bound).then(|| stream.content.clone())
    }
}

/// [`read_dss`], with `decode` the one place a stream's content is had: split
/// so a test can count the decoding.
fn read_dss_with(
    document: &Document,
    decode: &mut dyn FnMut(&lopdf::Stream, usize) -> Option<Vec<u8>>,
) -> crate::revocation::Material {
    let mut out = crate::revocation::Material::default();
    let Some(dss) = document
        .catalog()
        .ok()
        .and_then(|catalog| catalog.get(b"DSS").ok())
        .and_then(|o| resolve(document, o).as_dict().ok())
    else {
        return out;
    };
    #[derive(Clone, Copy, PartialEq, Eq, Hash)]
    enum Kind {
        Certificate,
        Response,
        List,
    }
    let bound = |kind: Kind| match kind {
        Kind::Certificate => crate::trust::MAX_CERTIFICATE_BYTES,
        Kind::Response => crate::revocation::MAX_RESPONSE_BYTES,
        Kind::List => crate::revocation::MAX_LIST_BYTES,
    };
    let most = |kind: Kind| match kind {
        Kind::Certificate => crate::revocation::MAX_DSS_CERTIFICATES,
        Kind::Response => crate::revocation::MAX_RESPONSES,
        Kind::List => crate::revocation::MAX_LISTS,
    };
    // What has been decoded, by kind and object, and how many of each kind.
    let mut seen: std::collections::HashSet<(Kind, lopdf::ObjectId)> =
        std::collections::HashSet::new();
    let mut decoded: std::collections::HashMap<Kind, usize> = std::collections::HashMap::new();
    let mut take =
        |dict: &Dictionary, key: &[u8], kind: Kind, out: &mut crate::revocation::Material| {
            let Some(array) = dict
                .get(key)
                .ok()
                .and_then(|o| resolve(document, o).as_array().ok())
            else {
                return;
            };
            for item in array {
                if let Object::Reference(id) = item {
                    if !seen.insert((kind, *id)) {
                        continue;
                    }
                }
                let Ok(stream) = resolve(document, item).as_stream() else {
                    out.unread += 1;
                    continue;
                };
                let count = decoded.entry(kind).or_insert(0);
                if *count >= most(kind) {
                    out.dropped += 1;
                    continue;
                }
                *count += 1;
                let Some(content) = decode(stream, bound(kind)) else {
                    out.unread += 1;
                    continue;
                };
                match kind {
                    Kind::Certificate => out.certificate(content),
                    Kind::Response => out.response(&content),
                    Kind::List => out.list(content),
                }
            }
        };
    take(dss, b"Certs", Kind::Certificate, &mut out);
    take(dss, b"OCSPs", Kind::Response, &mut out);
    take(dss, b"CRLs", Kind::List, &mut out);
    if let Some(vri) = dss
        .get(b"VRI")
        .ok()
        .and_then(|o| resolve(document, o).as_dict().ok())
    {
        for (at, (_, entry)) in vri.iter().enumerate() {
            if at >= crate::revocation::MAX_VRI {
                out.dropped += 1;
                continue;
            }
            let Ok(entry) = resolve(document, entry).as_dict() else {
                continue;
            };
            take(entry, b"Cert", Kind::Certificate, &mut out);
            take(entry, b"OCSP", Kind::Response, &mut out);
            take(entry, b"CRL", Kind::List, &mut out);
        }
    }
    out
}

/// The certificate `blob`'s `SignerInfo.sid` names --- a signature's signer,
/// or a token's authority --- with `blob`'s whole certificate set. `None` when
/// that certificate cannot be identified, which the trust standing beside it
/// has already reported.
fn identified(blob: &[u8]) -> Option<(x509_cert::Certificate, Vec<x509_cert::Certificate>)> {
    use cms::content_info::ContentInfo;
    use cms::signed_data::SignedData;
    use der::Decode;

    let info = ContentInfo::from_der(blob).ok()?;
    let signed: SignedData = crate::certificate::read_signed(&info).ok()?;
    let (subject, matched) = signer_certificate(&signed)?;
    if !matched {
        return None;
    }
    let subject = subject.clone();
    let set = certificates_of(&signed).into_iter().cloned().collect();
    Some((subject, set))
}

/// The time a timestamp attests, when it may stand for when the signature
/// existed: the token `intact` (not `weak` --- SHA-1 does not show the time
/// belongs to this signature), its authority `trusted` for timestamping by
/// this computer's store, neither its certificate nor any above it revoked by
/// the document's own data, and `at` inside that certificate's dates. Anything less and the
/// signer is judged now, as before 2026-09-28.
fn attested_moment(timestamp: &Timestamp, token: &[u8], at: u64) -> Option<u64> {
    use cms::content_info::ContentInfo;
    use cms::signed_data::SignedData;
    use der::Decode;

    let intact = timestamp
        .integrity
        .as_ref()
        .is_some_and(|i| i.verdict == crate::integrity::Verdict::Intact);
    // Trusted now, or at the moment an archive timestamp attests.
    let trusted = timestamp.trust.as_ref().is_some_and(|t| {
        matches!(
            t.standing,
            crate::trust::Standing::Trusted | crate::trust::Standing::TrustedAtTimestamp
        )
    });
    // The authority's own certificate, or any above it: an issuing authority
    // the document shows revoked vouches for nothing below it.
    let revoked = timestamp
        .revocation
        .as_ref()
        .is_some_and(|r| r.standing == crate::revocation::Status::Revoked)
        || timestamp
            .revocation_chain
            .as_ref()
            .is_some_and(|c| c.standing == crate::revocation::Status::Revoked);
    if !intact || !trusted || revoked {
        return None;
    }
    let info = ContentInfo::from_der(token).ok()?;
    let signed: SignedData = crate::certificate::read_signed(&info).ok()?;
    let (authority, matched) = signer_certificate(&signed)?;
    let validity = &authority.tbs_certificate.validity;
    let from = validity.not_before.to_unix_duration().as_secs();
    let until = validity.not_after.to_unix_duration().as_secs();
    (matched && (from..=until).contains(&at)).then_some(at)
}

/// A PDF date string (PDF 32000-1 §7.9.4) as seconds since the epoch, when
/// it states at least a year and every part it states is in range. The
/// offset is applied; one that is missing is read as UTC, as the
/// specification's own default is "unknown" and a moment has to be somewhere.
fn pdf_date_seconds(raw: &str) -> Option<u64> {
    PdfDate::parse(raw)?.utc_seconds
}

/// Seconds since the epoch, now: the moment every trust question is asked at.
fn now_seconds() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// Whether a verdict leaves anything to attribute to a signer.
///
/// Only `intact` and `weak`: an altered signature's signer vouched for bytes
/// that are no longer there, a broken one's signed nothing that checks out, and
/// an unchecked one's was not looked at. "Trusted" beside any of those would be
/// read as softening it, so [`Signature::trust`] is `None` for them.
fn attributable(integrity: &crate::integrity::Integrity) -> bool {
    use crate::integrity::Verdict;
    matches!(integrity.verdict, Verdict::Intact | Verdict::Weak)
}

/// Reads the signer's certificate out of the `/Contents` blob.
///
/// `/Contents` holds DER: a CMS `ContentInfo` wrapping a `SignedData`, whose
/// optional `certificates` set carries the signer's certificate and usually the
/// chain above it. The set is *unordered* --- taking its first element would
/// name a certificate authority as the signer about as often as not --- so the
/// signer is identified through `SignerInfo.sid`, which is either an issuer and
/// serial pair or a subject key identifier.
///
/// Returns `None` and leaves `limits` untouched when there is simply nothing to
/// read; increments [`Limits::certificates_unread`] when there was and it could
/// not be parsed.
fn read_certificate(
    document: &Document,
    sig: &Dictionary,
    limits: &mut Limits,
) -> Option<Certificate> {
    read_certificate_bounded(document, sig, limits, MAX_SIG_BLOB)
}

/// [`read_certificate`] with its bound named, so a test can make a *valid* blob
/// exceed it.
///
/// The bound cannot be tested with an oversized piece of garbage: refusing it
/// and parsing it and failing produce the same `None` and the same increment,
/// so such a test passes whether the guard is there or not --- which is what
/// the first version of it did, and a mutation deleting the guard survived it.
/// Handing a real signature's blob a bound of a hundred bytes is the only
/// arrangement where the two outcomes differ.
fn read_certificate_bounded(
    document: &Document,
    sig: &Dictionary,
    limits: &mut Limits,
    bound: usize,
) -> Option<Certificate> {
    let der_bytes = &signature_contents(document, sig, bound, &mut limits.certificates_unread)?;

    match parse_certificate(der_bytes) {
        Some(certificate) => Some(certificate),
        None => {
            limits.certificates_unread += 1;
            None
        }
    }
}

/// One signature's `/Contents` blob, ended where its structure ends and bounded.
///
/// A signature is written by reserving a fixed span and filling it, so the blob
/// is right-padded with zeros to whatever the writer reserved. Those are not
/// part of the encoding and a decoder is entitled to reject them.
///
/// All zeros is a reserved-but-unwritten placeholder, not a failure --- so that
/// case leaves the counter alone, and a mutation that increments there is
/// caught by `an_untouched_placeholder_is_absent_rather_than_unread`. It has to
/// be answered **before** the walk, which would otherwise read the leading
/// `00 00` as a well-formed empty value.
///
/// [`ber::to_definite_length`] decides where the blob ends by reading its
/// structure, which is what closed the two defects the trailing-zero scan this
/// replaced had: a value ending in a legitimate `0x00` lost it, and a BER blob
/// lost its end-of-contents markers. It also rewrites indefinite lengths, so a
/// signature no parser here could read now reaches one. See the traps of those
/// names.
///
/// **`bound` is applied twice, and the first one is the load-bearing half.**
/// The walk is itself a parser on attacker-chosen bytes, so bounding only its
/// *output* lets a document choose how much work the walk does. The input check
/// is deliberately looser than the output one --- see the comment on it.
fn signature_contents(
    document: &Document,
    sig: &Dictionary,
    bound: usize,
    unread: &mut usize,
) -> Option<Vec<u8>> {
    let raw = sig
        .get(b"Contents")
        .ok()
        .and_then(|o| resolve(document, o).as_str().ok())?;
    if raw.iter().all(|byte| *byte == 0) {
        return None;
    }

    // Bounded **before** the BER walk, not only after it. `ber` is a parser on
    // the same attacker-chosen bytes as `cms` and `der`, and the bound below
    // was the only one --- so a 200 MB `/Contents` was measured, walked once
    // per constructed level, and copied into an allocation its own size before
    // being declared too large. `docs/THREAT-MODEL.md` §T6.8 claims the blob is
    // capped before the parser sees it; this is the line that makes that true
    // of every parser rather than of two out of three.
    //
    // Twice the bound rather than the bound itself, and the factor is the whole
    // of the reasoning. `bound` measures the walk's *output*, and rewriting can
    // make a value shorter: an indefinite level costs four bytes (`30 80` and
    // the `00 00` that closes it) where a definite one costs two. So the most a
    // blob can shrink is half, and it cannot reach half --- with `L` levels
    // around content of `c` bytes the input is `4L + c` and the output `2L + c`,
    // whose ratio is under 2 for every `L` and every `c`, approaching it only as
    // the content vanishes and the nesting grows without bound.
    //
    // So on the *rewriting* term this refuses nothing the check below would
    // have accepted, at any bound. A tighter factor would not: at 1x, a
    // legitimately nested signature is refused unparsed. The test pins the
    // constant by building the shape that comes closest to the limit.
    //
    // **Rewriting is not the only term, and the first version of this comment
    // claimed "at *any* bound" on the strength of it alone.** `raw` is the
    // whole reserved span and the walk drops the writer's zero padding with
    // everything else past the value's end, so the input can also exceed the
    // output by however much was reserved --- a term with no bound in the
    // format at all. Where a writer reserves more than double what it fills,
    // this refuses a blob the check below would have taken. Measured on
    // `incr-signed.pdf`: 2,202 raw against 1,468 walked, a ratio of 1.50, so
    // the fixtures here are nowhere near it, and at [`MAX_SIG_BLOB`] reaching
    // it means a `/Contents` reservation over 2 MiB holding under 1 MiB of
    // signature, which no signer writes. It is a real edge rather than a
    // reachable one, and it is stated because the sentence above it was a
    // stronger claim than the argument supported.
    if raw.len() > bound.saturating_mul(2) {
        *unread += 1;
        return None;
    }

    let Some(blob) = ber::to_definite_length(raw) else {
        *unread += 1;
        return None;
    };

    if blob.len() > bound {
        *unread += 1;
        return None;
    }
    Some(blob)
}

/// The RFC 3161 token a signer carries, and what it says.
///
/// The token lives in `SignerInfo.unsignedAttrs` under
/// 1.2.840.113549.1.9.16.2.14, which is where it has to live: it is minted
/// *after* the signature exists, so it cannot be inside what the signature
/// covers.
///
/// `None` is a signature with no token. `Some` with an empty [`Timestamp::when`]
/// cannot happen --- a token whose `genTime` will not read is reported through
/// `unread` and returns nothing, because a timestamp with no time is not a
/// weaker claim, it is no claim.
///
/// A token that reads is then **checked** against the value octets of the
/// signer's `signature` --- RFC 3161 Appendix A's imprint --- and its authority
/// asked about at `now` under `anchors` when the verdict is `intact` or
/// `weak`. `budget` is the document's; the imprint charges a few hundred bytes.
#[cfg(test)]
fn read_timestamp(
    blob: &[u8],
    unread: &mut usize,
    budget: &mut u64,
    anchors: crate::trust::Anchors<'_>,
    now: u64,
) -> Option<Timestamp> {
    let judging = Judging::from_material(crate::revocation::Material::default(), anchors, now);
    read_timestamp_token(blob, unread, budget, &judging, None).map(|(timestamp, _, _)| timestamp)
}

/// [`read_timestamp`], with the token's own bytes beside it, which the scan needs
/// for the authority's revocation and the time the token states, and the chain
/// the store vouched for, which that revocation follows.
fn read_timestamp_token(
    blob: &[u8],
    unread: &mut usize,
    budget: &mut u64,
    judging: &Judging<'_>,
    archive: Option<u64>,
) -> Option<(Timestamp, Vec<u8>, Vec<Vec<u8>>)> {
    use cms::content_info::ContentInfo;
    use cms::signed_data::SignedData;
    use der::{Decode, Encode};

    let info = ContentInfo::from_der(blob).ok()?;
    let signed: SignedData = crate::certificate::read_signed(&info).ok()?;
    let signer = signed.signer_infos.0.as_slice().first()?;
    let attribute = signer
        .unsigned_attrs
        .as_ref()?
        .iter()
        // 1.2.840.113549.1.9.16.2.14, id-aa-timeStampToken, written out for the
        // reason every other OID in this module is.
        .find(|attribute| attribute.oid.to_string() == "1.2.840.113549.1.9.16.2.14")?;

    // The attribute's value is a SET OF, and a timestamp attribute carries
    // exactly one. Taking the first of several would be a guess; there is
    // nothing to choose between them, so several is refused.
    let [value] = attribute.values.as_slice() else {
        *unread += 1;
        return None;
    };
    let Ok(token) = value.to_der() else {
        *unread += 1;
        return None;
    };
    let Some(timestamp) = parse_timestamp_token(&token) else {
        *unread += 1;
        return None;
    };
    let (checked, vouched) = checked(
        timestamp,
        &token,
        crate::integrity::token::Target::Signature(signer.signature.as_bytes()),
        budget,
        judging,
        archive,
    );
    Some((checked, token, vouched))
}

/// A read token with its verdict, its authority's standing, and whether its
/// time is attested --- in that order, and the order is the rule: nothing
/// about the time is decided until the verdict is.
fn checked(
    timestamp: Timestamp,
    token: &[u8],
    target: crate::integrity::token::Target<'_>,
    budget: &mut u64,
    judging: &Judging<'_>,
    archive: Option<u64>,
) -> (Timestamp, Vec<Vec<u8>>) {
    let integrity = crate::integrity::token::check(token, target, budget);
    let attested = attributable(&integrity);
    // The authority now --- or, when an archive timestamp later in the file
    // attests that this token existed at a moment, at that moment: the
    // archive's authority vouches for the time, so the authority under
    // question does not choose it (PAdES B-LTA, `docs/PLAN.md` §9).
    let purpose = crate::trust::Purpose::Timestamping;
    let (trust, vouched) = attested
        .then(|| match archive {
            Some(at) => crate::trust::of_blob_at(
                token,
                &judging.dss_certificates,
                purpose,
                at,
                judging.anchors,
            ),
            None => crate::trust::of_blob_vouching(
                token,
                &judging.dss_certificates,
                purpose,
                judging.now,
                judging.anchors,
            ),
        })
        .unzip();
    let timestamp = Timestamp {
        integrity: Some(integrity),
        trust,
        attested,
        ..timestamp
    };
    (timestamp, vouched.unwrap_or_default())
}

/// Reads one RFC 3161 `TimeStampToken`.
///
/// The token is itself a CMS `SignedData`, so its **signer is the authority**
/// and [`parse_certificate`] reads it with no second implementation. Its
/// encapsulated content is a `TSTInfo`, which is where the attested time lives.
///
/// Public because a document timestamp --- a signature field whose `/SubFilter`
/// is `ETSI.RFC3161` --- carries the token directly in `/Contents` rather than
/// as an attribute on something else.
pub fn parse_timestamp_token(token: &[u8]) -> Option<Timestamp> {
    use cms::content_info::ContentInfo;
    use cms::signed_data::SignedData;
    use der::Decode;

    let info = ContentInfo::from_der(token).ok()?;
    let signed: SignedData = crate::certificate::read_signed(&info).ok()?;
    // 1.2.840.113549.1.9.16.1.4, id-ct-TSTInfo. Checked rather than assumed:
    // a CMS carrying something else is not a timestamp, and reading its content
    // as a TSTInfo would produce a time out of whatever bytes happened to sit
    // in the fifth position.
    if signed.encap_content_info.econtent_type.to_string() != "1.2.840.113549.1.9.16.1.4" {
        return None;
    }
    let content = signed.encap_content_info.econtent.as_ref()?;
    let wrapped = content.decode_as::<der::asn1::OctetString>().ok()?;
    let when = read_gen_time(wrapped.as_bytes())?;

    Some(Timestamp {
        when,
        authority: parse_certificate(token),
        integrity: None,
        trust: None,
        attested: false,
        revocation: None,
        revocation_chain: None,
    })
}

/// `genTime` out of a `TSTInfo`, formatted as every date in this module is.
///
/// RFC 3161 §2.4.2 puts it fifth:
///
/// ```text
/// TSTInfo ::= SEQUENCE {
///    version         INTEGER { v1(1) },
///    policy          TSAPolicyId,
///    messageImprint  MessageImprint,
///    serialNumber    INTEGER,
///    genTime         GeneralizedTime,
///    ...             -- five optional fields this does not read
/// }
/// ```
///
/// The integrity reader validates the mandatory fields and returns the time.
fn read_gen_time(tst_info: &[u8]) -> Option<String> {
    let at = gen_time_of(tst_info)?;
    Some(format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02} UTC",
        at.year(),
        at.month(),
        at.day(),
        at.hour(),
        at.minutes(),
        at.seconds()
    ))
}

/// `genTime` out of a token --- the whole `ContentInfo` --- as seconds since
/// the epoch: what the token *states*, to be judged as such.
fn gen_time_seconds(token: &[u8]) -> Option<u64> {
    use cms::content_info::ContentInfo;
    use cms::signed_data::SignedData;
    use der::Decode;

    let info = ContentInfo::from_der(token).ok()?;
    let signed: SignedData = crate::certificate::read_signed(&info).ok()?;
    let content = signed.encap_content_info.econtent.as_ref()?;
    let wrapped = content.decode_as::<der::asn1::OctetString>().ok()?;
    Some(gen_time_of(wrapped.as_bytes())?.unix_duration().as_secs())
}

/// `genTime`, read by position as [`read_gen_time`] describes.
///
/// **Fractional seconds are read, and dropped.** RFC 3161 §2.4.2 permits them
/// (`YYYYMMDDhhmmss[.s...]Z`), and `der`'s `GeneralizedTime` refuses them ---
/// so until 2026-09-28 a token from an authority that states milliseconds was
/// counted unreadable and its timestamp read as absent. pyHanko's own test
/// authority writes microseconds, which is how `incr-lt.pdf` found it; the
/// three public authorities measured that day write whole seconds. The
/// seconds are what every date here shows and every comparison uses, and a
/// moment rounded down is never later than the one attested.
fn gen_time_of(tst_info: &[u8]) -> Option<der::DateTime> {
    crate::integrity::token::statement(tst_info).map(|(_, time)| time)
}

/// Reads the same DER time in both an incoming signing response and a saved token.
pub(crate) fn decode_gen_time(inner: &mut der::SliceReader<'_>) -> Option<der::DateTime> {
    use der::{Decode, Tagged as _};
    let time = der::asn1::AnyRef::decode(inner).ok()?;
    if time.tag() != der::Tag::GeneralizedTime {
        return None;
    }
    generalized_time(time.value())
}

/// A `GeneralizedTime`'s value in the form DER requires (X.690 §11.7): UTC,
/// `Z`, seconds present, and a fraction only when it is not zero --- read to
/// the second. Anything else is `None`, for the reason every positional read
/// here refuses rather than guesses.
fn generalized_time(value: &[u8]) -> Option<der::DateTime> {
    let text = std::str::from_utf8(value).ok()?;
    let body = text.strip_suffix('Z')?;
    let (whole, fraction) = match body.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (body, None),
    };
    if let Some(fraction) = fraction {
        // DER: at least one digit, and no trailing zero.
        if fraction.is_empty()
            || !fraction.bytes().all(|b| b.is_ascii_digit())
            || fraction.ends_with('0')
        {
            return None;
        }
    }
    if whole.len() != 14 || !whole.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let part = |from: usize, len: usize| whole[from..from + len].parse::<u16>().ok();
    der::DateTime::new(
        part(0, 4)?,
        u8::try_from(part(4, 2)?).ok()?,
        u8::try_from(part(6, 2)?).ok()?,
        u8::try_from(part(8, 2)?).ok()?,
        u8::try_from(part(10, 2)?).ok()?,
        u8::try_from(part(12, 2)?).ok()?,
    )
    .ok()
}

/// The DocMDP level a signature certifies at, or zero for an ordinary one.
///
/// `/Reference` is an array of transform dictionaries and only the one whose
/// `/TransformMethod` is `/DocMDP` says anything about permitted changes ---
/// `/FieldMDP` and `/UR` are the other two and mean different things, so taking
/// the first entry's `/P` would report a field-locking signature as a
/// certification of the whole document.
pub(crate) fn certification_of(document: &Document, sig: &Dictionary) -> u8 {
    let Some(references) = sig
        .get(b"Reference")
        .ok()
        .and_then(|o| resolve(document, o).as_array().ok())
    else {
        return 0;
    };

    transform_level(document, references, "DocMDP")
}

/// The first defined `/P` among the transforms of one method in a signature's
/// `/Reference`, or zero.
fn transform_level(document: &Document, references: &[Object], method: &str) -> u8 {
    for entry in references {
        let Ok(reference) = resolve(document, entry).as_dict() else {
            continue;
        };
        if name_of(document, reference, b"TransformMethod") != method {
            continue;
        }
        let level = reference
            .get(b"TransformParams")
            .ok()
            .and_then(|o| resolve(document, o).as_dict().ok())
            .map_or(0, |params| {
                if method == "DocMDP" && !params.has(b"P") {
                    2 // ISO 32000-1, Table 254
                } else {
                    level_of(document, params)
                }
            });
        if level > 0 {
            return level;
        }
    }
    0
}

/// A dictionary's `/P` as a DocMDP level, or zero when it is absent or not one
/// of the three the specification defines.
fn level_of(document: &Document, params: &Dictionary) -> u8 {
    let level = params
        .get(b"P")
        .ok()
        .map(|o| resolve(document, o))
        .and_then(|o| match o {
            Object::Integer(level) => Some(*level),
            // A level written as a real number: readers take `1.0` for 1,
            // and reading it as no certification would let a document
            // certified against any change pass for one that is not.
            // (The cast is exact: only an integral value is taken.)
            #[allow(clippy::cast_possible_truncation)]
            Object::Real(level) if level.fract() == 0.0 => Some(*level as i64),
            _ => None,
        })
        .unwrap_or(0);
    // §12.8.2.2 defines 1, 2 and 3. Anything else is a document saying
    // something the specification does not define, and is not repeated.
    if (1..=3).contains(&level) {
        level as u8
    } else {
        0
    }
}

/// The DocMDP level a signature's **lock** leaves the document at, or zero
/// when it locks nothing of the document as a whole.
///
/// A signature that is not a certification can still say what may change
/// after it (PDF 32000-2 §12.7.5.5, §12.8.2.4): its field's `/Lock` carries a
/// `/P`, and so do the parameters of the `/FieldMDP` transform in its
/// `/Reference`. Writers put it in both, and a reader that honours it reads
/// either; so **the stricter of the two is reported**, which is the direction
/// to be wrong in for a statement that forbids. A lock that names fields and
/// carries no `/P` says nothing about the document, and reads as zero.
pub(crate) fn lock_of(document: &Document, field: &Dictionary, sig: &Dictionary) -> u8 {
    let on_field = field
        .get(b"Lock")
        .ok()
        .and_then(|o| resolve(document, o).as_dict().ok())
        .map_or(0, |lock| level_of(document, lock));
    let in_signature = sig
        .get(b"Reference")
        .ok()
        .and_then(|o| resolve(document, o).as_array().ok())
        .map_or(0, |references| {
            transform_level(document, references, "FieldMDP")
        });
    match (on_field, in_signature) {
        (0, level) | (level, 0) => level,
        (a, b) => a.min(b),
    }
}

/// Whether a signature in the document locked it against any change.
///
/// For the writers that must not add to such a document. Walked with the
/// bounds [`fields::one_part_names`] reads by, the other walk a signing makes
/// before it writes: the node budget [`read_signatures`] has, and groups 32
/// deep rather than its 8, so a form a signing could name a field in is a
/// form whose lock it can see.
///
/// # Errors
///
/// **When the walk was cut short**, at those bounds: a field past them could
/// be the lock, and "not locked" is then a guess in the direction that breaks
/// it. Until 2026-10-15 a field past the bounds was simply not seen, while
/// [`fields::one_part_names`] beside it already refused on the same cut.
/// `/FT` and `/V` are read through `/Parent` as well, since a field may take
/// both from the node above it; until the same day `/FT` was read on the node
/// alone, so a signature whose type its parent stated locked nothing here.
#[cfg(test)]
pub(crate) fn locked(document: &Document) -> Result<bool, String> {
    locked_for(document, None)
}

/// Also refuses a change to a named field protected by an earlier approval.
pub(crate) fn locked_for(document: &Document, target: Option<&str>) -> Result<bool, String> {
    let bounds = fields::Bounds {
        nodes: MAX_FIELD_NODES,
        depth: Some(32),
        dedup: false,
        names: false,
        order: fields::Order::Document,
    };
    let mut locked = false;
    let mut field_permission = Ok(());
    let cut = fields::walk(document, &bounds, |node| {
        let Some(field) = node.dict else {
            return fields::Flow::Leaf;
        };
        let typed = inherited(document, field, b"FT")
            .and_then(|o| resolve(document, o).as_name().ok())
            == Some(b"Sig".as_slice());
        if typed {
            if let Some(sig) =
                inherited(document, field, b"V").and_then(|o| resolve(document, o).as_dict().ok())
            {
                locked |= lock_of(document, field, sig) == 1;
                if let Some(name) = target {
                    if field_permission.is_ok() {
                        field_permission =
                            crate::sign_prepare::permit_field(document, field, sig, name);
                    }
                }
            }
        }
        fields::Flow::Descend
    });
    if cut.unreadable_root {
        return Err(said!("the form field tree could not be read"));
    }
    if cut.dropped > 0 || cut.too_deep > 0 {
        return Err(said!(
            "this form has more fields, or groups nested deeper, than tpdf reads, so it \
             cannot tell whether a signature locked the document"
        ));
    }
    field_permission?;
    Ok(locked)
}

/// A signed prefix must parse on its own. Recovery could use a previous
/// trailer and silently return the wrong revision.
fn load_revision(bytes: &[u8], password: Option<&str>) -> lopdf::Result<Document> {
    Document::load_mem_with_options(
        bytes,
        LoadOptions {
            strict: true,
            max_decompressed_size: Some(MAX_DECODE),
            password: password.map(str::to_string),
            ..Default::default()
        },
    )
}

/// What the bytes after `end` added to the document, by comparing two parses.
///
/// `end` is where a signature's `/ByteRange` stops, so `bytes[..end]` is the
/// document as that signature saw it and `bytes` is the document now. The
/// difference between their object tables is the append.
///
/// # Why a second parse rather than a scan of the appended bytes
///
/// The appended range is not a list of objects. It is a revision: a body, a
/// cross-reference section and a trailer, and its body may be a compressed
/// object stream holding a dozen objects with no `N G obj` header anywhere in
/// the file. Scanning it was tried on a real contract and reported three objects
/// as rewritten that the parser says were never touched.
///
/// # Cost
///
/// Two extra `lopdf` parses per signature that has an appendix --- the prefix
/// and the whole document again, since neither is the parse `scan` already
/// holds. **Measured at +3.56 ms** on the 126 KB contract this was written for:
/// 2.20 ms without it against 5.78 ms with, interleaved A,B,A,B over six samples
/// a leg, the two rounds agreeing to 0.16 ms.
///
/// Affordable because of *when* it runs, not because it is cheap.
/// `Request::Properties` is the laziest of the three `lopdf` requests --- nothing
/// asks for it until a reader opens the dialog --- and a document with no append
/// pays nothing at all, because this is not called. What would make it a problem
/// is a caller on the open path; there is none, and adding one is the change to
/// re-measure this for.
///
/// # What it does not establish
///
/// That an append is harmless, or that it is not. A touched page means its
/// object, or something it draws from, was written again; it does not mean what
/// the page shows has changed. The types are what the file says they are.
fn read_appendix(bytes: &[u8], end: usize, password: Option<&str>) -> Appendix {
    let unread = Appendix {
        unread: true,
        ..Default::default()
    };
    if end == 0 || end >= bytes.len() {
        return unread;
    }

    let load = |slice: &[u8]| load_revision(slice, password);

    // Both parses, or nothing. A whole document that parses beside a prefix that
    // does not is exactly the case where guessing would be worst: every object
    // would read as added, and an ordinary LTV append would be reported as the
    // document having been rewritten from nothing.
    let (Ok(whole), Ok(signed)) = (load(bytes), load(&bytes[..end])) else {
        return unread;
    };

    // The chain supplies the revision of an indirect stream length as well as
    // the objects marked free. Anything we cannot follow stays unread.
    let Some(sections) = freed::after(bytes, end, whole.xref_start, MAX_DECODE) else {
        return unread;
    };
    if !append_syntax::with_revision_lengths(bytes, end, &sections.offsets, &whole, |prefix| {
        load(prefix).ok()
    }) {
        return unread;
    }
    let freed = sections.freed;

    let mut out = Appendix::default();
    let mut kinds: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut changed: std::collections::BTreeSet<lopdf::ObjectId> =
        std::collections::BTreeSet::new();
    for (id, object) in &whole.objects {
        match signed.objects.get(id) {
            None => out.added += 1,
            Some(before) if !same_object(before, object) => out.replaced += 1,
            // Present and unchanged: the overwhelming majority, and the reason
            // this is a diff rather than a count of what the whole document has.
            Some(_) => continue,
        }
        changed.insert(*id);
        kinds.insert(kind_of(object));
    }
    // What each page refers to apart from signing, for the pages that signing
    // reached: one that lists a new signature field, and one with a place a
    // signature was put in. The walks below take a page's word from here.
    let judged = values_judged(&whole);
    let mut listings: Vec<(lopdf::ObjectId, PageListing)> = Vec::new();
    let mut apart_from_signing = Referring::new();
    for (number, id) in whole.get_pages() {
        let (Some(before), Some(after)) = (signed.objects.get(&id), whole.objects.get(&id)) else {
            continue;
        };
        let read = PageRead {
            signed: &signed,
            whole: &whole,
            changed: &changed,
            judged: &judged,
            signed_end: end as u64,
        };
        if let Some((timestamp, refers_to)) = read.listing(id, before, after) {
            listings.push((
                id,
                PageListing {
                    page: number,
                    timestamp,
                },
            ));
            apart_from_signing.insert(id, refers_to);
        } else if let Some(refers_to) = read.signed_places(after) {
            apart_from_signing.insert(id, refers_to);
        }
    }
    // The pages written again, and the pages whose own object stands as it
    // was while something they draw from does not. A page that lists a new
    // field is one of them whichever object holds the list.
    let mut touched = pages_reaching(&whole, Some(&signed), &changed, &apart_from_signing);
    touched.extend(
        changed
            .iter()
            .filter(|id| whole.objects.get(id).is_some_and(|o| kind_of(o) == "Page")),
    );
    touched.extend(listings.iter().map(|(page, _)| *page));
    // A page written again to list a field is only that when nothing it
    // draws from was added or changed: its content streams, its resources
    // and what they name however far down, the annotations it already had,
    // what it inherits. The same walk answers it, over the same changes, with
    // two things taken out. The page's own object is one of the changes, and
    // `PageRead::listing` has compared it entry by entry. And the fields the
    // page gained are reached from it, with their appearance streams; they
    // are what the row names, so each such page stands in the walk as
    // referring to everything it names except those entries.
    if !listings.is_empty() {
        let besides: std::collections::BTreeSet<lopdf::ObjectId> = changed
            .iter()
            .filter(|id| !apart_from_signing.contains_key(id))
            .copied()
            .collect();
        let redrawn = pages_reaching(&whole, Some(&signed), &besides, &apart_from_signing);
        listings.retain(|(page, _)| !redrawn.contains(page));
    }
    // And what the signed revision had that a reader of the document no
    // longer finds. A cross-reference section that marks an object free
    // writes no object, and `lopdf` keeps no free entry, so the object is
    // still in the whole parse as it was and the walk above passes it by
    // (`freed` has the measurement). The sections are read for it here; an
    // object the whole parse itself no longer has is counted the same way.
    // The pages that drew from one are found in the signed document, where
    // they still reach it; a page that was itself removed is one of them.
    let mut removed: std::collections::BTreeSet<lopdf::ObjectId> = signed
        .objects
        .keys()
        .filter(|id| freed.contains(&id.0) || !whole.objects.contains_key(id))
        .copied()
        .collect();
    // lopdf can retain an object freed before signing in the prefix, too.
    if !removed.is_empty() {
        let Some(baseline) = freed::after(&bytes[..end], 0, signed.xref_start, MAX_DECODE) else {
            return unread;
        };
        removed.retain(|id| !baseline.freed.contains(&id.0));
    }
    out.removed = removed.len();
    if !removed.is_empty() {
        let lost = pages_drawing_from(&signed, &removed);
        // A page that lost something it drew is not one that was only
        // written again to list a field, whatever its own object says.
        listings.retain(|(page, _)| !lost.contains(page));
        touched.extend(lost);
    }
    // Asked of the catalog, and answered for every page: a layer turned off there
    // changes what any page shows, and no page refers to what changed.
    // Resolve catalog containers against the live whole revision. A removed
    // /Names or /AcroForm dictionary can otherwise still supply old values.
    let mut whole = whole;
    for id in &removed {
        whole.objects.remove(id);
    }
    if catalog_redraws(&signed, &whole, &changed)
        || (!removed.is_empty() && catalog_redraws(&signed, &signed, &removed))
    {
        listings.clear();
        touched.extend(whole.get_pages().into_values());
    }
    out.pages_listing = listings.into_iter().map(|(_, listing)| listing).collect();
    let now = whole.get_pages();
    let moved = signed
        .get_pages()
        .into_iter()
        .filter(|(number, page)| now.get(number) != Some(page) && !touched.contains(page))
        .count();
    out.pages_touched = touched.len() + moved;
    out.kinds = kinds.into_iter().collect();
    out.pages_listing.sort_by_key(|listing| listing.page);

    // The catalog is where an LTV append announces itself: `/DSS` arriving there
    // is the difference between validation data and anything else, and it is one
    // key rather than a heuristic over fifteen objects.
    if let (Ok(before), Ok(after)) = (signed.catalog(), whole.catalog()) {
        out.catalog_gained = after
            .iter()
            .filter(|(key, _)| !before.has(key))
            .map(|(key, _)| String::from_utf8_lossy(key).into_owned())
            .collect();
        out.catalog_gained.sort();
    }

    out
}

/// What a node of the page tree passes to the pages below it: the four
/// entries a page inherits when it states none itself (PDF 32000-1 §7.7.3.4),
/// and --- through its own parent --- whatever the nodes above it pass down.
const HANDED_DOWN: [&[u8]; 4] = [b"Resources", b"MediaBox", b"CropBox", b"Rotate"];

/// Every object `object` refers to, however deep inside it the reference is.
fn references_in(object: &Object, into: &mut Vec<lopdf::ObjectId>) {
    let mut pending = vec![object];
    while let Some(at) = pending.pop() {
        match at {
            Object::Reference(id) => into.push(*id),
            Object::Array(items) => pending.extend(items),
            Object::Dictionary(dict) => pending.extend(dict.iter().map(|(_, value)| value)),
            Object::Stream(stream) => pending.extend(stream.dict.iter().map(|(_, value)| value)),
            _ => {}
        }
    }
}

/// The pages of `whole` that draw from an object in `changed`: the pages an
/// append touched without writing their own objects again.
///
/// **A page reaches what it refers to, and what that refers to, and never
/// through another page.** A link's destination and an annotation's `/P` name
/// a page without drawing from it, so a page that links to a rewritten page
/// is not touched by that.
///
/// **A node of the page tree is read for what it hands down and nothing
/// else** ([`HANDED_DOWN`]). A page reaches the nodes above it by `/Parent`,
/// and through each of them the resources and boxes it inherits; it does not
/// reach its siblings through a node's `/Kids`, which would make one branch
/// written again touch every page of the document.
///
/// **A reference is followed by its object number alone.** PDFium ignores the
/// generation it names, so a page saying `7 3 R` draws object 7 while `lopdf`
/// finds nothing there, and a page saying `7 0 R` draws a new `7 3 obj`.
///
/// One pass over the document builds who refers to whom, and one walk back
/// from the changed objects finds what reaches them, so the cost is the
/// document's size and not its size times its page count.
fn pages_drawing_from(
    whole: &Document,
    changed: &std::collections::BTreeSet<lopdf::ObjectId>,
) -> std::collections::BTreeSet<lopdf::ObjectId> {
    pages_reaching(whole, None, changed, &Referring::new())
}

/// What some objects refer to, stated for them: the walk takes this in place
/// of what it would read in the object itself.
type Referring = std::collections::BTreeMap<lopdf::ObjectId, Vec<lopdf::ObjectId>>;

/// [`pages_drawing_from`], with what the objects in `stated` refer to taken
/// from there. That is how a page is asked what it draws from apart from
/// signing ([`PageRead`]): by leaving out of what it refers to the entries of
/// its `/Annots` it gained, and the signature of a place that was signed. The
/// edge is left out and not the field, so a field the page reaches some other
/// way --- named in its resources as well --- is reached.
fn pages_reaching(
    whole: &Document,
    before: Option<&Document>,
    changed: &std::collections::BTreeSet<lopdf::ObjectId>,
    stated: &Referring,
) -> std::collections::BTreeSet<lopdf::ObjectId> {
    use lopdf::ObjectId;
    use std::collections::{BTreeMap, BTreeSet};

    if changed.is_empty() {
        return BTreeSet::new();
    }
    let pages: BTreeSet<ObjectId> = whole.get_pages().into_values().collect();
    let parent_of = |id: &ObjectId| {
        whole
            .objects
            .get(id)
            .and_then(|object| object.as_dict().ok())
            .and_then(|dict| dict.get(b"Parent").ok())
            .and_then(|parent| parent.as_reference().ok())
    };
    // The tree's nodes: every page's ancestors. A chain stops at a node
    // already met, which is also what ends a `/Parent` that points in a
    // circle --- it is the document's word.
    let mut tree: BTreeSet<ObjectId> = BTreeSet::new();
    for page in &pages {
        let mut at = *page;
        while let Some(parent) = parent_of(&at) {
            if pages.contains(&parent) || !tree.insert(parent) {
                break;
            }
            at = parent;
        }
    }

    let mut referrers: BTreeMap<u32, Vec<ObjectId>> = BTreeMap::new();
    let mut named = Vec::new();
    for (id, object) in &whole.objects {
        named.clear();
        if let Some(stated) = stated.get(id) {
            named.extend(stated);
        } else {
            match (tree.contains(id), object.as_dict()) {
                (true, Ok(node)) => {
                    if let Ok(parent) = node.get(b"Parent") {
                        references_in(parent, &mut named);
                    }
                }
                (true, Err(_)) => {}
                (false, _) => references_in(object, &mut named),
            }
        }
        for to in &named {
            referrers.entry(to.0).or_default().push(*id);
        }
    }
    // Everything that reaches a changed object, the changed ones included.
    // A page is where a path ends: what refers to a page does not draw from
    // it.
    let mut reaching = changed.clone();
    // Replacing only inherited entries at a node cannot affect pages that
    // override them. Include the change for the actual owners below instead.
    let mut attribute_changes = BTreeSet::new();
    if let Some(before) = before {
        for id in changed.intersection(&tree) {
            if let (Ok(old), Ok(new)) = (before.get_dictionary(*id), whole.get_dictionary(*id)) {
                if same_apart_from(old, new, &HANDED_DOWN) {
                    reaching.remove(id);
                    for key in HANDED_DOWN {
                        let same = match (old.get(key), new.get(key)) {
                            (Ok(a), Ok(b)) => same_object(a, b),
                            (Err(_), Err(_)) => true,
                            _ => false,
                        };
                        if !same {
                            attribute_changes.insert((*id, key));
                        }
                    }
                }
            }
        }
    }
    let mut pending: Vec<ObjectId> = reaching
        .iter()
        .filter(|id| !pages.contains(id))
        .copied()
        .collect();
    while let Some(at) = pending.pop() {
        for from in referrers.get(&at.0).into_iter().flatten() {
            if reaching.insert(*from) && !pages.contains(from) {
                pending.push(*from);
            }
        }
    }
    // A page uses only the nearest definition of each inherited attribute.
    // Resolve it per page, but inspect a shared direct dictionary just once.
    let mut inherited_hits = BTreeMap::new();
    pages
        .into_iter()
        .filter(|page| {
            reaching.contains(page)
                || HANDED_DOWN.iter().any(|key| {
                    // A removed definition can be the old owner only.
                    if let Some(prior) = before.filter(|_| !attribute_changes.is_empty()) {
                        match crate::pagetree::inherited_entry(prior, *page, key) {
                            Ok(Some((owner, _))) if attribute_changes.contains(&(owner, *key)) => {
                                return true
                            }
                            Err(_) => return true,
                            _ => {}
                        }
                    }
                    match crate::pagetree::inherited_entry(whole, *page, key) {
                        Ok(Some((owner, value))) if owner != *page => {
                            attribute_changes.contains(&(owner, *key))
                                || *inherited_hits.entry((owner, key)).or_insert_with(|| {
                                    named.clear();
                                    references_in(value, &mut named);
                                    named.iter().any(|id| {
                                        reaching
                                            .range((id.0, 0)..=(id.0, u16::MAX))
                                            .next()
                                            .is_some()
                                    })
                                })
                        }
                        Err(_) => true,
                        _ => false,
                    }
                })
        })
        .collect()
}

/// What a signer writes on the widget of a signature field the document
/// already has, when it puts a signature there. A widget that differs from
/// its signed self in these entries and no other has been signed in its
/// place; one that differs in anything else has been changed as well, and its
/// page is then a page something was done to.
///
/// - `V`: the signature. It is what makes the place signed, and
///   [`PageRead::signed_place`] asks more of it than of the others: there was
///   none, in the field or above it, and this one is a signature dictionary
///   the signed revision did not have.
/// - `AP`: what the signature shows. The signed revision gave the place its
///   rectangle on the page, and an appearance is drawn inside that rectangle
///   whatever it holds (PDF 32000-1 §12.5.5), so it shows where the signed
///   document said a signature would.
/// - `F`: the annotation's flags. A signer sets Print and Locked on the
///   widget it fills, as it does on one it adds. This is the one entry here
///   that can also hide the place; a place that is hidden shows nothing of
///   the page that the signed revision did not show around it.
/// - `M`: the date the annotation was last changed, which is the signing.
///
/// Deliberately not here, each of them an entry a signer has no need to
/// write: `Rect` (where the place is and how large), `FT`, `Subtype` and
/// `Parent` (what it is), `T` (which field), `P`, `MK`, `A` and `AA` (what it
/// does when pressed), `Lock` and `SV` (what the form's author asked of the
/// signer, except for the newly signed field's matching approval lock), `OC` (whether it shows at all), and anything not named. A signer
/// that writes one of those reads as a rewritten page, which is the answer
/// to be wrong with.
const SIGNING_WRITES: [&[u8]; 4] = [b"V", b"AP", b"F", b"M"];

/// And on a field above the widget, when the two are objects of their own:
/// the signature and nothing else.
const SIGNING_WRITES_ABOVE: [&[u8]; 1] = [b"V"];

/// How far up `/Parent` a place is followed. `/Parent` is the document's
/// word and can point in a circle; a field deeper than this is not read as a
/// signed place, and its page is counted.
const PLACE_DEPTH: usize = 16;

/// One page of an appended revision, asked what signing did to it.
///
/// Signing reaches a page in two ways, and neither is a change to the page:
///
/// - **A new field is listed** ([`PageRead::listing`]). A field has to be in
///   a page's `/Annots`, so the append writes that list again --- the page
///   object, or the array when the list is an object of its own.
/// - **A place is signed** ([`PageRead::signed_place`]). The signed revision
///   already had an empty signature field on the page, and the append writes
///   the field and its widget again with the signature in it. No page object
///   is written at all; the page reaches the changed widget through the
///   `/Annots` it always had.
///
/// Both answers come with what the page refers to **apart from that**: every
/// object it names, leaving out the entries of `/Annots` it gained and the
/// signing entries of the places that were signed. `read_appendix` walks from
/// there, so anything else the page draws from that was added or changed
/// still counts. **An edge is left out and never an object**: a widget the
/// page also names in its resources is reached through the resources.
struct PageRead<'a> {
    signed: &'a Document,
    whole: &'a Document,
    /// Every object the append added or wrote differently.
    changed: &'a std::collections::BTreeSet<lopdf::ObjectId>,
    /// [`values_judged`] of `whole`.
    judged: &'a std::collections::BTreeSet<lopdf::ObjectId>,
    /// Where the signed revision ends.
    signed_end: u64,
}

impl PageRead<'_> {
    /// A page's `/Annots` entries, wherever the array is held. No entry is no
    /// annotations; one that is not an array is no answer.
    fn annots(document: &Document, page: &lopdf::Dictionary) -> Option<Vec<Object>> {
        match page.get(b"Annots") {
            Ok(entry) => resolve(document, entry).as_array().ok().cloned(),
            Err(_) => Some(Vec::new()),
        }
    }

    /// Whether `/Annots` is an object of its own that the append wrote.
    fn list_rewritten(&self, page: &lopdf::Dictionary) -> bool {
        page.get(b"Annots")
            .and_then(Object::as_reference)
            .is_ok_and(|held| self.changed.contains(&held))
    }

    /// Whether the append wrote the page's annotations again only to list a
    /// new signature or timestamp field: whether the new field is a
    /// timestamp's, and what the page refers to apart from signing.
    ///
    /// `Some` only when all three hold, each checked against both parses:
    ///
    /// 1. the page dictionary is the same apart from `/Annots`;
    /// 2. the new `/Annots` is the old one with entries added --- none
    ///    removed, none replaced;
    /// 3. every added entry is a widget of a signature field (`/FT /Sig`, its
    ///    own or inherited) holding a signature the append wrote
    ///    ([`PageRead::new_signature`]).
    ///
    /// **A field with no signature in it is not a listing.** What is left out
    /// of the walk is the gained widget and everything it refers to, its
    /// appearance included, and that is right only for a signature, whose
    /// appearance is what the signature row names. Until 2026-10-15 a widget
    /// with `/FT /Sig` and no `/V` was enough, so an empty field the size of
    /// the page, appended after the last signature, could paint anything over
    /// the page and still read "no page was rewritten", and `verify --strict`
    /// passed. That includes the empty signature field tpdf itself adds
    /// (`formfields.rs`), whose appearance is a border: an exception for an
    /// appearance that draws only a border would need its content stream
    /// judged, and a field nobody signed is a change the signature before it
    /// does not account for, so it is counted.
    ///
    /// Anything else is `None`, and the page is then reported as rewritten
    /// with no reason given: a false "only a field was listed" is the
    /// reassuring answer, so every doubt goes the other way.
    ///
    /// **`/Annots` is compared as its entries, wherever they are held.** A
    /// list that is an object of its own is written again without the page
    /// object, and until 2026-10-09 this was asked only of a page object
    /// that had itself been written, so that ordinary second signature read
    /// "1 page was rewritten".
    ///
    /// **These three are about the page's own annotations, and a listing
    /// needs a fourth that is not: nothing the page draws from was added or
    /// changed.** `read_appendix` holds that one, with the walk that finds
    /// which pages an append touched, because it is a question about every
    /// object the page reaches and not about this dictionary. Until
    /// 2026-10-09 the fourth was held here and read `/Contents` alone, so a
    /// form, a font or a graphics state replaced in the page's resources
    /// beside a new signature field read "the page's content is unchanged".
    /// A visible signature draws through its widget's appearance, which is
    /// the field and is what the row names.
    fn listing(
        &self,
        id: lopdf::ObjectId,
        before: &Object,
        after: &Object,
    ) -> Option<(bool, Vec<lopdf::ObjectId>)> {
        let (before, after) = (before.as_dict().ok()?, after.as_dict().ok()?);
        // Not a condition, only the cost: a page gains an entry by one of
        // these two objects being written, and every other page of the
        // document is answered here without a comparison.
        if !self.changed.contains(&id) && !self.list_rewritten(after) {
            return None;
        }
        if !same_apart_from(before, after, &[b"Annots"]) {
            return None;
        }
        let old = Self::annots(self.signed, before)?;
        let new = Self::annots(self.whole, after)?;
        let listed = |entry: &Object| old.iter().any(|o| same_object(o, entry));
        // In their order and first: a later annotation draws over an earlier one,
        // so two swapped change the page with every entry still present.
        if new.len() < old.len() || !old.iter().zip(new.iter()).all(|(o, n)| same_object(o, n)) {
            return None;
        }
        let (kept, gained): (Vec<&Object>, Vec<&Object>) =
            new.iter().partition(|entry| listed(entry));
        if gained.is_empty() {
            return None;
        }
        let mut timestamp = true;
        for entry in gained {
            let widget = resolve(self.whole, entry).as_dict().ok()?;
            if !is_widget(self.whole, widget)
                || !is_signature_field(self.whole, widget)
                || self.new_signature(widget).is_none()
            {
                return None;
            }
            let stamp = self.holds_timestamp(widget);
            if stamp && !draws_nothing(self.whole, widget) {
                return None;
            }
            timestamp &= stamp;
        }
        // `/Annots` is taken as the entries compared above and not as the
        // object that holds them, so an array written as an object of its
        // own is neither a change the page draws from nor a way around the
        // comparison.
        Some((timestamp, self.apart_from_signing(after, &kept).0))
    }

    /// What a page the append did not list a field on refers to apart from
    /// signing, when a place on it was signed; `None` when none was, and the
    /// page is then read as it stands.
    ///
    /// **Not of a page whose list of annotations was written again as an
    /// object of its own.** What comes back names the list's entries in
    /// place of the list, which is right while the list stands as it was;
    /// one written again and not a listing --- an annotation taken off it,
    /// or one added that is no signature field --- is a change the page
    /// reaches through that object, and has to stay one. A page whose own
    /// object was written again needs no such care: it is counted for that,
    /// whatever it is said to refer to.
    fn signed_places(&self, after: &Object) -> Option<Vec<lopdf::ObjectId>> {
        let after = after.as_dict().ok()?;
        if self.list_rewritten(after) {
            return None;
        }
        let entries = Self::annots(self.whole, after)?;
        let entries: Vec<&Object> = entries.iter().collect();
        let (refers_to, places) = self.apart_from_signing(after, &entries);
        (places > 0).then_some(refers_to)
    }

    /// Every object `page` refers to outside `/Annots`, and through each of
    /// `entries`, with a signed place standing as what it refers to apart
    /// from its signature. The second answer is how many places were signed.
    fn apart_from_signing(
        &self,
        page: &lopdf::Dictionary,
        entries: &[&Object],
    ) -> (Vec<lopdf::ObjectId>, usize) {
        let mut refers_to = Vec::new();
        for (key, value) in page.iter() {
            if key.as_slice() != b"Annots" {
                references_in(value, &mut refers_to);
            }
        }
        let mut places = 0;
        for entry in entries {
            match self.signed_place(entry) {
                Some(rest) => {
                    places += 1;
                    refers_to.extend(rest);
                }
                None => references_in(entry, &mut refers_to),
            }
        }
        (refers_to, places)
    }

    /// Whether an annotation the page already had is a place for a signature
    /// that the append signed and did nothing else to; and then what it
    /// refers to apart from the signature.
    ///
    /// `Some` only when all of these hold:
    ///
    /// 1. it is an object of its own in both revisions, and in the signed
    ///    one a widget of a signature field (`/FT /Sig`, its own or
    ///    inherited);
    /// 2. the signed revision gave it no `/V`, its own or inherited --- a
    ///    signature that was there and is replaced is not a place signed;
    /// 3. it now has one the append wrote ([`PageRead::new_signature`]);
    /// 4. the widget differs from its signed self in [`SIGNING_WRITES`]
    ///    alone, and each field above it in [`SIGNING_WRITES_ABOVE`] alone.
    ///
    /// So the widget is where it was, the size it was, the kind of thing it
    /// was, under the field it was under. What comes back is every object
    /// the widget and the fields above it refer to through any other entry:
    /// those are the page's as they were before, and a change to one of them
    /// is a change the page draws from. Left out with the signing entries
    /// are `/Parent`, which this follows itself, and a field's `/Kids`: its
    /// widgets are each on a page by that page's own `/Annots`, and are
    /// asked there.
    fn signed_place(&self, entry: &Object) -> Option<Vec<lopdf::ObjectId>> {
        let mut id = entry.as_reference().ok()?;
        let was = self.signed.get_dictionary(id).ok()?;
        let now = self.whole.get_dictionary(id).ok()?;
        // Asked of the signed revision alone: what it is cannot have changed
        // and pass the comparison below, which leaves `/Subtype`, `/FT` and
        // `/Parent` in.
        if !is_widget(self.signed, was)
            || !is_signature_field(self.signed, was)
            || inherited(self.signed, was, b"V").is_some()
        {
            return None;
        }
        let signature = self.new_signature(now)?;
        // Both sides: a token's widget that drew in the signed revision and has
        // gone blank has taken something off the page, for the price of a token.
        if self.holds_timestamp(now)
            && !(draws_nothing(self.whole, now) && draws_nothing(self.signed, was))
        {
            return None;
        }

        let mut refers_to = Vec::new();
        let mut writes: &[&[u8]] = &SIGNING_WRITES;
        for depth in 0..PLACE_DEPTH {
            let now = self.whole.get_dictionary(id).ok()?;
            if self.changed.contains(&id) {
                let old = self.signed.get_dictionary(id).ok()?;
                let added_lock = now.has(b"Lock")
                    && !old.has(b"Lock")
                    && now.get(b"V").and_then(Object::as_reference).ok() == Some(signature)
                    && self
                        .whole
                        .trailer
                        .get(b"Root")
                        .and_then(Object::as_reference)
                        .is_ok_and(|root| {
                            crate::sign_prepare::has_approval_lock(
                                now,
                                self.whole.get_dictionary(signature).ok(),
                                root,
                            )
                        });
                let mut changes = writes.to_vec();
                if added_lock {
                    changes.push(b"Lock");
                }
                if !same_apart_from(old, now, &changes) {
                    return None;
                }
            }
            for (key, value) in now.iter() {
                let followed_here =
                    key.as_slice() == b"Parent" || (depth > 0 && key.as_slice() == b"Kids");
                if !followed_here && !writes.contains(&key.as_slice()) {
                    references_in(value, &mut refers_to);
                }
            }
            match now.get(b"Parent") {
                Err(_) => return Some(refers_to),
                Ok(parent) => id = parent.as_reference().ok()?,
            }
            writes = &SIGNING_WRITES_ABOVE;
        }
        None
    }

    /// The signature a field now holds, its own `/V` or inherited, when it is
    /// one the append wrote and `--strict` will have judged:
    ///
    /// 1. an object the signed revision did not have;
    /// 2. a value [`read_signatures`] reaches from `/AcroForm /Fields`
    ///    ([`values_judged`]), so that one which is not intact and trusted fails
    ///    `--strict` by itself. A widget outside the form with a `/V` of its own is
    ///    never judged, and its appearance is as visible as anybody's;
    /// 3. with a range reaching past the signed revision. A copy of the signature
    ///    this append follows is intact, and answers for nothing the append wrote.
    fn new_signature(&self, field: &lopdf::Dictionary) -> Option<lopdf::ObjectId> {
        let signature = inherited(self.whole, field, b"V")?.as_reference().ok()?;
        let dict = self.whole.get_dictionary(signature).ok()?;
        (!self.signed.objects.contains_key(&signature)
            && self.judged.contains(&signature)
            && range_end(self.whole, dict)? > self.signed_end)
            .then_some(signature)
    }

    /// Whether a field holds a document timestamp.
    fn holds_timestamp(&self, field: &lopdf::Dictionary) -> bool {
        inherited(self.whole, field, b"V")
            .and_then(|v| resolve(self.whole, v).as_dict().ok())
            .is_some_and(|sig| name_of(self.whole, sig, b"SubFilter") == "ETSI.RFC3161")
    }
}

/// Whether a widget holding a document timestamp cannot draw anything.
///
/// Anybody can get a document timestamp from a public authority, for any bytes,
/// so one vouches for no person and a visible one could repaint a signed page.
/// **The appearance's size is not asked.** `lopdf` and PDFium read a rectangle
/// differently (2^32 rounds to no width in an `f32`, and PDFium painted it), and
/// PDFium draws an appearance with no `/BBox` whatever `/Rect` says; content that
/// is not there is the one answer both have to agree on.
fn draws_nothing(document: &Document, widget: &Dictionary) -> bool {
    let Ok(appearances) = widget.get(b"AP") else {
        return true;
    };
    resolve(document, appearances)
        .as_dict()
        .is_ok_and(|appearances| {
            appearances.iter().all(|(_, shown)| {
                matches!(resolve(document, shown), Object::Stream(stream) if blank_stream(stream))
            })
        })
}

/// How long a compressed appearance may be and still be read for being blank:
/// far past the eight bytes an empty one takes, and bounding what it can expand to.
const BLANK_STREAM_MAX: usize = 256;

/// Whether a stream, plain or Flate-compressed and nothing else, is [`blank_content`].
///
/// Decoded because honest producers compress an empty appearance: five of the 134
/// public DSS validation files do. Any other filter, and parameters on this one,
/// read as something drawn, so that no decoder's reading is in question.
fn blank_stream(stream: &lopdf::Stream) -> bool {
    let filter = stream.dict.get(b"Filter").ok();
    let flate = |o: &Object| o.as_name().is_ok_and(|n| n == b"FlateDecode");
    match filter {
        None => blank_content(&stream.content),
        Some(filter)
            if !stream.dict.has(b"DecodeParms")
                && stream.content.len() <= BLANK_STREAM_MAX
                && (flate(filter)
                    || filter
                        .as_array()
                        .is_ok_and(|a| a.len() == 1 && flate(&a[0]))) =>
        {
            stream
                .decompressed_content()
                .is_ok_and(|content| blank_content(&content))
        }
        Some(_) => false,
    }
}

/// Whether content-stream bytes hold nothing but white space, comments, and the
/// `q` and `Q` that save and restore a state nothing then changes. Those are
/// what producers write for an appearance with nothing in it.
fn blank_content(content: &[u8]) -> bool {
    content
        .split(|byte| matches!(byte, b'\r' | b'\n'))
        .all(|line| {
            let code = line.split(|byte| *byte == b'%').next().unwrap_or_default();
            code.split(|byte| matches!(byte, b' ' | b'\t' | b'\x0c' | 0))
                .all(|word| word.is_empty() || word == b"q" || word == b"Q")
        })
}

/// Whether the append changed one of the things in the catalog that change what a
/// reader is shown with no page referring to them: `/Pages`, `/OCProperties`, which
/// turns a layer off, `/AcroForm /NeedAppearances`, which has a reader draw the fields
/// anew, `/OpenAction`, `/AA` and the scripts in `/Names`, which a viewer that runs them
/// can draw with whatever a signature covers, and the files in `/Names`, which read as
/// part of what was signed.
///
/// **These by name, and not every entry but a list of harmless ones.** That
/// was tried and failed 22 of the 134 public DSS validation files: honest signers
/// change `/DR`, `/DA`, `/StructTreeRoot` and `/OutputIntents`. `/OpenAction` read as
/// changing too only when compared through the page it names: as itself, `/OpenAction`
/// and `/AA` changed in none of the 241 revisions after a signature in those files.
/// Fails closed on a catalog it cannot find in one parse and not the other.
fn catalog_redraws(
    signed: &Document,
    whole: &Document,
    changed: &std::collections::BTreeSet<lopdf::ObjectId>,
) -> bool {
    let (Ok(before), Ok(after)) = (signed.catalog(), whole.catalog()) else {
        return true;
    };
    // Another root for the page tree. `lopdf` walks only kids with a `/Type` and PDFium
    // takes any kid without `/Kids` for a page, so a new root can show a forged page
    // first while the walk finds the old pages unchanged. No signer writes one.
    match (before.get(b"Pages"), after.get(b"Pages")) {
        (Ok(a), Ok(b)) if same_object(a, b) => {}
        _ => return true,
    }
    let redraws_form = |document: &Document, catalog: &Dictionary| {
        catalog
            .get(b"AcroForm")
            .ok()
            .and_then(|form| resolve(document, form).as_dict().ok())
            .and_then(|form| form.get(b"NeedAppearances").ok())
            .and_then(|flag| resolve(document, flag).as_bool().ok())
            .unwrap_or(false)
    };
    if redraws_form(signed, before) != redraws_form(whole, after) {
        return true;
    }
    // What a viewer does on opening, the layers it shows, what it runs and the
    // files it offers. Of `/Names` only those two: signers add appearances there.
    let entries = |document: &Document, catalog: &Dictionary| -> Vec<Option<Object>> {
        let entry = |key: &[u8]| catalog.get(key).ok().cloned();
        let names = catalog
            .get(b"Names")
            .ok()
            .and_then(|names| resolve(document, names).as_dict().ok());
        let named = |key: &[u8]| names.and_then(|names| names.get(key).ok()).cloned();
        vec![
            entry(b"OCProperties"),
            entry(b"OpenAction"),
            entry(b"AA"),
            named(b"JavaScript"),
            named(b"EmbeddedFiles"),
        ]
    };
    let (entries_before, entries_after) = (entries(signed, before), entries(whole, after));
    let same = entries_before
        .iter()
        .zip(&entries_after)
        .all(|pair| match pair {
            (None, None) => true,
            (Some(a), Some(b)) => same_object(a, b),
            _ => false,
        });
    if !same {
        return true;
    }
    // The same entries unchanged as references, over objects that are not. Not
    // into a page: `/OpenAction` names one, and a page is judged as a page, so a
    // signature's widget on it is not a change of what the document does on opening.
    let pages: std::collections::BTreeSet<lopdf::ObjectId> =
        whole.get_pages().into_values().collect();
    let mut pending = Vec::new();
    for entry in entries_after.iter().flatten() {
        references_in(entry, &mut pending);
    }
    let mut met = std::collections::BTreeSet::new();
    while let Some(id) = pending.pop() {
        if pages.contains(&id) {
            continue;
        }
        if changed.iter().any(|c| c.0 == id.0) {
            return true;
        }
        if met.insert(id) {
            if let Ok(object) = whole.get_object(id) {
                references_in(object, &mut pending);
            }
        }
    }
    false
}

/// The `/V` of every signature field [`read_signatures`] reads in `document`, by
/// its walk and its bounds, so a field that walk cut is not in here either.
fn values_judged(document: &Document) -> std::collections::BTreeSet<lopdf::ObjectId> {
    let mut fields_met = 0;
    let mut values = std::collections::BTreeSet::new();
    fields::walk(document, &signature_bounds(), |node| {
        if fields_met >= MAX_SIGNATURES {
            return fields::Flow::Leaf;
        }
        let Some(field) = node.dict else {
            return fields::Flow::Leaf;
        };
        if terminal_signature(document, field) {
            fields_met += 1;
            if let Some(value) =
                inherited(document, field, b"V").and_then(|v| v.as_reference().ok())
            {
                values.insert(value);
            }
        }
        fields::Flow::Descend
    });
    values
}

/// Whether two dictionaries are the same with the entries `apart` left out
/// of both.
fn same_apart_from(before: &lopdf::Dictionary, after: &lopdf::Dictionary, apart: &[&[u8]]) -> bool {
    let rest = |dict: &lopdf::Dictionary| {
        let mut rest = dict.clone();
        for key in apart {
            rest.remove(key);
        }
        Object::Dictionary(rest)
    };
    same_object(&rest(before), &rest(after))
}

/// Whether an annotation is a widget.
fn is_widget(document: &Document, annotation: &lopdf::Dictionary) -> bool {
    annotation
        .get(b"Subtype")
        .ok()
        .and_then(|o| resolve(document, o).as_name().ok())
        == Some(b"Widget".as_slice())
}

/// A field's own entry for `key`, or the nearest ancestor's. Bounded, because
/// `/Parent` is the document's word and can point in a circle.
fn inherited<'a>(
    document: &'a Document,
    field: &'a lopdf::Dictionary,
    key: &[u8],
) -> Option<&'a Object> {
    let mut at = field;
    for _ in 0..16 {
        if let Ok(found) = at.get(key) {
            return Some(found);
        }
        at = resolve(document, at.get(b"Parent").ok()?).as_dict().ok()?;
    }
    None
}

/// The same traversal and limits that Properties will use on the signed revision.
pub(crate) fn check_signature_room(
    document: &Document,
    target: Option<lopdf::ObjectId>,
) -> Result<(), String> {
    let bounds = signature_bounds();
    let mut nodes = 0;
    let mut count = 0;
    let mut in_range = false;
    let cut = fields::walk(document, &bounds, |node| {
        nodes += 1;
        if node
            .dict
            .is_some_and(|field| terminal_signature(document, field))
        {
            if target.is_some() && target == node.id && count < MAX_SIGNATURES {
                in_range = true;
            }
            count += 1;
        }
        fields::Flow::Descend
    });
    if target.is_none() {
        // A new top-level field is appended after all the existing entries.
        in_range = !cut.unreadable_root
            && cut.dropped == 0
            && nodes < bounds.nodes
            && count < MAX_SIGNATURES;
    }
    if in_range {
        Ok(())
    } else {
        Err(said!(
            "The signature would be outside the form fields tpdf can verify."
        ))
    }
}

/// Absent and null values are unsigned. An unreadable value leaves the inventory incomplete.
pub(crate) fn signature_value<'a>(
    document: &'a Document,
    field: &'a Dictionary,
) -> Result<Option<&'a Dictionary>, ()> {
    let mut field = field;
    for _ in 0..=32 {
        if let Ok(value) = field.get(b"V") {
            return match document.dereference(value).map_err(|_| ())?.1 {
                Object::Null => Ok(None),
                value => value.as_dict().map(Some).map_err(|_| ()),
            };
        }
        let Ok(parent) = field.get(b"Parent") else {
            return Ok(None);
        };
        field = document
            .dereference(parent)
            .map_err(|_| ())?
            .1
            .as_dict()
            .map_err(|_| ())?;
    }
    Err(())
}

/// Whether a widget belongs to a signature field.
fn is_signature_field(document: &Document, widget: &lopdf::Dictionary) -> bool {
    inherited(document, widget, b"FT").and_then(|o| resolve(document, o).as_name().ok())
        == Some(b"Sig".as_slice())
}

/// A terminal field has either no children or widget annotations as children.
/// A separate widget has no field attributes of its own. A merged field/widget
/// does, and must itself be counted.
fn terminal_signature(document: &Document, field: &Dictionary) -> bool {
    let widget_only = |dict: &Dictionary| {
        is_widget(document, dict) && !dict.has(b"T") && !dict.has(b"FT") && !dict.has(b"V")
    };
    if widget_only(field) || !is_signature_field(document, field) {
        return false;
    }
    // In a field tree the children of one node are all fields or all widgets.
    field
        .get(b"Kids")
        .ok()
        .and_then(|kids| resolve(document, kids).as_array().ok())
        .and_then(|kids| kids.first())
        .and_then(|kid| resolve(document, kid).as_dict().ok())
        .is_none_or(widget_only)
}

/// Whether two objects are the same, for the purpose of "did the append rewrite
/// this": every byte of every name and string, the value of every number, every
/// entry in its order, and a stream's content as well as its dictionary. A
/// difference in the order reads as a change, which over-reports and is the safe
/// direction. **A difference in how a value is written does not**: producers write
/// a page's `612.0` again as `612`, or a literal string as hex, and it draws the
/// same; calling that a change failed honest documents.
///
/// **Compared value by value and never through `Debug`.** `lopdf` prints a name
/// lossily and without delimiting it from what follows, so a page's `/Resources 4 0 R`
/// and a key spelled `/Resources#204#200#20R` printed alike and the page read
/// unchanged. `Debug` also leaves out a stream's bytes, which until 2026-10-09 made
/// a content stream written again at its old length an object nothing had changed.
fn same_object(before: &Object, after: &Object) -> bool {
    match (before, after) {
        (Object::Null, Object::Null) => true,
        (Object::Boolean(a), Object::Boolean(b)) => a == b,
        (Object::Integer(a), Object::Integer(b)) => a == b,
        (Object::Real(a), Object::Real(b)) => a == b,
        #[allow(clippy::cast_precision_loss)]
        (Object::Integer(a), Object::Real(b)) | (Object::Real(b), Object::Integer(a)) => {
            *a as f64 == *b
        }
        (Object::Name(a), Object::Name(b)) => a == b,
        (Object::String(a, _), Object::String(b, _)) => a == b,
        (Object::Array(a), Object::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same_object(a, b))
        }
        (Object::Dictionary(a), Object::Dictionary(b)) => same_dictionary(a, b),
        (Object::Stream(a), Object::Stream(b)) => {
            a.content == b.content && same_dictionary(&a.dict, &b.dict)
        }
        (Object::Reference(a), Object::Reference(b)) => a == b,
        _ => false,
    }
}

/// [`same_object`] for two dictionaries, entry by entry in the order written.
fn same_dictionary(before: &lopdf::Dictionary, after: &lopdf::Dictionary) -> bool {
    before.len() == after.len()
        && before
            .iter()
            .zip(after.iter())
            .all(|((a_key, a), (b_key, b))| a_key == b_key && same_object(a, b))
}

/// What the file calls an object: `/Type`, with `/Subtype` where there is one.
///
/// A stream with no dictionary type is named as a stream rather than dropped ---
/// seven of the fifteen objects in a real LTV append are exactly that, each
/// holding a certificate or a revocation response, and omitting them would make
/// the appendix read as two dictionaries.
fn kind_of(object: &Object) -> String {
    let (dict, unnamed) = match object {
        Object::Dictionary(dict) => (dict, "untyped"),
        Object::Stream(stream) => (&stream.dict, "stream"),
        _ => return "value".into(),
    };
    let name = |key: &[u8]| {
        dict.get(key)
            .ok()
            .and_then(|o| o.as_name().ok())
            .map(|n| String::from_utf8_lossy(n).into_owned())
    };
    match (name(b"Type"), name(b"Subtype")) {
        (Some(kind), Some(sub)) => format!("{kind}/{sub}"),
        (Some(kind), None) => kind,
        (None, Some(sub)) => format!("/{sub}"),
        (None, None) => unnamed.into(),
    }
}

#[cfg(test)]
mod revocation_tests;

pub mod append_syntax;

mod freed;

#[cfg(test)]
mod appendix_tests;

#[cfg(test)]
mod pades_tests;

#[cfg(test)]
mod tests {
    use super::*;

    /// What [`read_signatures`] judges with in a test that is about something
    /// else: no roots, no `/DSS`, the tests' fixed present.
    fn judging() -> Judging<'static> {
        Judging {
            anchors: crate::trust::Anchors::Only(&[]),
            now: crate::sign_cms::testkeys::NOW,
            dss: crate::revocation::Pool::new(&crate::revocation::Material::default()),
            dss_certificates: Vec::new(),
        }
    }
    use lopdf::dictionary;

    /// An encrypted document says so, whether or not it asked for a password.
    ///
    /// **The empty-password row is the one with history.** Until 2026-08-23 the
    /// only route to an `Encryption` value was the trailer's `/Encrypt`, and
    /// `lopdf` strips that the moment it authenticates --- which it does with the
    /// empty password, unprompted, for exactly the documents this row covers. So
    /// a permission-restricted AES-256 file reported *no encryption at all*, and
    /// the panel told a reader it was unprotected. `encryption_from_state` is the
    /// second route and this is what it is for.
    ///
    /// Two fixtures because one cannot discriminate: `-open` is the case the
    /// trailer route cannot see, `-pw` is the case it can, and a version that
    /// dropped either route would still pass on the other one.
    #[test]
    fn a_marker_inside_a_stream_is_not_a_revision_a_reader_is_shown() {
        // An uncompressed CMap ends with the PostScript comment `%%EOF`.
        let bytes = b"%PDF-1.7\n1 0 obj\n<</Length 20>>\nstream\n%%EndResource\n%%EOF\n\nendstream\nendobj\nstartxref\n9\n%%EOF\n";
        assert_eq!(super::revisions_in(bytes), 1);
        // The control: a second revision is a second one.
        let mut twice = bytes.to_vec();
        twice.extend_from_slice(b"startxref\n120\n%%EOF\n");
        assert_eq!(super::revisions_in(&twice), 2);
    }

    #[test]
    fn an_encrypted_document_reports_its_encryption_either_way() {
        let mut examined = 0;
        for (name, password, opened_freely, locked) in [
            ("incr-encrypted-open.pdf", None, true, false),
            ("incr-encrypted-open.pdf", Some("swordfish"), false, false),
            ("incr-encrypted-pw.pdf", None, false, true),
            ("incr-encrypted-pw.pdf", Some("swordfish"), false, false),
        ] {
            let path = std::path::Path::new("../testdata").join(name);
            let Ok(bytes) = std::fs::read(&path) else {
                crate::fixtures::missing(&format!("[SKIP] {name}: fixture not generated"));
                continue;
            };
            examined += 1;
            let properties = scan(&bytes, 2, password)
                .unwrap_or_else(|why| panic!("{name} {password:?}: must parse: {why}"));
            let stated = properties
                .encryption
                .as_ref()
                .unwrap_or_else(|| panic!("{name} {password:?}: reports no encryption"));
            assert_eq!(stated.method, "AES-256", "{name} {password:?}");
            assert_eq!(stated.revision, 6, "{name} {password:?}");
            assert_eq!(
                stated.opened_without_password, opened_freely,
                "{name} {password:?}"
            );
            assert_eq!(properties.limits.locked, locked, "{name} {password:?}");
            // The permissions are read either way, which is the point of
            // reporting the encryption at all --- a method with no restrictions
            // beside it tells a reader nothing they can act on.
            assert_eq!(stated.permissions.len(), 8, "{name} {password:?}");
        }
        assert!(
            examined > 0,
            "no encrypted fixture, so this checked nothing"
        );
    }

    /// The control: a document with no encryption reports none.
    ///
    /// Without it, a version of [`encryption_from_state`] that answered `Some`
    /// unconditionally would pass every assertion above --- and would put a
    /// Security section on every document tpdf opens.
    #[test]
    fn a_document_with_no_encryption_reports_none() {
        let path = std::path::Path::new("../testdata/comments.pdf");
        let Ok(bytes) = std::fs::read(path) else {
            crate::fixtures::missing("[SKIP] comments.pdf: fixture not generated");
            return;
        };
        let properties = scan(&bytes, 4, None).expect("must parse");
        assert!(properties.encryption.is_none());
        assert!(!properties.limits.locked);
    }

    /// Builds a one-page document, letting the caller add to its catalog.
    ///
    /// Synthetic rather than a fixture on disk, and the reason is what this
    /// module reads: every field here is a **structural** one --- a name, an
    /// integer, an array of offsets --- so a document built to have that
    /// structure is the honest subject, not a stand-in for one. Nothing here
    /// renders, decrypts or verifies anything, so there is no property a real
    /// file would have that a built one lacks.
    ///
    /// The exception is stated where it applies: a real signature's `/Contents`
    /// is a PKCS#7 blob, and nothing in this module looks inside it.
    fn document(extra: Dictionary) -> Vec<u8> {
        let mut document = Document::with_version("1.7");
        let pages_id = document.new_object_id();
        let page_id = document.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
        });
        document.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => vec![page_id.into()],
                "Count" => 1,
            }),
        );
        let mut catalog = dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        };
        for (key, value) in extra.iter() {
            catalog.set(key.clone(), value.clone());
        }
        let catalog_id = document.add_object(catalog);
        document.trailer.set("Root", catalog_id);

        let mut bytes = Vec::new();
        document.save_to(&mut bytes).expect("the fixture must save");
        bytes
    }

    /// A document carrying one signature field with the entries given.
    fn document_signed(signature: Dictionary) -> Vec<u8> {
        let mut document = Document::with_version("1.7");
        let pages_id = document.new_object_id();
        let page_id = document.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
        });
        document.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => vec![page_id.into()],
                "Count" => 1,
            }),
        );
        let sig_id = document.add_object(signature);
        let field_id = document.add_object(dictionary! {
            "FT" => "Sig",
            "T" => Object::string_literal("Signature1"),
            "V" => sig_id,
        });
        let form_id = document.add_object(dictionary! {
            "SigFlags" => 3,
            "Fields" => vec![field_id.into()],
        });
        let catalog_id = document.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
            "AcroForm" => form_id,
        });
        document.trailer.set("Root", catalog_id);

        let mut bytes = Vec::new();
        document.save_to(&mut bytes).expect("the fixture must save");
        bytes
    }

    /// Reads a synthetic document, which must parse.
    fn read(bytes: &[u8]) -> Properties {
        scan(bytes, 1, None).expect("the fixture must parse")
    }

    // ------------------------------------------------- against another writer

    /// The bytes a signature's `/Contents` occupies, angle brackets included.
    ///
    /// Found by scanning the file rather than by asking `lopdf`, so that a check
    /// comparing this against `/ByteRange` is comparing two readings and not one
    /// reading against itself.
    ///
    /// **`/Contents` is also a page key**, naming the content stream, and the
    /// first version of this counted those as well: it took the next `<` after
    /// every occurrence, which on a page dictionary is some later dictionary
    /// entirely. It over-counted by 181 bytes on `incr-signed.pdf` and the check
    /// went red for a reason that had nothing to do with signatures. Only a
    /// `/Contents` followed immediately by a hex string is a signature's.
    fn contents_span(bytes: &[u8]) -> u64 {
        let needle = b"/Contents";
        let mut total = 0u64;
        let mut at = 0usize;
        while let Some(found) = bytes[at..]
            .windows(needle.len())
            .position(|window| window == needle)
        {
            let after = at + found + needle.len();
            at = after;
            let open = match bytes[after..]
                .iter()
                .position(|byte| !byte.is_ascii_whitespace())
            {
                Some(offset) if bytes[after + offset] == b'<' => after + offset,
                // A page's content stream, or anything else wearing the name.
                _ => continue,
            };
            let Some(close) = bytes[open..].iter().position(|byte| *byte == b'>') else {
                continue;
            };
            total += close as u64 + 1;
            at = open + close;
        }
        total
    }

    /// Reads the certification level off four documents **pyhanko** signed.
    ///
    /// Every other test here builds its subject with `lopdf` and reads it with
    /// `lopdf`, which is the writer-and-its-own-reader shape `docs/TRAPS.md`
    /// warns about: a fixture that agrees with the code that made it can agree
    /// about something wrong. These four were written by a different program, in
    /// a different language, for a different purpose --- spike 0.6 built them to
    /// measure what a *validator* does with an appended edit --- and they carry
    /// real cryptographic signatures at the three DocMDP levels.
    ///
    /// So this is the one test here whose passing says the reading is right
    /// rather than merely self-consistent.
    ///
    /// **It pinned a file size and a byte count, and those are not stable.**
    /// Both came from `qpdf --json`, which really is a third reader --- and a
    /// number read off one machine's fixture is a fact about that machine's
    /// pyhanko. Two runs *here* give the same size and different bytes, which
    /// is what made the size look safe; both CI runners give **8097** where
    /// this laptop gives **8128**, on the same commit. So the cross-check moved
    /// rather than went: the coverage is now derived in this test, from the raw
    /// bytes, by a route `docinfo` does not take.
    ///
    /// `covered_bytes` comes from `/ByteRange`; the sum below comes from where
    /// the `/Contents` hex actually sits. A whole-file signature covers
    /// everything except that span, so the two must agree, and they are read
    /// from different keys by different code. What cannot be asserted is any
    /// absolute number, because the next machine mints a different key.
    #[test]
    fn the_docmdp_levels_of_four_documents_another_program_signed() {
        let cases = [
            ("incr-signed.pdf", 0u8),
            ("incr-certified-1.pdf", 1),
            ("incr-certified-2.pdf", 2),
            ("incr-certified-3.pdf", 3),
            ("incr-certified-3-indirect.pdf", 3),
        ];

        let mut examined = 0;
        for (name, level) in cases {
            let path = std::path::Path::new("../testdata").join(name);
            let Ok(bytes) = std::fs::read(&path) else {
                crate::fixtures::missing(&format!("[SKIP] {name}: not generated"));
                continue;
            };

            let properties = scan(&bytes, 1, None).expect("a signed fixture must parse");
            assert_eq!(properties.signatures.len(), 1, "{name} has one signature");
            let signature = &properties.signatures[0];

            assert!(signature.signed, "{name} is signed");
            assert_eq!(signature.field, "Signature1", "{name}");
            assert_eq!(signature.handler, "Adobe.PPKLite", "{name}");
            assert_eq!(signature.kind, "adbe.pkcs7.detached", "{name}");
            assert_eq!(signature.certification, level, "{name} is DocMDP {level}");
            assert!(
                signature.covers_whole_file,
                "{name}: the range ends at the file's last byte"
            );
            assert_eq!(
                signature.covered_bytes,
                bytes.len() as u64 - contents_span(&bytes),
                "{name}: /ByteRange and the /Contents span must agree about \
                 which bytes are signed"
            );
            // Every one of them is an incremental update over a base document,
            // which is what makes them a signed-then-appended shape without
            // being a *tampered* one --- the append is the signature itself.
            assert!(properties.revisions >= 2, "{name} is an incremental save");
            examined += 1;
        }

        let names: Vec<&str> = cases.iter().map(|case| case.0).collect();
        if none_generated(&names) {
            crate::fixtures::missing(
                "[SKIP] no signed fixture is generated here (BUILD.md, Test fixtures)",
            );
            return;
        }
        // Five SKIP lines and a pass look identical, and this is the check that
        // separates them --- see the same guard in `crate::print`.
        assert_eq!(
            examined,
            cases.len(),
            "every signed fixture that exists must be read --- generate testdata/ (BUILD.md, Test fixtures)"
        );
    }

    /// A document appended to after signing is caught by the coverage check.
    ///
    /// The failure the whole `covers_whole_file` field exists for, and it is
    /// built by doing the thing rather than by describing it: bytes are appended
    /// to a real signed document, and the signature's own byte range then stops
    /// short of the end. No cryptography is involved on either side --- which is
    /// the point, since this is what tpdf can check without any.
    #[test]
    fn appending_to_a_signed_document_stops_the_signature_covering_it() {
        let path = std::path::Path::new("../testdata/incr-certified-1.pdf");
        let Ok(bytes) = std::fs::read(path) else {
            crate::fixtures::missing("[SKIP] incr-certified-1.pdf: not generated");
            return;
        };

        // The control first: untouched, it covers the file.
        let before = scan(&bytes, 1, None).expect("must parse");
        assert!(before.signatures[0].covers_whole_file);
        assert_eq!(
            before.signatures[0].appended_bytes, 0,
            "nothing has been written after this signature"
        );

        let extra = b"\n% and one more line\n";
        let mut tampered = bytes.clone();
        tampered.extend_from_slice(extra);
        let after = scan(&tampered, 1, None).expect("must still parse");
        assert!(
            !after.signatures[0].covers_whole_file,
            "the range no longer reaches the last byte"
        );
        assert_eq!(
            after.signatures[0].covered_bytes, before.signatures[0].covered_bytes,
            "what the signature covers has not changed --- the file has"
        );
        // The message above used to read "22 bytes now lie outside the signed
        // range", and it was wrong twice over: the slice is 21 bytes, and what
        // lies outside the range also includes the container, which is tens of
        // kilobytes. Neither number could be checked, because until
        // `appended_bytes` existed there was nothing to compare an append
        // against. Now the append is exactly the bytes appended, whatever the
        // container's size.
        assert_eq!(
            after.signatures[0].appended_bytes,
            extra.len() as u64,
            "the append is what was appended, and nothing else"
        );
        assert!(
            tampered.len() as u64 - after.signatures[0].covered_bytes > extra.len() as u64,
            "and it is much smaller than the uncovered total, which is the whole point"
        );
    }

    /// A page rewritten for any other reason is not excused as a field listing.
    ///
    /// The refusals of [`PageRead::listing`], each on a page built for it, and the
    /// acceptance beside them so that a function answering `None` to
    /// everything does not pass. What it refuses is what the page's own
    /// object shows; a content stream or a resource changed beside the field
    /// is refused by `read_appendix`, from what this hands it, and
    /// `appendix_tests` has those.
    #[test]
    fn a_page_is_excused_only_when_listing_a_field_is_all_that_changed() {
        use lopdf::dictionary;
        use lopdf::Stream;

        let build = |annots: Vec<Object>, rotate: i64, content: &[u8], field: &[u8]| {
            let mut document = Document::with_version("1.7");
            document.objects.insert(
                (3, 0),
                Object::Stream(Stream::new(dictionary! {}, content.to_vec())),
            );
            document.objects.insert(
                (4, 0),
                Object::Dictionary(dictionary! {
                    "Type" => "Annot", "Subtype" => "Widget", "FT" => Object::Name(field.to_vec()),
                    "V" => Object::Reference((7, 0)),
                }),
            );
            // The signature in the field, in a revision that lists it: one the
            // signed revision did not have (`PageRead::new_signature`).
            if annots.contains(&Object::Reference((4, 0))) {
                document.objects.insert(
                    (7, 0),
                    Object::Dictionary(dictionary! {
                        "Type" => "Sig",
                        "ByteRange" => vec![0.into(), 10.into(), 20.into(), 30.into()],
                    }),
                );
            }
            document.objects.insert(
                (5, 0),
                Object::Dictionary(dictionary! { "Type" => "Annot", "Subtype" => "Link" }),
            );
            document.objects.insert(
                (2, 0),
                Object::Dictionary(dictionary! {
                    "Type" => "Page", "Parent" => Object::Reference((1, 0)),
                    "Rotate" => rotate, "Contents" => Object::Reference((3, 0)),
                    "Annots" => annots,
                }),
            );
            document.objects.insert(
                (1, 0),
                Object::Dictionary(dictionary! {
                    "Type" => "Pages", "Count" => 1, "Kids" => vec![Object::Reference((2, 0))],
                }),
            );
            document.objects.insert(
                (6, 0),
                Object::Dictionary(
                    dictionary! { "Type" => "Catalog", "Pages" => Object::Reference((1, 0)) },
                ),
            );
            document.trailer.set("Root", Object::Reference((6, 0)));
            document
        };
        let link = Object::Reference((5, 0));
        let widget = Object::Reference((4, 0));
        let signed = build(vec![link.clone()], 0, b"q Q", b"Sig");
        let the_page = std::collections::BTreeSet::from([(2, 0)]);
        let the_value = std::collections::BTreeSet::from([(7, 0)]);
        let asked = |whole: &Document| {
            PageRead {
                signed: &signed,
                whole,
                changed: &the_page,
                judged: &the_value,
                signed_end: 49,
            }
            .listing((2, 0), &signed.objects[&(2, 0)], &whole.objects[&(2, 0)])
        };
        // Whether the field is a timestamp's, of a page that is a listing.
        let ask = |whole: &Document| asked(whole).map(|(timestamp, _)| timestamp);

        let listed = vec![link.clone(), widget.clone()];
        assert_eq!(
            ask(&build(listed.clone(), 0, b"q Q", b"Sig")),
            Some(false),
            "a signature field added to the list, and nothing else"
        );
        assert_eq!(
            ask(&build(listed.clone(), 90, b"q Q", b"Sig")),
            None,
            "another key of the page changed with it"
        );
        assert_eq!(
            ask(&build(vec![widget.clone()], 0, b"q Q", b"Sig")),
            None,
            "an annotation was taken off the list"
        );
        assert_eq!(
            ask(&build(listed.clone(), 0, b"q Q", b"Tx")),
            None,
            "what was added is not a signature field"
        );
        // What the page refers to apart from the field it gained: its tree,
        // its content stream and the link it already had, and not the widget.
        let mut refers_to = asked(&build(listed, 0, b"q Q", b"Sig"))
            .expect("a listing")
            .1;
        refers_to.sort_unstable();
        assert_eq!(refers_to, [(1, 0), (3, 0), (5, 0)]);
        assert_eq!(
            ask(&build(vec![link], 0, b"q Q", b"Sig")),
            None,
            "nothing was added to the list"
        );
    }

    /// A second signature's append is reported as what it is, not as a size.
    ///
    /// `incr-two-signers.pdf` is the one fixture here with a real appendix, and
    /// it is the contrasting case to the one this was written for: nine
    /// kilobytes of *signing*, where the DocuSign contract that prompted this
    /// carries nine kilobytes of *validation data*. A reader shown only the size
    /// cannot tell those apart, which is the whole reason `Appendix` exists.
    ///
    /// What the first signature's appendix holds, measured: five objects added
    /// and three replaced, among them a `/Sig`, an `/Annot/Widget` -- the second
    /// signer's field -- and a `/Page`, because the widget has to be listed in
    /// the page's `/Annots`.
    ///
    /// Asserted by *kind* rather than by count, deliberately. The counts move
    /// with pyhanko's version and with the fresh key it mints on every run --
    /// this repository has already had one release fail on a fixture number
    /// transcribed from one machine's output. The kinds are what the append
    /// means and they do not move.
    #[test]
    fn a_second_signature_is_reported_as_a_signature_rather_than_as_a_size() {
        let path = std::path::Path::new("../testdata/incr-two-signers.pdf");
        let Ok(bytes) = std::fs::read(path) else {
            crate::fixtures::missing("[SKIP] incr-two-signers.pdf: not generated");
            return;
        };

        let properties = scan(&bytes, 1, None).expect("a signed fixture must parse");
        let first = properties
            .signatures
            .iter()
            .find(|signature| signature.appended_bytes > 0)
            .expect("the first of two signers has the second's revision after it");

        let appendix = first
            .appendix
            .as_ref()
            .expect("a signature with an append has an appendix");
        assert!(!appendix.unread, "this one is readable");
        assert!(appendix.added > 0, "the second signature added objects");

        // The three that say what happened. A `/Sig` is a signature; a widget is
        // the field it sits in; a touched page is what makes this different from
        // an append that changes nothing a reader could see.
        assert!(
            appendix.kinds.iter().any(|kind| kind == "Sig"),
            "a signature is among what was appended: {:?}",
            appendix.kinds
        );
        assert!(
            appendix.kinds.iter().any(|kind| kind == "Annot/Widget"),
            "and the field it sits in: {:?}",
            appendix.kinds
        );
        assert_eq!(
            appendix.pages_touched, 1,
            "the page holding the new widget was rewritten: {:?}",
            appendix.kinds
        );
        // And why it was rewritten: to list the second signer's field, with
        // the page's own content stream untouched. A signature, so not a
        // timestamp --- `incr-doc-timestamped.pdf` is the other answer.
        assert_eq!(
            appendix.pages_listing,
            vec![PageListing {
                page: 1,
                timestamp: false
            }],
            "the page was rewritten only to list the new field"
        );
        // The control on the other half of the classification: this append is
        // not an LTV one, so the catalog gained nothing. Without it, a
        // `catalog_gained` that always came back empty would look correct here.
        assert!(
            appendix.catalog_gained.is_empty(),
            "a second signature is not a validation-data append: {:?}",
            appendix.catalog_gained
        );
    }

    /// A document nobody touched after signing has no appendix at all.
    ///
    /// `None` rather than an empty `Appendix`, and the difference is the one
    /// this module keeps making: nothing was appended is a fact about the
    /// document, an appendix with no objects in it would be a reading, and the
    /// two must not render as the same row.
    #[test]
    fn a_signature_with_nothing_after_it_has_no_appendix() {
        let path = std::path::Path::new("../testdata/incr-signed.pdf");
        let Ok(bytes) = std::fs::read(path) else {
            crate::fixtures::missing("[SKIP] incr-signed.pdf: not generated");
            return;
        };
        let properties = scan(&bytes, 1, None).expect("must parse");
        let signature = &properties.signatures[0];
        assert_eq!(
            signature.appended_bytes, 0,
            "nothing follows this signature"
        );
        assert!(
            signature.appendix.is_none(),
            "and so there is no appendix to describe"
        );
    }

    /// An appendix whose signed prefix will not parse is reported as unread.
    ///
    /// The reassuring failure this must not have: with no prefix to compare
    /// against, every object in the document reads as *added*, and an ordinary
    /// validation-data append would be reported as the document having been
    /// rewritten from nothing. `read_appendix` requires both parses or neither.
    ///
    /// Driven directly rather than through a fixture, because a document with a
    /// well-formed signature over a malformed earlier revision is not something
    /// any generator here writes -- and the guard is about that combination
    /// rather than about any real file.
    #[test]
    fn an_appendix_whose_signed_prefix_is_unparseable_is_reported_as_unread() {
        let path = std::path::Path::new("../testdata/incr-two-signers.pdf");
        let Ok(bytes) = std::fs::read(path) else {
            crate::fixtures::missing("[SKIP] incr-two-signers.pdf: not generated");
            return;
        };

        // The control first: at the real boundary it reads.
        let real_end = bytes.len()
            - scan(&bytes, 1, None)
                .expect("must parse")
                .signatures
                .iter()
                .find(|s| s.appended_bytes > 0)
                .expect("one signature has an append")
                .appended_bytes as usize;
        assert!(
            !read_appendix(&bytes, real_end, None).unread,
            "the control: the real prefix parses"
        );

        // Cut the prefix in the middle of the body, where no cross-reference
        // section ends. That is what a malformed earlier revision looks like to
        // the parser, and it is the case the guard exists for.
        let broken = read_appendix(&bytes, real_end / 2, None);
        assert!(
            broken.unread,
            "an unparseable prefix is not an empty append"
        );
        assert_eq!(broken.added, 0, "and it claims nothing about what changed");
        assert_eq!(broken.replaced, 0);
        assert!(broken.kinds.is_empty());

        // Cut where what follows still reads plainly: just before the signed
        // revision's own `startxref`, which is then the prefix's to lack. A cut in
        // the middle of the body is refused for what follows it, so only this one
        // reaches the parse of the prefix.
        let last = bytes[..real_end]
            .windows(9)
            .rposition(|word| word == b"startxref")
            .expect("the signed revision's startxref");
        assert!(
            read_appendix(&bytes, last, None).unread,
            "a prefix with no startxref is not an empty append"
        );
    }

    /// The bounds a reader's own document sets: nothing before the file, nothing
    /// past its end.
    ///
    /// Both are refusals rather than clamps. An `end` past the file is a
    /// `/ByteRange` written for bytes a truncation removed, and slicing on it
    /// would panic; an `end` of zero is a range that covers nothing, where every
    /// object would read as appended.
    #[test]
    fn an_appendix_outside_the_file_is_refused_rather_than_sliced() {
        let bytes = document_signed(dictionary! { "Type" => "Sig" });
        assert!(
            read_appendix(&bytes, bytes.len() + 1, None).unread,
            "past the end"
        );
        assert!(
            read_appendix(&bytes, bytes.len(), None).unread,
            "at the end"
        );
        assert!(read_appendix(&bytes, 0, None).unread, "covering nothing");
    }

    /// A document that needs a password reports that, and claims nothing else.
    ///
    /// The rule the module is built on, and the one a partial implementation
    /// gets wrong in the reassuring direction: the strings are unreadable, and
    /// an empty `/Info` list beside `tagged: Some(false)` would be four false
    /// statements about a document nothing could look inside.
    #[test]
    fn a_document_that_needs_a_password_says_so_rather_than_reporting_nothing() {
        let path = std::path::Path::new("../testdata/incr-encrypted-pw.pdf");
        let Ok(bytes) = std::fs::read(path) else {
            crate::fixtures::missing("[SKIP] incr-encrypted-pw.pdf: not generated");
            return;
        };

        let properties = scan(&bytes, 1, None).expect("the structure must still parse");
        assert!(
            properties.limits.locked,
            "an empty user password does not open it"
        );
        assert!(properties.limits.any(), "so the reader is told");

        // Nothing that needed the object graph may claim anything.
        assert!(properties.fields.is_empty());
        assert!(properties.signatures.is_empty());
        assert_eq!(properties.tagged, None, "not Some(false)");
        assert_eq!(properties.attachments, None, "not Some(0)");
        assert!(properties.language.is_empty());

        // What is readable without the password still is, which is the other
        // half of the claim: the security summary is always available.
        let security = properties
            .encryption
            .expect("the trailer states the encryption in plaintext");
        assert!(!security.opened_without_password);
        assert_eq!(security.permissions.len(), 8);
        assert!(properties.bytes > 0);
        assert!(!properties.version.is_empty());
    }

    // ------------------------------------------------------------ permissions

    /// Revision 2 leaves bits 9 to 12 reserved, so reading them reports
    /// permissions the document forbids.
    ///
    /// The numbers are not invented. They are `qpdf --show-encryption` on a real
    /// `R = 2, P = -60` document --- a supplier's compliance certificate --- and
    /// all eight lines here agree with all eight of its lines. That is what
    /// makes this a cross-check rather than this module agreeing with itself:
    /// qpdf implements the same table from the same specification and shares no
    /// code with any of this.
    #[test]
    fn revision_2_reads_the_reserved_bits_as_the_coarser_ones_they_stand_for() {
        let rows = permissions(2, -60);
        let allowed = |what: &str| {
            rows.iter()
                .find(|row| row.what == what)
                .unwrap_or_else(|| panic!("no permission named {what}"))
                .allowed
        };

        assert!(allowed("Print"), "bit 3 is set");
        // Bit 12 is reserved under revision 2, so a naive read makes this false
        // while qpdf says "print high resolution: allowed".
        assert!(allowed("Print at high resolution"));
        assert!(!allowed("Copy text and graphics"), "bit 5 is clear");
        // Bit 10 is reserved, and qpdf says "extract for accessibility: not
        // allowed" --- reading the reserved bit would report it as allowed.
        assert!(!allowed("Extract for accessibility"));
        assert!(!allowed("Change the content"), "bit 4 is clear");
        assert!(!allowed("Add or change comments"), "bit 6 is clear");
        assert!(!allowed("Fill in form fields"));
        assert!(!allowed("Assemble pages"));
    }

    /// From revision 3 the four fine-grained bits mean what they say.
    ///
    /// **The control for the test above, and it is the same `P`.** `-60` is a
    /// negative number, so every bit above 8 is set in it --- 9, 10, 11 and 12
    /// all read as "allowed" to anything that looks at them. That is precisely
    /// why revision 2 must not: qpdf reports accessibility extraction as *not
    /// allowed* on that document, and an implementation ignoring the revision
    /// says the opposite. So the two tests disagree on the same input, which is
    /// what makes either of them evidence.
    ///
    /// The first draft of this test wrote `-60 | (1 << 9)` to "set" bit 10 and
    /// asserted the revision-3 answer was *false*. Both halves were wrong and
    /// the second half is what failed: the bit was already set, so the `|` was a
    /// no-op and the assertion contradicted the code, correctly.
    #[test]
    fn revision_3_reads_the_fine_grained_bits() {
        let row = |rows: &[Permission], what: &str| {
            rows.iter().find(|r| r.what == what).expect("named").allowed
        };

        // The same `P` the test above uses, read under revision 3.
        let modern = permissions(3, -60);
        assert!(
            row(&modern, "Extract for accessibility"),
            "bit 10 is set in -60, and from revision 3 it means what it says"
        );
        assert!(
            !row(&permissions(2, -60), "Extract for accessibility"),
            "under revision 2 the same bit is reserved, and bit 5 decides"
        );

        // And a `P` that sets only what it names, so each answer is traceable to
        // one bit rather than to the sign of the number.
        let printing_only = permissions(3, 4);
        assert!(row(&printing_only, "Print"));
        assert!(
            !row(&printing_only, "Print at high resolution"),
            "bit 12 is clear"
        );
        assert!(
            !row(&printing_only, "Fill in form fields"),
            "bit 9 is clear"
        );
        assert!(!row(&printing_only, "Assemble pages"), "bit 11 is clear");

        // High-resolution printing needs both bits, which is the one permission
        // that is a conjunction: bit 12 alone permits nothing to be printed.
        let high_without_print = permissions(3, 1 << 11);
        assert!(!row(&high_without_print, "Print"));
        assert!(!row(&high_without_print, "Print at high resolution"));
    }

    // ------------------------------------------------------------------ dates

    /// The two dates off the real document, and the two shapes of offset.
    #[test]
    fn a_pdf_date_is_reformatted_into_something_a_person_reads() {
        assert_eq!(
            format_date("D:20260525160353+08'00'"),
            "2026-05-25 16:03:53 +08:00"
        );
        assert_eq!(format_date("D:20260525080507Z"), "2026-05-25 08:05:07 UTC");
    }

    /// Every optional tail is optional, down to the year alone.
    #[test]
    fn a_truncated_date_is_reported_as_far_as_it_goes() {
        assert_eq!(format_date("D:2026"), "2026");
        assert_eq!(format_date("D:202605"), "2026-05");
        assert_eq!(format_date("D:2026052516"), "2026-05-25 16:00");
    }

    /// A date this cannot read is shown as written rather than dropped.
    ///
    /// The alternative is worse than it looks: an empty Created row reads as a
    /// document that states no creation date, which is a different claim.
    #[test]
    fn a_date_that_does_not_parse_is_returned_unchanged() {
        assert_eq!(format_date("yesterday"), "yesterday");
        assert_eq!(format_date("D:20"), "D:20");
    }

    // -------------------------------------------------------------- structure

    /// A catalog `/Version` overrides the header, which is what it is for.
    #[test]
    fn the_later_of_the_header_and_the_catalog_version_wins() {
        let plain = read(&document(Dictionary::new()));
        assert_eq!(plain.version, "1.7");

        let raised = read(&document(dictionary! { "Version" => "2.0" }));
        assert_eq!(raised.version, "2.0");

        // And a catalog stating an *earlier* version does not lower it, which is
        // the direction a naive "the catalog wins" would get wrong.
        let lowered = read(&document(dictionary! { "Version" => "1.4" }));
        assert_eq!(lowered.version, "1.7");
    }

    #[test]
    fn page_insertion_checks_layer_visibility_in_the_source_properties() {
        let plain = read(&document(Dictionary::new()));
        assert_eq!(plain.import_refusal, None);
        let layered = read(&document(
            dictionary! { "OCProperties" => Dictionary::new() },
        ));
        assert!(layered
            .import_refusal
            .unwrap()
            .contains("visibility settings"));
    }

    /// A structure tree is reported as present, and its absence as absence.
    #[test]
    fn a_tagged_document_says_so_and_an_untagged_one_says_that() {
        let untagged = read(&document(Dictionary::new()));
        assert_eq!(untagged.tagged, Some(false));
        assert_eq!(
            read(&document(dictionary! { "StructTreeRoot" => Object::Null })).tagged,
            Some(false)
        );
        assert_eq!(
            read(&document(dictionary! { "StructTreeRoot" => 17 })).tagged,
            None
        );

        let mut indirect = Document::load_mem(&document(Dictionary::new())).unwrap();
        let root = indirect.add_object(Object::Null);
        indirect.catalog_mut().unwrap().set("StructTreeRoot", root);
        let mut bytes = Vec::new();
        indirect.save_to(&mut bytes).unwrap();
        assert_eq!(read(&bytes).tagged, Some(false));

        let tagged = read(&document(dictionary! {
            "StructTreeRoot" => dictionary! { "Type" => "StructTreeRoot" },
        }));
        assert_eq!(tagged.tagged, Some(true));
    }

    /// Embedded files are counted from the name tree's pairs, not its entries.
    #[test]
    fn attachments_are_counted_as_pairs_because_a_name_tree_interleaves_them() {
        let none = read(&document(Dictionary::new()));
        assert_eq!(none.attachments, Some(0));

        let two = read(&document(dictionary! {
            "Names" => dictionary! {
                "EmbeddedFiles" => dictionary! {
                    "Names" => vec![
                        Object::string_literal("a.txt"),
                        Object::Dictionary(dictionary! { "Type" => "Filespec" }),
                        Object::string_literal("b.txt"),
                        Object::Dictionary(dictionary! { "Type" => "Filespec" }),
                    ],
                },
            },
        }));
        // Four array entries, two files. Counting entries would say four.
        assert_eq!(two.attachments, Some(2));
    }

    // ----------------------------------------------------------------- fields

    #[test]
    fn malformed_metadata_does_not_make_a_complete_signature_walk_incomplete() {
        let mut doc = Document::load_mem(&document(Dictionary::new())).unwrap();
        let info = doc.add_object(dictionary! { "Title" => Object::Array(Vec::new()) });
        doc.trailer.set("Info", info);
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).unwrap();
        let properties = read(&bytes);
        assert_eq!(properties.limits.fields_dropped, 1);
        assert_eq!(properties.limits.unreadable, 0);
        assert_eq!(properties.limits.signatures_dropped, 0);
    }

    /// The standard keys come out in the specification's order, custom after.
    #[test]
    fn info_entries_are_ordered_for_a_reader_rather_than_as_the_file_lays_them_out() {
        let mut document = Document::with_version("1.7");
        let pages_id = document.new_object_id();
        let page_id = document.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
        });
        document.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => vec![page_id.into()],
                "Count" => 1,
            }),
        );
        let catalog = document.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        });
        document.trailer.set("Root", catalog);
        // Deliberately laid out worst-first, which is how the real document
        // this was built against reads: Producer before anything descriptive.
        let info = document.add_object(dictionary! {
            "Producer" => Object::string_literal("Aspose.PDF for .NET 19.1"),
            "Company" => Object::string_literal("ACME Ltd"),
            "Title" => Object::string_literal("A certificate"),
            "CreationDate" => Object::string_literal("D:20260525160353+08'00'"),
        });
        document.trailer.set("Info", info);

        let mut bytes = Vec::new();
        document.save_to(&mut bytes).expect("the fixture must save");
        let properties = read(&bytes);

        let names: Vec<&str> = properties.fields.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["Title", "Producer", "CreationDate", "Company"]);
        assert!(
            !properties.fields[3].standard,
            "Company is the document's own"
        );
        // The date arrives reformatted, which is the one value this rewrites.
        assert_eq!(properties.fields[2].value, "2026-05-25 16:03:53 +08:00");
    }

    // ------------------------------------------------------------- signatures

    /// The one checked fact: a byte range that ends at the file's last byte.
    ///
    /// The numbers are the real document's --- `[0, 705728, 889940, 4340]` over
    /// 894,280 bytes, where the gap is exactly the 184,212-byte `/Contents` hex
    /// string a detached signature leaves. Scaled here only in that the fixture
    /// is smaller; the arithmetic under test is the same.
    #[test]
    fn a_signature_covering_the_file_says_so_and_one_that_does_not_says_that() {
        let bytes = document_signed(dictionary! {
            "Type" => "Sig",
            "Filter" => "Adobe.PPKLite",
            "SubFilter" => "adbe.pkcs7.detached",
            "ByteRange" => vec![0.into(), 100.into(), 300.into(), 40.into()],
            "Contents" => Object::string_literal("junk"),
        });
        // Read against a size the range does reach, and then against one it does
        // not --- the same document, so the only thing that moved is the file
        // length the range is compared with.
        let mut file = vec![b' '; 340];
        file[100..109].copy_from_slice(b"<6a756e6b");
        file[299] = b'>';
        let covering = read_signatures(
            &parse(&bytes),
            340,
            &file,
            &mut Limits::default(),
            &mut SignatureBudget::new(0),
            &judging(),
        );
        assert!(covering[0].covers_whole_file);
        assert_eq!(covering[0].covered_bytes, 140);

        let mut budget = SignatureBudget {
            hashing: 0,
            coverage: 198,
        };
        for expected in [true, false] {
            let found = read_signatures(
                &parse(&bytes),
                340,
                &file,
                &mut Limits::default(),
                &mut budget,
                &judging(),
            );
            assert_eq!(found[0].range_valid, expected);
            if !expected {
                assert_eq!(
                    found[0].integrity.as_ref().unwrap().why,
                    Some(crate::integrity::Why::Budget)
                );
            }
        }

        file.resize(900, b' ');
        let short = read_signatures(
            &parse(&bytes),
            900,
            &file,
            &mut Limits::default(),
            &mut SignatureBudget::new(0),
            &judging(),
        );
        assert!(!short[0].covers_whole_file, "560 bytes lie past the range");
        assert_eq!(
            short[0].covered_bytes, 140,
            "what it covers has not changed"
        );
    }

    /// What was appended after signing, which is not what is uncovered.
    ///
    /// The distinction the panel got wrong for a month, and the two numbers are
    /// far apart in exactly the ordinary case. Here the range ends at 340 over
    /// a 900-byte file: **760 bytes are uncovered and 560 were appended**, the
    /// other 200 being the gap from 100 to 300 that the signature leaves for
    /// its own `/Contents`. A detached signature cannot cover the value that
    /// holds its own hash, so that gap is in every signed PDF there is ---
    /// counting it as unprotected content is true of the bytes and false of the
    /// document.
    ///
    /// The whole-file case pins the other direction: nothing after the range
    /// means nothing appended, and the gap is still there.
    #[test]
    fn what_was_appended_after_signing_is_counted_apart_from_the_container() {
        let bytes = document_signed(dictionary! {
            "Type" => "Sig",
            "ByteRange" => vec![0.into(), 100.into(), 300.into(), 40.into()],
            "Contents" => Object::string_literal("junk"),
        });

        let appended = read_signatures(
            &parse(&bytes),
            900,
            &[],
            &mut Limits::default(),
            &mut SignatureBudget::new(0),
            &judging(),
        );
        assert_eq!(appended[0].appended_bytes, 560, "900 - (300 + 40)");
        assert_eq!(
            900 - appended[0].covered_bytes - appended[0].appended_bytes,
            200,
            "the rest is the container gap, 100 to 300"
        );

        let whole = read_signatures(
            &parse(&bytes),
            340,
            &[],
            &mut Limits::default(),
            &mut SignatureBudget::new(0),
            &judging(),
        );
        assert_eq!(
            whole[0].appended_bytes, 0,
            "the range ends at the last byte, so nothing followed it"
        );
        assert_eq!(
            340 - whole[0].covered_bytes,
            200,
            "and the container gap is unchanged, which is why it must not be reported as an append"
        );
    }

    /// A range claiming to reach past the end of the file appends nothing.
    ///
    /// Malformed rather than hypothetical: a truncated file leaves a range
    /// written for the bytes that are gone. The subtraction would go negative,
    /// and an unsigned negative is the largest number there is --- a reader
    /// would be told that 18 exabytes were appended.
    #[test]
    fn a_range_reaching_past_the_end_of_the_file_reports_no_append() {
        let bytes = document_signed(dictionary! {
            "Type" => "Sig",
            "ByteRange" => vec![0.into(), 100.into(), 300.into(), 40.into()],
        });
        let read = read_signatures(
            &parse(&bytes),
            200,
            &[],
            &mut Limits::default(),
            &mut SignatureBudget::new(0),
            &judging(),
        );
        assert_eq!(read[0].appended_bytes, 0);
        assert!(!read[0].covers_whole_file);
    }

    /// No byte range states no end, so nothing can be said about an append.
    ///
    /// Zero here means *not measured*, which is the same thing
    /// [`Signature::covered_bytes`] means at zero and is why the panel refuses
    /// on that field before it reads this one.
    #[test]
    fn a_signature_with_no_byte_range_reports_no_append() {
        let bytes = document_signed(dictionary! { "Type" => "Sig" });
        let read = read_signatures(
            &parse(&bytes),
            340,
            &[],
            &mut Limits::default(),
            &mut SignatureBudget::new(0),
            &judging(),
        );
        assert_eq!(read[0].appended_bytes, 0);
    }

    /// A range that does not start at zero leaves the file's head unsigned.
    ///
    /// Reaching the last byte is not sufficient on its own, and a check written
    /// only on the end offset passes here --- which is why both ends are read.
    #[test]
    fn a_range_that_skips_the_start_of_the_file_is_not_whole_coverage() {
        let bytes = document_signed(dictionary! {
            "Type" => "Sig",
            "ByteRange" => vec![8.into(), 92.into(), 300.into(), 40.into()],
        });
        let read = read_signatures(
            &parse(&bytes),
            340,
            &[],
            &mut Limits::default(),
            &mut SignatureBudget::new(0),
            &judging(),
        );
        assert!(
            !read[0].covers_whole_file,
            "the first eight bytes are outside it"
        );
        assert!(
            !read[0].starts_at_zero,
            "and the panel words that apart from an append"
        );
    }

    /// No byte range at all is not zero coverage, and must not read as it.
    #[test]
    fn a_signature_with_no_byte_range_reports_nothing_covered() {
        let bytes = document_signed(dictionary! { "Type" => "Sig" });
        let read = read_signatures(
            &parse(&bytes),
            340,
            &[],
            &mut Limits::default(),
            &mut SignatureBudget::new(0),
            &judging(),
        );
        assert_eq!(read[0].covered_bytes, 0);
        assert!(!read[0].covers_whole_file);
    }

    /// Lengths that cannot be added are saturated, not summed.
    ///
    /// `/ByteRange` is the document's own array, so its numbers are the
    /// attacker's: three lengths of `i64::MAX` fit in a five-line PDF and their
    /// `u64` sum does not exist. Adding them plainly panicked under debug
    /// assertions --- every `cargo test` and every developer build --- and
    /// wrapped in release, which is the worse half: a coverage figure of eight
    /// bytes for a file the range claims to cover twice over, printed in the
    /// panel as fact.
    #[test]
    fn byte_range_lengths_that_cannot_be_added_saturate_rather_than_wrap() {
        let bytes = document_signed(dictionary! {
            "Type" => "Sig",
            "ByteRange" => vec![
                0.into(),
                i64::MAX.into(),
                0.into(),
                i64::MAX.into(),
                0.into(),
                i64::MAX.into(),
            ],
        });
        let read = read_signatures(
            &parse(&bytes),
            340,
            &[],
            &mut Limits::default(),
            &mut SignatureBudget::new(0),
            &judging(),
        );
        assert_eq!(
            read[0].covered_bytes,
            u64::MAX,
            "the total has to be reported as larger than any file, not wrapped"
        );
        assert!(
            !read[0].covers_whole_file,
            "and a range that cannot be added up has not been shown to cover the file"
        );
    }

    /// An odd number of offsets is malformed, and the half pair is dropped.
    #[test]
    fn a_malformed_byte_range_drops_the_offset_with_no_length() {
        let bytes = document_signed(dictionary! {
            "Type" => "Sig",
            "ByteRange" => vec![0.into(), 100.into(), 300.into()],
        });
        let read = read_signatures(
            &parse(&bytes),
            340,
            &[],
            &mut Limits::default(),
            &mut SignatureBudget::new(0),
            &judging(),
        );
        // 300 is an offset, never a length. Summing every number would give 400.
        assert_eq!(read[0].covered_bytes, 100);
    }

    /// The DocMDP level comes from the entry that is a DocMDP.
    ///
    /// `/Reference` may hold `/FieldMDP` and `/UR` transforms too, and their
    /// `/P` means something else entirely --- so taking the first entry's would
    /// report a signature that locks one form field as certifying the document.
    /// The fixture puts a `/FieldMDP` first, which is the arrangement that makes
    /// the wrong implementation give the wrong answer.
    #[test]
    fn the_certification_level_comes_from_the_docmdp_reference_and_no_other() {
        let bytes = document_signed(dictionary! {
            "Type" => "Sig",
            "Reference" => vec![
                Object::Dictionary(dictionary! {
                    "Type" => "SigRef",
                    "TransformMethod" => "FieldMDP",
                    "TransformParams" => dictionary! { "P" => 3 },
                }),
                Object::Dictionary(dictionary! {
                    "Type" => "SigRef",
                    "TransformMethod" => "DocMDP",
                    "TransformParams" => dictionary! { "P" => 1 },
                }),
            ],
        });
        let read = read_signatures(
            &parse(&bytes),
            340,
            &[],
            &mut Limits::default(),
            &mut SignatureBudget::new(0),
            &judging(),
        );
        assert_eq!(
            read[0].certification, 1,
            "the DocMDP entry, not the first one"
        );
    }

    /// A lock is read from the field and from the signature's `/FieldMDP`
    /// transform, and the stricter of the two is the one reported. A
    /// certification is neither, and a lock that names no level locks nothing
    /// of the document.
    #[test]
    fn a_lock_is_the_stricter_of_what_the_field_and_the_signature_say() {
        let signature = |in_signature: Option<Object>| {
            let mut sig = dictionary! { "Type" => "Sig" };
            if let Some(level) = in_signature {
                sig.set(
                    "Reference",
                    vec![Object::Dictionary(dictionary! {
                        "Type" => "SigRef",
                        "TransformMethod" => "FieldMDP",
                        "TransformParams" => dictionary! { "Action" => "All", "P" => level },
                    })],
                );
            }
            sig
        };
        let on_field = |level: Object| dictionary! { "Action" => "All", "P" => level };
        let none = Dictionary::new();
        let document = Document::with_version("1.7");
        let lock = |field: Option<Object>, in_signature: Option<Object>| {
            let field = field.map_or_else(
                || none.clone(),
                |level| dictionary! { "Lock" => on_field(level) },
            );
            lock_of(&document, &field, &signature(in_signature))
        };
        let int = |level: i64| Some(Object::Integer(level));
        for (field, in_signature, wanted) in [
            (None, None, 0),
            (int(1), None, 1),
            (None, int(1), 1),
            (int(1), int(1), 1),
            // They disagree: the stricter, whichever holds it.
            (int(1), int(3), 1),
            (int(2), int(1), 1),
            (int(3), int(2), 2),
            // A real number, as `certification_of` reads one.
            (Some(Object::Real(1.0)), None, 1),
            (Some(Object::Real(1.5)), None, 0),
            // Not one of the three levels, so not a level; the other still is.
            (int(0), None, 0),
            (int(4), int(2), 2),
            (None, int(99), 0),
        ] {
            assert_eq!(
                lock(field.clone(), in_signature.clone()),
                wanted,
                "{field:?} on the field, {in_signature:?} in the signature"
            );
        }

        // A lock that names fields and no level says nothing of the document.
        let fields_only = dictionary! {
            "Lock" => dictionary! { "Action" => "Include", "Fields" => vec![Object::string_literal("Name")] },
        };
        assert_eq!(lock_of(&document, &fields_only, &signature(None)), 0);

        // A certification is the other transform: it is no lock, and a lock
        // is no certification.
        let certifying = dictionary! {
            "Type" => "Sig",
            "Reference" => vec![Object::Dictionary(dictionary! {
                "TransformMethod" => "DocMDP",
                "TransformParams" => dictionary! { "P" => 1 },
            })],
        };
        assert_eq!(lock_of(&document, &none, &certifying), 0);
        assert_eq!(certification_of(&document, &signature(int(1))), 0);
    }

    /// The scan reports the lock of each signed field, and [`locked`] is true
    /// for level 1 on a signed field and for nothing else.
    #[test]
    fn a_signed_field_that_locks_at_level_one_makes_the_document_locked() {
        let locking = |level: i64| {
            dictionary! {
                "Type" => "Sig",
                "Reference" => vec![Object::Dictionary(dictionary! {
                    "TransformMethod" => "FieldMDP",
                    "TransformParams" => dictionary! { "Action" => "All", "P" => level },
                })],
            }
        };
        for (level, wanted) in [(1, true), (2, false), (3, false)] {
            let bytes = document_signed(locking(level));
            let document = parse(&bytes);
            let read = read_signatures(
                &document,
                340,
                &[],
                &mut Limits::default(),
                &mut SignatureBudget::new(0),
                &judging(),
            );
            assert_eq!(i64::from(read[0].lock), level);
            assert_eq!(read[0].certification, 0, "a lock is not a certification");
            assert_eq!(locked(&document), Ok(wanted), "level {level}");
        }
        assert_eq!(
            locked(&parse(&document_signed(dictionary! { "Type" => "Sig" }))),
            Ok(false)
        );

        // An empty field that asks for a lock has locked nothing yet.
        let mut document = parse(&document_signed(locking(1)));
        let field = document
            .objects
            .iter()
            .find_map(|(id, object)| {
                object
                    .as_dict()
                    .ok()
                    .filter(|dict| dict.has(b"FT"))
                    .map(|_| *id)
            })
            .expect("the field");
        let dict = document.get_dictionary_mut(field).expect("the field");
        dict.remove(b"V");
        dict.set("Lock", dictionary! { "Action" => "All", "P" => 1 });
        assert_eq!(locked(&document), Ok(false));
    }

    /// A locking signature whose `/FT` its parent states still locks, and a
    /// form too large to walk is no answer rather than "not locked".
    #[test]
    fn a_lock_behind_an_inherited_type_or_past_the_walk_is_not_missed() {
        let locking = dictionary! {
            "Type" => "Sig",
            "Reference" => vec![Object::Dictionary(dictionary! {
                "TransformMethod" => "FieldMDP",
                "TransformParams" => dictionary! { "Action" => "All", "P" => 1 },
            })],
        };
        let field_of = |document: &Document| {
            document
                .objects
                .iter()
                .find_map(|(id, object)| {
                    object
                        .as_dict()
                        .ok()
                        .filter(|dict| dict.has(b"FT"))
                        .map(|_| *id)
                })
                .expect("the field")
        };

        let mut document = parse(&document_signed(locking.clone()));
        let field = field_of(&document);
        let parent =
            document.add_object(dictionary! { "FT" => "Sig", "Kids" => vec![field.into()] });
        let dict = document.get_dictionary_mut(field).expect("the field");
        dict.remove(b"FT");
        dict.set("Parent", parent);
        assert_eq!(locked(&document), Ok(true), "the type is the parent's");

        // Past the node budget, with the locking field last.
        let mut document = parse(&document_signed(locking));
        let field = field_of(&document);
        let mut fields: Vec<Object> = (0..MAX_FIELD_NODES)
            .map(|n| {
                document
                    .add_object(dictionary! {
                        "FT" => "Tx", "T" => Object::string_literal(format!("f{n}")),
                    })
                    .into()
            })
            .collect();
        fields.push(field.into());
        let form = document
            .catalog()
            .and_then(|catalog| catalog.get(b"AcroForm"))
            .and_then(Object::as_reference)
            .expect("the form");
        document
            .get_dictionary_mut(form)
            .expect("the form")
            .set("Fields", fields);
        assert!(locked(&document).is_err(), "a walk cut short is no answer");
    }

    /// A level outside 1 to 3 is not repeated back.
    #[test]
    fn a_certification_level_the_specification_does_not_define_is_not_reported() {
        for level in [0, 4, 99] {
            let bytes = document_signed(dictionary! {
                "Type" => "Sig",
                "Reference" => vec![Object::Dictionary(dictionary! {
                    "TransformMethod" => "DocMDP",
                    "TransformParams" => dictionary! { "P" => level },
                })],
            });
            let read = read_signatures(
                &parse(&bytes),
                340,
                &[],
                &mut Limits::default(),
                &mut SignatureBudget::new(0),
                &judging(),
            );
            assert_eq!(
                read[0].certification, 0,
                "level {level} is not one of the three"
            );
        }
    }

    /// A field with no `/V` is a form waiting for a signature, not an absence.
    #[test]
    fn an_unsigned_signature_field_is_listed_as_a_field() {
        let mut document = Document::with_version("1.7");
        let pages_id = document.new_object_id();
        let page_id = document.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
        });
        document.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => vec![page_id.into()],
                "Count" => 1,
            }),
        );
        let field = document.add_object(dictionary! {
            "FT" => "Sig",
            "T" => Object::string_literal("Waiting"),
        });
        let form = document.add_object(dictionary! { "Fields" => vec![field.into()] });
        let catalog = document.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
            "AcroForm" => form,
        });
        document.trailer.set("Root", catalog);
        let mut bytes = Vec::new();
        document.save_to(&mut bytes).expect("the fixture must save");

        let properties = read(&bytes);
        assert_eq!(properties.signatures.len(), 1);
        assert!(!properties.signatures[0].signed);
        assert_eq!(properties.signatures[0].field, "Waiting");
    }

    /// A form with no signature field at all yields no signatures.
    ///
    /// The control for every test above: a text field must not be read as an
    /// unsigned signature, which is what a walk that skipped the `/FT` check
    /// would do.
    #[test]
    fn a_form_of_ordinary_fields_yields_no_signatures() {
        let mut document = Document::with_version("1.7");
        let pages_id = document.new_object_id();
        let page_id = document.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
        });
        document.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => vec![page_id.into()],
                "Count" => 1,
            }),
        );
        let field = document.add_object(dictionary! {
            "FT" => "Tx",
            "T" => Object::string_literal("Name"),
        });
        let form = document.add_object(dictionary! { "Fields" => vec![field.into()] });
        let catalog = document.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
            "AcroForm" => form,
        });
        document.trailer.set("Root", catalog);
        let mut bytes = Vec::new();
        document.save_to(&mut bytes).expect("the fixture must save");

        assert!(read(&bytes).signatures.is_empty());
    }

    /// Claimed strings arrive as the document wrote them.
    #[test]
    fn what_the_signer_says_is_carried_through_unchanged() {
        let bytes = document_signed(dictionary! {
            "Type" => "Sig",
            "Filter" => "Adobe.PPKLite",
            "SubFilter" => "adbe.pkcs7.detached",
            "Name" => Object::string_literal("A. Signer"),
            "Reason" => Object::string_literal("SGS officially issued document"),
            "Location" => Object::string_literal("EUW"),
            "M" => Object::string_literal("D:20260525080507Z"),
        });
        let signature = &read(&bytes).signatures[0];
        assert_eq!(signature.name, "A. Signer");
        assert_eq!(signature.reason, "SGS officially issued document");
        assert_eq!(signature.location, "EUW");
        assert_eq!(signature.when, "2026-05-25 08:05:07 UTC");
        assert_eq!(signature.handler, "Adobe.PPKLite");
        assert_eq!(signature.kind, "adbe.pkcs7.detached");
    }

    /// Nothing this reports can carry a verdict, and the type is what says so.
    ///
    /// The frontend has a test over rendered words; this is the other half, and
    /// it is the stronger one --- adding a `valid: bool` here would be a
    /// compile error rather than a red test, because every field is matched.
    #[test]
    fn the_hashing_budget_is_shared_by_every_signature_of_a_document() {
        // Enough for the first signature's range and not for the second's:
        // the second is refused as over budget rather than hashed, and the
        // first is unaffected. Without the one shared budget, a document with
        // thirty-two signatures over a large file costs thirty-two hashes of it.
        let Ok(bytes) = std::fs::read(std::path::Path::new("../testdata/incr-two-signers.pdf"))
        else {
            crate::fixtures::missing("[SKIP] incr-two-signers.pdf: not generated");
            return;
        };
        let whole = scan(&bytes, 1, None).expect("parses");
        let first = whole.signatures[0].covered_bytes;
        let mut budget = SignatureBudget::new(first);
        let read = read_signatures(
            &parse(&bytes),
            bytes.len() as u64,
            &bytes,
            &mut Limits::default(),
            &mut budget,
            &judging(),
        );
        let verdicts: Vec<_> = read
            .iter()
            .map(|s| s.integrity.clone().expect("signed"))
            .collect();
        assert_eq!(verdicts[0].verdict, crate::integrity::Verdict::Intact);
        assert_eq!(verdicts[1].verdict, crate::integrity::Verdict::Unchecked);
        assert_eq!(verdicts[1].why, Some(crate::integrity::Why::Budget));
        assert_eq!(budget.hashing, 0);
    }

    #[test]
    fn a_byte_range_with_a_non_integer_in_it_is_not_checked() {
        // `[0 a b c 1.5]`: four integers survive the lenient reading the
        // coverage rows use, and they are the right four. The verdict must not
        // be computed over an array a non-integer was dropped from --- which
        // with the element anywhere else shifts every pair after it.
        let Ok(bytes) = std::fs::read(std::path::Path::new("../testdata/incr-signed.pdf")) else {
            crate::fixtures::missing("[SKIP] incr-signed.pdf: not generated");
            return;
        };
        let at = bytes
            .windows(11)
            .position(|w| w == b"/ByteRange ")
            .expect("a range");
        let close = at + bytes[at..].iter().position(|b| *b == b']').expect("]");
        // pyHanko pads the array with spaces after `]`; spend four of them.
        assert_eq!(&bytes[close + 1..close + 5], b"    ", "reserved padding");
        let mut edited = bytes.clone();
        edited[close..close + 5].copy_from_slice(b" 1.5]");
        let read = scan(&edited, 1, None).expect("parses");
        assert!(!read.signatures[0].covers_whole_file);
        let verdict = read.signatures[0].integrity.clone().expect("signed");
        assert_eq!(verdict.verdict, crate::integrity::Verdict::Unchecked);
        assert_eq!(verdict.why, Some(crate::integrity::Why::Range));
    }

    #[test]
    fn a_signature_dictionary_with_nothing_to_check_is_refused_rather_than_passed() {
        // `/V` present and empty: signed, in the sense that somebody put a
        // signature dictionary there, and with no subfilter, range or blob.
        // It must carry a verdict --- a signed field with none reads as a
        // pass nobody computed --- and that verdict must be a refusal.
        let read = read(&document_signed(Dictionary::new()));
        let signature = &read.signatures[0];
        assert!(signature.signed);
        let verdict = signature
            .integrity
            .clone()
            .expect("a signed field carries a verdict");
        assert_eq!(verdict.verdict, crate::integrity::Verdict::Unchecked);
        assert!(verdict.why.is_some());
    }

    #[test]
    fn no_signature_field_may_carry_a_verdict() {
        let signature = Signature::default();
        let Signature {
            field: _,
            signed: _,
            handler: _,
            kind: _,
            name: _,
            reason: _,
            location: _,
            when: _,
            covers_whole_file: _,
            // Where the range begins, which the panel words; not a judgement.
            starts_at_zero: _,
            covered_bytes: _,
            range_valid: _,
            // A count of bytes, not a judgement about them. What was appended
            // decides whether an append matters, and reading that is not done
            // here --- see `coverageOf`, which says when and not what.
            appended_bytes: _,
            certification: _,
            // What the signature says may change after it, as the level it
            // wrote. Whether anything did change is not read here.
            lock: _,
            // A struct of its own, with a guard of its own ---
            // `no_certificate_field_may_carry_a_verdict`.
            certificate: _,
            // Carries the token's own verdict and its authority's standing
            // since 2026-09-28 --- the same two types as the signature's, and
            // the same rule: the standing only beside intact or weak, and the
            // time attested only then (`Timestamp::attested`).
            timestamp: _,
            // Object counts and the names the file uses for them. It says what
            // an append contains, never whether the append was legitimate --
            // which is the distinction `Appendix`'s own note is about.
            appendix: _,
            // **The one verdict, on purpose, since 2026-09-26.** It is a type of
            // its own in `integrity.rs`, which states what each answer claims,
            // defaults to `Unchecked`, and has its own guards:
            // `an_unchecked_verdict_always_says_why` and the fixture tests that
            // pin each answer. This line is where adding it was decided.
            integrity: _,
            // **The second, since 2026-09-27**, and it rests on the first: a
            // type of its own in `trust.rs`, present only beside an intact or
            // weak verdict (`trust_is_asked_only_of_a_signature_with_a_signer`),
            // naming the store it asked. Judged at an attested moment since
            // 2026-09-28, when the signature's timestamp earns one.
            trust: _,
            // **The third, since 2026-09-28**: a type of its own in
            // `revocation.rs`, present exactly when `trust` is, judged only
            // from data the document carries --- `none` means not checked.
            revocation: _,
            // The same verdict for every certificate above the signer's, in
            // `revocation/chain.rs`, present exactly when `revocation` is.
            revocation_chain: _,
            // **Not a fourth verdict.** A name for which of the three above
            // are present and good, derived in `pades.rs` from their answers
            // and from nothing else; it is `None` unless the first holds.
            pades: _,
        } = signature;
    }

    #[test]
    fn trust_is_asked_only_of_a_signature_with_a_signer() {
        // Intact and weak signatures carry a standing; altered, broken and
        // unchecked ones carry none, because there is nothing to attribute.
        // The fixtures' signers are pyHanko test certificates no store holds,
        // so the intact ones end at a root this machine does not trust --- the
        // real store asked, and a control that `trust` is filled in at all.
        use crate::integrity::Verdict;
        let mut seen = Vec::new();
        for name in [
            "incr-signed.pdf",
            "signed-sha1.pdf",
            "signed-altered.pdf",
            "signed-broken.pdf",
            "signed-nested-field.pdf",
        ] {
            let Ok(bytes) = std::fs::read(std::path::Path::new("../testdata").join(name)) else {
                crate::fixtures::missing(&format!("[SKIP] {name}: not generated"));
                continue;
            };
            for signature in scan(&bytes, 1, None).expect("parses").signatures {
                let verdict = signature.integrity.clone().expect("signed").verdict;
                let attributable = matches!(verdict, Verdict::Intact | Verdict::Weak);
                assert_eq!(
                    signature.trust.is_some(),
                    attributable,
                    "{name}: {verdict:?}"
                );
                if let Some(trust) = signature.trust {
                    #[cfg(any(target_os = "macos", windows))]
                    assert_eq!(
                        trust.standing,
                        crate::trust::Standing::Untrusted,
                        "{name}: {trust:?}"
                    );
                    assert!(trust.why.is_some(), "{name}");
                }
                seen.push(verdict);
            }
        }
        println!("verdicts examined: {seen:?}");
    }

    // ---------------------------------------------------------------- helpers

    /// Parses fixture bytes the way [`scan`] does.
    fn parse(bytes: &[u8]) -> Document {
        Document::load_mem_with_options(
            bytes,
            LoadOptions {
                max_decompressed_size: Some(MAX_DECODE),
                ..Default::default()
            },
        )
        .expect("the fixture must parse")
    }

    /// A value too long to show is shortened, and the shortening is reported.
    #[test]
    fn a_value_that_would_fill_the_dialog_is_clipped_and_counted() {
        let mut limits = Limits::default();
        let long = "x".repeat(MAX_VALUE_CHARS + 10);
        assert_eq!(clip(long, &mut limits).chars().count(), MAX_VALUE_CHARS);
        assert_eq!(limits.values_clipped, 1);

        // The control: a value at the bound is not clipped and is not counted.
        let mut untouched = Limits::default();
        let exact = "y".repeat(MAX_VALUE_CHARS);
        assert_eq!(clip(exact, &mut untouched).chars().count(), MAX_VALUE_CHARS);
        assert_eq!(untouched.values_clipped, 0);
    }

    /// The whole point of reading the blob: a document can carry a certificate
    /// naming its signer while the `/Name` a reader is shown is empty.
    ///
    /// `incr-signed.pdf` is exactly that shape and it is not contrived --- it is
    /// what pyhanko writes when nobody passes a name, which is the default.
    /// Before this, tpdf showed an empty "Signer says" for a document that says
    /// who signed it in the one place that is cryptographically bound.
    #[test]
    fn a_signature_with_no_typed_name_still_names_its_signer() {
        let Ok(bytes) = std::fs::read("../testdata/incr-signed.pdf") else {
            crate::fixtures::missing("[SKIP] incr-signed.pdf: not generated");
            return;
        };
        let properties = scan(&bytes, 1, None).expect("a signed fixture must parse");
        let signature = &properties.signatures[0];

        assert_eq!(signature.name, "", "the fixture types no /Name");
        let certificate = signature
            .certificate
            .as_ref()
            .expect("and yet it carries a certificate");
        assert_eq!(certificate.subject_cn, "tpdf spike 0.6 test signer");
    }

    /// Every field of a certificate whose bytes this test chose itself.
    ///
    /// **No value here comes from a fixture, and that is the fix rather than a
    /// convenience.** The first version of this test pinned the serial and the
    /// validity dates of `incr-signed.pdf` --- read out of a file that
    /// `make_incremental_pdf.py` writes with `x509.random_serial_number()` and
    /// `datetime.now()`, so every regeneration changes them. It was green in
    /// both places it runs: locally against months-old fixtures, and on a runner
    /// because CI cannot build the signed fixtures at all and the test skipped.
    /// Regenerating turned it red, which is what a test asserting a random
    /// number was always going to do. See `docs/TRAPS.md`.
    ///
    /// The synthetic blob is deterministic, so a value can be pinned honestly ---
    /// and it is the only arrangement in which a *reversed* serial or a validity
    /// read from one end is visible at all, because both readers in the
    /// differential run this same parser.
    #[test]
    fn every_field_of_a_certificate_whose_bytes_the_test_chose() {
        // Three bytes, all different, so a reversal is not a palindrome.
        let blob = cms_blob(
            "A. Signer",
            "Test Root CA",
            &[0x01, 0x02, 0x03],
            &[0x01, 0x02, 0x03],
        );
        let certificate = parse_certificate(&blob).expect("a parseable blob");

        assert_eq!(certificate.subject, "CN=A. Signer");
        assert_eq!(certificate.subject_cn, "A. Signer");
        assert_eq!(certificate.issuer, "CN=Test Root CA");
        assert_eq!(certificate.issuer_cn, "Test Root CA");
        assert_eq!(
            certificate.serial, "010203",
            "most significant byte first; reversed would read 030201"
        );
        assert_eq!(certificate.from, "2026-01-01 00:00:00 UTC");
        assert_eq!(
            certificate.until, "2030-01-01 00:00:00 UTC",
            "the other end of the validity, which must not be the same one"
        );
        assert!(!certificate.self_issued);
        assert_eq!(certificate.chain, 1);
        assert!(certificate.matched_signer);
    }

    /// All five signed fixtures, so a certificate is read from every one of them
    /// rather than from the one that happened to be written first.
    ///
    /// **What is asserted is deliberately not a value.** These fixtures are
    /// generated and not committed, with a fresh random serial and a `not_before`
    /// of *now* on every run, so pinning either produces a test that fails the
    /// next time somebody follows `BUILD.md`. What is stable is the name the
    /// generator hardcodes, the shape of a serial, and --- the discriminating
    /// part --- that the five serials are five *different* serials, which a
    /// Whether *none* of a set of fixtures is present, which is a different
    /// state from one of them missing and needs a different answer.
    ///
    /// A hosted runner has no signed fixture at all: they need pyhanko, and
    /// `scripts/ci_fixtures.py` records in its own docstring which families a
    /// runner deliberately does not get. So `assert!(examined > 0)` beneath a
    /// loop over them is red on every machine that is not a development
    /// checkout --- measured: hiding `testdata/incr-*.pdf` reddens three tests
    /// here. It is the same shape as the `corpora` gate that demanded on a
    /// runner exactly what the repository had already written down as absent.
    ///
    /// The state that guard is *for* is the other one: some present and one
    /// missing, where every read is a `[SKIP]` and the run looks like a pass.
    /// That is now asserted directly --- every named fixture must be examined,
    /// not merely one of them --- which is stronger than the count it replaces
    /// and says nothing at all when the family is absent.
    ///
    /// **What makes that silence safe is that it is not the only check.** Since
    /// 2026-08-21 both workflows install pyhanko and run
    /// `ci_fixtures.py --signed`, which asserts each artifact exists after the
    /// generator returns and exits non-zero otherwise --- proved both ways. So
    /// a runner that failed to build them goes red at the step that built them,
    /// before a gate runs, rather than green through a suite that skipped.
    fn none_generated(names: &[&str]) -> bool {
        !names
            .iter()
            .any(|name| std::path::Path::new("../testdata").join(name).exists())
    }

    /// parser returning a cached or constant answer could not manage.
    #[test]
    fn each_signed_fixture_carries_its_own_certificate() {
        let cases = [
            "incr-signed.pdf",
            "incr-certified-1.pdf",
            "incr-certified-2.pdf",
            "incr-certified-3.pdf",
            "incr-certified-3-indirect.pdf",
        ];

        let mut examined = 0;
        let mut serials = std::collections::BTreeSet::new();
        for name in cases {
            let Ok(bytes) = std::fs::read(std::path::Path::new("../testdata").join(name)) else {
                crate::fixtures::missing(&format!("[SKIP] {name}: not generated"));
                continue;
            };
            let properties = scan(&bytes, 1, None).expect("a signed fixture must parse");
            let certificate = properties.signatures[0]
                .certificate
                .as_ref()
                .unwrap_or_else(|| panic!("{name} carries a certificate"));

            assert_eq!(
                certificate.subject_cn, "tpdf spike 0.6 test signer",
                "{name}"
            );
            assert!(certificate.self_issued, "{name}: the generator self-signs");
            assert_eq!(certificate.chain, 1, "{name}: no chain above it");
            assert!(certificate.matched_signer, "{name}");
            // Not `== 40`. pyhanko mints a random serial of at most 20 bytes
            // and DER drops leading zeros, so roughly one in 256 comes out a
            // byte shorter --- which is a flake, not a defect, and it fired on
            // the Windows leg with a 19-byte serial while macOS passed the same
            // commit. What is invariant is the bound and the encoding.
            assert!(
                !certificate.serial.is_empty() && certificate.serial.len() <= 40,
                "{name}: at most a 20-byte serial as hex, {:?}",
                certificate.serial
            );
            assert!(
                certificate.serial.len() % 2 == 0,
                "{name}: whole bytes, {:?}",
                certificate.serial
            );
            assert!(
                certificate
                    .serial
                    .chars()
                    .all(|c| c.is_ascii_digit() || c.is_ascii_uppercase()),
                "{name}: uppercase hex, {:?}",
                certificate.serial
            );
            assert!(
                !properties.limits.any(),
                "{name}: nothing was cut, so an absent certificate would be a fact"
            );
            serials.insert(certificate.serial.clone());
            examined += 1;
        }

        if none_generated(&cases) {
            crate::fixtures::missing(
                "[SKIP] no signed fixture is generated here (BUILD.md, Test fixtures)",
            );
            return;
        }
        // Five SKIP lines and a pass look identical without this.
        assert_eq!(
            examined,
            cases.len(),
            "every signed fixture that exists must be read, not merely one"
        );
        assert_eq!(
            serials.len(),
            examined,
            "every fixture reported a serial of its own"
        );
    }

    /// A blob that is not DER is *unread*, which is not the same as absent.
    ///
    /// The two want opposite readings --- absent is a fact about the document,
    /// unread is a fact about tpdf --- so the second must reach the reader as a
    /// limit rather than as a quiet `None`.
    #[test]
    fn a_blob_that_is_not_der_is_reported_as_unread_rather_than_absent() {
        let mut limits = Limits::default();
        let mut document = Document::with_version("1.7");
        // A well-formed value that is not a CMS `ContentInfo`. It has to be
        // well formed: `ber::to_definite_length` refuses a blob it cannot walk
        // and counts that itself, so a *malformed* blob reaches the same
        // counter without ever reaching the arm under test --- which is what
        // made a mutation of that arm survive when the walk was put in front of
        // it. One input per mechanism, and the other one is below.
        let sig = dictionary! {
            "Type" => "Sig",
            "Filter" => "Adobe.PPKLite",
            "SubFilter" => "adbe.pkcs7.detached",
            "Contents" => Object::String(vec![0x30, 0x03, 0x02, 0x01, 0x41], lopdf::StringFormat::Hexadecimal),
        };
        let id = document.add_object(Object::Dictionary(sig.clone()));
        let _ = id;

        assert!(read_certificate(&document, &sig, &mut limits).is_none());
        assert_eq!(limits.certificates_unread, 1, "and it says so");
        assert!(limits.any(), "so the panel shows the notice");
    }

    /// The other mechanism: a blob whose *structure* cannot be walked at all.
    ///
    /// `30 82 FF FF 01` is a SEQUENCE claiming 65,535 bytes with one byte
    /// present. Nothing here can parse it and nothing should try; the point is
    /// that it is counted rather than reported as a signature with no
    /// certificate, the same as the parse failure above and by a different
    /// route.
    #[test]
    fn a_blob_whose_structure_will_not_walk_is_reported_as_unread() {
        let mut limits = Limits::default();
        let mut document = Document::with_version("1.7");
        let sig = dictionary! {
            "Type" => "Sig",
            "Filter" => "Adobe.PPKLite",
            "SubFilter" => "adbe.pkcs7.detached",
            "Contents" => Object::String(vec![0x30, 0x82, 0xFF, 0xFF, 0x01], lopdf::StringFormat::Hexadecimal),
        };
        let id = document.add_object(Object::Dictionary(sig.clone()));
        let _ = id;

        assert!(read_certificate(&document, &sig, &mut limits).is_none());
        assert_eq!(limits.certificates_unread, 1, "and it says so");
        assert!(limits.any(), "so the panel shows the notice");
    }

    /// An all-zero `/Contents` is a reserved placeholder, not a parse failure.
    ///
    /// A signature is written by reserving a span and filling it, so this is
    /// what a half-written one looks like. Counting it as unread would put a
    /// "could not read" notice on a document with nothing wrong with it.
    #[test]
    fn an_untouched_placeholder_is_absent_rather_than_unread() {
        let mut limits = Limits::default();
        let document = Document::with_version("1.7");
        let sig = dictionary! {
            "Type" => "Sig",
            "Contents" => Object::String(vec![0; 512], lopdf::StringFormat::Hexadecimal),
        };

        assert!(read_certificate(&document, &sig, &mut limits).is_none());
        assert_eq!(limits.certificates_unread, 0);
        assert!(!limits.any(), "nothing is wrong with it");
    }

    /// The blob is bounded before the BER walk reads it, not only after.
    ///
    /// The walk is a parser on attacker-chosen bytes like `cms` and `der`, and
    /// until this guard it was the one with no bound in front of it: a 200 MB
    /// `/Contents` was measured, re-measured once per constructed level, and
    /// copied into an allocation its own size, and only then compared against
    /// [`MAX_SIG_BLOB`]. `docs/THREAT-MODEL.md` §T6.8 said the blob was capped
    /// before the parser saw it, which was true of two parsers out of three.
    ///
    /// **What this pins is the slack, because the guard itself has no outcome.**
    /// The input check can only refuse blobs the output check would refuse too
    /// --- that is the point of the factor of two --- so no input makes the two
    /// versions of this function return different answers, and an outcome test
    /// of the guard would pass with it deleted. Its real effect is work not
    /// done, which no assertion here can observe; `docs/TRAPS.md` has that shape
    /// under a length bound not being testable by the verdict it produces.
    ///
    /// The constant *is* testable, and it is where a mistake would land. The
    /// fixture is the shape that shrinks the most under rewriting --- maximal
    /// nesting around nothing, the case whose input-to-output ratio comes
    /// closest to two from below --- and asserts it still gets through. At a
    /// factor of one it does not, so a signature legitimately nested that deep
    /// would be refused unparsed.
    #[test]
    fn the_pre_walk_bound_refuses_nothing_the_walk_would_have_accepted() {
        // Nested indefinite-length values: `30 80` per level, `00 00` to close,
        // an empty value at the centre. Four bytes a level in, two out.
        let levels = ber::MAX_DEPTH;
        let mut blob = Vec::new();
        for _ in 0..levels {
            blob.extend_from_slice(&[0x30, 0x80]);
        }
        blob.extend_from_slice(&[0x05, 0x00]);
        for _ in 0..levels {
            blob.extend_from_slice(&[0x00, 0x00]);
        }

        let rewritten = ber::to_definite_length(&blob).expect("a walkable value");
        assert!(
            rewritten.len() < blob.len(),
            "the fixture is only interesting if rewriting shrinks it: {} -> {}",
            blob.len(),
            rewritten.len()
        );

        // The tightest bound that still admits the rewritten value. The input
        // is nearly twice this and must pass anyway.
        let bound = rewritten.len();
        assert!(
            blob.len() > bound,
            "and only if the input is larger than the bound at all: {} vs {}",
            blob.len(),
            bound
        );

        let document = Document::with_version("1.7");
        let sig = dictionary! {
            "Type" => "Sig",
            "Contents" => Object::String(blob.clone(), lopdf::StringFormat::Hexadecimal),
        };

        let mut unread = 0;
        let got = signature_contents(&document, &sig, bound, &mut unread);
        assert_eq!(
            got.as_deref(),
            Some(rewritten.as_slice()),
            "the deepest legitimate nesting survives the input check, at {} \
             bytes in against a bound of {}",
            blob.len(),
            bound
        );
        assert_eq!(unread, 0, "and nothing is reported as unread");
    }

    /// A bound a *valid* blob exceeds refuses it rather than parsing it.
    ///
    /// The pair is the test. An oversized piece of garbage cannot check this ---
    /// refused, and parsed-then-failed, produce the same `None` and the same
    /// increment --- so such a test passes whether the guard is there or not.
    /// The first version of it did exactly that, and a mutation deleting the
    /// guard survived it. The same real blob is offered twice instead, once
    /// under a bound it clears and once under one it does not; only the guard
    /// can make those two differ.
    ///
    /// **And the second version survived that mutation too, for a different
    /// reason.** `bound` is applied twice now --- once to the raw span before
    /// the BER walk and once to the walked blob --- and the two are
    /// indistinguishable in their observable: both return `None` and both
    /// increment the same counter. At a bound of 100 the *input* check refuses
    /// a 2,202-byte span long before the output check is reached, so deleting
    /// the output check changed nothing this test could see. It was covered
    /// until an unrelated change that only made things stricter took the cover
    /// away, which is the trap of that name, arriving in the same increment
    /// that added the front guard.
    ///
    /// So the refusal is asked for twice, at a bound chosen for each guard.
    /// `raw.len().div_ceil(2)` is the tightest bound the input check still
    /// admits --- `raw.len() > bound * 2` is false by construction there --- so
    /// a refusal at that bound can only be the output check's, and deleting it
    /// makes the call return `Some`.
    #[test]
    fn a_bound_a_valid_blob_exceeds_refuses_it_rather_than_parsing_it() {
        let Some(raw) = signature_blob("incr-signed.pdf") else {
            crate::fixtures::missing("[SKIP] incr-signed.pdf: not generated");
            return;
        };
        let document = Document::with_version("1.7");
        let sig = dictionary! {
            "Contents" => Object::String(raw.clone(), lopdf::StringFormat::Hexadecimal),
        };

        // The control: under the real bound the very same blob parses.
        let mut generous = Limits::default();
        assert!(
            read_certificate_bounded(&document, &sig, &mut generous, MAX_SIG_BLOB).is_some(),
            "the blob is a real one and must parse when it is allowed to"
        );
        assert_eq!(generous.certificates_unread, 0);

        // Far under both bounds: the input check is what refuses this one.
        let mut tight = Limits::default();
        assert!(
            read_certificate_bounded(&document, &sig, &mut tight, 100).is_none(),
            "and must be refused when it is over the bound"
        );
        assert_eq!(tight.certificates_unread, 1, "and say so");

        // The fixture has to be able to tell the two guards apart, and that is
        // a property of how much padding its writer reserved rather than of
        // anything here: the walked blob must still exceed half the raw span.
        // Measured on `incr-signed.pdf`, 1,468 walked against 2,202 raw. A
        // fixture padded past half would make the two bounds agree on every
        // input, and this assertion is what says so instead of the test
        // quietly ceasing to discriminate.
        let walked = ber::to_definite_length(&raw).expect("a real signature walks");
        let edge = raw.len().div_ceil(2);
        assert!(
            walked.len() > edge,
            "the fixture cannot separate the two bounds: {} walked, {} raw, so no bound \
             both the input check admits and the output check refuses",
            walked.len(),
            raw.len()
        );

        // Admitted by the input check by construction, and over the output one.
        let mut edged = Limits::default();
        assert!(
            read_certificate_bounded(&document, &sig, &mut edged, edge).is_none(),
            "a blob the walk admits must still be refused when the walked value is over the bound"
        );
        assert_eq!(edged.certificates_unread, 1, "and say so");
    }

    /// The `/Contents` blob of a signed fixture, padding and all.
    fn signature_blob(name: &str) -> Option<Vec<u8>> {
        let bytes = std::fs::read(std::path::Path::new("../testdata").join(name)).ok()?;
        let document = Document::load_mem(&bytes).ok()?;
        for object in document.objects.values() {
            let Ok(dict) = object.as_dict() else { continue };
            if !dict.has(b"ByteRange") {
                continue;
            }
            if let Ok(contents) = dict.get(b"Contents").and_then(|o| o.as_str()) {
                return Some(contents.to_vec());
            }
        }
        None
    }

    /// Builds a CMS blob by hand, so a test can vary what no fixture varies.
    ///
    /// Every signed fixture in `testdata` is a **self-signed, single-certificate**
    /// blob, which makes two things true by construction: a certificate's issuer
    /// and subject are the same name, and matching a signer by issuer common name
    /// gives the same answer as matching by encoded issuer and serial. Two
    /// mutations survived on exactly that --- `self_issued: true` for everything,
    /// and CN-only signer matching --- and neither is a variant. They are code no
    /// fixture reaches.
    ///
    /// Nothing here is cryptographically meaningful. The key is eight zero bytes
    /// and the signature is four more, because `parse_certificate` verifies
    /// nothing and must not start to; this is a shape, not a credential.
    fn cms_blob(subject: &str, issuer: &str, cert_serial: &[u8], sid_serial: &[u8]) -> Vec<u8> {
        cms_blob_with(subject, issuer, cert_serial, sid_serial, Vec::new())
    }

    /// One extension, built from a value that knows its own encoding.
    ///
    /// The OID is passed rather than taken from `AssociatedOid`, so a test can
    /// put a value under the *wrong* OID --- which is how the malformed case is
    /// built without hand-writing DER.
    fn extension(oid: &str, critical: bool, der_bytes: Vec<u8>) -> x509_cert::ext::Extension {
        use der::asn1::OctetString;

        x509_cert::ext::Extension {
            extn_id: oid.parse().expect("an oid"),
            critical,
            extn_value: OctetString::new(der_bytes).expect("octets"),
        }
    }

    /// As [`cms_blob`], with the certificate carrying the extensions given.
    ///
    /// An empty list means no `extensions` member at all, which is the
    /// distinction the reading turns on: a certificate with no key usage places
    /// no limit, and one with an empty key usage limits it to nothing.
    fn cms_blob_with(
        subject: &str,
        issuer: &str,
        cert_serial: &[u8],
        sid_serial: &[u8],
        extensions: Vec<x509_cert::ext::Extension>,
    ) -> Vec<u8> {
        use cms::cert::{CertificateChoices, IssuerAndSerialNumber};
        use cms::content_info::ContentInfo;
        use cms::signed_data::{
            CertificateSet, EncapsulatedContentInfo, SignedData, SignerIdentifier, SignerInfo,
            SignerInfos,
        };
        use der::asn1::{Any, BitString, OctetString, SetOfVec, Utf8StringRef};
        use der::{oid::ObjectIdentifier, Encode};

        let named = |text: &str| -> x509_cert::name::Name {
            let attribute = x509_cert::attr::AttributeTypeAndValue {
                oid: ObjectIdentifier::new_unwrap("2.5.4.3"),
                value: Any::encode_from(&Utf8StringRef::new(text).expect("utf8")).expect("any"),
            };
            let mut set = SetOfVec::new();
            set.insert(attribute).expect("one attribute");
            x509_cert::name::RdnSequence(vec![x509_cert::name::RelativeDistinguishedName(set)])
        };
        let algorithm = x509_cert::spki::AlgorithmIdentifierOwned {
            oid: ObjectIdentifier::new_unwrap("1.2.840.113549.1.1.11"),
            parameters: None,
        };
        let moment = |seconds: u64| -> x509_cert::time::Time {
            x509_cert::time::Time::UtcTime(
                der::asn1::UtcTime::from_unix_duration(std::time::Duration::from_secs(seconds))
                    .expect("a time inside the UTCTime range"),
            )
        };

        let certificate = x509_cert::Certificate {
            tbs_certificate: x509_cert::TbsCertificate {
                version: x509_cert::Version::V3,
                serial_number: x509_cert::serial_number::SerialNumber::new(cert_serial)
                    .expect("a serial"),
                signature: algorithm.clone(),
                issuer: named(issuer),
                validity: x509_cert::time::Validity {
                    not_before: moment(1_767_225_600),
                    not_after: moment(1_893_456_000),
                },
                subject: named(subject),
                subject_public_key_info: x509_cert::spki::SubjectPublicKeyInfoOwned {
                    algorithm: algorithm.clone(),
                    subject_public_key: BitString::from_bytes(&[0u8; 8]).expect("a key"),
                },
                issuer_unique_id: None,
                subject_unique_id: None,
                extensions: (!extensions.is_empty()).then_some(extensions),
            },
            signature_algorithm: algorithm.clone(),
            signature: BitString::from_bytes(&[0u8; 4]).expect("a signature"),
        };

        let signer = SignerInfo {
            version: cms::content_info::CmsVersion::V1,
            sid: SignerIdentifier::IssuerAndSerialNumber(IssuerAndSerialNumber {
                issuer: named(issuer),
                serial_number: x509_cert::serial_number::SerialNumber::new(sid_serial)
                    .expect("a serial"),
            }),
            digest_alg: algorithm.clone(),
            signed_attrs: None,
            signature_algorithm: algorithm,
            signature: OctetString::new(&[0u8; 4][..]).expect("a signature"),
            unsigned_attrs: None,
        };

        let mut certificates = SetOfVec::new();
        certificates
            .insert(CertificateChoices::Certificate(certificate))
            .expect("one certificate");
        let mut signers = SetOfVec::new();
        signers.insert(signer).expect("one signer");

        let signed = SignedData {
            version: cms::content_info::CmsVersion::V1,
            digest_algorithms: SetOfVec::new(),
            encap_content_info: EncapsulatedContentInfo {
                econtent_type: ObjectIdentifier::new_unwrap("1.2.840.113549.1.7.1"),
                econtent: None,
            },
            certificates: Some(CertificateSet(certificates)),
            crls: None,
            signer_infos: SignerInfos(signers),
        };

        let info = ContentInfo {
            content_type: ObjectIdentifier::new_unwrap("1.2.840.113549.1.7.2"),
            content: Any::encode_from(&signed).expect("any"),
        };
        info.to_der().expect("der")
    }

    /// A certificate somebody else issued is not reported as self-issued.
    ///
    /// Unreachable with any fixture in `testdata`, every one of which is
    /// self-signed --- so before this, `self_issued: true` hardcoded would have
    /// passed the whole suite while making a confident false statement about who
    /// vouched for every signer tpdf will ever show.
    #[test]
    fn a_certificate_somebody_else_issued_is_not_called_self_issued() {
        let blob = cms_blob("A. Signer", "Test Root CA", &[0x2A], &[0x2A]);
        let certificate = parse_certificate(&blob).expect("a parseable blob");

        assert_eq!(certificate.subject_cn, "A. Signer");
        assert_eq!(certificate.issuer_cn, "Test Root CA");
        assert!(!certificate.self_issued, "the issuer is not the subject");

        // The control, so the assertion above is about the comparison and not
        // about the builder: the same shape with one name reports the opposite.
        let same = cms_blob("Test Root CA", "Test Root CA", &[0x2A], &[0x2A]);
        let itself = parse_certificate(&same).expect("a parseable blob");
        assert!(itself.self_issued);
    }

    /// A certificate from the right authority but the wrong serial is not the
    /// signer's, and saying so is the whole of `matched_signer`.
    ///
    /// The decisive shape, and it took some finding: with **one** certificate in
    /// the set there is no ordering to reason about, so correct matching (issuer
    /// bytes *and* serial) and matching on the issuer's common name alone give
    /// visibly different answers. Two authorities sharing a common name is the
    /// real-world case this stands for, and it is the one where a reader would
    /// be shown a name that is not the signer's.
    #[test]
    fn a_certificate_from_the_right_issuer_but_the_wrong_serial_is_not_the_signer() {
        let blob = cms_blob("Decoy", "Test Root CA", &[0x01], &[0x02]);
        let certificate = parse_certificate(&blob).expect("a parseable blob");

        assert_eq!(certificate.chain, 1);
        assert!(
            !certificate.matched_signer,
            "the signature names serial 02 and the certificate is serial 01"
        );
        // Still reported, because a set of one leaves nothing to choose between.
        assert_eq!(certificate.subject_cn, "Decoy");

        // The control: the same builder with the serials agreeing does match.
        let agreeing = cms_blob("Decoy", "Test Root CA", &[0x01], &[0x01]);
        let matched = parse_certificate(&agreeing).expect("a parseable blob");
        assert!(matched.matched_signer);
        for (cert, expected) in [(certificate, ""), (matched, "Decoy")] {
            let report = crate::cli::verify::signature_report(&Signature {
                certificate: Some(cert),
                ..Signature::default()
            });
            assert_eq!(report.signer, expected);
            assert_eq!(report.issuer.is_empty(), expected.is_empty());
            assert_eq!(report.signer_sha256.is_none(), expected.is_empty());
        }
    }

    /// Two signatures, two signers, and a chain above each of them.
    ///
    /// `incr-two-signers.pdf` exists because four things were untestable while
    /// every signed fixture was one signature carrying one self-issued
    /// certificate: walking `/AcroForm /Fields` past its first entry, picking
    /// the signer out of a `certificates` set with something else in it, a first
    /// signature whose range stops short because a second was appended after it,
    /// and `signature-probe`'s pairing of our list against PDFium's.
    ///
    /// Both leaves are issued by one root, so a reader taking the wrong element
    /// of the set reports **the same name for both signatures** --- which is why
    /// the two subjects being different is the assertion that matters here.
    #[test]
    fn two_signers_are_told_apart_and_neither_is_reported_as_the_authority() {
        let Ok(bytes) = std::fs::read("../testdata/incr-two-signers.pdf") else {
            crate::fixtures::missing("[SKIP] incr-two-signers.pdf: not generated");
            return;
        };
        let properties = scan(&bytes, 2, None).expect("a signed fixture must parse");
        assert_eq!(properties.signatures.len(), 2, "two signature fields");

        let named: Vec<&str> = properties
            .signatures
            .iter()
            .map(|signature| {
                signature
                    .certificate
                    .as_ref()
                    .map_or("", |certificate| certificate.subject_cn.as_str())
            })
            .collect();
        assert_eq!(
            named,
            ["First Signer", "Second Signer"],
            "in document order"
        );

        for (index, signature) in properties.signatures.iter().enumerate() {
            let certificate = signature
                .certificate
                .as_ref()
                .unwrap_or_else(|| panic!("signature {} carries a certificate", index + 1));
            assert_eq!(
                certificate.chain,
                2,
                "signature {}: the leaf and the root above it",
                index + 1
            );
            assert!(
                certificate.matched_signer,
                "signature {}: found through SignerInfo.sid, not by position",
                index + 1
            );
            assert!(
                !certificate.self_issued,
                "signature {}: a root issued it",
                index + 1
            );
            assert_eq!(certificate.issuer_cn, "tpdf test root CA", "both leaves");
        }

        // The append is the second signature, so the first cannot cover the file
        // and the second must. Nothing else in the corpus has both answers in
        // one document, which is what makes this more than a restatement of
        // `a_signature_covering_the_file_says_so_and_one_that_does_not_says_that`.
        assert!(
            !properties.signatures[0].covers_whole_file,
            "the first was signed before the second was appended"
        );
        assert!(
            properties.signatures[1].covers_whole_file,
            "and the second reaches the last byte"
        );
        assert!(
            properties.signatures[0].covered_bytes < properties.signatures[1].covered_bytes,
            "so the first covers strictly less"
        );
    }

    /// A signature field two levels down the `/AcroForm` field tree is found.
    ///
    /// `/Fields` is a tree, not a list: an entry may be a node whose `/Kids` hold
    /// fields, and producers that group fields write it that way. Every other
    /// signature fixture puts its field directly in `/Fields`, so the recursion
    /// in [`read_signatures`] was reached by nothing at all.
    ///
    /// **PDFium does not walk that tree**, established by control rather than
    /// inferred --- the same document with the leaf flat instead of nested, same
    /// signature dictionary byte for byte, gives `FPDF_GetSignatureCount` 1 and 0
    /// respectively, and `qpdf --check` passes both. So this is one of the very
    /// few places where the differential cannot corroborate us and the reading
    /// has to stand on the specification; `signature-probe --mode nested`
    /// asserts the disagreement so it cannot expire quietly.
    #[test]
    fn a_signature_field_under_kids_is_found_rather_than_walked_past() {
        let Ok(bytes) = std::fs::read("../testdata/signed-nested-field.pdf") else {
            crate::fixtures::missing("[SKIP] signed-nested-field.pdf: not generated");
            return;
        };
        let properties = scan(&bytes, 1, None).expect("the fixture must parse");

        assert_eq!(
            properties.signatures.len(),
            1,
            "one signature, two levels down"
        );
        let signature = &properties.signatures[0];
        assert!(signature.signed);
        assert_eq!(
            signature.field, "top.group.Signature1",
            "the two groups it hangs under are levels of its name, not scenery"
        );
        assert_eq!(signature.kind, "adbe.pkcs7.detached");
        assert!(
            signature
                .certificate
                .as_ref()
                .is_some_and(|certificate| !certificate.subject_cn.is_empty()),
            "and its certificate is read like any other"
        );
        assert_eq!(properties.limits.unreadable, 0, "nothing was walked past");
    }

    #[test]
    fn signature_coverage_distinguishes_an_unreadable_field_tree_from_an_empty_one() {
        for (fields, complete) in [
            (None, true),
            (Some(Object::Array(vec![])), true),
            (Some(Object::Integer(1)), false),
        ] {
            let (mut doc, _, _) = crate::forms::tests::fixture();
            doc.catalog_mut().unwrap().remove(b"AcroForm");
            if let Some(fields) = fields {
                let form = doc.add_object(dictionary! { "Fields" => fields });
                doc.catalog_mut().unwrap().set("AcroForm", form);
            }
            let mut bytes = Vec::new();
            doc.save_to(&mut bytes).unwrap();
            let properties = scan(&bytes, 0, None).unwrap();
            assert_eq!(
                crate::cli::verify::signatures_complete(&properties.limits),
                complete
            );
            assert_eq!(
                crate::cli::fill::signed_refusal("form.pdf", &properties).is_none(),
                complete
            );
            assert_eq!(super::signature_values(&doc).complete, complete);
        }
    }

    #[test]
    fn only_empty_signature_values_are_reported_as_unsigned() {
        for (value, complete) in [
            (None, true),
            (Some(Object::Null), true),
            (Some(Object::Integer(3)), false),
            (Some(Object::Reference((99_999, 0))), false),
        ] {
            let (mut doc, _, _) = crate::forms::tests::fixture();
            let mut field = dictionary! { "FT" => "Sig" };
            if let Some(value) = value {
                field.set("V", value);
            }
            let field = doc.add_object(field);
            doc.catalog_mut()
                .unwrap()
                .set("AcroForm", dictionary! { "Fields" => vec![field.into()] });
            let mut bytes = Vec::new();
            doc.save_to(&mut bytes).unwrap();
            let properties = read(&bytes);
            assert_eq!(properties.signatures.len(), usize::from(complete));
            assert_eq!(properties.limits.unreadable, usize::from(!complete));
            assert_eq!(
                crate::cli::fill::signed_refusal("form.pdf", &properties).is_none(),
                complete
            );
            assert_eq!(super::signature_values(&doc).complete, complete);
        }
    }

    #[test]
    fn ordinary_fields_after_the_last_signature_do_not_charge_the_cap() {
        for count in [MAX_SIGNATURES, MAX_SIGNATURES + 1] {
            let (mut doc, _, _) = crate::forms::tests::fixture();
            let mut fields: Vec<Object> = (0..count)
                .map(|_| doc.add_object(dictionary! { "FT" => "Sig" }).into())
                .collect();
            fields.push(doc.add_object(dictionary! { "FT" => "Tx" }).into());
            doc.catalog_mut()
                .unwrap()
                .set("AcroForm", dictionary! { "Fields" => fields });
            let mut bytes = Vec::new();
            doc.save_to(&mut bytes).unwrap();
            let properties = read(&bytes);
            assert_eq!(properties.signatures.len(), MAX_SIGNATURES);
            assert_eq!(properties.limits.signatures_dropped, count - MAX_SIGNATURES);
            assert_eq!(
                crate::cli::verify::signatures_complete(&properties.limits),
                count == MAX_SIGNATURES
            );
        }
    }

    #[test]
    fn linearization_is_one_revision_until_an_update_is_appended() {
        let bytes = include_bytes!("save/fixtures/linearized.pdf");
        assert_eq!(revisions_in(bytes), 1);
        let mut update = lopdf::IncrementalDocument::create_from(bytes.to_vec(), parse(bytes));
        update
            .new_document
            .add_object(dictionary! {"Type" => "Example"});
        let mut appended = Vec::new();
        update.save_to(&mut appended).unwrap();
        assert_eq!(revisions_in(&appended), 2);
    }

    #[test]
    fn display_and_revocation_require_a_complete_valid_date_string() {
        for (raw, display) in [
            ("2026", "2026"),
            ("D:20261127103000Z", "2026-11-27 10:30:00 UTC"),
        ] {
            assert_eq!(format_date(raw), display);
            assert!(pdf_date_seconds(raw).is_some());
        }
        for raw in [
            "2026-11-27T10:30:00Z",
            "D:20260229",
            "D:20261127103000+25'00'",
            "D:20261",
            "D:20260101Zextra",
        ] {
            assert_eq!(format_date(raw), raw);
            assert_eq!(pdf_date_seconds(raw), None);
        }
    }

    #[test]
    fn effective_form_filling_includes_the_annotation_grant() {
        for revision in [2, 3, 6] {
            for bits in [0, 32, 256, 288] {
                let allowed = permissions(revision, bits)
                    .into_iter()
                    .find(|p| p.what == "Fill in form fields")
                    .unwrap()
                    .allowed;
                assert_eq!(
                    allowed,
                    bits & 32 != 0 || (revision >= 3 && bits & 256 != 0)
                );
            }
        }
    }

    #[test]
    fn inherited_signature_is_counted_once_and_prevents_a_form_rewrite() {
        let (mut doc, _, _) = crate::forms::tests::fixture();
        let value = doc.add_object(
            dictionary! { "Type" => "Sig", "Contents" => Object::string_literal(vec![0x30, 0x00]) },
        );
        let group = doc.add_object(
            dictionary! { "FT" => "Sig", "T" => Object::string_literal("Approval"), "V" => value },
        );
        let field = doc.add_object(
            dictionary! { "T" => Object::string_literal("Signature"), "Parent" => group },
        );
        let widget = doc.add_object(dictionary! { "Subtype" => "Widget", "Parent" => field });
        let second = doc.add_object(dictionary! { "Subtype" => "Widget", "Parent" => field });
        doc.get_dictionary_mut(field)
            .unwrap()
            .set("Kids", vec![Object::Reference(widget), second.into()]);
        doc.get_dictionary_mut(group)
            .unwrap()
            .set("Kids", vec![Object::Reference(field)]);
        let form = doc.add_object(dictionary! { "Fields" => vec![Object::Reference(group)] });
        doc.catalog_mut().unwrap().set("AcroForm", form);
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).unwrap();
        let properties = scan(&bytes, 0, None).unwrap();
        assert_eq!(properties.signatures.len(), 1);
        assert_eq!(properties.signatures[0].field, "Approval.Signature");
        assert!(properties.signatures[0].signed);
        assert!(crate::cli::fill::signed_refusal("form.pdf", &properties).is_some());
        let retained = super::signature_values(&doc);
        assert_eq!(
            retained.values,
            [("Approval.Signature".to_owned(), vec![0x30, 0])]
        );
        assert!(super::values_judged(&doc).contains(&value));
    }

    /// Builds a document whose `/AcroForm /Fields` is the tree described --- one
    /// chain per entry, each element a node's `/T` and the last of them the
    /// signature field itself --- and returns the names reported for it. `None`
    /// is a node carrying no `/T` at all.
    fn field_names(chains: &[&[Option<&str>]]) -> Vec<String> {
        let mut document = Document::with_version("1.7");
        let mut roots: Vec<Object> = Vec::new();
        for chain in chains {
            let sig = document.add_object(Object::Dictionary(dictionary! {
                "Type" => "Sig",
                "Filter" => "Adobe.PPKLite",
                "SubFilter" => "adbe.pkcs7.detached",
            }));
            let (leaf, above) = chain.split_last().expect("a chain ends in a field");
            let mut node = dictionary! {
                "FT" => "Sig",
                "V" => Object::Reference(sig),
            };
            if let Some(name) = leaf {
                node.set("T", Object::string_literal(*name));
            }
            let mut id = document.add_object(Object::Dictionary(node));
            for name in above.iter().rev() {
                let mut parent = dictionary! {
                    "Kids" => vec![Object::Reference(id)],
                };
                if let Some(name) = name {
                    parent.set("T", Object::string_literal(*name));
                }
                id = document.add_object(Object::Dictionary(parent));
            }
            roots.push(Object::Reference(id));
        }
        let form = document.add_object(Object::Dictionary(dictionary! {
            "Fields" => roots,
        }));
        let pages = document.add_object(Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => Object::Array(vec![]),
            "Count" => 0,
        }));
        let catalog = document.add_object(Object::Dictionary(dictionary! {
            "Type" => "Catalog",
            "Pages" => Object::Reference(pages),
            "AcroForm" => Object::Reference(form),
        }));
        document.trailer.set("Root", Object::Reference(catalog));
        let mut out = Vec::new();
        document.save_to(&mut out).expect("a writable document");
        scan(&out, 0, None)
            .expect("the document must parse")
            .signatures
            .iter()
            .map(|signature| signature.field.clone())
            .collect()
    }

    /// Two fields may share a partial name, and the tree is what tells them
    /// apart.
    ///
    /// This is the whole reason a qualified name exists rather than being
    /// tidiness: `/T` is unique only among *siblings*, so a form that groups its
    /// fields is free to have a `Signature1` under each group, and a reader
    /// showing the leaf's own name shows one string for two fields. Every
    /// fixture here happens to have unique leaf names, so nothing else can tell
    /// the two readings apart.
    #[test]
    fn two_fields_with_the_same_leaf_name_are_told_apart_by_the_groups_above_them() {
        let names = field_names(&[
            &[Some("payer"), Some("Signature1")],
            &[Some("payee"), Some("Signature1")],
        ]);
        assert_eq!(names, vec!["payer.Signature1", "payee.Signature1"]);
    }

    /// A node with no `/T` is not a level of the name.
    ///
    /// PDF 32000-1 §12.7.3.2 says so, and it is not a detail: a widget
    /// annotation merged into its own field is exactly such a node, and so is a
    /// group written only to hold kids together. Joining unconditionally would
    /// put an empty component in the middle of every name that has one ---
    /// `top..Signature1` --- which is a string no other reader shows.
    #[test]
    fn a_node_with_no_name_of_its_own_is_not_a_level_of_the_name() {
        assert_eq!(
            field_names(&[&[Some("top"), None, Some("Signature1")]]),
            vec!["top.Signature1"],
            "the unnamed group in the middle contributes nothing"
        );
        assert_eq!(
            field_names(&[&[Some("top"), Some("group"), None]]),
            vec!["top.group"],
            "and neither does an unnamed leaf, which is then named by its parents"
        );
        assert_eq!(
            field_names(&[&[None, None]]),
            vec![""],
            "a chain naming nothing is reported as having no name, not as a dot"
        );
    }

    /// The field tree is walked to eight levels and no further.
    ///
    /// A `/Kids` chain is attacker-shaped: a document is free to make it a
    /// thousand deep, or to point a node at itself. The bound is what stops that,
    /// and until now nothing exercised it --- so this asserts both halves, which
    /// is what makes it a bound rather than a refusal. Seven levels are walked;
    /// nine are not, and the refusal is *counted* rather than silent, because a
    /// signature dropped without a word is indistinguishable from a document that
    /// has none.
    #[test]
    fn a_field_tree_is_walked_to_a_bounded_depth_and_the_refusal_is_counted() {
        // `depth` counts the nodes above the signature field.
        let scan_at = |depth: usize| -> Properties {
            let mut document = Document::with_version("1.7");
            let sig = document.add_object(Object::Dictionary(dictionary! {
                "Type" => "Sig",
                "Filter" => "Adobe.PPKLite",
                "SubFilter" => "adbe.pkcs7.detached",
            }));
            let mut node = document.add_object(Object::Dictionary(dictionary! {
                "FT" => "Sig",
                "T" => Object::string_literal("Signature1"),
                "V" => Object::Reference(sig),
            }));
            for _ in 0..depth {
                node = document.add_object(Object::Dictionary(dictionary! {
                    "Kids" => vec![Object::Reference(node)],
                }));
            }
            let form = document.add_object(Object::Dictionary(dictionary! {
                "Fields" => vec![Object::Reference(node)],
            }));
            let pages = document.add_object(Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => Object::Array(vec![]),
                "Count" => 0,
            }));
            let catalog = document.add_object(Object::Dictionary(dictionary! {
                "Type" => "Catalog",
                "Pages" => Object::Reference(pages),
                "AcroForm" => Object::Reference(form),
            }));
            document.trailer.set("Root", Object::Reference(catalog));
            let mut out = Vec::new();
            document.save_to(&mut out).expect("a writable document");
            scan(&out, 0, None).expect("the document must parse")
        };

        let shallow = scan_at(7);
        assert_eq!(
            shallow.signatures.len(),
            1,
            "seven levels are within the bound"
        );
        assert_eq!(shallow.limits.unreadable, 0, "and nothing was refused");

        let deep = scan_at(9);
        assert!(deep.signatures.is_empty(), "nine levels are past it");
        assert!(
            deep.limits.unreadable > 0,
            "and the refusal is counted, so the reader is told rather than \
             shown a document that looks unsigned"
        );
        assert!(deep.limits.any(), "which puts the notice on the dialog");
    }

    /// A node that names itself in `/Kids` is walked in bounded steps.
    ///
    /// The depth bound above cannot do this, and the test above cannot see it:
    /// its fixture is a *chain*, one kid per node, where eight levels are eight
    /// pops. Give one node sixty-four kids and eight levels are 64^8 pops, and
    /// `MAX_SIGNATURES` never fires because a group node carries no `/FT` and
    /// so emits nothing to count. The whole cost of the trap is in the fan-out,
    /// which is the dimension neither existing bound touches.
    ///
    /// The two halves are what make this a bound rather than a refusal: a form
    /// wide enough to be real is read in full, and the self-referencing one
    /// returns *and says it gave up*. Without the first half a scan that
    /// refused every form would pass.
    ///
    /// **The looping half carries no signature field at all**, and that is the
    /// load-bearing choice rather than a simplification. `signatures_dropped`
    /// is incremented by [`MAX_SIGNATURES`] as well as by the node budget, so a
    /// fixture whose leaves are signatures satisfies the assertion by the wrong
    /// bound --- measured: with signature leaves, mutating the budget's own
    /// count to `+= 0` left this test green. With no `/FT` anywhere, nothing is
    /// ever emitted, `MAX_SIGNATURES` cannot fire, and the only mechanism that
    /// can produce a non-zero count is the one under test.
    ///
    /// **Deleting the budget makes this hang rather than fail**, because the
    /// walk it removes is 65^8 pops. That is the shape `docs/TRAPS.md` records
    /// as a check whose failure mode is a wait, and it is why the assertion is
    /// on the *count* --- which fails in milliseconds --- rather than on the
    /// walk having terminated, which is what a timeout would have to report.
    #[test]
    fn a_field_tree_that_fans_out_onto_itself_is_walked_in_bounded_steps() {
        // `kids` names per node. `looping` makes every one of them the node
        // itself, which both removes the signature fields --- so nothing is
        // emitted and `MAX_SIGNATURES` cannot fire --- and makes the walk
        // exponential, which is the thing under test.
        let scan_wide = |kids: usize, looping: bool| -> Properties {
            let mut document = Document::with_version("1.7");
            let sig = document.add_object(Object::Dictionary(dictionary! {
                "Type" => "Sig",
                "Filter" => "Adobe.PPKLite",
                "SubFilter" => "adbe.pkcs7.detached",
            }));
            // Reserved first, so the node can name itself. `lopdf` hands out
            // ids in order, so the group is the object after the signature.
            let group = (sig.0 + 1, 0);
            let leaf = |n: usize| {
                Object::Dictionary(dictionary! {
                    "FT" => "Sig",
                    "T" => Object::string_literal(format!("Signature{n}")),
                    "V" => Object::Reference(sig),
                })
            };
            // **Every** kid is the node itself, not one of them. One
            // self-reference beside `kids` ordinary leaves grows *linearly* ---
            // each level has exactly one node that fans out, so eight levels
            // cost 8 x kids pops and never reach the bound. Measured: that
            // fixture made this test fail on a correct implementation. What
            // makes the cost exponential is every entry fanning out, so level
            // `k` holds `kids^k` nodes.
            let names: Vec<Object> = if looping {
                (0..kids).map(|_| Object::Reference(group)).collect()
            } else {
                (0..kids).map(leaf).collect()
            };
            let made = document.add_object(Object::Dictionary(dictionary! {
                "Kids" => Object::Array(names),
            }));
            assert_eq!(made, group, "the reserved id must be the one handed out");
            let form = document.add_object(Object::Dictionary(dictionary! {
                "Fields" => vec![Object::Reference(group)],
            }));
            let pages = document.add_object(Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => Object::Array(vec![]),
                "Count" => 0,
            }));
            let catalog = document.add_object(Object::Dictionary(dictionary! {
                "Type" => "Catalog",
                "Pages" => Object::Reference(pages),
                "AcroForm" => Object::Reference(form),
            }));
            document.trailer.set("Root", Object::Reference(catalog));
            let mut out = Vec::new();
            document.save_to(&mut out).expect("a writable document");
            scan(&out, 0, None).expect("the document must parse")
        };

        // A form with sixteen signature fields under one group is ordinary, and
        // is read in full: 1 group + 16 leaves is 17 pops, far inside the bound.
        let wide = scan_wide(16, false);
        assert_eq!(
            wide.signatures.len(),
            16,
            "a wide form that terminates is read in full"
        );
        assert_eq!(
            wide.limits.signatures_dropped, 0,
            "and nothing is reported as dropped"
        );

        // The same shape with one self-reference and no signature field in it.
        // Without a node budget this does not return in any time worth waiting
        // for; with one, it returns having counted what it did not walk.
        let looping = scan_wide(64, true);
        assert!(
            looping.signatures.is_empty(),
            "nothing in this fixture is a signature field, which is what makes \
             the count below attributable to the node budget alone"
        );
        assert!(
            looping.limits.signatures_dropped > 0,
            "the walk gave up, and said so"
        );
        assert!(looping.limits.any(), "which puts the notice on the dialog");
    }

    /// The honesty rule, held by the type rather than by review.
    ///
    /// Adding a field to [`Certificate`] is a compile error here, which is the
    /// moment to ask whether the new field states something the parser checked
    /// or something it merely read. `self_issued` is the only checked one and
    /// its doc comment says why that is not a verdict.
    ///
    /// The three usage fields are the case the question is worth asking about,
    /// because they are one short step from one: *the issuer says this key is
    /// for signing* is read out of the certificate, and *therefore this
    /// signature is sound* is a verdict nothing here is entitled to. What the
    /// extension constrains is the **key**, and only a chain built to a trusted
    /// issuer makes that constraint mean anything --- so these say what the
    /// certificate says, and the dialog labels them that way.
    #[test]
    fn no_certificate_field_may_carry_a_verdict() {
        let Certificate {
            subject: _,
            subject_cn: _,
            issuer: _,
            issuer_cn: _,
            serial: _,
            from: _,
            until: _,
            self_issued: _,
            chain: _,
            sha256: _,
            matched_signer: _,
            key_usage: _,
            extended_usage: _,
            authority: _,
            extensions_unread: _,
        } = Certificate::default();
    }

    /// What a real certificate says it is for, against `openssl x509 -text`.
    ///
    /// The oracle shares no code with the parser --- for `incr-signed.pdf` it
    /// reads *"X509v3 Key Usage: critical / Digital Signature, Non Repudiation"*
    /// and *"X509v3 Basic Constraints: critical / CA:FALSE"*, and reports no
    /// extended key usage at all. Both of those are the *encoded* form: the bit
    /// order and the CA default are the two things a hand-rolled reading gets
    /// wrong, and neither is visible in a certificate that merely parses.
    #[test]
    fn the_usage_a_real_certificate_states_is_the_usage_openssl_reads() {
        let Ok(bytes) = std::fs::read("../testdata/incr-signed.pdf") else {
            crate::fixtures::missing("[SKIP] incr-signed.pdf: not generated");
            return;
        };
        let properties = scan(&bytes, 1, None).expect("the fixture must parse");
        let certificate = properties.signatures[0]
            .certificate
            .as_ref()
            .expect("the fixture is signed");

        assert_eq!(
            certificate.key_usage.as_deref(),
            Some(
                &[
                    "Digital signature".to_string(),
                    "Non-repudiation".to_string()
                ][..]
            ),
            "the two bits openssl names, in the order RFC 5280 numbers them"
        );
        assert_eq!(
            certificate.extended_usage, None,
            "the certificate carries no extended key usage, which is not the \
             same as carrying an empty one"
        );
        assert_eq!(certificate.authority, Some(false), "CA:FALSE, stated");
        assert_eq!(certificate.extensions_unread, 0);
    }

    /// What the authority attested, against the instant the fixture pinned.
    ///
    /// `genTime` is fixed by the generator rather than taken from the clock, so
    /// this asserts the **instant** and not merely its shape --- the distinction
    /// a serial and a date pinned out of generated bytes got wrong here once
    /// already. The authority's name is likewise the generator's own string.
    #[test]
    fn the_time_a_timestamp_authority_attested_is_read() {
        let Ok(bytes) = std::fs::read("../testdata/incr-timestamped.pdf") else {
            crate::fixtures::missing("[SKIP] incr-timestamped.pdf: not generated");
            return;
        };
        let properties = scan(&bytes, 2, None).expect("the fixture must parse");
        let signature = &properties.signatures[0];
        let timestamp = signature
            .timestamp
            .as_ref()
            .expect("the fixture's signature carries a token");

        assert_eq!(timestamp.when, "2026-08-21 12:00:00 UTC");
        assert_eq!(
            timestamp
                .authority
                .as_ref()
                .map(|certificate| certificate.subject_cn.as_str()),
            Some("tpdf dummy timestamp authority"),
            "the token's own signer is the authority, read by the same parser \
             the signer's certificate goes through"
        );
        assert_eq!(properties.limits.timestamps_unread, 0);
        // pyHanko's dummy authority writes a sound token over this signature,
        // bound by ESS v1: intact, and so attested. Its certificate is its own
        // root and names no purpose, so the store is asked, and says no.
        let integrity = timestamp.integrity.as_ref().expect("a verdict");
        assert_eq!(
            (integrity.verdict, integrity.why),
            (crate::integrity::Verdict::Intact, None),
            "{integrity:?}"
        );
        assert_eq!(integrity.digest, "SHA-256");
        assert_eq!(integrity.method, "RSA");
        assert!(timestamp.attested);
        let trust = timestamp
            .trust
            .as_ref()
            .expect("the authority is asked about");
        if cfg!(any(target_os = "macos", windows)) {
            assert_eq!(
                trust.standing,
                crate::trust::Standing::Untrusted,
                "{trust:?}"
            );
        }
    }

    /// The attested time and the signer's own clock are two different answers.
    ///
    /// This is the whole reason a timestamp is worth reading separately. `/M`
    /// is written by the machine doing the signing and nothing checks it; the
    /// token is a third party's statement. In the fixture they differ by hours,
    /// because the generator pins one and the signing clock supplies the other
    /// --- so a reader that showed one number for both would be caught here.
    #[test]
    fn the_attested_time_is_not_the_clock_the_signer_wrote() {
        let Ok(bytes) = std::fs::read("../testdata/incr-timestamped.pdf") else {
            crate::fixtures::missing("[SKIP] incr-timestamped.pdf: not generated");
            return;
        };
        let signature = &scan(&bytes, 2, None).expect("must parse").signatures[0];

        assert!(!signature.when.is_empty(), "the signer's clock is reported");
        let attested = &signature.timestamp.as_ref().expect("a token").when;
        assert_ne!(
            &signature.when, attested,
            "two sources, two answers -- and the readout must not collapse them"
        );
    }

    /// A signature with no token reports none, and counts nothing.
    ///
    /// The control for every assertion above: most signatures carry no
    /// timestamp --- 1 of 10 signed documents to hand does --- so a reader that
    /// invented one would fail this and a reader that found none would fail
    /// only the tests above.
    #[test]
    fn a_signature_with_no_token_reports_no_timestamp_and_no_failure() {
        let Ok(bytes) = std::fs::read("../testdata/incr-signed.pdf") else {
            crate::fixtures::missing("[SKIP] incr-signed.pdf: not generated");
            return;
        };
        let properties = scan(&bytes, 1, None).expect("must parse");

        assert!(properties.signatures[0].timestamp.is_none());
        assert_eq!(
            properties.limits.timestamps_unread, 0,
            "absent is not the same as unreadable, and only one of them is a \
             failure worth telling the reader about"
        );
    }

    /// An ordinary signature blob is a CMS and is not a timestamp token.
    ///
    /// The check that makes that true is one comparison ---
    /// `eContentType == id-ct-TSTInfo` --- and without it this would read the
    /// encapsulated content of *any* CMS as a `TSTInfo` and hand back whatever
    /// a `GeneralizedTime` could be made of the fifth value in it. A time
    /// invented out of an ordinary signature is the worst outcome this module
    /// has, because it is a plausible number attributed to an authority.
    #[test]
    fn an_ordinary_signature_blob_is_not_read_as_a_timestamp_token() {
        let Ok(bytes) = std::fs::read("../testdata/incr-signed.pdf") else {
            crate::fixtures::missing("[SKIP] incr-signed.pdf: not generated");
            return;
        };
        let document = Document::load_mem(&bytes).expect("must parse");
        let mut limits = Limits::default();
        let field = document
            .objects
            .values()
            .filter_map(|object| object.as_dict().ok())
            .find(|dict| dict.has(b"ByteRange"))
            .expect("the fixture is signed");
        // `signature_contents`, not the test helper of a similar name one
        // module down -- the collision cost a compile error, which is the
        // outcome to want from two functions with nearly the same name.
        let blob = signature_contents(
            &document,
            field,
            MAX_SIG_BLOB,
            &mut limits.certificates_unread,
        )
        .expect("a blob");

        // It is a well-formed CMS -- the certificate reader gets a certificate
        // out of it -- so this is not refused for being unparseable.
        assert!(
            parse_certificate(&blob).is_some(),
            "the control: these bytes are a CMS this module reads"
        );
        assert!(
            parse_timestamp_token(&blob).is_none(),
            "and they are still not a timestamp token"
        );
    }

    /// A real token relabelled as something else is not read as a timestamp.
    ///
    /// The fixture above cannot test the `eContentType` check and a mutation
    /// deleting it **survived**, correctly: an `adbe.pkcs7.detached` signature
    /// is *detached*, so it carries no encapsulated content at all and the step
    /// after the check refuses it anyway. Two guards, one outcome, and the
    /// weaker one doing the work.
    ///
    /// What discriminates is a CMS that **has** content the check must reject:
    /// the real token with its content type changed and its `TSTInfo` left
    /// exactly where it was. Reading it would be reading a time out of
    /// something that does not claim to be a timestamp.
    #[test]
    fn a_token_relabelled_as_something_else_is_not_read_as_a_timestamp() {
        let Ok(bytes) = std::fs::read("../testdata/incr-timestamped.pdf") else {
            crate::fixtures::missing("[SKIP] incr-timestamped.pdf: not generated");
            return;
        };
        let token = timestamp_token_of(&timestamped_blob(&bytes));

        // The control: as it stands it reads, so the refusal below is about the
        // one thing that changed.
        assert!(
            parse_timestamp_token(&token).is_some(),
            "the token itself reads"
        );
        assert!(
            parse_timestamp_token(&relabelled(&token)).is_none(),
            "and the same bytes under another content type do not"
        );
    }

    /// The timestamp token out of a signature blob's unsigned attributes.
    fn timestamp_token_of(blob: &[u8]) -> Vec<u8> {
        use cms::content_info::ContentInfo;
        use cms::signed_data::SignedData;
        use der::{Decode, Encode};

        let info = ContentInfo::from_der(blob).expect("a CMS");
        let signed: SignedData = info.content.decode_as().expect("signed data");
        let signer = signed.signer_infos.0.get(0).expect("a signer");
        let attribute = signer
            .unsigned_attrs
            .as_ref()
            .expect("unsigned attrs")
            .iter()
            .find(|attribute| attribute.oid.to_string() == "1.2.840.113549.1.9.16.2.14")
            .expect("a timestamp attribute");
        attribute.values.as_slice()[0]
            .to_der()
            .expect("the token's bytes")
    }

    /// A token whose encapsulated content type says it is something else.
    ///
    /// `id-data` rather than `id-ct-TSTInfo`. Nothing else about the token
    /// changes, which is what makes it a control over one comparison.
    fn relabelled(token: &[u8]) -> Vec<u8> {
        use cms::content_info::ContentInfo;
        use cms::signed_data::SignedData;
        use der::{Decode, Encode};

        let info = ContentInfo::from_der(token).expect("a CMS");
        let mut signed: SignedData = info.content.decode_as().expect("signed data");
        signed.encap_content_info.econtent_type = "1.2.840.113549.1.7.1".parse().expect("id-data");
        let content = der::Any::encode_from(&signed).expect("re-encodable");
        ContentInfo {
            content_type: info.content_type,
            content,
        }
        .to_der()
        .expect("a CMS")
    }

    /// A timestamp attribute carrying several values is refused.
    ///
    /// The attribute's value is a `SET OF`, and RFC 3161 puts exactly one token
    /// in it. Several is not a richer document, it is one nothing can choose
    /// between --- and picking the first would present a guess as an
    /// authority's statement. Refusing is the only honest answer, and it is
    /// **counted**, because a refusal in silence reads as no timestamp at all.
    ///
    /// Built by hand rather than taken from a file, because no producer emits
    /// this: the fixture is the signed one with a second copy of the token
    /// spliced into the same attribute.
    #[test]
    fn a_timestamp_attribute_carrying_more_than_one_value_is_refused() {
        let Ok(bytes) = std::fs::read("../testdata/incr-timestamped.pdf") else {
            crate::fixtures::missing("[SKIP] incr-timestamped.pdf: not generated");
            return;
        };
        let blob = timestamped_blob(&bytes);
        let mut unread = 0;

        // The control first: as it stands, one value, and it reads.
        assert!(
            read_token(&blob, &mut unread).is_some(),
            "the unaltered blob carries a readable token"
        );
        assert_eq!(unread, 0);

        let doubled = with_a_second_timestamp_value(&blob);
        let mut unread = 0;
        assert!(
            read_token(&doubled, &mut unread).is_none(),
            "two values leave nothing to choose between"
        );
        assert_eq!(unread, 1, "and the refusal is counted, not silent");
    }

    /// A token that will not parse is counted, not read as an absent one.
    #[test]
    fn a_token_that_will_not_parse_is_counted_rather_than_read_as_absent() {
        let Ok(bytes) = std::fs::read("../testdata/incr-timestamped.pdf") else {
            crate::fixtures::missing("[SKIP] incr-timestamped.pdf: not generated");
            return;
        };
        let blob = timestamped_blob(&bytes);
        let broken = with_broken_timestamp_attribute(&blob);
        let mut unread = 0;

        assert!(read_token(&broken, &mut unread).is_none());
        assert_eq!(
            unread, 1,
            "a token nobody could read is a failure worth reporting; a \
             signature nobody timestamped is not"
        );
    }

    /// [`read_timestamp`] with the document's whole budget, no roots at all
    /// and the tests' fixed present --- for the tests about *reading* a token,
    /// which the verdict and the standing do not enter into.
    fn read_token(blob: &[u8], unread: &mut usize) -> Option<Timestamp> {
        read_timestamp(
            blob,
            unread,
            &mut crate::integrity::MAX_HASHED.clone(),
            crate::trust::Anchors::Only(&[]),
            crate::sign_cms::testkeys::NOW,
        )
    }

    // ------------------------------------------ the token's verdict, in place

    /// The fixture's signature blob with its token replaced by `token`.
    fn with_token(blob: &[u8], token: &[u8]) -> Vec<u8> {
        rebuilt_with(blob, |values| {
            *values = Default::default();
            values
                .insert(<der::Any as der::Decode>::from_der(token).expect("a token"))
                .expect("one value");
        })
    }

    /// The value octets of the fixture's `SignerInfo.signature`: what RFC 3161
    /// Appendix A says a signature's token is an imprint of.
    fn signature_value(blob: &[u8]) -> Vec<u8> {
        use cms::content_info::ContentInfo;
        use cms::signed_data::SignedData;
        use der::Decode as _;
        let info = ContentInfo::from_der(blob).expect("a CMS");
        let signed: SignedData = info.content.decode_as().expect("signed data");
        signed.signer_infos.0.as_slice()[0]
            .signature
            .as_bytes()
            .to_vec()
    }

    /// The fixture's blob, with a minted token over its signature value, read
    /// with the minting authority's root as the only one.
    fn stamped(faults: &crate::integrity::test_tsa::Faults) -> Option<Timestamp> {
        use crate::integrity::test_tsa::{mint_with, Imprint, TestTsa};
        let Ok(bytes) = std::fs::read("../testdata/incr-timestamped.pdf") else {
            crate::fixtures::missing("[SKIP] incr-timestamped.pdf: not generated");
            return None;
        };
        let blob = timestamped_blob(&bytes);
        let value = signature_value(&blob);
        let tsa = TestTsa::new();
        let token = mint_with(
            Imprint::Sha256,
            &Imprint::Sha256.digest(&value),
            None,
            // 2026-09-01 00:00:00 UTC.
            1_788_220_800,
            &tsa,
            faults,
        );
        let mut unread = 0;
        let found = read_timestamp(
            &with_token(&blob, &token),
            &mut unread,
            &mut crate::integrity::MAX_HASHED.clone(),
            crate::trust::Anchors::Only(std::slice::from_ref(&tsa.root)),
            crate::sign_cms::testkeys::NOW,
        );
        assert_eq!(unread, 0, "a minted token reads");
        Some(found.expect("a token"))
    }

    #[test]
    fn a_sound_token_over_the_signature_value_attests_its_time() {
        // The control for the two below: the same fixture, a token that is of
        // this signature, and its authority's root as the anchor.
        let Some(found) = stamped(&Default::default()) else {
            return;
        };
        assert_eq!(found.when, "2026-09-01 00:00:00 UTC");
        let integrity = found.integrity.expect("a verdict");
        assert_eq!(
            (integrity.verdict, integrity.why),
            (crate::integrity::Verdict::Intact, None)
        );
        assert!(found.attested, "an intact token's time is attested");
        let trust = found.trust.expect("the authority is asked about");
        if cfg!(any(target_os = "macos", windows)) {
            assert_eq!(trust.standing, crate::trust::Standing::Trusted, "{trust:?}");
        }
    }

    #[test]
    fn a_broken_tokens_time_is_not_attested_and_its_authority_not_asked() {
        // The verdict is decided before anything about the time is: a token
        // whose own signature fails states a time nobody vouched for.
        let Some(found) = stamped(&crate::integrity::test_tsa::Faults {
            corrupt_signature: true,
            ..Default::default()
        }) else {
            return;
        };
        assert_eq!(
            found.integrity.expect("a verdict").verdict,
            crate::integrity::Verdict::Broken
        );
        assert_eq!(
            found.when, "2026-09-01 00:00:00 UTC",
            "what it states is kept"
        );
        assert!(!found.attested, "and it is not called attested");
        assert_eq!(found.trust, None, "nor is its authority asked about");
    }

    #[test]
    fn a_token_of_another_signature_attests_nothing_about_this_one() {
        let Some(found) = stamped(&crate::integrity::test_tsa::Faults {
            wrong_imprint: true,
            ..Default::default()
        }) else {
            return;
        };
        assert_eq!(
            found.integrity.expect("a verdict").verdict,
            crate::integrity::Verdict::Altered
        );
        assert!(!found.attested);
        assert_eq!(found.trust, None);
    }

    #[test]
    fn an_authority_not_issued_for_timestamping_is_not_trusted_for_it() {
        // Through the whole path: the purpose the scan asks a token's authority
        // about is timestamping, not signing documents --- a certificate with
        // no stated purpose would pass the second and fails the first.
        use crate::integrity::test_tsa::{mint, Imprint, TestTsa};
        if !cfg!(any(target_os = "macos", windows)) {
            return;
        }
        let Ok(bytes) = std::fs::read("../testdata/incr-timestamped.pdf") else {
            crate::fixtures::missing("[SKIP] incr-timestamped.pdf: not generated");
            return;
        };
        let blob = timestamped_blob(&bytes);
        let value = signature_value(&blob);
        let tsa = TestTsa::with_purposes(None);
        let token = mint(
            Imprint::Sha256,
            &Imprint::Sha256.digest(&value),
            None,
            1_788_220_800,
            &tsa,
        );
        let found = read_timestamp(
            &with_token(&blob, &token),
            &mut 0,
            &mut crate::integrity::MAX_HASHED.clone(),
            crate::trust::Anchors::Only(std::slice::from_ref(&tsa.root)),
            crate::sign_cms::testkeys::NOW,
        )
        .expect("a token");
        assert!(found.attested, "the token itself is sound");
        let trust = found.trust.expect("so its authority is asked about");
        assert_eq!(
            (trust.standing, trust.why),
            (
                crate::trust::Standing::Untrusted,
                Some(crate::trust::Doubt::Timestamping)
            )
        );
    }

    // ------------------------------------------------- document timestamps

    #[test]
    fn a_document_timestamp_is_checked_as_a_token_over_its_range() {
        // pyHanko's document timestamp: the field's own verdict is the token's,
        // and the timestamp carries the same verdict and the time, attested.
        let Ok(bytes) = std::fs::read("../testdata/incr-doc-timestamped.pdf") else {
            crate::fixtures::missing("[SKIP] incr-doc-timestamped.pdf: not generated");
            return;
        };
        let properties = scan(&bytes, 2, None).expect("the fixture must parse");
        let [signature] = properties.signatures.as_slice() else {
            panic!("one field: {:?}", properties.signatures);
        };
        assert_eq!(signature.kind, "ETSI.RFC3161");
        let integrity = signature.integrity.as_ref().expect("a verdict");
        assert_eq!(
            (integrity.verdict, integrity.why),
            (crate::integrity::Verdict::Intact, None),
            "{integrity:?}"
        );
        let stamp = signature.timestamp.as_ref().expect("the token's time");
        assert_eq!(stamp.when, "2026-08-21 12:00:00 UTC");
        assert_eq!(
            stamp.integrity.as_ref(),
            Some(integrity),
            "one verdict, not two"
        );
        assert!(stamp.attested);
        assert_eq!(stamp.trust, signature.trust, "one standing, not two");
        assert!(signature.trust.is_some(), "the authority is asked about");
        assert_eq!(properties.limits.timestamps_unread, 0);
    }

    #[test]
    fn a_document_timestamp_over_changed_bytes_attests_nothing() {
        // One byte of the covered range changed, outside the token: the token
        // is sound and is of different bytes, so the time is not attested and
        // its authority is not asked about.
        let Ok(mut bytes) = std::fs::read("../testdata/incr-doc-timestamped.pdf") else {
            crate::fixtures::missing("[SKIP] incr-doc-timestamped.pdf: not generated");
            return;
        };
        // The header's comment line, covered and read by nothing else.
        let at = bytes
            .iter()
            .position(|b| *b == b'\n')
            .expect("a header line")
            + 2;
        bytes[at] ^= 0x01;
        let properties = scan(&bytes, 2, None).expect("still parses");
        let signature = &properties.signatures[0];
        assert_eq!(
            signature.integrity.as_ref().map(|i| i.verdict),
            Some(crate::integrity::Verdict::Altered)
        );
        let stamp = signature.timestamp.as_ref().expect("the token's time");
        assert!(
            !stamp.attested,
            "a time of other bytes is not this document's"
        );
        assert_eq!(stamp.trust, None);
        assert_eq!(signature.trust, None);
    }

    #[test]
    fn a_document_timestamps_signer_is_trusted_for_timestamping() {
        // The authority's certificate is issued for timestamping and nothing
        // else, so judged for signing documents it would read as issued for
        // the wrong thing --- and the reverse for an ordinary signature.
        assert_eq!(
            purpose_of("ETSI.RFC3161"),
            crate::trust::Purpose::Timestamping
        );
        for kind in ["ETSI.CAdES.detached", "adbe.pkcs7.detached", ""] {
            assert_eq!(purpose_of(kind), crate::trust::Purpose::Documents, "{kind}");
        }
    }

    /// The `/Contents` blob of the timestamped fixture.
    fn timestamped_blob(bytes: &[u8]) -> Vec<u8> {
        let document = Document::load_mem(bytes).expect("the fixture must parse");
        let field = document
            .objects
            .values()
            .filter_map(|object| object.as_dict().ok())
            .find(|dict| dict.has(b"ByteRange"))
            .expect("the fixture is signed");
        let mut unread = 0;
        signature_contents(&document, field, MAX_SIG_BLOB, &mut unread).expect("a blob")
    }

    /// The same blob with a second value on the timestamp attribute.
    ///
    /// The second value is **not** a copy of the token, because it cannot be: a
    /// `SET OF` forbids duplicate members and `SetOfVec::insert` refuses one.
    /// So the attribute carries the real token and something else, which is
    /// still the shape the guard exists for --- more than one value, nothing to
    /// choose between them.
    ///
    /// Rebuilt through the CMS types rather than spliced at the byte level, so
    /// the result is a structurally valid signature differing from the input in
    /// exactly one thing.
    fn with_a_second_timestamp_value(blob: &[u8]) -> Vec<u8> {
        rebuilt_with(blob, |values| {
            // An empty SET, whose encoding is `31 00`. The tag matters: a
            // `SET OF` is ordered by encoded bytes, so a value beginning below
            // 0x30 sorts **ahead** of the token, and a mutation taking the
            // first value would then get the rubbish and fail anyway --- which
            // is what an INTEGER did here, and the mutation survived. 0x31
            // sorts after 0x30, so the token stays first and "take the first"
            // and "refuse several" give different answers.
            let other = der::Any::new(der::Tag::Set, []).expect("an empty set");
            values.insert(other).expect("a second, different value");
        })
    }

    /// The same blob with the token replaced by something that is not one.
    fn with_broken_timestamp_attribute(blob: &[u8]) -> Vec<u8> {
        rebuilt_with(blob, |values| {
            let rubbish =
                der::Any::encode_from(&der::asn1::Uint::new(&[7]).expect("a small integer"))
                    .expect("encodable");
            *values = Default::default();
            values.insert(rubbish).expect("one value");
        })
    }

    /// Rebuilds a signature blob with its timestamp attribute's values edited.
    fn rebuilt_with(blob: &[u8], edit: impl FnOnce(&mut der::asn1::SetOfVec<der::Any>)) -> Vec<u8> {
        use cms::content_info::ContentInfo;
        use cms::signed_data::{SignedData, SignerInfos};
        use der::{Decode, Encode};

        let info = ContentInfo::from_der(blob).expect("a CMS");
        let mut signed: SignedData = info.content.decode_as().expect("signed data");

        // `SetOfVec` offers no mutable access at all, so both sets are rebuilt
        // from clones. The fixture carries one signer, which is what makes
        // rebuilding rather than editing straightforward here.
        let mut signer = signed.signer_infos.0.get(0).cloned().expect("a signer");
        let attributes = signer
            .unsigned_attrs
            .as_ref()
            .expect("unsigned attrs")
            .clone();
        let mut edit = Some(edit);
        let mut rebuilt = der::asn1::SetOfVec::new();
        for attribute in attributes.iter() {
            let mut attribute = attribute.clone();
            if attribute.oid.to_string() == "1.2.840.113549.1.9.16.2.14" {
                if let Some(edit) = edit.take() {
                    edit(&mut attribute.values);
                }
            }
            rebuilt.insert(attribute).expect("one attribute");
        }
        assert!(
            edit.is_none(),
            "the fixture must carry a timestamp attribute for this to alter one"
        );
        signer.unsigned_attrs = Some(rebuilt);

        let mut infos = der::asn1::SetOfVec::new();
        infos.insert(signer).expect("one signer");
        signed.signer_infos = SignerInfos(infos);

        let content = der::Any::encode_from(&signed).expect("re-encodable");
        ContentInfo {
            content_type: info.content_type,
            content,
        }
        .to_der()
        .expect("a CMS")
    }

    /// A `TSTInfo` whose fields are shifted reads as no time, not a wrong one.
    ///
    /// The four fields ahead of `genTime` are skipped by position rather than
    /// modelled, which is a deliberate trade --- and this is what bounds it. A
    /// structure short of five fields, or one whose fifth is something else,
    /// has to yield nothing: a time read out of the wrong field would be
    /// presented as an authority's statement, which is worse than silence.
    #[test]
    fn a_tst_info_that_is_not_shaped_like_one_yields_no_time() {
        // Written as bytes rather than through a DER writer, because the point
        // of each fixture is its *shape* and the bytes say it in one line.
        // `02 01 vv` is an INTEGER; `30 LL` a SEQUENCE of that length.
        let four_integers = &[
            0x30, 0x0C, // SEQUENCE, 12 bytes
            0x02, 0x01, 0x01, // version
            0x02, 0x01, 0x02, // policy, standing in
            0x02, 0x01, 0x03, // messageImprint, standing in
            0x02, 0x01,
            0x04, // serialNumber
                  // and nothing where genTime belongs
        ];
        assert!(
            read_gen_time(four_integers).is_none(),
            "four fields and no fifth is not a time"
        );

        let fifth_is_not_a_time = &[
            0x30, 0x0F, // SEQUENCE, 15 bytes
            0x02, 0x01, 0x01, 0x02, 0x01, 0x02, 0x02, 0x01, 0x03, 0x02, 0x01, 0x04, 0x02, 0x01,
            0x05, // an INTEGER where the GeneralizedTime belongs
        ];
        assert!(
            read_gen_time(fifth_is_not_a_time).is_none(),
            "a fifth field that is not a GeneralizedTime is not a time"
        );

        // Not a SEQUENCE at all. The discriminating shape is an OCTET STRING
        // wrapping a body that IS well formed: an INTEGER holding rubbish is
        // refused with or without the tag check --- the four-value walk fails on
        // it either way --- so a mutation deleting the check survived that
        // version of this assertion. Same contents, different tag, and only the
        // check can tell them apart.
        let well_formed = crate::integrity::test_tsa::tst_info(
            crate::integrity::test_tsa::Imprint::Sha256,
            &[0; 32],
            None,
            1_787_313_600,
            false,
        );
        let mut octet_string = well_formed.clone();
        octet_string[0] = 0x04;
        assert!(
            read_gen_time(&octet_string).is_none(),
            "an OCTET STRING holding a well-formed body is still not a TSTInfo"
        );
        assert!(
            read_gen_time(&[0x02, 0x01, 0x09]).is_none(),
            "and neither is an INTEGER"
        );

        // And the control, so the three refusals above are not three ways of
        // saying that this function never answers: the same shape with a real
        // GeneralizedTime fifth **does** read.
        assert_eq!(
            read_gen_time(&well_formed).as_deref(),
            Some("2026-08-21 12:00:00 UTC")
        );
    }

    /// A document whose catalog points at the XMP packet given.
    fn with_metadata(packet: &[u8], compress: bool) -> Vec<u8> {
        let mut document = Document::with_version("1.7");
        let mut stream = lopdf::Stream::new(
            dictionary! {
                "Type" => "Metadata",
                "Subtype" => "XML",
            },
            packet.to_vec(),
        );
        if compress {
            stream.compress().expect("a compressible stream");
        }
        let metadata = document.add_object(Object::Stream(stream));
        let pages = document.add_object(Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => Object::Array(vec![]),
            "Count" => 0,
        }));
        let catalog = document.add_object(Object::Dictionary(dictionary! {
            "Type" => "Catalog",
            "Pages" => Object::Reference(pages),
            "Metadata" => Object::Reference(metadata),
        }));
        document.trailer.set("Root", Object::Reference(catalog));
        let mut out = Vec::new();
        document.save_to(&mut out).expect("a writable document");
        out
    }

    #[test]
    fn legacy_pdfx_info_can_supply_a_claim_or_disagree_with_xmp() {
        let mut doc = Document::new();
        let mut catalog = dictionary! {};
        let info = doc.add_object(
            dictionary! { "GTS_PDFXVersion" => Object::string_literal("PDF/X-3:2002") },
        );
        doc.trailer.set("Info", info);
        assert_eq!(
            conformance(&doc, &catalog).unwrap().conformance,
            ["PDF/X-3:2002"]
        );
        for (xmp_version, expected) in [
            ("PDF/X-3:2002", vec!["PDF/X-3:2002"]),
            ("PDF/X-4", vec!["PDF/X-3:2002", "PDF/X-4"]),
        ] {
            let packet = format!(
                r#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description xmlns:x="http://www.npes.org/pdfx/ns/id/" x:GTS_PDFXVersion="{xmp_version}"/></rdf:RDF>"#
            );
            catalog.set(
                "Metadata",
                doc.add_object(lopdf::Stream::new(dictionary! {}, packet.into_bytes())),
            );
            assert_eq!(conformance(&doc, &catalog).unwrap().conformance, expected);
        }
    }

    /// A PDF/A claim in the packet reaches the readout.
    ///
    /// The end-to-end half of `xmp.rs`'s own tests, which take bytes: this is
    /// what proves the catalog is consulted, the stream is fetched and the
    /// packet handed over. All three are things a unit test over the parser is
    /// structurally unable to check.
    #[test]
    fn a_conformance_claim_in_the_metadata_stream_reaches_the_readout() {
        let packet = br#"<x:xmpmeta xmlns:x="adobe:ns:meta/">
 <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
  <rdf:Description xmlns:pdfaid="http://www.aiim.org/pdfa/ns/id/" rdf:about="">
   <pdfaid:part>3</pdfaid:part><pdfaid:conformance>B</pdfaid:conformance>
  </rdf:Description>
 </rdf:RDF>
</x:xmpmeta>"#;

        let plain = scan(&with_metadata(packet, false), 0, None).expect("must parse");
        let xmp = plain.xmp.as_ref().expect("the catalog names a packet");
        assert_eq!(xmp.conformance, vec!["PDF/A-3B"]);
        assert!(!xmp.unread);

        let mut doc = parse(&with_metadata(packet, false));
        let metadata = doc
            .catalog()
            .unwrap()
            .get(b"Metadata")
            .unwrap()
            .as_reference()
            .unwrap();
        for (filter, unread) in [("DCTDecode", true), ("Crypt", false)] {
            doc.get_object_mut(metadata)
                .unwrap()
                .as_stream_mut()
                .unwrap()
                .dict
                .set("Filter", filter);
            let report = read_xmp(&doc, doc.catalog().unwrap()).unwrap();
            assert_eq!(report.unread, unread);
            assert_eq!(report.conformance.is_empty(), unread);
        }

        // And the same packet behind a filter. The specification wants a packet
        // readable by a tool that does not parse PDF, so uncompressed is the
        // common case -- which is exactly why the compressed one is the path
        // that would ship unexercised.
        let squeezed = scan(&with_metadata(packet, true), 0, None).expect("must parse");
        assert_eq!(
            squeezed.xmp.as_ref().map(|x| x.conformance.clone()),
            Some(vec!["PDF/A-3B".to_string()]),
            "a filtered stream states the same thing as an unfiltered one"
        );
    }

    /// A packet declaring more than [`crate::xmp::MAX_PACKET`] is never inflated.
    ///
    /// **The assertion is on `bytes`, and the first draft of this test asserted
    /// on `unread` and could not fail.** `xmp::scan` sets `unread` for any
    /// packet over `MAX_PACKET` whether it was decoded or not, so two mutations
    /// --- restoring the unbounded `decompressed_content()`, and dropping the
    /// refusal so it falls through to the raw bytes --- both survived it. That is
    /// an outcome two mechanisms produce, and it tests neither.
    ///
    /// `bytes` separates them because `xmp::scan` fills it from the length of
    /// what it is *handed*: the decoded packet if this function inflated one,
    /// and the stored stream if it refused to. So the mutation that restores the
    /// unbounded decode reports 64 MiB here, which is the allocation this bound
    /// exists to prevent, expressed as a number a test can read.
    #[test]
    fn a_metadata_packet_over_the_packet_bound_is_never_inflated() {
        // Spaces deflate to almost nothing, so the *file* is small and the
        // decode it asks for is far past the bound --- which is the whole shape
        // of a decompression bomb, and why a size check on the stream as stored
        // cannot catch one.
        // One byte past `MAX_PACKET`, deliberately, rather than comfortably past
        // it: a bomb sized past `MAX_DECODE` instead would be refused by a
        // 64 MiB bound too, so the test would pass against the wrong constant
        // and could not tell the two apart.
        let bomb = vec![b' '; crate::xmp::MAX_PACKET + 1];
        let bytes = with_metadata(&bomb, true);
        assert!(
            bytes.len() < 100_000,
            "the fixture must be small or it is not testing what a bomb is: {} bytes",
            bytes.len()
        );

        let properties = scan(&bytes, 0, None).expect("must parse");
        let xmp = properties
            .xmp
            .as_ref()
            .expect("the catalog names a packet, so this is not None");
        assert!(
            xmp.bytes <= bytes.len(),
            "the packet was inflated to {} bytes from a {}-byte file, so the \
             bound did not hold",
            xmp.bytes,
            bytes.len()
        );
        assert!(
            xmp.unread,
            "and a packet nobody could read is reported unread"
        );
        assert!(
            xmp.conformance.is_empty(),
            "nothing may be claimed on behalf of a packet nobody decoded"
        );
    }

    /// No `/Metadata` is `None`, which is not the same as an unread packet.
    #[test]
    fn a_document_with_no_metadata_stream_reports_no_packet_at_all() {
        let properties = scan(&with_no_metadata(), 0, None).expect("must parse");
        assert!(
            properties.xmp.is_none(),
            "a document that carries no packet is not a document whose packet \
             could not be read"
        );
    }

    /// A document with a catalog and no `/Metadata`.
    fn with_no_metadata() -> Vec<u8> {
        let mut document = Document::with_version("1.7");
        let pages = document.add_object(Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => Object::Array(vec![]),
            "Count" => 0,
        }));
        let catalog = document.add_object(Object::Dictionary(dictionary! {
            "Type" => "Catalog",
            "Pages" => Object::Reference(pages),
        }));
        document.trailer.set("Root", Object::Reference(catalog));
        let mut out = Vec::new();
        document.save_to(&mut out).expect("a writable document");
        out
    }

    /// The one fixture carrying a real packet is read, and claims nothing.
    ///
    /// A file written by the hostile-document generator rather than by these
    /// tests, so it exercises the byte layout a real producer emits ---
    /// `<?xpacket?>` wrappers included. It states a `dc:title` and no
    /// conformance, which is what most documents with XMP look like, so this is
    /// the control against a reader that finds a claim in anything.
    #[test]
    fn the_fixture_with_a_real_packet_is_read_and_claims_nothing() {
        let Ok(bytes) = std::fs::read("../testdata/hostile-metadata.pdf") else {
            crate::fixtures::missing("[SKIP] hostile-metadata.pdf: not generated");
            return;
        };
        let properties = scan(&bytes, 1, None).expect("the fixture must parse");
        let xmp = properties.xmp.as_ref().expect("it carries a packet");

        assert!(xmp.conformance.is_empty(), "it claims no standard");
        assert!(!xmp.unread, "and all of it was read");
        assert!(xmp.bytes > 100, "its size is reported: {}", xmp.bytes);
    }

    /// Every key usage bit, on its own, against the name RFC 5280 gives it.
    ///
    /// Written because a mutation swapping the first two rows of the table
    /// **survived**, and it was right to: the fixture certificate sets both
    /// bits, so a permutation of two selected entries produces the same list.
    /// That is a fixture on which the right table and a wrong one agree, and no
    /// assertion over it could have said so --- the discrimination has to come
    /// from a certificate setting **one** bit, which no real one does.
    ///
    /// Enumerating the domain rather than sampling it: nine bits is the whole
    /// of it, so every mapping is checked rather than the two that happen to
    /// appear in the corpus.
    #[test]
    fn each_key_usage_bit_is_named_by_the_name_rfc_5280_gives_it() {
        use der::Encode as _;
        use x509_cert::ext::pkix::{KeyUsage, KeyUsages};

        let bits = [
            (KeyUsages::DigitalSignature, "Digital signature"),
            (KeyUsages::NonRepudiation, "Non-repudiation"),
            (KeyUsages::KeyEncipherment, "Key encipherment"),
            (KeyUsages::DataEncipherment, "Data encipherment"),
            (KeyUsages::KeyAgreement, "Key agreement"),
            (KeyUsages::KeyCertSign, "Certificate signing"),
            (KeyUsages::CRLSign, "CRL signing"),
            (KeyUsages::EncipherOnly, "Encipher only"),
            (KeyUsages::DecipherOnly, "Decipher only"),
        ];

        for (bit, expected) in bits {
            let blob = cms_blob_with(
                "Signer",
                "Signer",
                &[1],
                &[1],
                vec![extension(
                    "2.5.29.15",
                    true,
                    KeyUsage(bit.into()).to_der().expect("der"),
                )],
            );
            let certificate = parse_certificate(&blob).expect("a certificate");
            assert_eq!(
                certificate.key_usage.as_deref(),
                Some(&[expected.to_string()][..]),
                "the bit for {expected} must produce that name and no other"
            );
        }

        // And the half the loop above structurally cannot check: **order**.
        // Every assertion in it is over a one-element list, so a table whose
        // rows are correct pairs in the wrong sequence satisfies all nine and
        // then lists a real certificate's usage in an order no other reader
        // shows. A certificate setting every bit is the only input that can
        // see it.
        //
        // The table below is a second copy of the one in `key_usage`, which is
        // what makes this able to fail at all --- comparing a table against
        // itself is the failure this repository has recorded from the other
        // direction. What it does not cover is a *tenth* row added to the
        // production table, which nothing here sets and so nothing here sees;
        // RFC 5280 closes the domain at nine, so that is a bound rather than a
        // gap.
        let all = bits.iter().fold(
            Default::default(),
            |set: der::flagset::FlagSet<KeyUsages>, (bit, _)| set | *bit,
        );
        let blob = cms_blob_with(
            "Signer",
            "Signer",
            &[1],
            &[1],
            vec![extension(
                "2.5.29.15",
                true,
                KeyUsage(all).to_der().expect("der"),
            )],
        );
        let named: Vec<String> = bits.iter().map(|(_, name)| name.to_string()).collect();
        assert_eq!(
            parse_certificate(&blob)
                .expect("a certificate")
                .key_usage
                .as_deref(),
            Some(named.as_slice())
        );
    }

    /// A certificate with the extension and one without make different claims.
    ///
    /// Absent places **no** limit on the key; empty limits it to **nothing**.
    /// Collapsing them onto one value --- an empty list, or a `None` --- makes
    /// the dialog say the same thing about two certificates that say opposite
    /// things, and the direction it would fall is the reassuring one.
    #[test]
    fn a_certificate_stating_no_usage_and_one_stating_none_are_told_apart() {
        use der::Encode as _;
        use x509_cert::ext::pkix::KeyUsage;

        let read = |blob: Vec<u8>| parse_certificate(&blob).expect("a certificate");

        let silent = read(cms_blob("Signer", "Signer", &[1], &[1]));
        assert_eq!(silent.key_usage, None, "no extension: no limit stated");
        assert_eq!(silent.extended_usage, None);
        assert_eq!(silent.authority, None, "and no basic constraints either");

        let empty = read(cms_blob_with(
            "Signer",
            "Signer",
            &[1],
            &[1],
            vec![extension(
                "2.5.29.15",
                true,
                KeyUsage(Default::default()).to_der().expect("der"),
            )],
        ));
        assert_eq!(
            empty.key_usage,
            Some(Vec::new()),
            "an extension naming nothing limits the key to nothing"
        );
        assert_eq!(empty.extensions_unread, 0, "and it read perfectly well");
    }

    /// A purpose nobody here has heard of is reported, not dropped.
    ///
    /// Adobe's own signing purposes are outside RFC 5280, and so is every
    /// enterprise arc; a reader shown *"Email protection"* for a certificate
    /// that also names something else has been told the issuer named one
    /// purpose. Dotted digits are ugly and true.
    #[test]
    fn an_extended_usage_this_module_cannot_name_is_shown_as_its_oid() {
        use der::Encode as _;
        use x509_cert::ext::pkix::ExtendedKeyUsage;

        let purposes = ExtendedKeyUsage(vec![
            "1.3.6.1.5.5.7.3.4".parse().expect("email protection"),
            "1.2.840.113583.1.1.5".parse().expect("an adobe arc"),
        ]);
        let blob = cms_blob_with(
            "Signer",
            "Signer",
            &[1],
            &[1],
            vec![extension(
                "2.5.29.37",
                false,
                purposes.to_der().expect("der"),
            )],
        );

        let certificate = parse_certificate(&blob).expect("a certificate");
        assert_eq!(
            certificate.extended_usage.as_deref(),
            Some(
                &[
                    "Email protection".to_string(),
                    "1.2.840.113583.1.1.5".to_string()
                ][..]
            )
        );
    }

    /// A certificate saying it may issue others says so.
    ///
    /// Rare on a signer and worth surfacing when it happens, because a
    /// certificate that is both the signer and an authority is one nobody
    /// vouched for. It is still not a verdict --- see the exhaustive-match test.
    #[test]
    fn a_certificate_claiming_to_be_an_authority_is_reported_as_one() {
        use der::Encode as _;
        use x509_cert::ext::pkix::BasicConstraints;

        let blob = cms_blob_with(
            "Signer",
            "Signer",
            &[1],
            &[1],
            vec![extension(
                "2.5.29.19",
                true,
                BasicConstraints {
                    ca: true,
                    path_len_constraint: None,
                }
                .to_der()
                .expect("der"),
            )],
        );

        assert_eq!(
            parse_certificate(&blob).expect("a certificate").authority,
            Some(true)
        );
    }

    /// An extension that will not decode is counted, not read as absent.
    ///
    /// This is the failure with a reassuring shape: a malformed key usage
    /// reported as `None` reads as *"the issuer placed no limit"*, which is a
    /// claim the certificate does not make. The fixture puts basic constraints
    /// under the key usage OID, so the bytes are real DER of the wrong type ---
    /// which is what a producer bug actually looks like, and is not something a
    /// length check would catch.
    #[test]
    fn an_extension_that_will_not_decode_is_counted_rather_than_read_as_absent() {
        use der::Encode as _;
        use x509_cert::ext::pkix::BasicConstraints;

        let wrong_type = BasicConstraints {
            ca: true,
            path_len_constraint: None,
        }
        .to_der()
        .expect("der");
        let blob = cms_blob_with(
            "Signer",
            "Signer",
            &[1],
            &[1],
            vec![extension("2.5.29.15", true, wrong_type)],
        );

        let certificate = parse_certificate(&blob).expect("the certificate still parses");
        assert_eq!(certificate.key_usage, None, "nothing could be read");
        assert_eq!(
            certificate.extensions_unread, 1,
            "and the reader is told, which is the whole difference between \
             this and a certificate that states no usage"
        );
    }

    /// A `BMPString` name is UTF-16BE, which is what Windows authorities emit.
    ///
    /// Decoded as bytes it comes out as text interleaved with nulls, which reads
    /// as a mangled name rather than as a decoding bug --- so this is the case
    /// that would ship looking merely ugly.
    #[test]
    fn a_utf16_name_is_decoded_rather_than_shown_with_nulls() {
        use der::asn1::{Any, BmpString};

        let name = BmpString::from_utf8("Müller GmbH").expect("encodable");
        let attribute = x509_cert::attr::AttributeTypeAndValue {
            oid: "2.5.4.3".parse().expect("the common-name oid"),
            value: Any::encode_from(&name).expect("any"),
        };

        assert_eq!(attribute_text(&attribute), "Müller GmbH");
    }

    /// The pair that makes a check of [`ber::to_definite_length`] discriminate.
    ///
    /// `incr-ber.pdf` is `incr-signed.pdf` with every constructed value in its
    /// signature blob rewritten in BER's indefinite form and **nothing else**
    /// changed --- the file is the same length, byte for byte identical outside
    /// the `/Contents` span. So two blobs that come out equal can only have
    /// done so by the length form being normalised away.
    #[test]
    fn a_ber_blob_and_its_der_twin_arrive_identical() {
        let (Ok(der), Ok(ber)) = (
            std::fs::read("../testdata/incr-signed.pdf"),
            std::fs::read("../testdata/incr-ber.pdf"),
        ) else {
            crate::fixtures::missing("[SKIP] incr-signed.pdf / incr-ber.pdf: not generated");
            return;
        };
        assert_ne!(der, ber, "the fixtures must differ, or this tests nothing");
        assert_eq!(
            timestamped_blob(&der),
            timestamped_blob(&ber),
            "the same signature written two ways must read as the same bytes"
        );
    }

    /// The same document, read the whole way through rather than as bytes.
    #[test]
    fn a_ber_signature_names_the_same_signer_as_its_der_twin() {
        let read = |name: &str| -> Option<Properties> {
            let bytes = std::fs::read(std::path::Path::new("../testdata").join(name)).ok()?;
            scan(&bytes, 1, None).ok()
        };
        let (Some(der), Some(ber)) = (read("incr-signed.pdf"), read("incr-ber.pdf")) else {
            crate::fixtures::missing("[SKIP] incr-signed.pdf / incr-ber.pdf: not generated");
            return;
        };
        let named = |properties: &Properties| {
            properties
                .signatures
                .first()
                .and_then(|signature| signature.certificate.as_ref())
                .map(|certificate| certificate.subject_cn.clone())
        };
        assert!(named(&der).is_some(), "the DER twin must name a signer");
        assert_eq!(named(&der), named(&ber));
        assert_eq!(der.limits.certificates_unread, 0);
        assert_eq!(ber.limits.certificates_unread, 0);
    }

    /// A blob that is already DER must survive the walk untouched, because it
    /// now goes through it on the way to every parser here.
    ///
    /// **The oracle is the blob's own declared length, and it was the old
    /// trailing-zero scan until 2026-08-25.** That comment argued the scan was
    /// "a fair oracle *for these fixtures*: every one ends in a non-zero byte,
    /// which is the case the scan gets right" --- true of the fixtures in front
    /// of whoever wrote it, and these fixtures are **regenerated with a fresh
    /// key on every run**, so "these fixtures" is not a fixed set. A signature's
    /// last byte is effectively random, so about one run in 256 per signature
    /// produces one ending in `0x00`, the scan trims a byte that belongs to the
    /// value, and a correct reader fails the assertion.
    ///
    /// It cost a release: it passed the rehearsal tag and failed the real one
    /// forty minutes later on the same commit, on `incr-two-signers.pdf` ---
    /// 2,145 bytes returned against 2,144 expected. The trap *"A signature blob
    /// is trimmed by trailing zero, and BER ends in zeros"* names this exact
    /// arithmetic, and the scan it describes was removed from the code and left
    /// standing in the test that checks it.
    ///
    /// So the expectation now comes from the outer TLV header: tag, length, and
    /// where that says the value stops. That is an independent computation and
    /// not a second copy of [`ber::to_definite_length`], which walks the whole
    /// structure recursively --- reading one header is five lines and shares no
    /// mechanism with it. Padding cannot reach it and neither can the value's
    /// last byte.
    #[test]
    fn a_der_signature_blob_is_returned_byte_for_byte() {
        let names = [
            "incr-signed.pdf",
            "incr-timestamped.pdf",
            "incr-two-signers.pdf",
        ];
        let mut examined = 0;
        let mut files = 0;
        for name in names {
            let Ok(bytes) = std::fs::read(std::path::Path::new("../testdata").join(name)) else {
                continue;
            };
            files += 1;
            let document = Document::load_mem(&bytes).expect("the fixture must parse");
            for field in document
                .objects
                .values()
                .filter_map(|object| object.as_dict().ok())
                .filter(|dict| dict.has(b"ByteRange"))
            {
                let raw = field
                    .get(b"Contents")
                    .ok()
                    .and_then(|object| resolve(&document, object).as_str().ok())
                    .expect("a signed field carries its blob");
                // Where the outer value says it stops: tag byte, then either a
                // short length or `0x80 | n` followed by n big-endian bytes.
                let short = raw[1];
                assert_ne!(
                    short, 0x80,
                    "{name}: an indefinite-length blob is BER, so the walk is \
                     entitled to rewrite it and this test does not apply --- \
                     give it its own case rather than weakening this one"
                );
                let (length, header) = if short & 0x80 != 0 {
                    let count = usize::from(short & 0x7F);
                    let mut length = 0usize;
                    for byte in &raw[2..2 + count] {
                        length = length * 256 + usize::from(*byte);
                    }
                    (length, 2 + count)
                } else {
                    (usize::from(short), 2)
                };
                let declared_end = header + length;

                let mut unread = 0;
                let read = signature_contents(&document, field, MAX_SIG_BLOB, &mut unread)
                    .expect("a walkable blob");
                assert_eq!(
                    read,
                    raw[..declared_end],
                    "{name}: DER must come back unchanged"
                );
                assert_eq!(unread, 0);
                // The padding really is padding: everything past the declared
                // end is zero. Without this the check above would pass for a
                // `declared_end` that stopped short of the real value, which is
                // the failure the trailing-zero oracle used to produce.
                assert!(
                    raw[declared_end..].iter().all(|byte| *byte == 0),
                    "{name}: a non-zero byte past the declared end, so the blob \
                     does not end where its own header says it does"
                );
                examined += 1;
            }
        }
        if none_generated(&names) {
            crate::fixtures::missing(
                "[SKIP] no signed fixture is generated here (BUILD.md, Test fixtures)",
            );
            return;
        }
        assert_eq!(
            files, names.len(),
            "every signed fixture that exists must be read --- generate testdata/ (BUILD.md, Test fixtures)"
        );
        assert!(
            examined > files,
            "incr-two-signers.pdf carries two signatures"
        );
    }
}
