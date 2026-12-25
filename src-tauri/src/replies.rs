//! One serialised sample of every named reply payload, committed as JSON.
//!
//! `src/lib/ipc.test.ts` diffs the command *names* between `generate_handler!`
//! and `ipc.ts`'s `Commands` map, and stops there on purpose: a name is a
//! string a machine can compare, and a shape is a type on one side of a boundary
//! TypeScript cannot see across. What it could not answer is whether the mirror
//! still describes the reply --- which is the drift `ipc.ts`'s own header
//! records, four hand-written copies of `DocumentInfo` of which two had already
//! stopped listing the same fields.
//!
//! These files close that. Rust writes the bytes it would actually send, this
//! module pins them, and `src/lib/replyshapes.test.ts` reads the same files and
//! checks them against the TypeScript mirror. Neither side is generated from the
//! other, so the two can disagree, and a disagreement is what the JSON in the
//! middle makes visible: a renamed Rust field changes the sample, and the sample
//! no longer satisfies the mirror.
//!
//! **What a sample is chosen to be.** Not `T::default()`, which is the cheap
//! route and weaker than it looks: it pins field names and JSON types and
//! nothing else. Every `Option` here is `Some` at least once, because
//! `skip_serializing_if` means a `None` writes no key at all and a mirror can
//! then be wrong about a field the sample never mentions; every `Vec` is
//! non-empty for the same reason; and where a nested enum has several arms, the
//! containing list carries more than one so an arm the mirror omits is in the
//! bytes rather than in nobody's sample.
//!
//! **Regenerate with `TPDF_REPLIES=write cargo test --lib
//! replies::tests::every_named_reply_payload_serialises_to_its_committed_sample`**, which rewrites the files from the
//! samples below and is the only supported way to change them --- editing one by
//! hand states what Rust sends without asking Rust.
//!
//! The directory is compared as a **set**, both ways. A type with no file fails,
//! which is what makes a new payload visible instead of silently uncovered; a
//! file with no type fails too, which is what a removed payload leaves behind.

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::{annots, docinfo, docmodel, edits, encoding, findreplace, links, outline, redact};
use crate::{render, save};
use crate::{search, session, structure, text, xmp};

/// Where the committed samples live.
fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("testdata")
        .join("replies")
}

/// A comment, with every optional field carrying a value.
fn comment_full() -> annots::Comment {
    annots::Comment {
        styles: vec![],
        id: 12,
        page: 0,
        kind: annots::Kind::Text,
        author: "A. Reader".into(),
        body: "the first note".into(),
        body_clipped: true,
        locked: true,
        contents_locked: true,
        subject: "a subject".into(),
        date: Some("2026-01-02T03:04:05Z".into()),
        rect: [10.0, 20.0, 110.0, 60.0],
        quads: vec![10.0, 20.0, 110.0, 20.0, 10.0, 60.0, 110.0, 60.0],
        reply_to: Some(11),
        hidden: false,
        color: Some([1.0, 0.9, 0.2]),
        object: Some((7, 0)),
    }
}

/// The same shape with every optional field empty, so both spellings are pinned.
fn comment_bare() -> annots::Comment {
    annots::Comment {
        styles: vec![],
        id: 13,
        page: 1,
        kind: annots::Kind::Highlight,
        author: String::new(),
        body: "the second note".into(),
        body_clipped: false,
        locked: false,
        contents_locked: false,
        subject: String::new(),
        date: None,
        rect: [0.0, 0.0, 1.0, 1.0],
        quads: Vec::new(),
        reply_to: None,
        hidden: true,
        color: None,
        object: None,
    }
}

/// A certificate with both of its optional lists present.
fn certificate() -> docinfo::Certificate {
    docinfo::Certificate {
        subject: "CN=A. Signer,O=Example".into(),
        subject_cn: "A. Signer".into(),
        issuer: "CN=Example CA,O=Example".into(),
        issuer_cn: "Example CA".into(),
        sha256: "ab".repeat(32),
        serial: "0a0b0c".into(),
        // Both in the past, and deliberately: `scripts/check_dates.py` reads
        // any `20dd-dd-dd` in a tracked file as a claim about when something
        // was measured, and a sample is not the place to argue with it. The
        // `T` after the day happens to keep these out of its regex today, which
        // is not a property to depend on.
        from: "2025-01-01T00:00:00Z".into(),
        until: "2026-01-01T00:00:00Z".into(),
        self_issued: false,
        chain: 2,
        matched_signer: true,
        key_usage: Some(vec!["digitalSignature".into()]),
        extended_usage: Some(vec!["1.2.840.113583.1.1.5".into()]),
        authority: Some(false),
        extensions_unread: 1,
    }
}

/// Every named payload a `#[tauri::command]` answers with, as it goes on the wire.
///
/// Keyed by the Rust type's own name, which is also the file's stem and the name
/// `src/lib/replyshapes.test.ts` reads them back under.
/// A revocation answer with every key set: `revoked`, from a list, with a
/// reason and after an attested moment --- a shape, so the mirror's every
/// field carries a value, not a pairing the backend is claimed to produce.
fn revocation_sample() -> crate::revocation::Revocation {
    crate::revocation::Revocation {
        standing: crate::revocation::Status::Revoked,
        why: Some(crate::revocation::Gap::Stale),
        source: Some(crate::revocation::Source::Crl),
        issued: "2026-01-03 00:00:00 UTC".into(),
        next: "2026-01-10 00:00:00 UTC".into(),
        revoked: "2026-01-02 12:00:00 UTC".into(),
        reason: Some(crate::revocation::Reason::KeyCompromise),
        basis: crate::revocation::Basis::Attested,
        moment: "2026-01-02 03:04:06 UTC".into(),
        after_moment: true,
    }
}

