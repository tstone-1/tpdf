//! `tpdf verify <file.pdf>... [--strict [--accept-timestamps]] [--json]`: every signature's
//! integrity verdict and trust standing, and its timestamp's, in the
//! properties dialog's words.

use std::io::Write;
use std::path::{Path, PathBuf};

use super::args::unknown;
use super::report::{
    self, AppendixReport, ChainCertificate, ChainReport, ErrorKind, FileError, IntegrityReport,
    ListedPage, RevocationReport, TrustReport, SCHEMA,
};
use super::{json, say, words, Env, Exit, Failure, Registered, Subcommand};
use crate::docinfo;
use crate::save_outside::Declined;

/// `verify`, registered.
pub const COMMAND: Registered = Registered {
    name: "verify",
    usage: "verify <file.pdf>... [--strict [--accept-timestamps]] [--fetch-roots] [--json]",
    summary: "Says whether each signature is intact and whether this computer\n            trusts its signer, in the words the application's properties\n            dialog uses.",
    parse: boxed,
};

/// `tpdf verify <file.pdf>... [--json] [--strict]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verify {
    /// The documents, in the order given.
    pub files: Vec<PathBuf>,
    /// `--json`.
    pub json: bool,
    /// `--strict`: exit 1 unless every document has a signature, every
    /// signature is intact and trusted, and nothing appended after the last
    /// of them touches a page ([`After`]).
    pub strict: bool,
    /// `--accept-timestamps`, only beside `--strict`: a document with no
    /// signature passes when it holds document timestamps, each passing as a
    /// signature would, and nothing after the first of them touches a page
    /// ([`after_first_timestamp`]). A document with a signature is judged as
    /// without it.
    pub accept_timestamps: bool,
    /// `--fetch-roots`: where a root may only be missing, let Windows fetch it
    /// and read the document again. Off, nothing here goes online.
    pub fetch_roots: bool,
}

fn boxed(args: &[String]) -> Result<Box<dyn Subcommand>, String> {
    parse(args).map(|c| Box::new(c) as Box<dyn Subcommand>)
}

/// Reads the arguments after `verify`.
///
/// # Errors
///
/// The sentence for exit code 2.
pub fn parse(args: &[String]) -> Result<Verify, String> {
    let mut files = Vec::new();
    let mut json = false;
    let mut positional = false;
    let mut strict = false;
    let mut fetch_roots = false;
    let mut accept_timestamps = false;
    for arg in args {
        match (positional, arg.as_str()) {
            (false, "--") => positional = true,
            (false, "--json") => json = true,
            (false, "--strict") => strict = true,
            (false, "--accept-timestamps") => accept_timestamps = true,
            (false, "--fetch-roots") => fetch_roots = true,
            (false, flag) if flag.starts_with('-') && flag != "-" => {
                return Err(unknown("verify", flag))
            }
            (after, path) => files.push(super::args::operand(after, path)),
        }
    }
    if files.is_empty() {
        return Err("`verify` needs at least one document".into());
    }
    // It changes what `--strict` lets pass, and nothing without it.
    if accept_timestamps && !strict {
        return Err(
            "`--accept-timestamps` changes what `--strict` passes, so give it with \
                    `--strict`"
                .into(),
        );
    }
    Ok(Verify {
        files,
        json,
        strict,
        accept_timestamps,
        fetch_roots,
    })
}

impl Subcommand for Verify {
    fn run(
        &self,
        env: &Env<'_>,
        out: &mut dyn Write,
        err: &mut dyn Write,
    ) -> Result<Exit, Failure> {
        run_verify(env, self, out, err)
    }
}