/// A chain with every key set: two certificates, the second deciding, the
/// walk ended short of a root and a certificate past the bound --- a shape, as
/// [`revocation_sample`] is.
fn chain_sample() -> crate::revocation::chain::Chain {
    crate::revocation::chain::Chain {
        certificates: vec![
            crate::revocation::chain::Judged {
                subject: "CN=A. Signer".into(),
                subject_cn: "A. Signer".into(),
                serial: "05".into(),
                revocation: revocation_sample(),
            },
            crate::revocation::chain::Judged {
                subject: "CN=An Issuing CA".into(),
                subject_cn: "An Issuing CA".into(),
                serial: "07".into(),
                revocation: revocation_sample(),
            },
        ],
        standing: crate::revocation::Status::Revoked,
        after_moment: true,
        decided_by: Some(1),
        dropped: 1,
        end: crate::revocation::chain::End::NoIssuer,
    }
}

fn samples() -> BTreeMap<&'static str, String> {
    let mut out: BTreeMap<&'static str, String> = BTreeMap::new();
    let mut put = |name: &'static str, value: &dyn erased::Sample| {
        out.insert(name, value.pretty());
    };

    put(
        "DocumentInfo",
        &render::DocumentInfo {
            id: 1,
            pages: vec![
                render::PageSize {
                    width_pt: 595.0,
                    height_pt: 842.0,
                },
                render::PageSize {
                    width_pt: 612.0,
                    height_pt: 792.0,
                },
            ],
            page_count: 2,
            lazy_geometry: false,
            open_ms: 12.5,
            at_ms: 340.25,
        },
    );

    put(
        "CropGeometry",
        &render::CropGeometry {
            width_pt: 300.0,
            height_pt: 400.0,
            left: 20.0,
            top: 30.0,
        },
    );

    put(
        "Comments",
        &annots::Comments {
            items: vec![comment_full(), comment_bare()],
            limits: annots::Limits {
                crowded_pages: 1,
                over_budget: true,
                bodies_clipped: 2,
                unknown_kinds: 3,
                unreadable: 4,
                cycles: 5,
                pages_missed: 6,
            },
            scan_ms: 1.5,
        },
    );

    put(
        "Properties",
        &docinfo::Properties {
            version: "1.7".into(),
            bytes: 123_456,
            pages: 2,
            revisions: 3,
            fields: vec![docinfo::Field {
                name: "Title".into(),
                value: "A document".into(),
                standard: true,
            }],
            encryption: Some(docinfo::Encryption {
                method: "AESV3".into(),
                revision: 6,
                opened_without_password: false,
                permissions: vec![
                    docinfo::Permission {
                        what: "print".into(),
                        allowed: true,
                    },
                    docinfo::Permission {
                        what: "copy".into(),
                        allowed: false,
                    },
                ],
            }),
            signatures: vec![docinfo::Signature {
                field: "Signature1".into(),
                signed: true,
                handler: "Adobe.PPKLite".into(),
                kind: "ETSI.CAdES.detached".into(),
                name: "A. Signer".into(),
                reason: "I approve".into(),
                location: "Hamburg".into(),
                when: "2026-01-02T03:04:05Z".into(),
                covers_whole_file: false,
                starts_at_zero: true,
                covered_bytes: 100_000,
                range_valid: true,
                appended_bytes: 23_456,
                appendix: Some(docinfo::Appendix {
                    added: 4,
                    replaced: 1,
                    removed: 0,
                    kinds: vec!["/Annot".into()],
                    catalog_gained: vec!["/AcroForm".into()],
                    pages_touched: 1,
                    pages_listing: vec![docinfo::PageListing {
                        page: 1,
                        timestamp: true,
                    }],
                    unread: false,
                }),
                certification: 1,
                lock: 1,
                certificate: Some(certificate()),
                // Every key set, for the reason the verdict below is: a
                // `None` writes a `null` the mirror cannot tell from a typo.
                timestamp: Some(docinfo::Timestamp {
                    when: "2026-01-02T03:04:06Z".into(),
                    authority: Some(certificate()),
                    integrity: Some(crate::integrity::Integrity {
                        verdict: crate::integrity::Verdict::Unchecked,
                        why: Some(crate::integrity::Why::Binding),
                        digest: "SHA-256".into(),
                        method: "ECDSA P-256".into(),
                    }),
                    trust: Some(crate::trust::Trust {
                        standing: crate::trust::Standing::Untrusted,
                        why: Some(crate::trust::Doubt::Timestamping),
                        store: Some(crate::trust::Store::Mac),
                        attested_at: String::new(),
                    }),
                    attested: true,
                    revocation: Some(revocation_sample()),
                    revocation_chain: Some(chain_sample()),
                }),
                // `Unchecked` with a reason, so the sample carries every key the
                // mirror has --- `why` is `null` on every other verdict, and a
                // `null` sample cannot tell the mirror's enum from a typo.
                integrity: Some(crate::integrity::Integrity {
                    verdict: crate::integrity::Verdict::Unchecked,
                    why: Some(crate::integrity::Why::Budget),
                    digest: "SHA-256".into(),
                    method: "ECDSA P-256".into(),
                }),
                // A shape, not a document: the backend never pairs a standing
                // with an unchecked verdict. `Untrusted` with a reason and a
                // store, so every key the mirror has carries a value.
                trust: Some(crate::trust::Trust {
                    standing: crate::trust::Standing::Untrusted,
                    why: Some(crate::trust::Doubt::Root),
                    store: Some(crate::trust::Store::Mac),
                    attested_at: "2026-01-02 03:04:06 UTC".into(),
                }),
                revocation: Some(revocation_sample()),
                revocation_chain: Some(chain_sample()),
                pades: Some(crate::pades::Level::Lta),
            }],
            import_refusal: None,
            tagged: Some(true),
            language: "en-GB".into(),
            attachments: Some(2),
            embedded: vec![
                crate::attachments::Embedded {
                    name: "orders.csv".into(),
                    description: "the order lines".into(),
                    size: Some(1200),
                },
                crate::attachments::Embedded {
                    name: "invoice.xml".into(),
                    description: String::new(),
                    size: None,
                },
            ],
            xmp: Some(xmp::Xmp {
                bytes: 2048,
                conformance: vec!["PDF/A-2b".into()],
                unread: false,
            }),
            limits: docinfo::Limits {
                locked: false,
                fields_dropped: 1,
                values_clipped: 2,
                timestamps_unread: 3,
                signatures_dropped: 4,
                unreadable: 5,
                certificates_unread: 6,
                revocation_unread: 7,
                revocation_dropped: 8,
            },
            scan_ms: 11.75,
        },
    );

    put(
        "Image",
        &crate::signature::Image {
            width: 1,
            height: 1,
            rgba: vec![0, 20, 30, 255],
        },
    );
    put(
        "PageRuns",
        &crate::textedit::PageRuns {
            // The sample is an inserted page's, so the mirror has to carry the
            // file: a sample with no `source` would let the key sets agree
            // while the one key an imported page adds went unmirrored.
            source: Some(1),
            font_retry: None,
            preview: Some(crate::textedit::Preview {
                png: vec![137, 80, 78, 71],
                font: "Noto Sans".into(),
                rect: [40., 48., 120., 63.],
                extent: [40., 48., 180., 63.],
                lines: 1,
                wants: None,
                installed: None,
            }),
            page: 0,
            revision: vec![1; 32],
            runs: vec![crate::textedit::Run {
                operator: 3,
                text: "ACME text".into(),
                font: "F1".into(),
                size: 12.0,
                matrix: [1.0, 0.0, 0.0, 1.0, 40.0, 180.0],
                advance: 60.0,
                display_rect: [40.0, 48.0, 100.0, 63.0],
                minimum_height: None,
            }],
        },
    );
    put("Form", &{
        let text = crate::forms::Widget {
            unit: 1.0,
            object: (12, 0),
            widget: (13, 0),
            page: 0,
            rect: [10.0, 20.0, 110.0, 40.0],
            display_rect: [10.0, 20.0, 110.0, 40.0],
            name: "ACME.answer".into(),
            value: crate::forms::Value::Text("answer".into()),
            control: crate::forms::Control::Text,
            multiline: false,
            max_length: Some(20),
            reason: Some("Read-only".into()),
            hidden: false,
            tooltip: "Your answer".into(),
            required: false,
            read_only: true,
            align: crate::forms::Align::Left,
            text_size: Some(10.0),
            default_value: String::new(),
            turns: 0,
        };
        let mut radio = text.clone();
        radio.value = crate::forms::Value::Selection(vec![1]);
        radio.control = crate::forms::Control::Radio {
            index: 0,
            states: vec![b"One".to_vec(), b"Two".to_vec()],
            exports: None,
            unison: false,
            no_toggle_off: true,
        };
        let mut choice = text.clone();
        choice.value = crate::forms::Value::Selection(vec![0]);
        choice.control = crate::forms::Control::Choice {
            options: vec![crate::forms::Choice {
                export: "VALUE".into(),
                label: "Visible label".into(),
            }],
            combo: false,
            editable: false,
            multiple: true,
        };
        crate::forms::Form {
            widgets: vec![text, radio, choice],
        }
    });

    put(
        "EditState",
        &edits::EditState {
            text_edits: vec![crate::textedit::Edit::opened(crate::textedit::Change {
                layout: Some(crate::textedit::Layout {
                    width: 120.,
                    height: 30.,
                    size: 12.,
                    wrap: true,
                    font: crate::textedit::EditFont::Auto,
                    grow: false,
                    installed: None,
                }),
                page: 0,
                revision: vec![1; 32],
                operator: 3,
                original: "ACME original".into(),
                replacement: "ACME edit".into(),
            })],
            forms: vec![crate::forms::Change {
                object: (12, 0),
                value: crate::forms::Value::Text("ACME answer".into()),
            }],
            pages: vec![
                edits::PageView {
                    id: 1,
                    source: docmodel::PageSource::Baseline(0),
                    turns: 1,
                    crop: Some([10.0, 20.0, 300.0, 400.0]),
                },
                edits::PageView {
                    id: 2,
                    source: docmodel::PageSource::Blank(docmodel::Size {
                        width: 595.0,
                        height: 842.0,
                    }),
                    turns: 0,
                    crop: None,
                },
                edits::PageView {
                    id: 3,
                    source: docmodel::PageSource::Imported {
                        source: docmodel::SourceId::from_raw(1),
                        page: 4,
                    },
                    turns: 0,
                    crop: None,
                },
            ],
            can_undo: true,
            can_redo: false,
            marks: vec![
                edits::MarkView {
                    text_unit: None,
                    styles: vec![],
                    is_reply: false,
                    id: 3,
                    kind: docmodel::MarkKind::Highlight,
                    page: 1,
                    quads: vec![10.0, 20.0, 110.0, 20.0, 10.0, 60.0, 110.0, 60.0],
                    strokes: Vec::new(),
                    stamp: None,
                    field: None,
                    image: None,
                    picture: None,
                    color: [1.0, 0.9, 0.2],
                    width: 1.0,
                    note: "a note on the mark".into(),
                    lines: vec!["the line under it".into()],
                },
                edits::MarkView {
                    text_unit: None,
                    styles: vec![],
                    is_reply: false,
                    id: 4,
                    kind: docmodel::MarkKind::Stamp,
                    page: 2,
                    quads: vec![0.0, 0.0, 100.0, 40.0],
                    strokes: vec![vec![1.0, 2.0, 3.0, 4.0]],
                    stamp: Some(docmodel::StampName::Draft),
                    field: None,
                    image: None,
                    picture: None,
                    color: [0.8, 0.1, 0.1],
                    width: 2.5,
                    note: String::new(),
                    lines: Vec::new(),
                },
                edits::MarkView {
                    text_unit: None,
                    styles: vec![],
                    is_reply: false,
                    id: 6,
                    kind: docmodel::MarkKind::Signature,
                    page: 2,
                    quads: vec![10.0, 20.0, 110.0, 70.0],
                    strokes: Vec::new(),
                    stamp: None,
                    field: None,
                    image: Some(std::sync::Arc::new(crate::signature::Image {
                        width: 2,
                        height: 1,
                        rgba: vec![10, 20, 30, 255, 40, 50, 60, 128],
                    })),
                    picture: None,
                    color: [0.0; 3],
                    width: 1.0,
                    note: String::new(),
                    lines: Vec::new(),
                },
                edits::MarkView {
                    text_unit: None,
                    styles: vec![],
                    is_reply: false,
                    id: 7,
                    kind: docmodel::MarkKind::Picture,
                    page: 2,
                    quads: vec![10.0, 80.0, 210.0, 230.0],
                    strokes: Vec::new(),
                    stamp: None,
                    field: None,
                    image: None,
                    picture: Some(edits::PictureSize {
                        width: 400,
                        height: 300,
                    }),
                    color: [0.0; 3],
                    width: 1.0,
                    note: String::new(),
                    lines: Vec::new(),
                },
            ],
            redactions: vec![edits::RedactionView {
                id: 5,
                page: 1,
                area: [1.0, 2.0, 3.0, 4.0],
            }],
            notes: vec![edits::NoteEditView {
                styles: vec![],
                object: (9, 0),
                page: 1,
                body: "the rewritten body".into(),
                made: "2026-01-02T03:04:05Z".into(),
                shown: Some("2026-01-02T03:04:05Z".into()),
            }],
            discards: vec![edits::DiscardView {
                object: (10, 0),
                page: 2,
            }],
            fields: vec![edits::FieldEditView {
                value: Some("Cash".into()),
                object: (14, 0),
                page: 1,
                rect: Some([10.0, 20.0, 110.0, 40.0]),
                name: Some("Name".into()),
                removed: false,
                props: crate::formedit::Props {
                    tooltip: Some("Your answer".into()),
                    required: Some(true),
                    read_only: Some(false),
                    max_length: Some(20),
                    align: Some(crate::forms::Align::Center),
                    options: Some(vec!["Red".into(), "Green".into()]),
                    text_size: Some(10.0),
                    default_value: Some("Ada".into()),
                },
            }],
            dirty: true,
            tab_order: true,
            sources: vec![edits::SourceView { source: 1, doc: 12 }],
        },
    );

    // The state is `EditState`'s own sample above; here it is the smallest one
    // the model gives.
    put("Replaced", &{
        let model = edits::Edits::default();
        model.open(1, 1, None);
        findreplace::Replaced {
            state: model.state(1).expect("a document just opened"),
            replaced: 3,
            kept: vec![findreplace::Kept {
                count: 2,
                reason: "it is not in text that can be edited".into(),
            }],
        }
    });

    put(
        "PreparedImport",
        &edits::PreparedImport {
            pending: 3,
            pages: 12,
            name: "report.pdf".into(),
        },
    );

    put(
        "PageMapping",
        &encoding::PageMapping {
            composite: 3,
            guessing: 1,
            truncated: true,
        },
    );

    put(
        "Links",
        &links::Links {
            items: vec![
                links::Link {
                    quads: vec![[[10.0, 20.0], [110.0, 20.0], [110.0, 60.0], [10.0, 60.0]]],
                    id: 1,
                    page: 0,
                    rect: [10.0, 20.0, 110.0, 60.0],
                    target: outline::Target::Page {
                        page: 2,
                        top_pt: Some(700.0),
                        other_edges: Some(outline::DestinationEdges {
                            left: Some(10.0),
                            right: Some(80.0),
                            bottom: Some(730.0),
                            width: 612.0,
                            height: 792.0,
                        }),
                    },
                },
                links::Link {
                    quads: Vec::new(),
                    id: 2,
                    page: 0,
                    rect: [0.0, 0.0, 10.0, 10.0],
                    target: outline::Target::Broken,
                },
                links::Link {
                    quads: Vec::new(),
                    id: 3,
                    page: 1,
                    rect: [0.0, 0.0, 10.0, 10.0],
                    target: outline::Target::Refused {
                        action: "Launch".into(),
                    },
                },
                links::Link {
                    quads: Vec::new(),
                    id: 4,
                    page: 1,
                    rect: [0.0, 0.0, 10.0, 10.0],
                    target: outline::Target::None,
                },
                // The fifth arm, and the sample carries it for the reason the
                // header gives: an arm no sample mentions is one the mirror can
                // be wrong about indefinitely.
                links::Link {
                    quads: Vec::new(),
                    id: 5,
                    page: 1,
                    rect: [0.0, 0.0, 10.0, 10.0],
                    target: outline::Target::Web {
                        token: 0,
                        host: "example.com".into(),
                        rest: "/spec#section-4".into(),
                    },
                },
            ],
            limits: links::Limits {
                crowded_pages: 1,
                over_budget: true,
                unreadable: 2,
                unresolved_names: 3,
                pages_missed: 4,
            },
            scan_ms: 2.25,
            // Non-empty, so the key is in the bytes and `UNMIRRORED`'s entry
            // for it names a field that is really sent. What the *frontend*
            // receives is empty, because `document_links` drains it --- see
            // `webopen::Registry::adopt`, which is where that guarantee lives
            // rather than here.
            urls: vec!["https://example.com/spec#section-4".into()],
        },
    );

    put(
        "Outline",
        &outline::Outline {
            items: vec![outline::OutlineItem {
                title: "Chapter one".into(),
                open: true,
                target: outline::Target::Page {
                    other_edges: None,
                    page: 0,
                    top_pt: None,
                },
                children: vec![
                    outline::OutlineItem {
                        title: "A section".into(),
                        open: false,
                        target: outline::Target::Broken,
                        children: Vec::new(),
                    },
                    // A web entry here too: the outline's `Target` is the same
                    // type as a link's, and a sample that exercised the arm on
                    // one side only would leave the other's mirror untested.
                    outline::OutlineItem {
                        title: "Further reading".into(),
                        open: false,
                        target: outline::Target::Web {
                            token: 0,
                            host: "example.org".into(),
                            rest: "/further".into(),
                        },
                        children: Vec::new(),
                    },
                ],
            }],
            total: 3,
            limits: outline::Limits {
                cycles: 1,
                too_deep: 2,
                over_budget: true,
                titles_clipped: 3,
            },
            walk_ms: 0.75,
            // Non-empty for `Links::urls`'s reason, and its own list: the two
            // scans number their tokens independently.
            urls: vec!["https://example.org/further".into()],
            // Non-empty, so the key is in the bytes the mirror is held to; one
            // entry empty, which is a page the document gives no label.
            page_labels: vec!["i".into(), "".into(), "x".repeat(32)],
            clipped_labels: vec![2],
        },
    );

    let applied = redact::Applied {
        regions: 2,
        shows: 5,
        changed: true,
        verified: false,
        why: vec!["one object could not be read".into()],
        notes: Vec::new(),
        kinds: vec![redact::ReasonKind::Unchecked],
    };
    put("Applied", &applied);
    put(
        "InPlaceRedaction",
        &crate::commands::redact::InPlaceRedaction {
            applied,
            digest: std::array::from_fn(|i| i as u8),
        },
    );

    put(
        "RegionPlan",
        &redact::RegionPlan {
            lines: String::new(),
            kept_spans: Vec::new(),
            show_cuts: Vec::new(),
            form_paths: redact::FormPaths {
                whole: vec![(4, 0)],
                cuts: vec![(4, 2)],
                objects: vec![(4, 3)],
            },
            shared: vec![redact::Unhandled {
                at: 3,
                kind: "image".to_string(),
                drawn: Some(4),
            }],
            shows: vec![1, 2],
            text_objects: 2,
            images: vec![3],
            image_objects: 1,
            paths: Vec::new(),
            path_objects: 0,
            cuts: Vec::new(),
            form_shows: vec![(4, 5)],
            form_images: vec![(4, 1)],
            form_image_objects: vec![(4, 2)],
            form_text_objects: vec![(4, 6)],
            area: [10.0, 20.0, 110.0, 60.0],
            taking: "the quick brown fox".into(),
            unhandled: vec![redact::Unhandled {
                at: 7,
                kind: "Type3".into(),
                drawn: Some(3),
            }],
        },
    );

    put("Copied", &save::Copied { changed: true });
    put(
        "GraphicFound",
        &crate::graphic::GraphicFound {
            objects: 1,
            original: Some("jpg".to_owned()),
            no_svg: Some("it holds text, which the SVG cannot draw yet; save it as PNG".to_owned()),
            width: 157,
            height: 51,
            extension: "jpg".to_owned(),
            object: Some(3),
            rect: Some([12.5, 40.0, 220.0, 95.5]),
        },
    );

    put(
        "Forward",
        &crate::synctex::Forward {
            page: 2,
            line: 8,
            boxes: vec![crate::synctex::Rect {
                x: 133.77,
                top: 127.85,
                width: 343.71,
                height: 8.86,
            }],
        },
    );

    put(
        "QueuedOpening",
        &crate::launch::QueuedOpening {
            request: 5,
            opening: crate::launch::Opening {
                path: PathBuf::from("/tmp/a.pdf"),
                place: crate::launch::Place {
                    page: Some("12".into()),
                    zoom: Some("fit-width".into()),
                    forward: Some("/tmp/chapter.tex:3".into()),
                },
            },
        },
    );

    put("Made", &save::Made { pages: 3 });

    put(
        "Comparison",
        &crate::compare::Comparison {
            left_words: 9,
            right_words: 16,
            removed_words: 1,
            added_words: 1,
            changes: vec![crate::compare::Change {
                kind: crate::compare::Kind::Replaced,
                left: vec![crate::compare::Span {
                    page: 0,
                    start: 12,
                    end: 14,
                }],
                right: vec![crate::compare::Span {
                    page: 0,
                    start: 12,
                    end: 14,
                }],
                left_at: crate::compare::Place { page: 0, index: 12 },
                right_at: crate::compare::Place { page: 0, index: 12 },
                removed: "30".into(),
                added: "45".into(),
                before: "Payment is due within".into(),
                after: "days of the invoice".into(),
            }],
            total_changes: 1,
            unaligned: 0,
            left_unread: 0,
            right_unread: 7,
            left_without_words: vec![1],
            right_without_words: Vec::new(),
        },
    );

    put(
        "CompressionSize",
        &crate::commands::compress::CompressionSize {
            bytes_before: 8_412_330,
            bytes_after: 1_902_118,
        },
    );
    put(
        "Shrinkage",
        &crate::commands::compress::Shrinkage {
            bytes_before: 8_412_330,
            bytes_after: 1_902_118,
            pictures: 14,
            pictures_changed: 9,
            sample: Some(crate::commands::compress::SampleView {
                width: 320,
                height: 320,
                before: "data:image/png;base64,iVBORw0KGgo=".into(),
                after: "data:image/png;base64,iVBORw0KGgp=".into(),
                page: 3,
                zoom_percent: 200,
                dpi_before: 520,
                dpi_after: 150,
            }),
        },
    );

    put(
        "Recognised",
        &crate::commands::ocr::Recognised {
            pages: vec![crate::commands::ocr::LayerPage { page: 1, words: 40 }],
            already_text: vec![2],
            nothing_read: vec![3],
            refused: vec![5],
            too_large: vec![4],
            engine: "vision (26A428)".into(),
            language_unavailable: Some("de-DE".into()),
        },
    );

    put(
        "Setup",
        &crate::commands::print::Setup {
            printers: vec!["Brother".into(), "Microsoft Print to PDF".into()],
            device: crate::print_layout::Device {
                printer: "Brother".into(),
                papers: vec![crate::print_layout::PaperChoice {
                    id: 9,
                    name: "A4".into(),
                }],
                paper: 9,
                landscape: false,
                copies: 1,
                most_copies: 999,
                two_sided: Some(crate::print_layout::TwoSided::Long),
                colour: Some(true),
            },
            paper: crate::print_layout::Paper {
                width: 595.0,
                height: 842.0,
                left: 12.0,
                top: 12.0,
                printable_width: 571.0,
                printable_height: 818.0,
            },
            sheets: vec![vec![crate::print_layout::Placement {
                page: 0,
                x: 0.0,
                y: 0.0,
                width: 571.0,
                height: 818.0,
                turned: true,
            }]],
        },
    );

    put(
        "HiddenText",
        &crate::commands::hidden::HiddenText::of(
            crate::hidden::survey::Survey {
                found: vec![crate::hidden::survey::Passage {
                    page: 2,
                    text: "Jane Example".into(),
                    rect: [100.25, 103.5, 175.5, 114.25],
                    characters: 11,
                    off_page: true,
                }],
                compared: 1200,
                unjudged: 40,
                without_text: vec![3],
                not_compared: vec![9],
                selected: 9,
            },
            true,
        ),
    );

    put(
        "ToolState",
        &crate::clitool::ToolState {
            installed: true,
            occupied: true,
        },
    );

    // Two of `Owner`'s three arms, one per slot; `Nobody` carries no field.
    put(
        "Handlers",
        &crate::explorer::Handlers {
            thumbnail: crate::explorer::Owner::Tpdf,
            preview: crate::explorer::Owner::Other {
                name: "PDF Preview Handler".into(),
            },
        },
    );

    put(
        "Offered",
        &crate::commands::ocr::Offered {
            languages: vec!["en-US".into(), "de-DE".into()],
            installable: true,
        },
    );

    put(
        "Choices",
        &crate::sign_cms::Choices {
            usable: vec![crate::sign_cms::Choice {
                id: "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08".into(),
                subject: "A. Signer".into(),
                issuer: "Example CA".into(),
                // In the past, for `scripts/check_dates.py`'s reason (see `certificate`).
                expires: "2026-01-01 00:00:00 UTC".into(),
                method: "ECDSA P-256".into(),
            }],
            skipped: vec![crate::sign_cms::Skipped {
                subject: "Old Signer".into(),
                why: "it has expired".into(),
            }],
        },
    );

    // `sign_document`'s answer. Exactly one half is set in anything it sends;
    // both are set here, for the reason every `Option` in these samples is.
    put(
        "Signing",
        &crate::commands::sign::Signing {
            signed: Some(crate::sign_cms::Signed {
                path: "/tmp/one-signed.pdf".into(),
                field: "Signature2".into(),
                signatures: vec![
                    crate::sign_cms::Checked {
                        field: "Signature1".into(),
                        integrity: Some(crate::integrity::Integrity {
                            verdict: crate::integrity::Verdict::Unchecked,
                            why: Some(crate::integrity::Why::Range),
                            digest: String::new(),
                            method: String::new(),
                        }),
                        ours: false,
                        timestamp: None,
                        revocation: None,
                        archive: false,
                        lock: 0,
                    },
                    crate::sign_cms::Checked {
                        field: "Signature2".into(),
                        integrity: Some(crate::integrity::Integrity {
                            verdict: crate::integrity::Verdict::Intact,
                            why: None,
                            digest: "SHA-256".into(),
                            method: "ECDSA P-256".into(),
                        }),
                        ours: true,
                        // The one just made, with the timestamp the reader asked
                        // for, every key set for the reason `Properties`' is.
                        timestamp: Some(docinfo::Timestamp {
                            when: "2026-01-02T03:04:06Z".into(),
                            authority: Some(certificate()),
                            integrity: Some(crate::integrity::Integrity {
                                verdict: crate::integrity::Verdict::Intact,
                                why: None,
                                digest: "SHA-256".into(),
                                method: "RSA".into(),
                            }),
                            trust: Some(crate::trust::Trust {
                                standing: crate::trust::Standing::Trusted,
                                why: None,
                                store: Some(crate::trust::Store::Mac),
                                attested_at: String::new(),
                            }),
                            attested: true,
                            revocation: Some(revocation_sample()),
                            revocation_chain: Some(chain_sample()),
                        }),
                        revocation: Some(revocation_sample()),
                        archive: false,
                        // Locked, so the sample carries a level that is not zero.
                        lock: 1,
                    },
                    // The archive timestamp a long-term signing writes after
                    // it, so the sample carries `archive` both ways.
                    crate::sign_cms::Checked {
                        field: "Signature3".into(),
                        integrity: None,
                        ours: false,
                        timestamp: None,
                        revocation: None,
                        archive: true,
                        lock: 0,
                    },
                ],
            }),
            unstamped: Some(crate::commands::sign::Unstamped {
                why: "tpdf could not reach the timestamp authority at tsa.example: \
                      connection refused"
                    .into(),
                pending: 7,
                stage: crate::commands::sign::Waiting::LongTerm,
            }),
        },
    );

    // `sign_record`'s answer, which only the checks build's signing phase
    // asks for: something held, so `held` carries a value.
    put(
        "SignRecord",
        &crate::commands::sign::SignRecord {
            key_requests: 3,
            held: Some(crate::commands::sign::Waiting::LongTerm),
        },
    );

    put(
        "PrintPreview",
        &crate::commands::print::PrintPreview {
            job: 7,
            pages: vec![render::PageSize {
                width_pt: 612.0,
                height_pt: 792.0,
            }],
        },
    );
    put(
        "Preview",
        &crate::sign_prepare::Preview {
            // A PNG signature and the start of a header: the sample pins the
            // shape, and the bytes are a list of numbers either way.
            png: vec![137, 80, 78, 71, 13, 10, 26, 10],
            width: 480,
            height: 160,
        },
    );

    put(
        "Merged",
        &save::Merged {
            changed: false,
            pages: 6,
            files: 3,
        },
    );

    put(
        "Split",
        &save::Split {
            changed: true,
            paths: vec!["/tmp/one.pdf".into(), "/tmp/two.pdf".into()],
        },
    );

    put(
        "PageMatches",
        &search::PageMatches {
            page: 1,
            matches: vec![search::Match {
                page: 1,
                start: 10,
                end: 14,
                end_page: Some(2),
                before: "the ".into(),
                hit: "quick".into(),
                after: " brown".into(),
            }],
            chars: 1200,
            problem: Some("the page has no character map".into()),
            tail: Some(search::Carry {
                page: 1,
                from: 1190,
                available_from: 1190,
                codes: vec![113, 117, 105],
            }),
            more: vec![search::PageMatches {
                page: 2,
                matches: Vec::new(),
                chars: 900,
                problem: None,
                tail: None,
                more: Vec::new(),
            }],
        },
    );

    put(
        "Loaded",
        &session::Loaded {
            home: Some("/Users/reader".into()),
            session: session::Session {
                places: vec![session::Place {
                    path: "/tmp/one.pdf".into(),
                    page: 3,
                    top_pt: 120.5,
                    left_pt: 64.0,
                    zoom: 1.25,
                    fit: session::Fit::Page,
                    turns: 2,
                    sidebar: true,
                    columns: 2,
                    cover_alone: true,
                    right_to_left: false,
                    continuous: false,
                    wheel_pages: false,
                    page_count: 40,
                }],
                invert_pages: true,
                favourites: vec![session::Favourite {
                    path: "/tmp/one.pdf".into(),
                    page: 7,
                    name: "Results".into(),
                }],
                ocr_language: Some("de-DE".into()),
                tabs: vec!["/tmp/one.pdf".into(), "/tmp/two.pdf".into()],
                active_tab: Some("/tmp/one.pdf".into()),
                restore_tabs: true,
                sides: Some(session::Sides {
                    right: vec!["/tmp/two.pdf".into()],
                    beside: Some("/tmp/two.pdf".into()),
                    share: 0.4,
                }),
            },
        },
    );

    put(
        "PageText",
        &text::PageText {
            artifacts: vec![[2, 3]],
            codes: vec![84, 104, 101],
            boxes: vec![10.0, 20.0, 18.0, 32.0],
            height_pt: 842.0,
            width_pt: 595.0,
            quarter_turns: 1,
            char_turns: vec![0, 3, 3],
            extract_ms: 3.5,
            runs: vec![structure::TaggedRun {
                heading: Some(2),
                tag: "Span".into(),
                path: vec!["Document".into(), "H1".into(), "Span".into()],
                start: 0,
                end: 2,
            }],
        },
    );

    put(
        "ScrollBenchConfig",
        &crate::commands::spike::ScrollBenchConfig {
            path: "/tmp/one.pdf".into(),
            rounds: 3,
            frames: 120,
            warmup_frames: 10,
            px_per_frame: 40.0,
            tile_px: 512,
            zooms: vec![1.0, 2.0],
            layouts: vec!["single".into()],
            cache_tiles: 64,
            max_in_flight: 4,
            prefetch_screens: 1.5,
            cancels: vec![0, 1],
            panes: vec![1, 2],
        },
    );

    out
}