/// One signature, as the report shows it, from what a worker read.
#[must_use]
pub fn signature_report(signature: &docinfo::Signature) -> report::Signature {
    let integrity = signature.integrity.clone().unwrap_or_default();
    let certificate = signature.certificate.as_ref().filter(|c| c.matched_signer);
    let (from, until) = certificate.map_or((String::new(), String::new()), |c| {
        (c.from.clone(), c.until.clone())
    });
    let document_timestamp = signature.kind == "ETSI.RFC3161";
    let trust = signature.trust.as_ref().map(|trust| TrustReport {
        standing: trust.standing,
        why: trust.why,
        store: trust.store,
        attested_at: trust.attested_at.clone(),
        // A document timestamp's certificate is its authority's and names no
        // person, so the signer's sentence would be wrong about it twice.
        sentence: if document_timestamp {
            words::authority_sentence(trust, &from, &until)
        } else {
            words::trust_sentence(trust, &from, &until)
        },
    });
    let name = |cn: &str, whole: &str| {
        if cn.is_empty() {
            whole.to_string()
        } else {
            cn.to_string()
        }
    };
    report::Signature {
        document_timestamp,
        field: signature.field.clone(),
        signer_sha256: certificate.map(|c| c.sha256.clone()),
        signer: certificate.map_or_else(String::new, |c| name(&c.subject_cn, &c.subject)),
        issuer: certificate.map_or_else(String::new, |c| name(&c.issuer_cn, &c.issuer)),
        claimed_time: signature.when.clone(),
        covers_whole_file: signature.covers_whole_file,
        appended_bytes: signature.appended_bytes,
        appendix: signature.appendix.as_ref().map(appendix_report),
        lock: signature.lock,
        integrity: IntegrityReport {
            verdict: integrity.verdict,
            why: integrity.why,
            digest: integrity.digest.clone(),
            method: integrity.method.clone(),
            sentence: words::integrity_sentence(
                &integrity,
                signature.appended_bytes,
                trust.is_some(),
            ),
        },
        trust,
        timestamp: signature
            .timestamp
            .as_ref()
            .map(|stamp| timestamp_report(stamp, document_timestamp)),
        // A document timestamp's signer is its authority, so its revocation
        // is the authority's and is worded so.
        revocation: signature
            .revocation
            .as_ref()
            .map(|r| revocation_report(r, document_timestamp)),
        revocation_chain: signature
            .revocation_chain
            .as_ref()
            .map(|c| chain_report(c, document_timestamp)),
        pades_level: signature.pades,
        pades: signature.pades.map(words::pades_sentence),
    }
}

/// What was appended after one signature, as the report shows it: every
/// count and name the worker read, and the dialog's sentence over them.
#[must_use]
pub fn appendix_report(appendix: &docinfo::Appendix) -> AppendixReport {
    AppendixReport {
        unread: appendix.unread,
        added: appendix.added,
        replaced: appendix.replaced,
        removed: appendix.removed,
        kinds: appendix.kinds.clone(),
        catalog_gained: appendix.catalog_gained.clone(),
        pages_touched: appendix.pages_touched,
        pages_listing: appendix
            .pages_listing
            .iter()
            .map(|listed| ListedPage {
                page: listed.page,
                timestamp: listed.timestamp,
            })
            .collect(),
        sentence: appendix_sentence(appendix),
    }
}

/// The Appended row's value: `properties.ts`'s `appendixRow(signature).value`,
/// restated as `words.rs` restates `integrity.ts` and held to it the same
/// way --- `wording.json`'s `appended` cases, which `cliwording.test.ts` asks
/// the original.
///
/// What arrived comes first, most specific reading first: validation data
/// when the catalog gained `/DSS`, another signature when a `/Sig` is among
/// the objects, otherwise the file's own names for them. Then what was
/// removed, when anything was, and then the pages.
#[must_use]
pub fn appendix_sentence(appendix: &docinfo::Appendix) -> String {
    if appendix.unread {
        return "something, but its contents could not be read".into();
    }
    let arrived = appendix.added + appendix.replaced;
    let what = if appendix.catalog_gained.iter().any(|key| key == "DSS") {
        "the certificates and revocation records a signature needs to be checked later".to_string()
    } else if appendix.kinds.iter().any(|kind| kind == "Sig") {
        "another signature".to_string()
    } else if arrived == 0 && appendix.removed > 0 {
        // Nothing arrived and something went: the removal is the whole of
        // it, and "0 objects" in front of it would be noise.
        let removed = match appendix.removed {
            1 => "1 object was removed".to_string(),
            n => format!("{n} objects were removed"),
        };
        return format!("{removed}, and {}", appendix_pages(appendix));
    } else {
        let objects = match arrived {
            1 => "1 object".to_string(),
            n => format!("{n} objects"),
        };
        if appendix.kinds.is_empty() {
            objects
        } else {
            format!("{objects}: {}", appendix.kinds.join(", "))
        }
    };
    match appendix.removed {
        0 => format!("{what}, and {}", appendix_pages(appendix)),
        1 => format!(
            "{what}, with 1 object removed, and {}",
            appendix_pages(appendix)
        ),
        n => format!(
            "{what}, with {n} objects removed, and {}",
            appendix_pages(appendix)
        ),
    }
}

/// The Lock row's value for the level a signature's lock leaves the document
/// at ([`report::Signature::lock`]), or nothing when it locks nothing.
///
/// Level 1 is the sentence after signing (`words::LOCKED`), so a document
/// locked by `sign --lock` reads the same here as it did when it was signed.
/// What the signature says, and no more: nothing here says whether anything
/// changed after it, which is the Appended row's.
#[must_use]
pub fn lock_sentence(level: u8) -> Option<&'static str> {
    match level {
        1 => Some("the signature locks the document: no changes are permitted after it"),
        2 => Some(
            "the signature locks the document: only form filling and signing are permitted \
             after it",
        ),
        3 => Some(
            "the signature locks the document: only form filling, signing and comments are \
             permitted after it",
        ),
        _ => None,
    }
}

/// What the append did to pages: `properties.ts`'s `describePages`.
///
/// Only when every touched page was rewritten to list a field does the
/// sentence say so and name the pages. A mix keeps the bare count, so "pages
/// were rewritten" still means a page changed and tpdf does not know why.
fn appendix_pages(appendix: &docinfo::Appendix) -> String {
    let touched = appendix.pages_touched;
    let listing = &appendix.pages_listing;
    if touched == 0 {
        return "no page was rewritten".into();
    }
    let numbers: Vec<String> = listing.iter().map(|l| l.page.to_string()).collect();
    let Some((last, before)) = numbers.split_last().filter(|_| listing.len() == touched) else {
        return match touched {
            1 => "1 page was rewritten".into(),
            n => format!("{n} pages were rewritten"),
        };
    };
    let field = if listing.iter().all(|listed| listed.timestamp) {
        "timestamp field"
    } else if listing.iter().any(|listed| listed.timestamp) {
        "signature or timestamp field"
    } else {
        "signature field"
    };
    if before.is_empty() {
        format!(
            "a {field} was added to page {last}'s annotations (the page's content is unchanged)"
        )
    } else {
        format!(
            "a {field} was added to the annotations of pages {} and {last} \
             (their content is unchanged)",
            before.join(", ")
        )
    }
}

/// One chain's answer, as the report shows it. `authority` says the chain is
/// a timestamp authority's.
#[must_use]
pub fn chain_report(chain: &crate::revocation::chain::Chain, authority: bool) -> ChainReport {
    ChainReport {
        standing: chain.standing,
        after_moment: chain.after_moment,
        decided_by: chain.decided_by,
        dropped: chain.dropped,
        end: chain.end,
        certificates: chain
            .certificates
            .iter()
            .enumerate()
            .map(|(at, judged)| ChainCertificate {
                subject: if judged.subject_cn.is_empty() {
                    judged.subject.clone()
                } else {
                    judged.subject_cn.clone()
                },
                serial: judged.serial.clone(),
                revocation: RevocationReport {
                    sentence: if at == 0 {
                        words::revocation_sentence(&judged.revocation, authority)
                    } else {
                        words::revocation_sentence_about(
                            &judged.revocation,
                            authority,
                            &words::issuing_certificate(judged),
                        )
                    },
                    ..revocation_report(&judged.revocation, authority)
                },
            })
            .collect(),
        sentence: words::chain_sentence(chain, authority),
    }
}

/// Whether a chain's own row is shown: it holds a certificate above the leaf,
/// or one past the bound. Otherwise the leaf's row already says all of it.
/// `integrity.ts`'s `chainRow` returns nothing on the same rule.
#[must_use]
pub fn chain_shown(chain: &ChainReport) -> bool {
    chain.certificates.len() > 1
        || chain.dropped > 0
        || chain.end == crate::revocation::chain::End::Budget
}

/// One revocation answer, as the report shows it. `authority` says the
/// certificate is a timestamp authority's.
#[must_use]
pub fn revocation_report(
    revocation: &crate::revocation::Revocation,
    authority: bool,
) -> RevocationReport {
    RevocationReport {
        standing: revocation.standing,
        why: revocation.why,
        source: revocation.source,
        issued: revocation.issued.clone(),
        next: revocation.next.clone(),
        revoked: revocation.revoked.clone(),
        reason: revocation.reason,
        basis: revocation.basis,
        moment: revocation.moment.clone(),
        after_moment: revocation.after_moment,
        sentence: words::revocation_sentence(revocation, authority),
    }
}

/// One timestamp, as the report shows it. `document` says it is a document
/// timestamp, whose imprint covers the signed bytes rather than a signature.
#[must_use]
pub fn timestamp_report(stamp: &docinfo::Timestamp, document: bool) -> report::TimestampReport {
    let authority = stamp.authority.as_ref();
    let by = authority.map_or_else(String::new, |c| {
        if c.subject_cn.is_empty() {
            c.subject.clone()
        } else {
            c.subject_cn.clone()
        }
    });
    let (from, until) = authority.map_or((String::new(), String::new()), |c| {
        (c.from.clone(), c.until.clone())
    });
    let integrity = stamp.integrity.clone().unwrap_or_default();
    report::TimestampReport {
        time: stamp.when.clone(),
        authority: by.clone(),
        attested: stamp.attested,
        integrity: IntegrityReport {
            verdict: integrity.verdict,
            why: integrity.why,
            digest: integrity.digest.clone(),
            method: integrity.method.clone(),
            sentence: words::timestamp_sentence(
                &stamp.when,
                &by,
                stamp.integrity.as_ref(),
                document,
            ),
        },
        trust: stamp.trust.as_ref().map(|trust| TrustReport {
            standing: trust.standing,
            why: trust.why,
            store: trust.store,
            attested_at: trust.attested_at.clone(),
            sentence: words::authority_sentence(trust, &from, &until),
        }),
        revocation: stamp
            .revocation
            .as_ref()
            .map(|r| revocation_report(r, true)),
        revocation_chain: stamp
            .revocation_chain
            .as_ref()
            .map(|c| chain_report(c, true)),
    }
}