/// Serialising without naming each type twice.
///
/// `put` above takes `&dyn Sample` rather than a generic parameter so the whole
/// table is one expression per payload; a generic closure cannot be called with
/// that many different types.
mod erased {
    /// Anything that can write itself as the JSON a command would send.
    pub trait Sample {
        /// The pretty-printed bytes, which is what the file holds.
        fn pretty(&self) -> String;
    }

    impl<T: serde::Serialize> Sample for T {
        fn pretty(&self) -> String {
            serde_json::to_string_pretty(self).expect("a reply payload serialises")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{dir, samples};

    /// Whether this run is allowed to rewrite the committed samples.
    fn writing() -> bool {
        std::env::var("TPDF_REPLIES").as_deref() == Ok("write")
    }

    #[test]
    fn every_named_reply_payload_serialises_to_its_committed_sample() {
        let at = dir();
        if writing() {
            std::fs::create_dir_all(&at).expect("the samples directory");
        }
        let mut wrong = Vec::new();
        for (name, json) in samples() {
            let file = at.join(format!("{name}.json"));
            let text = format!("{json}\n");
            if writing() {
                std::fs::write(&file, &text).expect("write a sample");
                continue;
            }
            match std::fs::read_to_string(&file) {
                // A missing file is a failure and not a reason to write one.
                // A type added without a sample is otherwise silently uncovered,
                // which is the emptiness control this repository asks for
                // everywhere -- and a check that repairs itself on the run that
                // finds the disagreement can never report one.
                Err(why) => wrong.push(format!("{name}.json could not be read: {why}")),
                Ok(found) if found != text => wrong.push(format!(
                    "{name}.json is not what {name} serialises to.\n\
                     --- committed ---\n{found}\n--- now ---\n{text}"
                )),
                Ok(_) => {}
            }
        }
        assert!(
            wrong.is_empty(),
            "{} sample(s) disagree with the Rust types. \
             Regenerate with TPDF_REPLIES=write and read the diff -- a changed \
             sample is a changed wire shape, and `src/lib/ipc.ts` mirrors it.\n\n{}",
            wrong.len(),
            wrong.join("\n\n")
        );
    }

    #[test]
    fn the_samples_directory_holds_one_file_per_payload_and_nothing_else() {
        // The other direction, and the one that goes stale on its own: a payload
        // that stops being a reply leaves its sample behind, and `ipc.ts` then
        // keeps a mirror nothing sends. Compared as a set, so a failure names
        // which side is over.
        let at = dir();
        let mut found: Vec<String> = std::fs::read_dir(&at)
            .unwrap_or_else(|why| panic!("the samples directory at {at:?}: {why}"))
            .map(|entry| entry.expect("a directory entry").file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .collect();
        found.sort();
        let mut want: Vec<String> = samples()
            .keys()
            .map(|name| format!("{name}.json"))
            .collect();
        want.sort();
        assert!(
            !want.is_empty(),
            "no samples at all, so this check compares nothing"
        );
        assert_eq!(found, want, "the samples directory and the payload table");
    }
}