/// Whether a signature passes `--strict`: intact; trusted, now or at the
/// time a trusted timestamp attests; and neither its certificate nor any above
/// it shown revoked by the document's own data, unless after that attested
/// time.
///
/// **`none` passes, and so do `unknown` and `unchecked`**: a document
/// carrying no revocation data is the ordinary case, and failing it would
/// fail nearly every signed document there is. `--strict` asks whether
/// anything tpdf checked speaks against the signature, not whether
/// everything was checked --- `docs/PLAN.md` records the decision.
///
/// This is the signature's half. What was appended after the last signature
/// is the document's, and [`after_last_signature`] answers it.
#[must_use]
pub fn passes_strict(signature: &report::Signature) -> bool {
    use crate::trust::Standing;
    signature.integrity.verdict == crate::integrity::Verdict::Intact
        && (!signature.document_timestamp || signature.timestamp.as_ref().is_some_and(|t| t.attested))
        && signature
            .trust
            .as_ref()
            .is_some_and(|t| matches!(t.standing, Standing::Trusted | Standing::TrustedAtTimestamp))
        && !signature
            .revocation
            .as_ref()
            .is_some_and(|r| r.standing == crate::revocation::Status::Revoked && !r.after_moment)
        // A certificate above the signer's, revoked before the moment, undoes
        // the signature as the signer's own would: nothing it issued stands.
        // Above only: the chain's first certificate is the signer's, which the
        // clause before this one has answered for --- two clauses asking the
        // same question would leave either one's deletion unnoticed.
        && !signature.revocation_chain.as_ref().is_some_and(|c| {
            c.certificates.iter().skip(1).any(|above| {
                above.revocation.standing == crate::revocation::Status::Revoked
                    && !above.revocation.after_moment
            })
        })
}

/// What a document holds after its last signature that still stands, which no
/// signature covers.
///
/// **Why `--strict` asks.** A signature answers for the bytes in its range and
/// for nothing after them: a revision appended later can change every page a
/// reader sees while each signature stays `intact`, trusted and unrevoked. The
/// properties dialog states the appendix beside the verdict for that reason;
/// an exit code has nowhere to state it, so `--strict` judges it.
///
/// **What it lets pass** is what signing itself appends: validation data
/// (`/DSS`), which reaches no page; a signature or timestamp field listed
/// among a page's annotations with the page otherwise as it was
/// (`docinfo::Appendix::pages_listing`); and a signature put in an empty
/// signature field the signed revision already had, which is not counted as
/// a page touched at all (`docinfo::Appendix::pages_touched`). tpdf's own
/// revisions after a signature are those three and nothing else.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum After {
    /// Nothing, or nothing that touches a page other than to list a field.
    Unchanged,
    /// This many pages were touched, other than to list a signature or
    /// timestamp field.
    Pages(usize),
    /// Something tpdf could not read, which is never read as nothing.
    Unread,
}

/// [`After`] for a document's signatures, as a worker read them.
///
/// The last signature that stands is the `intact` one whose range reaches
/// furthest. One that is not intact answers for nothing, so what follows it is
/// still judged against the intact one before it --- and `--strict` fails on
/// the signature that is not intact whatever this says.
///
/// **A document timestamp is not a signature here.** Any public authority issues
/// one for any bytes, so a page rewritten after the last signature stays rewritten
/// when a timestamp follows it. The timestamp shows up in the appendix instead, as
/// what a listing has to be.
#[must_use]
pub fn after_last_signature(signatures: &[docinfo::Signature]) -> After {
    let last = signatures
        .iter()
        .filter(|s| {
            s.signed
                && s.kind != "ETSI.RFC3161"
                && s.integrity
                    .as_ref()
                    .is_some_and(|i| i.verdict == crate::integrity::Verdict::Intact)
        })
        .min_by_key(|s| s.appended_bytes);
    appended_after(last)
}

/// [`After`] for a document that holds no signature, only document
/// timestamps: what follows the **first** intact one, which answers for the
/// pages as they were when it was issued.
///
/// **The first, not the last.** Anybody can get a timestamp for any bytes, so
/// a later one says only that the pages existed at that later moment; a page
/// rewritten between two timestamps is rewritten whatever the second one
/// says. What `--accept-timestamps` lets pass is a document whose pages are
/// those of its first timestamp, with what `long-term` appends after it:
/// validation data, and further timestamps listed as fields with nothing to
/// draw.
#[must_use]
pub fn after_first_timestamp(signatures: &[docinfo::Signature]) -> After {
    let first = signatures
        .iter()
        .filter(|s| {
            s.signed
                && s.kind == "ETSI.RFC3161"
                && s.integrity
                    .as_ref()
                    .is_some_and(|i| i.verdict == crate::integrity::Verdict::Intact)
        })
        .max_by_key(|s| s.appended_bytes);
    appended_after(first)
}

/// [`After`] for what follows `signature`; nothing follows no signature.
fn appended_after(signature: Option<&docinfo::Signature>) -> After {
    match signature.and_then(|s| s.appendix.as_ref()) {
        None => After::Unchanged,
        Some(appendix) if appendix.unread => After::Unread,
        Some(appendix) => {
            match appendix
                .pages_touched
                .saturating_sub(appendix.pages_listing.len())
            {
                0 => After::Unchanged,
                pages => After::Pages(pages),
            }
        }
    }
}

/// [`After`] as `verify` says it under a document that holds only document
/// timestamps, judged under `--accept-timestamps`.
#[must_use]
pub fn after_timestamp_text(after: After) -> Option<String> {
    let what = match after {
        After::Unchanged => return None,
        After::Pages(1) => "1 page was rewritten, which that timestamp does not cover".to_string(),
        After::Pages(pages) => {
            format!("{pages} pages were rewritten, which that timestamp does not cover")
        }
        After::Unread => {
            "something was appended that tpdf could not read, and that timestamp does not cover \
             it"
            .into()
        }
    };
    Some(format!("  After the first timestamp: {what}"))
}

/// [`After`] as `verify` says it under a document's signatures, or nothing
/// when there is nothing to say.
#[must_use]
pub fn after_text(after: After) -> Option<String> {
    let what = match after {
        After::Unchanged => return None,
        After::Pages(1) => "1 page was rewritten, which no signature covers".to_string(),
        After::Pages(pages) => format!("{pages} pages were rewritten, which no signature covers"),
        After::Unread => {
            "something was appended that tpdf could not read, and no signature covers it".into()
        }
    };
    Some(format!("  After the last signature: {what}"))
}

/// Reads one document's signatures through a worker, and what follows the
/// last of them. A document that could not be read has nothing known to
/// follow: its error decides the exit code on its own.
fn verify_one(env: &Env<'_>, path: &Path, fetch_roots: bool) -> (report::File, Followed) {
    let shown = path.display().to_string();
    let failed = |kind: ErrorKind, message: String| {
        (
            report::File {
                path: shown.clone(),
                error: Some(FileError { kind, message }),
                signatures: Vec::new(),
                signatures_complete: false,
            },
            Followed::default(),
        )
    };
    let (file, len) = match super::opened_or_stdin(path) {
        Ok(opened) => opened,
        Err(why) => return failed(ErrorKind::Unreadable, why),
    };
    let worker = env.worker();
    let snapshot = fetch_roots
        .then(|| snapshot_for_roots(&file, len))
        .flatten();
    let offline = match &snapshot {
        Some(bytes) => worker.properties_snapshot(bytes),
        None => worker.properties(&file, len),
    };
    let properties = match offline {
        Ok(properties) => properties,
        Err(Declined::Refused(why)) => {
            return failed(ErrorKind::Refused, format!("{shown}: {why}"));
        }
        // PDFium could not open it without a password: the worker answers
        // every question with that, and the sentence is the one below.
        Err(Declined::Locked(_)) => return failed(ErrorKind::Locked, locked_sentence(&shown)),
        Err(Declined::Failed(why)) => return failed(ErrorKind::Failed, format!("{shown}: {why}")),
    };
    if properties.limits.locked {
        return failed(ErrorKind::Locked, locked_sentence(&shown));
    }
    let properties = snapshot
        .filter(|_| roots_may_be_missing(&properties.signatures))
        .and_then(|bytes| worker.refresh_signature_properties(&bytes).ok())
        .unwrap_or(properties);
    let followed = Followed {
        signature: after_last_signature(&properties.signatures),
        timestamp: after_first_timestamp(&properties.signatures),
    };
    (file_report(shown, &properties), followed)
}

/// What follows a document's last signature, and its first document
/// timestamp: [`after_last_signature`] and [`after_first_timestamp`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Followed {
    /// After the last signature.
    pub signature: After,
    /// After the first document timestamp.
    pub timestamp: After,
}

impl Default for Followed {
    fn default() -> Self {
        Followed {
            signature: After::Unchanged,
            timestamp: After::Unchanged,
        }
    }
}

/// One document's entry in the report, from what a worker read of it.
#[must_use]
pub fn file_report(shown: String, properties: &docinfo::Properties) -> report::File {
    report::File {
        path: shown,
        error: None,
        signatures: properties
            .signatures
            .iter()
            .filter(|s| s.signed)
            .map(signature_report)
            .collect(),
        signatures_complete: signatures_complete(&properties.limits),
    }
}

/// The object graph was readable and the scan reached every signature field.
#[must_use]
pub fn signatures_complete(limits: &docinfo::Limits) -> bool {
    !limits.locked && limits.signatures_dropped == 0 && limits.unreadable == 0
}

/// What `verify` says of a document whose list of signatures was cut.
#[must_use]
pub fn incomplete_sentence(shown: &str) -> String {
    format!(
        "{shown}: not every signature field could be read, so the signatures listed may not be \
         all of them, and --strict fails it"
    )
}

/// Whether any signature or its timestamp may only be waiting for a root.
fn roots_may_be_missing(signatures: &[docinfo::Signature]) -> bool {
    signatures.iter().any(|signature| {
        let own = signature.trust.as_ref();
        let stamped = signature.timestamp.as_ref().and_then(|t| t.trust.as_ref());
        own.into_iter()
            .chain(stamped)
            .any(crate::trust::Trust::root_may_be_missing)
    })
}

/// The bounded input shared by the offline and refreshed checks under `--fetch-roots`.
fn snapshot_for_roots(file: &std::fs::File, len: usize) -> Option<Vec<u8>> {
    use std::io::{Read as _, Seek as _};
    // The survey reads the whole document into this process, so it has the
    // bound every other whole-document read here has (`sign`'s), checked
    // before anything is allocated; a larger document keeps its offline
    // answer. One byte past the bound at most, for a file that grew since.
    let bound = crate::save::APPEND_MAX_BYTES;
    if len as u64 > bound {
        return None;
    }
    let mut bytes = Vec::with_capacity(len);
    let mut reading = file;
    reading.seek(std::io::SeekFrom::Start(0)).ok()?;
    reading.take(bound + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > bound {
        return None;
    }
    Some(bytes)
}

#[test]
fn a_root_lookup_snapshot_keeps_the_original_bytes_across_an_in_place_rewrite() {
    let dir = crate::testutil::TempDir::new("root-snapshot");
    let path = dir.join("source.pdf");
    std::fs::write(&path, b"first").unwrap();
    let opened = crate::fingerprint::Fingerprint::of(&path).unwrap();
    let file = std::fs::File::open(&path).unwrap();
    let desktop = crate::save::read_opened(&path, &opened).unwrap();
    let cli = snapshot_for_roots(&file, 5).unwrap();
    std::fs::write(&path, b"other").unwrap();
    assert_eq!(desktop, b"first");
    assert_eq!(cli, b"first");
    assert!(
        crate::save::read_opened(&path, &opened)
            .unwrap_err()
            .changed
    );
}

/// Why a document's signatures were not read: it needs a password.
///
/// One sentence for both ways of finding out --- PDFium refusing to open the
/// document at all, and `lopdf` opening it and finding every object ciphertext
/// --- because to the reader they are the same fact.
fn locked_sentence(shown: &str) -> String {
    format!(
        "{shown} is encrypted with a password, and its signatures cannot be read without it \
         --- open it in tpdf to check them"
    )
}

/// The exit code a verified report earns.
#[must_use]
pub fn verify_exit(report: &report::Verified, strict: bool) -> Exit {
    let worst = report
        .files
        .iter()
        .filter_map(|file| file.error.as_ref())
        .map(|error| match error.kind {
            ErrorKind::Failed => Exit::Internal,
            ErrorKind::Unreadable | ErrorKind::Refused | ErrorKind::Locked => Exit::Refused,
        })
        .max();
    match worst {
        Some(exit) => exit,
        None if strict && !report.strict_passed => Exit::Strict,
        None => Exit::Ok,
    }
}

/// Builds the report for files already read, with nothing known to follow
/// any document's last signature.
#[must_use]
pub fn verified(files: Vec<report::File>) -> report::Verified {
    let after = vec![After::Unchanged; files.len()];
    verified_after(files, &after)
}

/// [`verified`], with what follows each document's last signature: `after`
/// answers for `files` in order, and a document it does not reach has nothing
/// known to follow.
#[must_use]
pub fn verified_after(files: Vec<report::File>, after: &[After]) -> report::Verified {
    verified_with(files, after, None)
}

/// [`verified_after`], with `stamped` given under `--accept-timestamps`: what
/// follows each document's first document timestamp, in the order of
/// `files`. A document with no signature then passes on its document
/// timestamps, each held to [`passes_strict`] as a signature is and nothing
/// after the first touching a page. A document with neither still fails, and
/// one with a signature is judged by `after` alone, as without the flag.
#[must_use]
pub fn verified_with(
    files: Vec<report::File>,
    after: &[After],
    stamped: Option<&[After]>,
) -> report::Verified {
    let strict_passed = files.iter().enumerate().all(|(at, file)| {
        let signed = signed(file);
        // Without a signature, the document timestamps are what the pages are
        // judged against --- and only when the flag lets them be.
        let (counts, follows) = if signed {
            (true, after.get(at))
        } else {
            (
                stamped.is_some() && !file.signatures.is_empty(),
                stamped.and_then(|stamped| stamped.get(at)),
            )
        };
        file.error.is_none()
            && file.signatures_complete
            && counts
            && file.signatures.iter().all(passes_strict)
            && follows.is_none_or(|after| *after == After::Unchanged)
    });
    report::Verified {
        schema: SCHEMA,
        command: "verify".into(),
        strict_passed,
        files,
    }
}

/// Whether a document holds a signature: a document timestamp is not one,
/// since it names nobody.
fn signed(file: &report::File) -> bool {
    file.signatures.iter().any(|s| !s.document_timestamp)
}

/// What `verify` says on stderr of each document: why one could not be read,
/// or that its list of signatures may be cut, one line each.
#[must_use]
pub fn file_complaints(program: &str, report: &report::Verified) -> Vec<String> {
    report
        .files
        .iter()
        .filter_map(|file| match &file.error {
            Some(error) => Some(format!("{program}: {}", error.message)),
            None if !file.signatures_complete => {
                Some(format!("{program}: {}", incomplete_sentence(&file.path)))
            }
            None => None,
        })
        .collect()
}

fn run_verify(
    env: &Env<'_>,
    verify: &Verify,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<Exit, Failure> {
    let (files, followed): (Vec<report::File>, Vec<Followed>) = verify
        .files
        .iter()
        .map(|p| verify_one(env, p, verify.fetch_roots))
        .unzip();
    let after: Vec<After> = followed.iter().map(|f| f.signature).collect();
    let stamped: Vec<After> = followed.iter().map(|f| f.timestamp).collect();
    let stamped = verify.accept_timestamps.then_some(stamped.as_slice());
    let report = verified_with(files, &after, stamped);
    for line in file_complaints(&env.program, &report) {
        say(err, &line);
    }
    if !verify.fetch_roots && report_may_be_missing_a_root(&report) {
        say(
            err,
            &format!(
                "{}: Windows may not have fetched a root yet: --fetch-roots lets it, which \
                 contacts Microsoft and sends nothing of the document",
                env.program
            ),
        );
    }
    if verify.json {
        json(out, &report);
    } else {
        say(out, &verify_text_with(&report, &after, stamped));
    }
    Ok(verify_exit(&report, verify.strict))
}

/// Whether a report holds an answer that may only be waiting for a root:
/// [`crate::trust::Trust::root_may_be_missing`], over the report's words for it.
fn report_may_be_missing_a_root(report: &report::Verified) -> bool {
    let waiting = |trust: &report::TrustReport| {
        crate::trust::Trust {
            standing: trust.standing,
            why: trust.why,
            store: trust.store,
            attested_at: String::new(),
        }
        .root_may_be_missing()
    };
    report
        .files
        .iter()
        .flat_map(|file| &file.signatures)
        .any(|signature| {
            let stamped = signature.timestamp.as_ref().and_then(|t| t.trust.as_ref());
            signature.trust.iter().chain(stamped).any(waiting)
        })
}

/// `verify` without `--json`, with nothing known to follow any document's
/// last signature.
#[must_use]
pub fn verify_text(report: &report::Verified) -> String {
    verify_text_after(report, &[])
}

/// `verify` without `--json`: each document's signatures, and under them what
/// follows the last one when that is more than signing appends
/// ([`after_text`]). `after` answers for the report's files in order.
#[must_use]
pub fn verify_text_after(report: &report::Verified, after: &[After]) -> String {
    verify_text_with(report, after, None)
}

/// [`verify_text_after`], with `stamped` as [`verified_with`] takes it: under
/// a document with no signature, what follows its first document timestamp.
#[must_use]
pub fn verify_text_with(
    report: &report::Verified,
    after: &[After],
    stamped: Option<&[After]>,
) -> String {
    let mut lines = Vec::new();
    for (at, file) in report.files.iter().enumerate() {
        if file.error.is_some() {
            lines.push(format!("{}: could not be read (see above)", file.path));
            continue;
        }
        lines.push(format!("{}: {}", file.path, counted(&file.signatures)));
        if !file.signatures_complete {
            lines.push(
                "  Not every signature field could be read: the list may not be complete".into(),
            );
        }
        for signature in &file.signatures {
            lines.push(signature_text(signature));
        }
        let signed = signed(file);
        match stamped.filter(|_| !signed && !file.signatures.is_empty()) {
            Some(stamped) => lines.extend(stamped.get(at).copied().and_then(after_timestamp_text)),
            None => lines.extend(after.get(at).copied().and_then(after_text)),
        }
    }
    lines.join("\n")
}

/// How many signatures and how many document timestamps, counted apart: a
/// document timestamp is a signature field in the file and nobody's signature,
/// so "2 signatures" over one of each says a second party signed.
/// `properties.ts`'s `countedSignatures` is the dialog's half.
#[must_use]
pub(crate) fn counted(signatures: &[report::Signature]) -> String {
    let stamps = signatures.iter().filter(|s| s.document_timestamp).count();
    let signed = match signatures.len() - stamps {
        0 => "no signatures".to_string(),
        1 => "1 signature".to_string(),
        n => format!("{n} signatures"),
    };
    match stamps {
        0 => signed,
        1 => format!("{signed} and 1 document timestamp"),
        n => format!("{signed} and {n} document timestamps"),
    }
}

pub(crate) fn signature_text(signature: &report::Signature) -> String {
    signature_rows(signature)
        .iter()
        .map(|row| one_line(row))
        .collect::<Vec<_>>()
        .join("\n")
}

/// `text` kept to one line: every line break a terminal or a reader honours is
/// replaced by U+FFFD. A field's name and a certificate's are the document's to
/// choose, and with a line break in one it could print rows that read as tpdf's own,
/// `Trust:` among them. [`super::printable`] keeps `\n`, for output that is many
/// lines by nature. `comments` keeps an author and a body to one line by it
/// too.
pub(crate) fn one_line(text: &str) -> String {
    text.replace(['\n', '\r', '\u{85}', '\u{2028}', '\u{2029}'], "\u{fffd}")
}

/// [`signature_text`], a row at a time.
fn signature_rows(signature: &report::Signature) -> Vec<String> {
    // A document timestamp's own certificate is its authority's, so its rows
    // are the authority's rows and the token's copies below are not repeated.
    let document = signature.document_timestamp;
    let authority = |name: &str| {
        if document {
            format!("Authority {}", name.to_lowercase())
        } else {
            name.to_string()
        }
    };
    let who = if signature.signer.is_empty() {
        "signing certificate could not be identified".to_string()
    } else {
        format!(
            "certificate issued to {} by {}",
            signature.signer, signature.issuer
        )
    };
    let mut lines = vec![if document {
        format!("  Document timestamp {} --- {who}", signature.field)
    } else {
        format!("  {} --- {who}", signature.field)
    }];
    if !signature.claimed_time.is_empty() {
        lines.push(format!("    Date given: {}", signature.claimed_time));
    }
    lines.push(format!("    Integrity: {}", signature.integrity.sentence));
    // Under Integrity, whose sentence says something was appended: this row
    // says what.
    if let Some(appendix) = &signature.appendix {
        lines.push(format!("    Appended: {}", appendix.sentence));
    }
    // What the signature says may follow it, beside what did.
    if let Some(lock) = lock_sentence(signature.lock) {
        lines.push(format!("    Lock: {lock}"));
    }
    if let Some(trust) = &signature.trust {
        let name = if document {
            "Timestamp authority"
        } else {
            "Trust"
        };
        lines.push(format!("    {name}: {}", trust.sentence));
    }
    if let Some(revocation) = &signature.revocation {
        lines.push(format!(
            "    {}: {}",
            authority("Revocation"),
            revocation.sentence
        ));
    }
    if let Some(chain) = signature
        .revocation_chain
        .as_ref()
        .filter(|c| chain_shown(c))
    {
        lines.push(format!(
            "    {}: {}",
            authority("Chain revocation"),
            chain.sentence
        ));
    }
    if let Some(stamp) = &signature.timestamp {
        lines.push(format!("    Timestamped: {}", stamp.integrity.sentence));
        if document {
            return lines;
        }
        if let Some(trust) = &stamp.trust {
            lines.push(format!("    Timestamp authority: {}", trust.sentence));
        }
        if let Some(revocation) = &stamp.revocation {
            lines.push(format!("    Authority revocation: {}", revocation.sentence));
        }
        if let Some(chain) = stamp.revocation_chain.as_ref().filter(|c| chain_shown(c)) {
            lines.push(format!(
                "    Authority chain revocation: {}",
                chain.sentence
            ));
        }
    }
    if let Some(level) = &signature.pades {
        lines.push(format!("    PAdES level: {level}"));
    }
    lines
}
