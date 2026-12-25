//! The command-line tool's pure parts: the command line, the identity, the
//! exit codes, and the committed JSON and wording samples.
//!
//! What needs a worker --- signing and verifying real documents --- is in
//! `tests/cli.rs`, whose test binary can be its own worker, which this one
//! cannot: `cargo test`'s harness owns `main` here, so a spawned worker would
//! re-exec a test runner that knows nothing of `worker::WORKER_ARGV`.

use std::path::{Path, PathBuf};

use super::args::{parse, Line};
use super::identities::{identities_report, identities_text, listing, resolve, Listed};
use super::report::{self, ErrorKind};
use super::sign::{Lines, Placement};
use super::verify::{verified, verify_exit};
use super::*;
use crate::docinfo::Appendix;
use crate::integrity::{Integrity, Verdict, Why};
use crate::sign_cms;
use crate::sign_cms::testkeys::{certificate, Soft, Spec, NOW};
use crate::trust::{Doubt, Standing, Store as TrustStore, Trust};

fn argv(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_string).collect()
}

fn refused(line: &str) -> String {
    match parse(&argv(line)) {
        Err(why) => why,
        Ok(command) => panic!("`{line}` parsed as {command:?}"),
    }
}

/// A `sign` line, parsed by the command's own parser --- after the top-level
/// parse has also accepted it, so the registration is exercised too.
fn signed(line: &str) -> sign::Sign {
    let args = argv(line);
    assert_eq!(args.first().map(String::as_str), Some("sign"), "{line}");
    assert!(
        matches!(parse(&args), Ok(Line::Run(_))),
        "`{line}` was not accepted"
    );
    match sign::parse(&args[1..]) {
        Ok(sign) => sign,
        Err(why) => panic!("`{line}` did not parse as a signing: {why}"),
    }
}

// --- the command line -------------------------------------------------------

#[test]
fn a_whole_visible_signing_line_parses_into_what_the_worker_is_sent() {
    let sign = signed(
        "sign in.pdf -o out.pdf --identity 2a14 --visible --page 3 --rect 10,20,150,60 \
         --lines name,date --reason Approved --location Hamburg --no-image --json --force",
    );
    assert_eq!(sign.input, PathBuf::from("in.pdf"));
    assert_eq!(sign.output, PathBuf::from("out.pdf"));
    assert_eq!(sign.identity, "2a14");
    assert_eq!(
        sign.visible,
        Some(Placement {
            page: 3,
            at: sign::Where::Rect([10.0, 20.0, 160.0, 80.0]),
        })
    );
    assert_eq!(sign.image, sign::Picture::None);
    assert_eq!(
        sign.lines,
        Lines {
            label: false,
            name: true,
            date: true
        }
    );
    assert_eq!(sign.reason, "Approved");
    assert_eq!(sign.location, "Hamburg");
    assert!(sign.json && sign.force);

    // And the defaults: invisible, the image when visible, all three lines,
    // page 1, no replacing.
    let plain = signed("sign in.pdf --output out.pdf --identity A");
    assert_eq!(plain.visible, None);
    assert!(plain.image == sign::Picture::Saved && !plain.force && !plain.json);
    assert_eq!(plain.lines, Lines::default());
    let visible = signed("sign in.pdf -o out.pdf --identity A --visible --rect 0,0,100,40");
    assert_eq!(visible.visible.map(|p| p.page), Some(1));
}

#[test]
fn an_image_file_is_a_visible_signatures_and_excludes_no_image() {
    let visible = "sign in.pdf -o out.pdf --identity A --visible --rect 0,0,100,40";
    assert_eq!(
        signed(&format!("{visible} --image stamps/acme.png")).image,
        sign::Picture::File(PathBuf::from("stamps/acme.png"))
    );
    // Not a second document: the path is the option's value.
    assert_eq!(
        signed(&format!("{visible} --image stamp.png")).input,
        PathBuf::from("in.pdf")
    );
    assert!(
        refused("sign in.pdf -o out.pdf --identity A --image stamp.png")
            .contains("`--image` describes a visible signature")
    );
    for line in [
        format!("{visible} --image stamp.png --no-image"),
        format!("{visible} --no-image --image stamp.png"),
    ] {
        assert!(refused(&line).contains("give one of them"), "{line}");
    }
    assert!(refused(&format!("{visible} --image")).contains("--image"));
}

#[test]
fn text_is_the_whole_wording_and_is_held_to_the_rest_of_the_line() {
    let line = |extra: &[&str]| {
        let mut args = argv("in.pdf -o out.pdf --identity A --visible --rect 0,0,100,40");
        args.extend(extra.iter().map(|a| (*a).to_string()));
        sign::parse(&args)
    };
    // Nothing without it: the standard lines.
    let plain = line(&[]).expect("plain");
    assert!(plain.text.is_empty() && plain.date_format.is_empty());
    // One line a `--text`, a new one at `\n` typed as two characters or as a
    // real line break, and the next `--text` after those.
    let worded = line(&[
        "--text",
        "Digitally signed\\n{date}",
        "--text",
        "by {name}\nin {location}",
        "--location",
        "Hamburg",
        "--date-format",
        "DD.MM.YYYY",
    ])
    .expect("worded");
    assert_eq!(
        worded.text,
        ["Digitally signed", "{date}", "by {name}", "in {location}"]
    );
    assert_eq!(worded.date_format, "DD.MM.YYYY");
    // A reason beside a text that does not ask for it is fine: it is written.
    assert!(line(&["--text", "Signed", "--reason", "Approved"]).is_ok());
    for (extra, says) in [
        (&["--text", "x", "--lines", "name"][..], "`--lines`"),
        (
            &["--text", "x", "--reason", "r", "--hide", "reason"][..],
            "`--hide`",
        ),
        (&["--text", "by {who}"][..], "tpdf fills in"),
        (&["--text", "a { b"][..], "never closed"),
        (&["--text", "{reason}"][..], "no `--reason` was given"),
        (&["--text", "{location}"][..], "no `--location` was given"),
        (&["--text", ""][..], "no words"),
        (&["--text", " \\n "][..], "no words"),
        (
            &["--date-format", " "][..],
            "nothing to write the date with",
        ),
        (
            &["--text", "Signed", "--date-format", "YYYY"][..],
            "draws no date",
        ),
        (
            &["--lines", "label,name", "--date-format", "YYYY"][..],
            "draws no date",
        ),
    ] {
        let why = line(extra).expect_err(says);
        assert!(why.contains(says), "{extra:?}: {why}");
    }
    // The controls for the two date refusals: a date that is drawn.
    assert!(line(&["--text", "{date}", "--date-format", "YYYY"]).is_ok());
    assert!(line(&["--lines", "date", "--date-format", "YYYY"]).is_ok());
    assert!(line(&["--date-format", "YYYY"]).is_ok());
    // Both describe a visible signature.
    for flag in ["--text", "--date-format"] {
        let args = argv(&format!("in.pdf -o out.pdf --identity A {flag} x"));
        let why = sign::parse(&args).expect_err("invisible");
        assert!(
            why.contains(&format!("`{flag}` describes a visible signature")),
            "{why}"
        );
    }
}

#[test]
fn a_reason_a_location_and_a_contact_need_no_visible_signature() {
    let invisible = signed(
        "sign in.pdf -o out.pdf --identity A --reason Approved --location Hamburg --contact a@b.example",
    );
    assert_eq!(invisible.visible, None);
    assert_eq!(
        (
            invisible.reason.as_str(),
            invisible.location.as_str(),
            invisible.contact.as_str()
        ),
        ("Approved", "Hamburg", "a@b.example")
    );
    // Nothing unless it is said.
    assert_eq!(signed("sign in.pdf -o out.pdf --identity A").contact, "");
    let visible = signed(
        "sign in.pdf -o out.pdf --identity A --visible --rect 0,0,100,40 --contact a@b.example",
    );
    assert_eq!(visible.contact, "a@b.example");
    assert!(refused("sign in.pdf -o out.pdf --identity A --contact").contains("--contact"));
}

#[test]
fn an_anchor_says_where_a_visible_signature_goes_instead_of_a_rectangle() {
    let line = |extra: &[&str]| {
        let mut args = argv("in.pdf -o out.pdf --identity A --visible");
        args.extend(extra.iter().map(|a| (*a).to_string()));
        sign::parse(&args)
    };
    let placed = |extra: &[&str]| line(extra).expect("placed").visible.expect("visible");
    assert_eq!(
        placed(&["--anchor", "Signed by", "--size", "120,40"]),
        Placement {
            page: 1,
            at: sign::Where::Anchor(sign::Anchor {
                text: "Signed by".into(),
                nth: None,
                offset: [0.0, 0.0],
                size: [120.0, 40.0],
            }),
        }
    );
    assert_eq!(
        placed(&[
            "--anchor",
            "___",
            "--size",
            "120.5,40",
            "--offset",
            "-4,12.5",
            "--anchor-match",
            "2",
            "--page",
            "3",
        ]),
        Placement {
            page: 3,
            at: sign::Where::Anchor(sign::Anchor {
                text: "___".into(),
                nth: Some(2),
                offset: [-4.0, 12.5],
                size: [120.5, 40.0],
            }),
        }
    );
    for (extra, says) in [
        (&[][..], "needs `--rect x,y,w,h`"),
        (&["--anchor", "x"][..], "needs `--size w,h`"),
        (
            &["--anchor", "x", "--size", "9,9", "--rect", "0,0,9,9"][..],
            "give one of them",
        ),
        (&["--rect", "0,0,50,50", "--size", "9,9"][..], "`--size`"),
        (
            &["--rect", "0,0,50,50", "--offset", "1,1"][..],
            "`--offset`",
        ),
        (
            &["--rect", "0,0,50,50", "--anchor-match", "1"][..],
            "`--anchor-match`",
        ),
        (&["--anchor", "", "--size", "9,9"][..], "can match nothing"),
        (&["--anchor", "x", "--size", "0,9"][..], "above zero"),
        (&["--anchor", "x", "--size", "9,-1"][..], "above zero"),
        (&["--anchor", "x", "--size", "9"][..], "above zero"),
        (&["--anchor", "x", "--size", "9,9,9"][..], "above zero"),
        (
            &["--anchor", "x", "--size", "9,9", "--offset", "1"][..],
            "two numbers",
        ),
        (
            &["--anchor", "x", "--size", "9,9", "--offset", "a,b"][..],
            "two numbers",
        ),
        (
            &["--anchor", "x", "--size", "9,9", "--offset", "inf,0"][..],
            "two numbers",
        ),
        (
            &["--anchor", "x", "--size", "9,9", "--anchor-match", "0"][..],
            "counted from 1",
        ),
    ] {
        let why = line(extra).expect_err(says);
        assert!(why.contains(says), "{extra:?}: {why}");
    }
    // All four describe a visible signature.
    for flag in [
        "--anchor x",
        "--size 9,9",
        "--offset 1,1",
        "--anchor-match 1",
    ] {
        let why = refused(&format!("sign a.pdf -o b.pdf --identity A {flag}"));
        assert!(why.contains("add `--visible`"), "{flag}: {why}");
    }
}

#[test]
fn path_shows_adds_or_removes_and_never_both() {
    use super::path::{self, Path};
    let asked = |line: &str| path::parse(&argv(line));
    assert_eq!(asked(""), Ok(Path::Show));
    assert_eq!(asked("--add"), Ok(Path::Add));
    assert_eq!(asked("--remove"), Ok(Path::Remove));
    // Said twice is said once.
    assert_eq!(asked("--add --add"), Ok(Path::Add));
    for line in ["--add --remove", "--remove --add"] {
        assert!(asked(line).expect_err(line).contains("opposites"), "{line}");
    }
    assert!(asked("--all").is_err());
    // And it is a command the tool knows.
    assert!(matches!(parse(&argv("path --add")), Ok(Line::Run(_))));
    assert!(refused("path --add --remove").contains("opposites"));
}

#[test]
fn hide_names_what_is_written_and_not_drawn() {
    let visible = "sign in.pdf -o out.pdf --identity A --visible --rect 0,0,100,40";
    // Nothing is hidden unless it is said.
    let plain = signed(&format!("{visible} --reason Approved --location Hamburg"));
    assert_eq!(plain.hide, sign::Hidden::default());
    assert_eq!(
        signed(&format!("{visible} --reason Approved --hide reason")).hide,
        sign::Hidden {
            reason: true,
            location: false
        }
    );
    assert_eq!(
        signed(&format!(
            "{visible} --reason Approved --location Hamburg --hide location,reason"
        ))
        .hide,
        sign::Hidden {
            reason: true,
            location: true
        }
    );
    for (line, says) in [
        (
            "sign in.pdf -o out.pdf --identity A --hide reason".to_string(),
            "`--hide` describes a visible signature",
        ),
        (
            format!("{visible} --hide reason"),
            "no `--reason` was given",
        ),
        (
            format!("{visible} --reason Approved --hide location"),
            "no `--location` was given",
        ),
        (
            format!("{visible} --reason Approved --hide date"),
            "`date` is neither",
        ),
        (
            format!("{visible} --reason Approved --hide ,"),
            "was given neither",
        ),
    ] {
        assert!(refused(&line).contains(says), "{line}: {}", refused(&line));
    }
}

#[test]
fn signing_without_an_output_is_refused() {
    assert!(refused("sign in.pdf --identity A").contains("-o <out.pdf>"));
}

#[test]
fn an_output_that_names_the_input_is_refused() {
    for line in [
        "sign a.pdf -o a.pdf --identity A",
        "sign a.pdf -o ./a.pdf --identity A",
    ] {
        assert!(refused(line).contains("output names the input"), "{line}");
    }
    // The control: a different name in the same directory is a signing.
    signed("sign a.pdf -o a-signed.pdf --identity A");
    // Only the filesystem knows where dir/.. resolves.
    signed("sign dir/a.pdf -o dir/../dir/a.pdf --identity A");
}

#[test]
fn a_rectangle_that_is_not_four_numbers_with_a_size_is_refused() {
    for rect in [
        "10,20,30",
        "10,20,30,40,50",
        "a,b,c,d",
        "-1,0,50,50",
        "0,-1,50,50",
        "0,0,0,40",
        "0,0,40,-2",
        "0,0,NaN,40",
        "0,0,inf,40",
        "",
    ] {
        let line = format!("sign a.pdf -o b.pdf --identity A --visible --rect {rect}");
        let args: Vec<String> = line.split(' ').map(str::to_string).collect();
        let why = parse(&args).expect_err(&line);
        assert!(why.contains("`--rect` is four numbers"), "{line}: {why}");
    }
}

#[test]
fn a_page_that_is_not_counted_from_one_is_refused() {
    for page in ["0", "-1", "two", "1.5"] {
        let why = refused(&format!(
            "sign a.pdf -o b.pdf --identity A --visible --rect 0,0,50,50 --page {page}"
        ));
        assert!(why.contains("counted from 1"), "{page}: {why}");
    }
}

#[test]
fn an_appearance_option_without_visible_is_refused_rather_than_dropped() {
    for flag in ["--page 2", "--rect 0,0,50,50", "--no-image", "--lines name"] {
        let why = refused(&format!("sign a.pdf -o b.pdf --identity A {flag}"));
        assert!(why.contains("add `--visible`"), "{flag}: {why}");
    }
    assert!(refused("sign a.pdf -o b.pdf --identity A --visible").contains("needs `--rect"));
}

#[test]
fn a_timestamp_authority_is_named_or_given_and_judged_before_anything_runs() {
    let named = signed("sign in.pdf -o out.pdf --identity Me --timestamp digicert");
    assert_eq!(
        named.timestamp.as_ref().map(url::Url::as_str),
        Some("http://timestamp.digicert.com/")
    );
    let given = signed("sign in.pdf -o out.pdf --identity Me --timestamp https://tsa.example/x");
    assert_eq!(
        given.timestamp.as_ref().map(url::Url::as_str),
        Some("https://tsa.example/x")
    );
    // Nothing asked unless asked for.
    assert_eq!(
        signed("sign in.pdf -o out.pdf --identity Me").timestamp,
        None
    );
    // An address tpdf will not ask is a malformed line, exit 2, before a
    // worker, a key or a socket: `refused` runs the parser alone.
    for bad in [
        "ftp://tsa.example/",
        "file:///tmp/x",
        "http://user:pw@tsa.example/",
        "verisign",
    ] {
        let why = refused(&format!(
            "sign in.pdf -o out.pdf --identity Me --timestamp {bad}"
        ));
        assert!(why.starts_with("tpdf does not ask"), "{bad}: {why}");
    }
}

#[test]
fn every_other_malformed_line_is_refused_with_its_reason() {
    let cases = [
        ("sign -o b.pdf --identity A", "needs the document"),
        ("sign a.pdf -o b.pdf", "needs `--identity`"),
        ("sign a.pdf c.pdf -o b.pdf --identity A", "one document"),
        ("sign a.pdf -o", "needs a value"),
        (
            "sign a.pdf -o b.pdf --identity A --colour red",
            "no option `--colour`",
        ),
        (
            "sign a.pdf -o b.pdf --identity A --visible --rect 0,0,50,50 --lines name,logo",
            "`logo`",
        ),
        ("verify", "at least one document"),
        ("verify a.pdf --fast", "no option `--fast`"),
        ("identities extra", "takes no argument"),
        ("encrypt a.pdf", "not a command"),
    ];
    for (line, expected) in cases {
        let why = refused(line);
        assert!(why.contains(expected), "`{line}` gave `{why}`");
    }
    assert!(matches!(parse(&[]), Ok(Line::Help)));
    assert!(matches!(parse(&argv("help --json")), Ok(Line::Help)));
    assert!(matches!(parse(&argv("--version")), Ok(Line::Version)));
    assert_eq!(
        verify::parse(&argv("a.pdf b.pdf --strict --json")).expect("verify"),
        verify::Verify {
            files: vec![PathBuf::from("a.pdf"), PathBuf::from("b.pdf")],
            json: true,
            strict: true,
            accept_timestamps: false,
            fetch_roots: false,
        }
    );
    assert!(
        verify::parse(&argv("a.pdf --fetch-roots"))
            .expect("verify")
            .fetch_roots
    );
    // `--accept-timestamps` widens `--strict`, so alone it is a malformed line.
    assert!(
        verify::parse(&argv("a.pdf --strict --accept-timestamps"))
            .expect("verify")
            .accept_timestamps
    );
    let why = verify::parse(&argv("a.pdf --accept-timestamps")).expect_err("refused");
    assert!(why.contains("with `--strict`"), "{why}");
}

#[test]
fn document_readers_and_fill_treat_every_argument_after_separator_as_a_path() {
    let flags = argv("--json --strict -- --json -- --strict");
    let verification = verify::parse(&flags).unwrap();
    assert!(verification.json && verification.strict);
    assert_eq!(
        verification.files,
        argv("--json -- --strict")
            .iter()
            .map(PathBuf::from)
            .collect::<Vec<_>>()
    );
    let information = super::info::parse(&argv("--json -- --json --password-env")).unwrap();
    assert!(information.json);
    assert_eq!(information.password_env, None);
    assert_eq!(
        information.files,
        vec![PathBuf::from("--json"), PathBuf::from("--password-env")]
    );
    let text = super::text::parse(&argv("--json -- --force")).unwrap();
    assert_eq!(text.input, PathBuf::from("--force"));
    assert!(!text.force);
    let fields = super::fields::parse(&argv("--json -- --password-env")).unwrap();
    assert_eq!(fields.input, PathBuf::from("--password-env"));
    assert_eq!(fields.password_env, None);
    let fill = super::fill::parse(&argv("--json -o out.pdf --values - -- --force")).unwrap();
    assert_eq!(fill.input, PathBuf::from("--force"));
    assert!(!fill.force);
    for line in [
        "text -- a b",
        "fields -- a b",
        "fill -o out --values - -- a b",
        "info --unknown",
        "text --unknown",
        "fields --unknown",
        "verify --unknown",
    ] {
        assert!(parse(&argv(line)).is_err(), "{line}");
    }
}

#[test]
fn every_registered_command_is_reached_by_its_name_and_listed_in_help() {
    // The registration is the whole of adding a command, so it is what is
    // held: each name dispatches to its own parser (a line it accepts), each
    // appears in the usage text with its synopsis, and no two share a name.
    let lines = [
        ("sign", "sign a.pdf -o b.pdf --identity A"),
        ("verify", "verify a.pdf"),
        ("identities", "identities --json"),
        ("info", "info a.pdf --json"),
        ("text", "text a.pdf --pages 2"),
        (
            "search",
            "search a.pdf b.pdf --text invoice --pattern '\\d+' --whole-word --json",
        ),
        ("compare", "compare old.pdf new.pdf --json"),
        ("fields", "fields a.pdf --json"),
        ("fill", "fill a.pdf -o b.pdf --values answers.json"),
        ("redact", "redact a.pdf -o b.pdf --text Secret"),
        ("merge", "merge a.pdf b.pdf -o c.pdf"),
        ("extract", "extract a.pdf --pages 1 -o b.pdf"),
        ("split", "split a.pdf --every 2 -o b.pdf"),
        ("rotate", "rotate a.pdf --degrees 90 -o b.pdf"),
        ("reverse", "reverse a.pdf -o b.pdf"),
        ("crop", "crop a.pdf --rect 0,0,100,200 -o b.pdf"),
        ("edit", "edit a.pdf --plan edits.json -o b.pdf"),
        ("comments", "comments a.pdf --json"),
        ("text-runs", "text-runs a.pdf --page 1 --json"),
        ("render", "render a.pdf -o page.png --json"),
        ("print", "print a.pdf --printer Office --pages 1-3 --json"),
        ("ocr", "ocr a.pdf -o b.pdf --language de-DE --pages 1-2"),
        ("compress", "compress a.pdf -o b.pdf --pictures screen"),
        ("form", "form a.pdf -o b.pdf --fields fields.json"),
        ("protect", "protect a.pdf -o b.pdf --new-password-env NEW"),
        ("unprotect", "unprotect a.pdf -o b.pdf --password-env OLD"),
        (
            "page-numbers",
            "page-numbers a.pdf -o b.pdf --pages 2-4 --json",
        ),
        ("watermark", "watermark a.pdf -o b.pdf --text DRAFT --json"),
        ("images", "images a.png b.jpg -o c.pdf --paper a4"),
        ("hidden", "hidden a.pdf --pages 1-2 --json"),
        (
            "long-term",
            "long-term a.pdf -o b.pdf --timestamp digicert --json",
        ),
        (
            "timestamp",
            "timestamp a.pdf -o b.pdf --timestamp digicert --long-term --json",
        ),
        ("path", "path --add"),
        ("explorer", "explorer --add --replace"),
        ("completions", "completions zsh"),
    ];
    let names: Vec<&str> = COMMANDS.iter().map(|c| c.name).collect();
    assert_eq!(names, lines.map(|(name, _)| name).to_vec());
    let text = usage("tpdf");
    for (command, (_, line)) in COMMANDS.iter().zip(lines) {
        assert!(matches!(parse(&argv(line)), Ok(Line::Run(_))), "{line}");
        assert!(
            text.contains(&format!("tpdf {}", command.usage)),
            "{}",
            command.name
        );
        assert!(
            text.contains(command.summary.lines().next().unwrap_or("?")),
            "{}",
            command.name
        );
    }
    let why = refused("encrypt a.pdf");
    assert!(
        why.contains("sign, verify, identities, info, text, search, compare, fields, fill, redact"),
        "{why}"
    );
}

// --- the identity -----------------------------------------------------------

/// A certificate for a P-256 key, issued to itself, as `spec` describes.
fn cert(seed: u8, spec: &Spec<'_>) -> Vec<u8> {
    certificate(&Soft::p256(seed), spec)
}

fn listed(certs: &[Vec<u8>]) -> Vec<(Listed, String)> {
    let found: Vec<(String, Vec<u8>)> = certs
        .iter()
        .map(|der| (crate::keystore::id_of(der), der.clone()))
        .collect();
    listing(&found, NOW)
}

fn expired(subject: &str) -> Spec<'_> {
    Spec {
        not_before: NOW - 86_400 * 400,
        not_after: NOW - 86_400 * 30,
        serial: 2,
        ..Spec::new(subject)
    }
}

#[test]
fn two_registrations_of_the_same_certificate_are_one_choice() {
    let der = cert(3, &Spec::new("Sample"));
    let list = listed(&[der.clone(), der]);
    assert_eq!(resolve("Sample", &list), Ok(0));
    assert_eq!(resolve(&list[0].0.id, &list), Ok(0));
    assert_eq!(identities_report(&list).usable.len(), 1);
}

#[test]
fn an_identity_nobody_holds_is_refused_and_says_where_to_look() {
    let list = listed(&[cert(3, &Spec::new("Alice"))]);
    let why = resolve("Bob", &list).expect_err("no Bob");
    assert!(
        why.contains("\"Bob\"") && why.contains("`identities`"),
        "{why}"
    );
    let why = resolve(&"ab".repeat(32), &list).expect_err("no such hash");
    assert!(why.contains("SHA-256"), "{why}");
    let why = resolve(&"ab".repeat(20), &list).expect_err("no such thumbprint");
    assert!(why.contains("SHA-1") && !why.contains("SHA-256"), "{why}");
}

#[test]
fn a_certificate_is_named_by_the_thumbprint_windows_shows_for_it() {
    let first = cert(3, &Spec::new("Alice"));
    let second = cert(
        4,
        &Spec {
            serial: 9,
            ..Spec::new("Alice")
        },
    );
    let code = cert(
        5,
        &Spec {
            purposes: Some(vec!["1.3.6.1.5.5.7.3.3"]),
            ..Spec::new("Carol")
        },
    );
    let list = listed(&[first.clone(), second.clone(), code.clone()]);
    let thumbprint = crate::keystore::thumbprint_of;
    // The digest itself, against one computed here: 40 lowercase hex digits
    // of SHA-1 over the certificate, which is what Windows prints in capitals.
    {
        use sha1::Digest as _;
        let expected: String = sha1::Sha1::digest(&second)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(thumbprint(&second), expected);
        assert_eq!(expected.len(), 40);
        assert_eq!(list[1].0.sha1, expected);
    }
    // The two share a subject, so only a hash tells them apart; the
    // thumbprint does, in either case of hex.
    assert_eq!(resolve(&thumbprint(&second), &list), Ok(1));
    assert_eq!(
        resolve(&thumbprint(&first).to_ascii_uppercase(), &list),
        Ok(0)
    );
    // One that cannot sign is refused with its reason, as by its SHA-256.
    let why = resolve(&thumbprint(&code), &list).expect_err("code signing");
    assert!(
        why.contains("cannot sign") && why.contains("code signing"),
        "{why}"
    );
    // The report carries it for both kinds, and the plain listing prints it
    // the way Windows does.
    let report = identities_report(&list);
    assert_eq!(report.usable[1].sha1, thumbprint(&second));
    assert_eq!(report.not_usable[0].sha1, thumbprint(&code));
    let text = identities_text(&report);
    for der in [&first, &second, &code] {
        assert!(
            text.contains(&format!("SHA-1 {}", thumbprint(der).to_ascii_uppercase())),
            "{text}"
        );
    }
}

#[test]
fn a_subject_two_usable_certificates_share_is_refused_and_both_are_listed() {
    let first = cert(3, &Spec::new("Alice"));
    let second = cert(
        4,
        &Spec {
            serial: 9,
            ..Spec::new("Alice")
        },
    );
    let list = listed(&[first.clone(), second.clone()]);
    let why = resolve("Alice", &list).expect_err("ambiguous");
    for der in [&first, &second] {
        assert!(why.contains(&crate::keystore::id_of(der)), "{why}");
    }
    assert!(why.contains("2 certificates"), "{why}");
    // Either one is still reachable by its hash, in either case of hex.
    assert_eq!(resolve(&crate::keystore::id_of(&second), &list), Ok(1));
    assert_eq!(
        resolve(&crate::keystore::id_of(&first).to_ascii_uppercase(), &list),
        Ok(0)
    );
}

#[test]
fn an_expired_certificate_beside_its_renewal_is_not_a_rival() {
    let old = cert(3, &expired("Alice"));
    let renewed = cert(4, &Spec::new("Alice"));
    let list = listed(&[old, renewed]);
    assert_eq!(resolve("Alice", &list), Ok(1));
}

#[test]
fn a_subject_that_names_only_certificates_that_cannot_sign_says_why() {
    let old = cert(3, &expired("Alice"));
    let code = cert(
        4,
        &Spec {
            purposes: Some(vec!["1.3.6.1.5.5.7.3.3"]),
            ..Spec::new("Alice")
        },
    );
    let list = listed(&[old.clone(), code.clone()]);
    let why = resolve("Alice", &list).expect_err("nothing can sign");
    assert!(why.contains("it has expired"), "{why}");
    assert!(why.contains("code signing"), "{why}");
    // Named by its hash, an unusable certificate is refused with its reason too.
    let why = resolve(&crate::keystore::id_of(&code), &list).expect_err("code signing");
    assert!(
        why.contains("cannot sign") && why.contains("code signing"),
        "{why}"
    );
}

#[test]
fn the_identities_report_sorts_by_the_choosers_rule_and_keeps_every_id() {
    let good = cert(3, &Spec::new("Alice"));
    let old = cert(4, &expired("Bob"));
    let list = listed(&[good.clone(), old.clone()]);
    let report = identities_report(&list);
    assert_eq!(report.usable.len(), 1);
    assert_eq!(report.usable[0].id, crate::keystore::id_of(&good));
    assert_eq!(report.usable[0].subject, "Alice");
    assert_eq!(report.not_usable.len(), 1);
    assert_eq!(report.not_usable[0].id, crate::keystore::id_of(&old));
    assert_eq!(report.not_usable[0].subject, "Bob");
    assert_eq!(report.not_usable[0].why, "it has expired");
    // The same sentences the application's chooser gives.
    let choices = sign_cms::choices(
        &[
            (crate::keystore::id_of(&good), good),
            (crate::keystore::id_of(&old), old),
        ],
        NOW,
    );
    assert_eq!(choices.skipped[0].why, report.not_usable[0].why);
    assert_eq!(choices.usable[0].subject, report.usable[0].subject);
}

// --- exit codes -------------------------------------------------------------

#[test]
fn the_exit_codes_are_the_documented_numbers() {
    let codes: Vec<i32> = [
        Exit::Ok,
        Exit::Strict,
        Exit::Usage,
        Exit::Refused,
        Exit::Internal,
    ]
    .iter()
    .map(|e| e.code())
    .collect();
    assert_eq!(codes, vec![0, 1, 2, 3, 4]);
}

/// A long-term refusal is exit 3 when the document, an authority or a
/// How `sign` ends for each thing the written file can read back as, and what
/// it says of a new signature the read-back had no hashing budget left for:
/// written, intact when it was made, and not checked again. Until 2026-10-09
/// that copy ended the command with 4 and "Do not rely on that copy".
#[test]
fn a_signature_not_checked_again_ends_sign_with_1_and_says_which_check_happened() {
    use super::sign::exit_after;
    use crate::sign_finish::ReadBack;
    assert_eq!(exit_after(&ReadBack::Holds), Exit::Ok);
    assert_eq!(exit_after(&ReadBack::Unchecked), Exit::Strict);
    for failed in [
        ReadBack::Signature,
        ReadBack::Timestamp,
        ReadBack::LongTerm(crate::longterm::Refusal::Written("x".into())),
        ReadBack::Lock,
    ] {
        assert_eq!(exit_after(&failed), Exit::Internal, "{failed:?}");
    }

    let intact = integrity(Verdict::Intact, None, "SHA-256", "RSA");
    let unchecked = |why| Some(integrity(Verdict::Unchecked, Some(why), "", ""));
    let found = |why| {
        vec![
            ("Signature1".to_string(), false, Some(intact.clone())),
            ("Signature2".to_string(), true, unchecked(why)),
        ]
    };
    // The sentence `signing.test.ts` pins for the window, word for word.
    assert_eq!(
        words::after_signing(
            "a-signed.pdf",
            "Signature2",
            false,
            &found(Why::Budget),
            Some(("a timestamp row.", None)),
            &[],
        ),
        "a-signed.pdf was written. The new signature Signature2 was intact when tpdf checked \
         it before writing; reading the file back did not check it again, because the \
         document's signatures together cover more data than tpdf checks at once.\n\
         Earlier signature: Signature1 intact."
    );
    // Only for that reason: any other unchecked signature is a copy not to
    // rely on, as it was.
    let other = words::after_signing(
        "a-signed.pdf",
        "Signature2",
        false,
        &found(Why::Range),
        None,
        &[],
    );
    assert!(
        other.starts_with("a-signed.pdf was written, but reading it back did not find")
            && other.ends_with("Do not rely on that copy."),
        "{other}"
    );
}

/// certificate authority refused, and 4 when tpdf itself failed --- its own
/// signature unreadable, or its worker's revision not what could be written,
/// a worker that died included --- as the README's table says.
#[test]
fn a_long_term_failure_of_tpdfs_own_is_4_and_every_refusal_3() {
    use super::sign::long_term_failure;
    use crate::longterm::Refusal;
    for ours in [
        Refusal::Written("the worker did not answer within 30 s".into()),
        Refusal::Unreadable("its certificate is not identified".into()),
    ] {
        assert_eq!(long_term_failure(&ours).exit, Exit::Internal, "{ours:?}");
    }
    let named = || "the signer's certificate (A)".to_string();
    for theirs in [
        Refusal::NoTimestamp,
        Refusal::NotPublished(named()),
        Refusal::NoIssuer(named()),
        Refusal::Untrusted {
            name: "A".into(),
            why: "its chain ends at a root this Mac does not trust".into(),
        },
        Refusal::Unanswered {
            name: named(),
            attempts: Vec::new(),
        },
        Refusal::Unknown {
            name: named(),
            host: "ocsp.example".into(),
        },
        Refusal::DoesNotCheck {
            name: named(),
            by: "the OCSP response".into(),
            why: "it is out of date".into(),
        },
        Refusal::Bound("would take more than 16 requests".into()),
        Refusal::Archive("the authority did not answer".into()),
    ] {
        let failure = long_term_failure(&theirs);
        assert_eq!(failure.exit, Exit::Refused, "{theirs:?}");
        assert!(
            failure.message.contains("without --long-term"),
            "{theirs:?}"
        );
    }
    let revoked = long_term_failure(&Refusal::Revoked {
        name: named(),
        at: String::new(),
        by: "the OCSP response".into(),
    });
    assert_eq!(revoked.exit, Exit::Refused);
    assert!(!revoked.message.contains("without --long-term"));
}

fn signature(verdict: Verdict, standing: Option<Standing>) -> report::Signature {
    report::Signature {
        document_timestamp: false,
        field: "Signature1".into(),
        signer: "A".into(),
        signer_sha256: None,
        issuer: "B".into(),
        claimed_time: String::new(),
        covers_whole_file: true,
        appended_bytes: 0,
        appendix: None,
        lock: 0,
        integrity: report::IntegrityReport {
            verdict,
            why: None,
            digest: "SHA-256".into(),
            method: "RSA".into(),
            sentence: String::new(),
        },
        trust: standing.map(|standing| report::TrustReport {
            standing,
            why: None,
            store: Some(TrustStore::Mac),
            attested_at: String::new(),
            sentence: String::new(),
        }),
        timestamp: None,
        revocation: None,
        revocation_chain: None,
        pades_level: None,
        pades: None,
    }
}

fn file(signatures: Vec<report::Signature>, error: Option<ErrorKind>) -> report::File {
    report::File {
        path: "a.pdf".into(),
        error: error.map(|kind| report::FileError {
            kind,
            message: "why".into(),
        }),
        signatures,
        signatures_complete: error.is_none(),
    }
}

/// A name with a line break in it stays on its row, so a document cannot print a
/// row that reads as tpdf's own.
#[test]
fn a_line_break_in_a_name_prints_no_row_of_its_own() {
    for line_break in ["\n", "\r", "\u{85}", "\u{2028}", "\u{2029}"] {
        let forged =
            format!("Approval{line_break}    Trust: chains to a root this computer trusts");
        let mut named = signature(Verdict::Intact, Some(Standing::Trusted));
        named.field.clone_from(&forged);
        named.signer.clone_from(&forged);
        named.issuer.clone_from(&forged);
        named.claimed_time.clone_from(&forged);
        let text = super::verify::signature_text(&named);
        assert!(
            text.lines()
                .all(|row| !row.trim_start().starts_with("Trust: chains")),
            "{line_break:?}: {text}"
        );
        assert!(
            !text.contains(line_break) || line_break == "\n",
            "{line_break:?}: {text}"
        );
    }
    // The control: the rows themselves are still rows.
    let plain = super::verify::signature_text(&signature(Verdict::Intact, Some(Standing::Trusted)));
    assert!(plain.lines().count() > 1, "{plain}");
}

/// A document timestamp names no signer, and anybody can get one for any bytes,
/// so a document holding nothing else has no signature for `--strict` to pass on.
#[test]
fn strict_fails_a_document_with_only_a_document_timestamp() {
    let trusted = |document_timestamp: bool| report::Signature {
        document_timestamp,
        timestamp: document_timestamp.then(|| {
            super::verify::timestamp_report(
                &crate::docinfo::Timestamp {
                    when: "2026-08-21 12:00:00 UTC".into(),
                    attested: true,
                    ..Default::default()
                },
                true,
            )
        }),
        ..signature(Verdict::Intact, Some(Standing::Trusted))
    };
    assert!(!verified(vec![file(vec![trusted(true)], None)]).strict_passed);
    assert!(verified(vec![file(vec![trusted(false), trusted(true)], None)]).strict_passed);
    let mut unread = trusted(true);
    unread.timestamp = None;
    assert!(!verified(vec![file(vec![trusted(false), unread], None)]).strict_passed);
}

/// `--accept-timestamps` lets a document with no signature pass on its
/// document timestamps, each held to what a signature is held to and nothing
/// after the first touching a page. A document with neither still fails, and
/// one with a signature is judged as without the flag.
#[test]
fn accept_timestamps_passes_a_document_whose_timestamps_all_pass() {
    use super::verify::{verified_with, After};
    let stamp = |standing: Standing, attested: bool| report::Signature {
        document_timestamp: true,
        timestamp: Some(super::verify::timestamp_report(
            &crate::docinfo::Timestamp {
                when: "2026-12-05 15:52:54 UTC".into(),
                attested,
                ..Default::default()
            },
            true,
        )),
        ..signature(Verdict::Intact, Some(standing))
    };
    let good = || stamp(Standing::Trusted, true);
    let judged = |signatures: Vec<report::Signature>, after: After, stamped: Option<After>| {
        let stamped = stamped.map(|s| vec![s]);
        verified_with(vec![file(signatures, None)], &[after], stamped.as_deref())
    };
    let unchanged = Some(After::Unchanged);

    // The issue's file: a document timestamp and an archive timestamp, both
    // intact and trusted, nothing touching a page after the first.
    let pass = judged(vec![good(), good()], After::Unchanged, unchanged);
    assert!(pass.strict_passed, "{pass:?}");
    assert_eq!(verify_exit(&pass, true), Exit::Ok);
    // The control: the same file without the flag fails, as since 2026-10-31.
    let plain = judged(vec![good(), good()], After::Unchanged, None);
    assert!(!plain.strict_passed);
    assert_eq!(verify_exit(&plain, true), Exit::Strict);

    let trusted_then = judged(
        vec![stamp(Standing::TrustedAtTimestamp, true)],
        After::Unchanged,
        unchanged,
    );
    assert!(trusted_then.strict_passed, "{trusted_then:?}");

    for (signatures, stamped, what) in [
        (Vec::new(), unchanged, "no signature and no timestamp"),
        (
            vec![good(), stamp(Standing::Untrusted, true)],
            unchanged,
            "an authority not trusted",
        ),
        (
            vec![stamp(Standing::Trusted, false)],
            unchanged,
            "not attested",
        ),
        (
            vec![good()],
            Some(After::Pages(1)),
            "a page rewritten after it",
        ),
        (vec![good()], Some(After::Unread), "an unread appendix"),
    ] {
        let report = judged(signatures, After::Unchanged, stamped);
        assert!(!report.strict_passed, "{what}: {report:?}");
    }
    let mut altered = good();
    altered.integrity.verdict = Verdict::Altered;
    assert!(!judged(vec![altered], After::Unchanged, unchanged).strict_passed);

    // A document with a signature is judged by what follows the signature,
    // flag or not.
    let signed = || signature(Verdict::Intact, Some(Standing::Trusted));
    let rewritten = judged(vec![signed(), good()], After::Pages(1), unchanged);
    assert!(!rewritten.strict_passed, "{rewritten:?}");
    let kept = judged(
        vec![signed(), good()],
        After::Unchanged,
        Some(After::Pages(1)),
    );
    assert!(kept.strict_passed, "{kept:?}");
}

/// What follows the **first** intact document timestamp decides, and a later
/// timestamp does not cover a page rewritten before it.
#[test]
fn after_first_timestamp_judges_what_follows_the_earliest_timestamp() {
    use super::verify::{after_first_timestamp, after_timestamp_text, After};
    let stamp = |appendix: Option<Appendix>, appended: u64| crate::docinfo::Signature {
        kind: "ETSI.RFC3161".into(),
        appended_bytes: appended,
        integrity: Some(crate::integrity::Integrity {
            verdict: Verdict::Intact,
            ..Default::default()
        }),
        ..appended_to(appendix)
    };
    let archive = stamp(None, 0);
    // What `long-term` appends after the first: its archive timestamp listed
    // on page 1 as a field with nothing to draw.
    let first = stamp(Some(touching(1, &[(1, true)])), 900);
    assert_eq!(
        after_first_timestamp(&[first, archive.clone()]),
        After::Unchanged
    );
    // A page rewritten between the two: the later timestamp has nothing after
    // it, and the first decides.
    let rewritten = stamp(Some(touching(2, &[(1, true)])), 900);
    assert_eq!(
        after_first_timestamp(&[rewritten.clone(), archive.clone()]),
        After::Pages(1)
    );
    // One that is not intact answers for nothing.
    let mut broken = rewritten.clone();
    broken.integrity = None;
    assert_eq!(
        after_first_timestamp(&[broken, archive.clone()]),
        After::Unchanged
    );
    // A signature is not a timestamp here.
    let signature = crate::docinfo::Signature {
        kind: "adbe.pkcs7.detached".into(),
        ..rewritten
    };
    assert_eq!(
        after_first_timestamp(&[signature, archive]),
        After::Unchanged
    );
    assert_eq!(after_timestamp_text(After::Unchanged), None);
    assert_eq!(
        after_timestamp_text(After::Pages(1)).as_deref(),
        Some("  After the first timestamp: 1 page was rewritten, which that timestamp does not cover")
    );
}

/// The plain output says what follows the first timestamp only under the flag
/// and only for a document with no signature.
#[test]
fn verify_says_what_follows_the_first_timestamp_under_the_flag() {
    use super::verify::{verified_with, verify_text_with, After};
    let stamp = report::Signature {
        document_timestamp: true,
        ..signature(Verdict::Intact, Some(Standing::Trusted))
    };
    let files = vec![file(vec![stamp], None)];
    let after = [After::Unchanged];
    let stamped = [After::Pages(2)];
    let report = verified_with(files, &after, Some(&stamped));
    let with = verify_text_with(&report, &after, Some(&stamped));
    assert!(
        with.contains("After the first timestamp: 2 pages"),
        "{with}"
    );
    let without = verify_text_with(&report, &after, None);
    assert!(!without.contains("After the"), "{without}");
}

#[test]
fn strict_passes_only_intact_and_trusted_signatures_in_every_document() {
    let good = || signature(Verdict::Intact, Some(Standing::Trusted));
    let pass = verified(vec![file(vec![good(), good()], None)]);
    assert!(pass.strict_passed);
    assert_eq!(verify_exit(&pass, true), Exit::Ok);

    let failing = [
        vec![file(
            vec![
                good(),
                signature(Verdict::Intact, Some(Standing::Untrusted)),
            ],
            None,
        )],
        vec![file(
            vec![signature(Verdict::Intact, Some(Standing::Expired))],
            None,
        )],
        vec![file(
            vec![signature(Verdict::Weak, Some(Standing::Trusted))],
            None,
        )],
        vec![file(vec![signature(Verdict::Altered, None)], None)],
        vec![file(vec![good()], None), file(Vec::new(), None)],
    ];
    for files in failing {
        let report = verified(files);
        assert!(!report.strict_passed, "{report:?}");
        assert_eq!(verify_exit(&report, true), Exit::Strict);
        // Without --strict, a verdict is an answer and not a failure.
        assert_eq!(verify_exit(&report, false), Exit::Ok);
    }
}

/// A list of signatures cut at the scan's bound, or past a form field that
/// could not be read, may be missing the one that is not intact: `--strict`
/// fails it however good the listed ones are, and the plain output says so.
#[test]
fn strict_fails_a_document_whose_list_of_signatures_was_cut() {
    use crate::docinfo::Limits;
    let good = || signature(Verdict::Intact, Some(Standing::Trusted));
    let cut = report::File {
        signatures_complete: false,
        ..file(vec![good(), good()], None)
    };
    let report = verified(vec![file(vec![good()], None), cut]);
    assert!(!report.strict_passed, "{report:?}");
    assert_eq!(verify_exit(&report, true), Exit::Strict);
    assert_eq!(verify_exit(&report, false), Exit::Ok);
    let plain = super::verify::verify_text(&report);
    assert_eq!(
        plain.matches("the list may not be complete").count(),
        1,
        "{plain}"
    );
    // And stderr says so once, of the cut document only.
    let said = super::verify::file_complaints("tpdf", &report);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].starts_with("tpdf: ") && said[0].contains("may not be"),
        "{said:?}"
    );
    // Each reason for an incomplete enumeration is sufficient on its own.
    use super::verify::signatures_complete;
    assert!(signatures_complete(&Limits::default()));
    assert!(!signatures_complete(&Limits {
        locked: true,
        ..Limits::default()
    }));
    assert!(!signatures_complete(&Limits {
        signatures_dropped: 1,
        ..Limits::default()
    }));
    assert!(!signatures_complete(&Limits {
        unreadable: 1,
        ..Limits::default()
    }));
    // Other limits do not cut the list of signatures.
    assert!(signatures_complete(&Limits {
        fields_dropped: 3,
        timestamps_unread: 1,
        ..Limits::default()
    }));
    // And the entry a document read by a worker gets carries the answer.
    let read = |limits: Limits| crate::docinfo::Properties {
        limits,
        ..crate::docinfo::Properties::default()
    };
    let entry = super::verify::file_report("a.pdf".into(), &read(Limits::default()));
    assert!(entry.signatures_complete);
    let entry = super::verify::file_report(
        "a.pdf".into(),
        &read(Limits {
            signatures_dropped: 2,
            ..Limits::default()
        }),
    );
    assert!(!entry.signatures_complete);
}

#[test]
fn a_document_that_could_not_be_read_outranks_every_verdict() {
    let good = || signature(Verdict::Intact, Some(Standing::Trusted));
    for (kind, exit) in [
        (ErrorKind::Unreadable, Exit::Refused),
        (ErrorKind::Refused, Exit::Refused),
        (ErrorKind::Locked, Exit::Refused),
        (ErrorKind::Failed, Exit::Internal),
    ] {
        let report = verified(vec![file(vec![good()], None), file(Vec::new(), Some(kind))]);
        assert!(!report.strict_passed);
        assert_eq!(verify_exit(&report, false), exit, "{kind:?}");
        assert_eq!(verify_exit(&report, true), exit, "{kind:?}");
    }
    let both = verified(vec![
        file(Vec::new(), Some(ErrorKind::Refused)),
        file(Vec::new(), Some(ErrorKind::Failed)),
    ]);
    assert_eq!(verify_exit(&both, false), Exit::Internal);
}

/// An appendix that touches this many pages, the listed ones only to list a
/// field: `(page, whether every field it gained is a timestamp's)`.
fn touching(pages_touched: usize, listed: &[(u32, bool)]) -> Appendix {
    let mut appendix = Appendix {
        pages_touched,
        ..Appendix::default()
    };
    appendix
        .pages_listing
        .resize_with(listed.len(), Default::default);
    for (entry, (page, timestamp)) in appendix.pages_listing.iter_mut().zip(listed) {
        entry.page = *page;
        entry.timestamp = *timestamp;
    }
    appendix
}

/// A signed field as a worker reads it, with this appendix after its range.
fn appended_to(appendix: Option<Appendix>) -> crate::docinfo::Signature {
    crate::docinfo::Signature {
        field: "Signature1".into(),
        signed: true,
        appended_bytes: if appendix.is_some() { 900 } else { 0 },
        appendix,
        ..Default::default()
    }
}

/// The report says of each appendix what the worker read, count for count:
/// nothing appended is `null`, and an appendix that touches no page is not.
#[test]
fn a_signature_reports_what_was_appended_after_it() {
    use super::verify::signature_report;
    assert_eq!(signature_report(&appended_to(None)).appendix, None);

    // Two pages list a field and a third was rewritten for more.
    let read = Appendix {
        added: 5,
        replaced: 3,
        kinds: vec!["Annot/Widget".into(), "Page".into(), "Sig".into()],
        catalog_gained: vec!["Perms".into()],
        ..touching(3, &[(2, false), (7, true)])
    };
    let said = signature_report(&appended_to(Some(read)))
        .appendix
        .expect("an appendix");
    assert_eq!(
        (said.unread, said.added, said.replaced, said.pages_touched),
        (false, 5, 3, 3)
    );
    assert_eq!(said.kinds, ["Annot/Widget", "Page", "Sig"]);
    assert_eq!(said.catalog_gained, ["Perms"]);
    let listed: Vec<(u32, bool)> = said
        .pages_listing
        .iter()
        .map(|listed| (listed.page, listed.timestamp))
        .collect();
    assert_eq!(listed, [(2, false), (7, true)]);
    assert_eq!(
        said.sentence,
        "another signature, and 3 pages were rewritten"
    );
    // What `--strict` judges is read off the two keys.
    assert_eq!(said.pages_touched - said.pages_listing.len(), 1);
}

/// What an append removed is reported as a count of its own and said in the
/// sentence: beside what arrived, and alone when nothing did.
#[test]
fn a_signature_reports_what_was_removed_after_it() {
    use super::verify::signature_report;
    let said = |appendix: Appendix| {
        signature_report(&appended_to(Some(appendix)))
            .appendix
            .expect("an appendix")
    };
    let alone = said(Appendix {
        removed: 1,
        ..touching(1, &[])
    });
    assert_eq!((alone.added, alone.replaced, alone.removed), (0, 0, 1));
    assert_eq!(
        alone.sentence,
        "1 object was removed, and 1 page was rewritten"
    );
    assert_eq!(
        said(Appendix {
            removed: 2,
            ..touching(0, &[])
        })
        .sentence,
        "2 objects were removed, and no page was rewritten"
    );
    // Beside what arrived, whatever that is called.
    let beside = said(Appendix {
        added: 1,
        removed: 1,
        kinds: vec!["stream".into()],
        ..touching(1, &[])
    });
    assert_eq!(
        beside.sentence,
        "1 object: stream, with 1 object removed, and 1 page was rewritten"
    );
    assert_eq!(
        said(Appendix {
            added: 4,
            removed: 3,
            kinds: vec!["Sig".into()],
            ..touching(2, &[])
        })
        .sentence,
        "another signature, with 3 objects removed, and 2 pages were rewritten"
    );
    // The control: with nothing removed the sentence is as it was.
    assert_eq!(
        said(touching(1, &[])).sentence,
        "0 objects, and 1 page was rewritten"
    );
}

/// An appendix that could not be read says so, and is neither `null` nor an
/// appendix that holds nothing: `unread` is the one key that tells them apart.
#[test]
fn an_appendix_that_could_not_be_read_is_reported_as_unread() {
    use super::verify::signature_report;
    let unread = signature_report(&appended_to(Some(Appendix {
        unread: true,
        ..Appendix::default()
    })))
    .appendix
    .expect("an appendix");
    assert!(unread.unread);
    assert_eq!(
        (unread.added, unread.replaced, unread.pages_touched),
        (0, 0, 0)
    );
    assert_eq!(
        unread.sentence,
        "something, but its contents could not be read"
    );

    let nothing = signature_report(&appended_to(Some(Appendix::default())))
        .appendix
        .expect("an appendix");
    assert!(!nothing.unread);
    assert_ne!(nothing.sentence, unread.sentence);
}

/// What tpdf's own long-term signing appends: validation data, which reaches
/// no page, and an archive timestamp, whose field one page lists. Both are
/// reported as what they are, and neither is more than `--strict` lets pass.
#[test]
fn tpdfs_own_long_term_revisions_are_reported_and_touch_no_page_for_more() {
    use super::verify::{after_last_signature, signature_report, After};
    let intact = |appendix: Appendix| crate::docinfo::Signature {
        integrity: Some(integrity(Verdict::Intact, None, "SHA-256", "RSA")),
        ..appended_to(Some(appendix))
    };
    let validation = intact(Appendix {
        added: 8,
        replaced: 1,
        kinds: vec!["Catalog".into(), "VRI".into(), "stream".into()],
        catalog_gained: vec!["DSS".into()],
        ..Appendix::default()
    });
    let said = signature_report(&validation).appendix.expect("an appendix");
    assert_eq!((said.added, said.replaced, said.pages_touched), (8, 1, 0));
    assert!(said.pages_listing.is_empty());
    assert_eq!(said.catalog_gained, ["DSS"]);
    assert_eq!(
        said.sentence,
        "the certificates and revocation records a signature needs to be checked later, \
         and no page was rewritten"
    );
    assert_eq!(after_last_signature(&[validation]), After::Unchanged);

    let archived = intact(Appendix {
        added: 12,
        replaced: 2,
        kinds: vec!["DocTimeStamp".into(), "Page".into()],
        catalog_gained: vec!["DSS".into()],
        ..touching(1, &[(1, true)])
    });
    let said = signature_report(&archived).appendix.expect("an appendix");
    assert_eq!(said.pages_touched, 1);
    assert_eq!(said.pages_listing.len(), 1);
    assert!(said.pages_listing[0].timestamp);
    assert_eq!(
        said.sentence,
        "the certificates and revocation records a signature needs to be checked later, \
         and a timestamp field was added to page 1's annotations (the page's content is \
         unchanged)"
    );
    assert_eq!(after_last_signature(&[archived]), After::Unchanged);
}

/// `verify` without `--json` says the row under the signature it belongs to,
/// directly under Integrity, and says nothing for a signature with none.
#[test]
fn the_text_names_what_was_appended_under_its_signature() {
    use super::verify::{signature_report, signature_text};
    let with = signature_text(&signature_report(&appended_to(Some(touching(2, &[])))));
    let lines: Vec<&str> = with.lines().collect();
    let integrity = lines
        .iter()
        .position(|line| line.starts_with("    Integrity: "))
        .expect("an integrity row");
    assert_eq!(
        lines[integrity + 1],
        "    Appended: 0 objects, and 2 pages were rewritten"
    );
    let without = signature_text(&signature_report(&appended_to(None)));
    assert!(!without.contains("Appended"), "{without}");
}

/// The report carries the level a signature's lock leaves the document at as
/// the worker read it, and `verify` without `--json` says it in a row of its
/// own: nothing for a signature that locks nothing, and for each level what
/// remains permitted.
#[test]
fn a_lock_is_reported_by_its_level_and_said_under_its_signature() {
    use super::verify::{lock_sentence, signature_report, signature_text};
    let locking = |lock: u8| crate::docinfo::Signature {
        lock,
        ..appended_to(Some(touching(0, &[])))
    };
    let row = |lock: u8| {
        let report = signature_report(&locking(lock));
        assert_eq!(report.lock, lock);
        let text = signature_text(&report);
        let lines: Vec<String> = text.lines().map(str::to_string).collect();
        let at = lines.iter().position(|line| line.starts_with("    Lock: "));
        // Under Appended: what may follow the signature, beside what did.
        if let Some(at) = at {
            assert!(lines[at - 1].starts_with("    Appended: "), "{text}");
        }
        at.map(|at| lines[at].clone())
    };
    assert_eq!(row(0), None);
    assert_eq!(
        row(1).as_deref(),
        Some("    Lock: the signature locks the document: no changes are permitted after it")
    );
    assert_eq!(
        row(2).as_deref(),
        Some(
            "    Lock: the signature locks the document: only form filling and signing are \
             permitted after it"
        )
    );
    assert_eq!(
        row(3).as_deref(),
        Some(
            "    Lock: the signature locks the document: only form filling, signing and \
             comments are permitted after it"
        )
    );
    // Level 1 is the sentence after signing, so the two cannot drift apart.
    let after = words::LOCKED.trim().trim_end_matches('.');
    assert_eq!(
        lock_sentence(1).map(str::to_lowercase),
        Some(after.to_lowercase())
    );
    // A level the specification does not define is not worded.
    assert_eq!(lock_sentence(4), None);
}

/// `--lock` is read off the line and is off without it, the help says what
/// it does, and a lock that did not read back has a sentence of its own that
/// does not call the copy good.
#[test]
fn lock_is_a_flag_of_sign_that_its_help_explains() {
    let base = "sign in.pdf -o out.pdf --identity A";
    assert!(!signed(base).lock);
    assert!(signed(&format!("{base} --lock")).lock);
    // After the separator it is a path, as every flag is.
    assert!(!signed("sign --identity A -o out.pdf -- --lock").lock);

    assert!(sign::COMMAND.usage.contains("[--lock]"));
    let summary: String = sign::COMMAND
        .summary
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    for said in [
        "--lock writes into the signature that nothing may change after it.",
        "Validation data and document timestamps can still be added",
        "a further signature is refused",
        "A certified document",
    ] {
        assert!(summary.contains(said), "`{said}` is not in: {summary}");
    }

    let said = crate::sign_finish::ReadBack::Lock.sentence("signed.pdf", "Signature1");
    assert_eq!(
        said.as_deref().unwrap_or_default(),
        "signed.pdf was written, but reading it back did not find the new signature \
         Signature1 locking the document. Do not rely on that copy."
    );
}

/// A store holding P-256 keys made from seeds, and no saved image.
struct Soft256(Vec<(Vec<u8>, u8)>);

impl Store for Soft256 {
    fn identities(&self) -> Result<Vec<Held>, String> {
        Ok(self
            .0
            .iter()
            .map(|(der, seed)| Held {
                key_file: None,
                certificate: der.clone(),
                chain: Vec::new(),
                key: Box::new(Soft::p256(*seed)),
            })
            .collect())
    }
    fn saved_image(&self) -> Result<Option<crate::signature::Image>, String> {
        Ok(None)
    }
}

/// Runs a command line in-process, returning the code, stdout and stderr.
fn ran(line: &[String], store: &dyn Store) -> (i32, String, String) {
    let env = Env {
        store,
        library_dir: PathBuf::from("/nonexistent/no-workers-here"),
        now: NOW,
        program: "tpdf".into(),
        anchors: crate::trust::Anchors::Only(&[]),
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run(line, &env, &mut out, &mut err);
    (
        code,
        String::from_utf8(out).expect("utf-8"),
        String::from_utf8(err).expect("utf-8"),
    )
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tpdf-cli-tests-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch");
    dir
}

fn line(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|p| (*p).to_string()).collect()
}

#[test]
fn a_malformed_line_exits_2_with_the_reason_on_stderr_and_nothing_on_stdout() {
    let store = Soft256(Vec::new());
    let (code, out, err) = ran(&line(&["sign", "a.pdf", "--identity", "A"]), &store);
    assert_eq!(code, 2);
    assert!(out.is_empty(), "{out}");
    assert!(err.contains("-o <out.pdf>"), "{err}");
}

/// Standard output that takes `room` bytes and then fails every write with
/// `kind`: a disk that fills under `> out.txt`, or a reader that went away.
struct Refusing {
    room: usize,
    kind: std::io::ErrorKind,
}

impl std::io::Write for Refusing {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if self.room == 0 {
            return Err(std::io::Error::from(self.kind));
        }
        let n = bytes.len().min(self.room);
        self.room -= n;
        Ok(n)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// A line run in-process against [`Refusing`]: the code and stderr.
fn ran_into(line: &[String], room: usize, kind: std::io::ErrorKind) -> (i32, String) {
    let store = Soft256(Vec::new());
    let env = Env {
        store: &store,
        library_dir: PathBuf::from("/nonexistent/no-workers-here"),
        now: NOW,
        program: "tpdf".into(),
        anchors: crate::trust::Anchors::Only(&[]),
    };
    let mut out = Refusing { room, kind };
    let mut err = Vec::new();
    let code = run(line, &env, &mut out, &mut err);
    (code, String::from_utf8(err).expect("utf-8"))
}

/// A report that did not reach standard output is not an answer: exit 3 and
/// one sentence, for a write through `say`, through `json`, cut half way, and
/// through a command that writes to `out` itself (`completions`).
#[test]
fn a_report_that_could_not_be_written_exits_3_with_one_line() {
    use std::io::ErrorKind::Other;
    for (words, room) in [
        (&["--version"][..], 0),
        (&["help", "--json"][..], 0),
        (&["help"][..], 40),
        (&["completions", "bash"][..], 0),
    ] {
        let (code, err) = ran_into(&line(words), room, Other);
        assert_eq!(code, 3, "{words:?}: {err}");
        assert_eq!(err.lines().count(), 1, "{words:?}: {err}");
        assert!(
            err.contains("could not be written to standard output"),
            "{words:?}: {err}"
        );
    }
    // The control: with room for everything, the same lines exit 0, silent.
    let (code, err) = ran_into(&line(&["--version"]), usize::MAX, Other);
    assert_eq!((code, err.as_str()), (0, ""));
}

/// `tpdf ... | head`: a reader that stopped reading ends the run quietly with
/// the command's own code, so a pipeline that works as written stays clean.
#[test]
fn a_closed_pipe_ends_the_run_quietly_with_its_own_code() {
    let (code, err) = ran_into(&line(&["help"]), 40, std::io::ErrorKind::BrokenPipe);
    assert_eq!((code, err.as_str()), (0, ""));
    // A run that failed keeps its code and its own sentence, the pipe aside.
    let (code, err) = ran_into(
        &line(&["sign", "a.pdf", "--json"]),
        0,
        std::io::ErrorKind::Other,
    );
    assert_eq!(code, 2, "{err}");
    assert!(!err.contains("standard output"), "{err}");
}

#[test]
fn signing_refusals_that_need_no_worker_exit_before_one_is_asked_for() {
    // `library_dir` names nothing, so a refusal that reached a worker would
    // come back as a failure to start one --- exit 4 --- and not as these.
    let dir = scratch("refusals");
    let input = dir.join("in.pdf");
    std::fs::write(&input, crate::sign_cms::testkeys::plain_pdf()).expect("input");
    let store = Soft256(vec![(cert(3, &Spec::new("Alice")), 3)]);
    let s = |p: &Path| p.display().to_string();

    // An identity nobody holds: 3, and no output.
    let out = dir.join("out.pdf");
    let (code, stdout, err) = ran(
        &line(&["sign", &s(&input), "-o", &s(&out), "--identity", "Bob"]),
        &store,
    );
    assert_eq!(code, 3, "{err}");
    assert!(err.contains("\"Bob\""), "{err}");
    assert!(stdout.is_empty() && !out.exists());

    // Refuse the existing output before looking up even an unknown identity.
    std::fs::write(&out, b"keep me").expect("existing");
    let (code, _, err) = ran(
        &line(&["sign", &s(&input), "-o", &s(&out), "--identity", "Bob"]),
        &store,
    );
    assert_eq!(code, 3, "{err}");
    assert!(err.contains("--force"), "{err}");
    assert_eq!(std::fs::read(&out).expect("kept"), b"keep me");

    let (code, _, err) = ran(
        &line(&[
            "sign",
            &s(&input),
            "-o",
            &s(&dir),
            "--identity",
            "Alice",
            "--force",
        ]),
        &store,
    );
    assert_eq!(code, 3, "{err}");
    assert!(err.contains("regular file"), "{err}");

    // The input under a second name: 2, before anything else.
    let alias = dir.join("alias.pdf");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&input, &alias).expect("link");
    #[cfg(windows)]
    std::fs::hard_link(&input, &alias).expect("link");
    let (code, _, err) = ran(
        &line(&[
            "sign",
            &s(&input),
            "-o",
            &s(&alias),
            "--identity",
            "Alice",
            "--force",
        ]),
        &store,
    );
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("under another name"), "{err}");

    // A missing input: 3.
    let (code, _, err) = ran(
        &line(&[
            "sign",
            &s(&dir.join("missing.pdf")),
            "-o",
            &s(&dir.join("x.pdf")),
            "--identity",
            "Alice",
        ]),
        &store,
    );
    assert_eq!(code, 3, "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

// --- the samples ------------------------------------------------------------

fn samples_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("testdata")
        .join("cli")
}

fn writing() -> bool {
    std::env::var("TPDF_CLI_SAMPLES").as_deref() == Ok("write")
}

fn integrity(verdict: Verdict, why: Option<Why>, digest: &str, method: &str) -> Integrity {
    Integrity {
        verdict,
        why,
        digest: digest.into(),
        method: method.into(),
    }
}

/// Every case the wording can take, with what this module says for it.
fn wording() -> serde_json::Value {
    let whys = [
        Why::Format,
        Why::Range,
        Why::Unreadable,
        Why::Certificate,
        Why::Algorithm,
        Why::Attributes,
        Why::Budget,
        Why::Binding,
    ];
    let mut integrities = Vec::new();
    for verdict in [
        Verdict::Intact,
        Verdict::Weak,
        Verdict::Altered,
        Verdict::Broken,
        Verdict::Unchecked,
    ] {
        let mut shapes = vec![
            integrity(verdict, None, "SHA-256", "RSA"),
            integrity(verdict, None, "", ""),
            integrity(verdict, None, "SHA-1", ""),
        ];
        if verdict == Verdict::Unchecked {
            shapes.extend(whys.iter().map(|w| integrity(verdict, Some(*w), "", "")));
        }
        for shape in shapes {
            for appended in [0_u64, 9_101] {
                for follows in [false, true] {
                    integrities.push(serde_json::json!({
                        "integrity": shape,
                        "appended": appended,
                        "trust_follows": follows,
                        "sentence": words::integrity_sentence(&shape, appended, follows),
                    }));
                }
            }
        }
    }

    let doubts = [
        None,
        Some(Doubt::Incomplete),
        Some(Doubt::Root),
        Some(Doubt::Dates),
        Some(Doubt::Purpose),
        Some(Doubt::Rejected),
        Some(Doubt::Certificate),
        Some(Doubt::Unavailable),
        Some(Doubt::Timestamping),
        Some(Doubt::NotInForce),
    ];
    // Judged now, or at the time a trusted timestamp attests.
    let moments = ["", "2026-08-21 12:00:00 UTC"];
    let mut trusts = Vec::new();
    for standing in [
        Standing::Trusted,
        Standing::TrustedAtTimestamp,
        Standing::Expired,
        Standing::NotYetValid,
        Standing::Untrusted,
        Standing::Unchecked,
    ] {
        for store in [
            Some(TrustStore::Mac),
            Some(TrustStore::Windows),
            Some(TrustStore::Linux),
            None,
        ] {
            for why in doubts {
                for ((from, until), attested_at) in [
                    ("", ""),
                    ("2026-01-02 03:04:05 UTC", "2027-01-02 03:04:05 UTC"),
                ]
                .into_iter()
                .flat_map(|dates| moments.map(|m| (dates, m)))
                {
                    let trust = Trust {
                        standing,
                        why,
                        store,
                        attested_at: attested_at.into(),
                    };
                    trusts.push(serde_json::json!({
                        "trust": trust,
                        "from": from,
                        "until": until,
                        "sentence": words::trust_sentence(&trust, from, until),
                    }));
                }
            }
        }
    }

    let intact = integrity(Verdict::Intact, None, "SHA-256", "RSA");
    let cases: Vec<Vec<(String, bool, Option<Integrity>)>> = vec![
        vec![("Signature1".into(), true, Some(intact.clone()))],
        vec![
            ("Signature1".into(), false, Some(intact.clone())),
            ("Signature2".into(), true, Some(intact.clone())),
        ],
        vec![
            ("Signature1".into(), false, Some(intact.clone())),
            (
                "Signature2".into(),
                false,
                Some(integrity(Verdict::Altered, None, "", "")),
            ),
            ("Signature3".into(), true, Some(intact.clone())),
        ],
        vec![
            (
                "Signature1".into(),
                false,
                Some(integrity(Verdict::Unchecked, Some(Why::Format), "", "")),
            ),
            ("Signature2".into(), false, None),
            ("Signature3".into(), true, Some(intact.clone())),
        ],
        vec![(
            "Signature1".into(),
            true,
            Some(integrity(Verdict::Broken, None, "", "")),
        )],
        vec![(
            "Signature1".into(),
            true,
            Some(integrity(Verdict::Weak, None, "SHA-1", "RSA")),
        )],
        vec![("Signature1".into(), false, Some(intact.clone()))],
    ];
    // The same signings, each again with a timestamp on the new signature:
    // sound and named, sound and unnamed, and one that does not check out ---
    // whose words are the properties dialog's, whatever the verdict.
    let trusted = Trust {
        standing: Standing::Trusted,
        why: None,
        store: Some(TrustStore::Mac),
        attested_at: String::new(),
    };
    let stranger = Trust {
        standing: Standing::Untrusted,
        why: Some(Doubt::Root),
        store: Some(TrustStore::Windows),
        attested_at: String::new(),
    };
    let stamps: [Option<(&str, Integrity, Option<Trust>)>; 5] = [
        None,
        Some((
            "Acme Time Authority",
            integrity(Verdict::Intact, None, "SHA-256", "ECDSA P-256"),
            Some(trusted),
        )),
        // Checks out, from an authority nobody vouches for: what a token
        // substituted over plain HTTP looks like, and it must say so.
        Some((
            "Somebody Else",
            integrity(Verdict::Intact, None, "SHA-256", "RSA"),
            Some(stranger),
        )),
        Some(("", integrity(Verdict::Intact, None, "SHA-256", "RSA"), None)),
        Some((
            "Acme Time Authority",
            integrity(Verdict::Broken, None, "", ""),
            None,
        )),
    ];
    let mut after = Vec::new();
    for (stamp_at, stamp) in stamps.iter().enumerate() {
        for (n, signatures) in cases.iter().enumerate() {
            let field = signatures
                .iter()
                .find(|(_, ours, _)| *ours)
                .map_or("Signature2".to_string(), |(f, _, _)| f.clone());
            let path = format!("/tmp/signed-{stamp_at}-{n}.pdf");
            let name = format!("signed-{stamp_at}-{n}.pdf");
            let when = "2026-09-28 10:11:12 UTC";
            // Past dates, for `scripts/check_dates.py`: only the expired and
            // not-yet-valid sentences show them, and neither is among these.
            let (from, until) = ("2025-01-02 03:04:05 UTC", "2026-01-02 03:04:05 UTC");
            let stamp_json = stamp.as_ref().map(|(by, i, trust)| {
                serde_json::json!({
                    "when": when,
                    "authority": if by.is_empty() {
                        serde_json::Value::Null
                    } else {
                        serde_json::json!({
                            "subject": format!("CN={by}"),
                            "subject_cn": by,
                            "from": from,
                            "until": until,
                        })
                    },
                    "integrity": i,
                    "trust": trust,
                    "attested": matches!(i.verdict, Verdict::Intact | Verdict::Weak),
                })
            });
            let sentences = stamp.as_ref().map(|(by, i, trust)| {
                let (from, until) = if by.is_empty() {
                    ("", "")
                } else {
                    (from, until)
                };
                (
                    words::timestamp_sentence(when, by, Some(i), false),
                    trust
                        .as_ref()
                        .map(|trust| words::authority_sentence(trust, from, until)),
                )
            });
            after.push(serde_json::json!({
                "signed": {
                    "path": path,
                    "field": field,
                    "signatures": signatures.iter().map(|(f, ours, i)| serde_json::json!({
                        "field": f, "ours": ours, "integrity": i,
                        "timestamp": if *ours { stamp_json.clone() } else { None },
                    })).collect::<Vec<_>>(),
                },
                "sentence": words::after_signing(
                    &name,
                    &field,
                    false,
                    signatures,
                    sentences.as_ref().map(|(t, a)| (t.as_str(), a.as_deref())),
                    &[],
                ),
            }));
        }
    }
    // A long-term signing's archive timestamp after the new signature, intact
    // and not: named apart from the earlier signatures, never among them.
    for archive in [
        integrity(Verdict::Intact, None, "SHA-256", "ECDSA P-256"),
        integrity(Verdict::Broken, None, "", ""),
    ] {
        let signatures = [
            ("Signature1".to_string(), false, Some(intact.clone())),
            ("Signature2".to_string(), true, Some(intact.clone())),
        ];
        let archives = [("Signature3".to_string(), Some(archive.clone()))];
        after.push(serde_json::json!({
            "signed": {
                "path": "/tmp/signed-archive.pdf",
                "field": "Signature2",
                "signatures": signatures
                    .iter()
                    .map(|(f, ours, i)| serde_json::json!({
                        "field": f, "ours": ours, "integrity": i, "timestamp": null,
                    }))
                    .chain(archives.iter().map(|(f, i)| serde_json::json!({
                        "field": f, "ours": false, "integrity": i, "timestamp": null,
                        "archive": true,
                    })))
                    .collect::<Vec<_>>(),
            },
            "sentence": words::after_signing(
                "signed-archive.pdf",
                "Signature2",
                false,
                &signatures,
                None,
                &archives,
            ),
        }));
    }
    // A signature that locks the document: alone, after an earlier one, and
    // not checked again for want of budget, which is told nothing of a lock
    // nobody read. Then one whose lock is at another level, which is not the
    // lock the sentence is about.
    let budget = Some(integrity(Verdict::Unchecked, Some(Why::Budget), "", ""));
    for (n, (earlier, ours, lock)) in [
        (false, Some(intact.clone()), 1_u8),
        (true, Some(intact.clone()), 1),
        (true, budget, 1),
        (false, Some(intact.clone()), 2),
    ]
    .into_iter()
    .enumerate()
    {
        let mut signatures = Vec::new();
        if earlier {
            signatures.push(("Signature1".to_string(), false, Some(intact.clone())));
        }
        let field = format!("Signature{}", signatures.len() + 1);
        signatures.push((field.clone(), true, ours));
        after.push(serde_json::json!({
            "signed": {
                "path": format!("/tmp/signed-locked-{n}.pdf"),
                "field": field,
                "signatures": signatures
                    .iter()
                    .map(|(f, ours, i)| serde_json::json!({
                        "field": f, "ours": ours, "integrity": i, "timestamp": null,
                        "lock": if *ours { lock } else { 0 },
                    }))
                    .collect::<Vec<_>>(),
            },
            "sentence": words::after_signing(
                &format!("signed-locked-{n}.pdf"),
                &field,
                lock == 1,
                &signatures,
                None,
                &[],
            ),
        }));
    }

    // The Appended row: an appendix that could not be read, and each thing
    // an appendix is called over each thing it does to pages.
    let mut appended = vec![Appendix {
        unread: true,
        ..Appendix::default()
    }];
    let called = |added: usize, kinds: &[&str], catalog_gained: &[&str]| Appendix {
        added,
        replaced: 1,
        kinds: kinds.iter().map(|kind| (*kind).to_string()).collect(),
        catalog_gained: catalog_gained
            .iter()
            .map(|key| (*key).to_string())
            .collect(),
        ..Appendix::default()
    };
    let callings = [
        called(14, &["Catalog", "VRI", "stream"], &["DSS"]),
        // Validation data and a signature: the validation data is named.
        called(14, &["Catalog", "Sig", "stream"], &["DSS"]),
        called(4, &["Annot/Widget", "Page", "Sig"], &[]),
        called(2, &["Page", "stream"], &["Metadata"]),
        called(0, &["Page"], &[]),
        called(0, &[], &[]),
        called(1, &[], &[]),
    ];
    for what in callings.clone() {
        for pages in [
            touching(0, &[]),
            touching(1, &[]),
            touching(3, &[]),
            touching(1, &[(2, false)]),
            touching(1, &[(2, true)]),
            touching(2, &[(1, false), (4, false)]),
            touching(2, &[(1, true), (4, true)]),
            touching(3, &[(1, false), (2, true), (4, false)]),
            // One page lists a field and two were rewritten for more.
            touching(3, &[(2, false)]),
        ] {
            appended.push(Appendix {
                pages_touched: pages.pages_touched,
                pages_listing: pages.pages_listing,
                ..what.clone()
            });
        }
    }
    // With objects removed: one and several, beside each thing an appendix
    // is called and beside nothing arriving at all, over no page and one.
    let nothing_arrived = Appendix::default();
    for what in callings.iter().chain([&nothing_arrived]) {
        for removed in [1, 3] {
            for pages_touched in [0, 1] {
                appended.push(Appendix {
                    removed,
                    pages_touched,
                    ..what.clone()
                });
            }
        }
    }
    let appended: Vec<serde_json::Value> = appended
        .iter()
        .map(|appendix| {
            serde_json::json!({
                "appendix": appendix,
                "sentence": super::verify::appendix_sentence(appendix),
            })
        })
        .collect();

    // Every shape `afterRedaction` has: verified or not, one or several of
    // each count, one reason or several, changed or not.
    let mut after_redaction = Vec::new();
    let reasons: [Vec<String>; 3] = [
        Vec::new(),
        vec![
            "page 1: object 0 is of kind path and overlaps the region; only text is removed here"
                .into(),
        ],
        vec![
            "4711-0815 is still in the file, on page 2".into(),
            "page 2: the removed area could not be shown unreadable. the engine rejected the image"
                .into(),
        ],
    ];
    let none: Vec<String> = Vec::new();
    for (regions, shows) in [(1, 1), (3, 2), (0, 0)] {
        for why in &reasons {
            for changed in [false, true] {
                let verified = why.is_empty();
                after_redaction.push(serde_json::json!({
                    "applied": {
                        "regions": regions,
                        "shows": shows,
                        "verified": verified,
                        "why": why,
                        "notes": none,
                        "changed": changed,
                    },
                    "sentence": words::after_redaction(regions, shows, verified, why, &none, changed),
                }));
            }
        }
    }
    // A clean verdict that covers less than usual: one note, and two.
    let sized = "page 1: the marked areas held no text, so the check was sized from the smallest \
                 print left on the page: nothing 8.7 pt or larger is readable there"
        .to_string();
    for notes in [
        vec![sized.clone()],
        vec![sized.clone(), sized.replace("page 1", "page 3")],
    ] {
        for changed in [false, true] {
            after_redaction.push(serde_json::json!({
                "applied": {
                    "regions": 1,
                    "shows": 2,
                    "verified": true,
                    "why": none,
                    "notes": notes,
                    "changed": changed,
                },
                "sentence": words::after_redaction(1, 2, true, &none, &notes, changed),
            }));
        }
    }

    // A timestamp's row: every verdict in the three shapes, the unchecked one
    // with every reason; with no verdict at all; named and unnamed; attached
    // to a signature and a document timestamp.
    let mut timestamps = Vec::new();
    let mut stamp_shapes: Vec<Option<Integrity>> = vec![None];
    for verdict in [
        Verdict::Intact,
        Verdict::Weak,
        Verdict::Altered,
        Verdict::Broken,
        Verdict::Unchecked,
    ] {
        stamp_shapes.push(Some(integrity(verdict, None, "SHA-256", "ECDSA P-256")));
        stamp_shapes.push(Some(integrity(verdict, None, "", "")));
        if verdict == Verdict::Unchecked {
            stamp_shapes.extend(
                whys.iter()
                    .map(|w| Some(integrity(verdict, Some(*w), "", ""))),
            );
        }
    }
    for shape in &stamp_shapes {
        for by in ["Acme Time Authority", ""] {
            for document in [false, true] {
                let when = "2026-08-21 12:00:00 UTC";
                timestamps.push(serde_json::json!({
                    "when": when,
                    "by": by,
                    "integrity": shape,
                    "document": document,
                    "sentence": words::timestamp_sentence(when, by, shape.as_ref(), document),
                }));
            }
        }
    }
    // The authority's row: every standing, store and reason, both date pairs.
    let mut authorities = Vec::new();
    for standing in [
        Standing::Trusted,
        Standing::TrustedAtTimestamp,
        Standing::Expired,
        Standing::NotYetValid,
        Standing::Untrusted,
        Standing::Unchecked,
    ] {
        for store in [
            Some(TrustStore::Mac),
            Some(TrustStore::Windows),
            Some(TrustStore::Linux),
            None,
        ] {
            for why in doubts {
                for ((from, until), attested_at) in [
                    ("", ""),
                    ("2026-01-02 03:04:05 UTC", "2027-01-02 03:04:05 UTC"),
                ]
                .into_iter()
                .flat_map(|dates| moments.map(|m| (dates, m)))
                {
                    let trust = Trust {
                        standing,
                        why,
                        store,
                        attested_at: attested_at.into(),
                    };
                    authorities.push(serde_json::json!({
                        "trust": trust,
                        "from": from,
                        "until": until,
                        "sentence": words::authority_sentence(&trust, from, until),
                    }));
                }
            }
        }
    }

    // A revocation row: every standing, in the shapes each can take --- every
    // reason a revocation gives, every gap, every basis, both sources --- for
    // the signer's certificate and an authority's.
    let mut revocations = Vec::new();
    let mut chains = Vec::new();
    {
        use crate::revocation::{Basis, Gap, Reason, Revocation, Source, Status};
        let bases = [Basis::Attested, Basis::Stated, Basis::Claimed, Basis::Now];
        let reasons = [
            None,
            Some(Reason::Unspecified),
            Some(Reason::KeyCompromise),
            Some(Reason::CaCompromise),
            Some(Reason::AffiliationChanged),
            Some(Reason::Superseded),
            Some(Reason::CessationOfOperation),
            Some(Reason::CertificateHold),
            Some(Reason::RemoveFromCrl),
            Some(Reason::PrivilegeWithdrawn),
            Some(Reason::AaCompromise),
        ];
        let gaps = [
            None,
            Some(Gap::Unreadable),
            Some(Gap::Bound),
            Some(Gap::Issuer),
            Some(Gap::Signature),
            Some(Gap::Unauthorised),
            Some(Gap::Algorithm),
            Some(Gap::Unsupported),
            Some(Gap::Stale),
            Some(Gap::Expired),
            Some(Gap::Dates),
            Some(Gap::Budget),
        ];
        let at = |basis: Basis| Revocation {
            basis,
            moment: "2026-08-21 12:00:00 UTC".into(),
            ..Revocation::default()
        };
        let answered = |basis: Basis, standing: Status, source: Source, next: &str| Revocation {
            standing,
            source: Some(source),
            issued: "2026-08-20 09:00:00 UTC".into(),
            next: next.into(),
            ..at(basis)
        };
        let mut shapes = Vec::new();
        for basis in bases {
            shapes.push(at(basis));
            for why in gaps {
                shapes.push(Revocation {
                    standing: Status::Unchecked,
                    why,
                    ..at(basis)
                });
            }
            for source in [Source::Ocsp, Source::Crl] {
                for next in ["", "2026-08-27 09:00:00 UTC"] {
                    shapes.push(answered(basis, Status::Good, source, next));
                    shapes.push(answered(basis, Status::Unknown, source, next));
                }
                for reason in reasons {
                    for after_moment in [false, true] {
                        shapes.push(Revocation {
                            revoked: "2026-08-01 00:00:00 UTC".into(),
                            reason,
                            after_moment,
                            ..answered(basis, Status::Revoked, source, "2026-08-27 09:00:00 UTC")
                        });
                    }
                }
            }
        }
        for shape in &shapes {
            for authority in [false, true] {
                revocations.push(serde_json::json!({
                    "revocation": shape,
                    "authority": authority,
                    "sentence": words::revocation_sentence(shape, authority),
                }));
            }
        }

        // A chain row: every revocation shape on the certificate above the
        // leaf, which then decides or is outweighed by nothing; each answer
        // but `good` on the leaf, with a good certificate above it and alone;
        // a longer good chain; the bound; and the three ways an issuer is
        // named --- each for the signer and for an authority.
        use crate::revocation::chain::{combine, End, Judged};
        let good = answered(
            Basis::Attested,
            Status::Good,
            Source::Ocsp,
            "2026-08-27 09:00:00 UTC",
        );
        let named = |cn: &str, subject: &str, revocation: &Revocation| Judged {
            subject: subject.into(),
            subject_cn: cn.into(),
            serial: "07".into(),
            revocation: revocation.clone(),
        };
        let leaf = |revocation: &Revocation| named("A. Signer", "CN=A. Signer", revocation);
        let issuer =
            |revocation: &Revocation| named("An Issuing CA", "CN=An Issuing CA,O=Acme", revocation);
        let mut built = Vec::new();
        for shape in &shapes {
            built.push(combine(vec![leaf(&good), issuer(shape)], 0, End::Root));
        }
        // One of each answer the leaf's own can decide with: the chain's
        // sentence then names only the answer, never its detail.
        let mut heads: Vec<&Revocation> = Vec::new();
        for shape in shapes.iter().filter(|s| s.standing != Status::Good) {
            if !heads
                .iter()
                .any(|h| (h.standing, h.after_moment) == (shape.standing, shape.after_moment))
            {
                heads.push(shape);
            }
        }
        for shape in &heads {
            built.push(combine(vec![leaf(shape), issuer(&good)], 0, End::Root));
            for end in [End::Root, End::NoIssuer] {
                built.push(combine(vec![leaf(shape)], 0, end));
            }
        }
        built.push(combine(vec![leaf(&good)], 0, End::Root));
        built.push(combine(
            vec![leaf(&good), issuer(&good), issuer(&good), issuer(&good)],
            0,
            End::Root,
        ));
        built.push(combine(vec![leaf(&good), issuer(&good)], 3, End::Root));
        built.push(combine(vec![leaf(&good), issuer(&good)], 1, End::Root));
        let unknown = heads
            .iter()
            .find(|h| h.standing == Status::Unknown)
            .copied()
            .expect("an unknown");
        built.push(combine(vec![leaf(unknown), issuer(&good)], 2, End::Root));
        for (cn, subject) in [("", "CN=An Issuing CA,O=Acme"), ("", "")] {
            built.push(combine(
                vec![leaf(&good), named(cn, subject, &good)],
                0,
                End::Root,
            ));
            built.push(combine(
                vec![leaf(&good), named(cn, subject, &at(Basis::Attested))],
                0,
                End::NoIssuer,
            ));
        }
        for chain in built {
            for authority in [false, true] {
                chains.push(serde_json::json!({
                    "chain": chain,
                    "authority": authority,
                    "sentence": words::chain_sentence(&chain, authority),
                    "issuers": chain
                        .certificates
                        .iter()
                        .skip(1)
                        .map(|c| words::revocation_sentence_about(
                            &c.revocation,
                            authority,
                            &words::issuing_certificate(c),
                        ))
                        .collect::<Vec<_>>(),
                }));
            }
        }
    }

    let pades: Vec<serde_json::Value> = [
        crate::pades::Level::B,
        crate::pades::Level::T,
        crate::pades::Level::Lt,
        crate::pades::Level::Lta,
    ]
    .iter()
    .map(|level| serde_json::json!({ "level": level, "sentence": words::pades_sentence(*level) }))
    .collect();
    serde_json::json!({
        "integrity": integrities,
        "trust": trusts,
        "timestamp": timestamps,
        "authority": authorities,
        "revocation": revocations,
        "chain": chains,
        "after_signing": after,
        "after_redaction": after_redaction,
        "appended": appended,
        "pades": pades,
        // The window offers these by name and the tool takes their names:
        // `signtimestamp.test.ts` holds its list to this one.
        "timestamp_servers": crate::tsa::SERVERS,
    })
}

fn full_signature() -> report::Signature {
    let integrity = integrity(Verdict::Intact, None, "SHA-256", "RSA");
    let trust = Trust {
        standing: Standing::Untrusted,
        why: Some(Doubt::Root),
        store: Some(TrustStore::Mac),
        attested_at: String::new(),
    };
    report::Signature {
        document_timestamp: false,
        field: "Signature1".into(),
        signer: "First Signer".into(),
        signer_sha256: Some("ab".repeat(32)),
        issuer: "tpdf test root CA".into(),
        claimed_time: "2026-09-26 20:20:13 +02:00".into(),
        covers_whole_file: false,
        appended_bytes: 9_101,
        // What long-term signing appends: validation data, and an archive
        // timestamp whose field the first page lists.
        appendix: Some(super::verify::appendix_report(&Appendix {
            added: 12,
            replaced: 2,
            kinds: [
                "Annot/Widget",
                "Catalog",
                "DocTimeStamp",
                "Page",
                "VRI",
                "stream",
                "untyped",
            ]
            .map(String::from)
            .to_vec(),
            catalog_gained: vec!["DSS".into()],
            ..touching(1, &[(1, true)])
        })),
        lock: 1,
        integrity: report::IntegrityReport {
            verdict: integrity.verdict,
            why: None,
            digest: integrity.digest.clone(),
            method: integrity.method.clone(),
            sentence: words::integrity_sentence(&integrity, 9_101, true),
        },
        trust: Some(report::TrustReport {
            standing: trust.standing,
            why: trust.why,
            store: trust.store,
            attested_at: trust.attested_at.clone(),
            sentence: words::trust_sentence(&trust, "", ""),
        }),
        revocation: Some(super::verify::revocation_report(
            &crate::revocation::Revocation {
                standing: crate::revocation::Status::Good,
                why: None,
                source: Some(crate::revocation::Source::Ocsp),
                issued: "2026-09-26 12:00:00 UTC".into(),
                next: "2026-09-27 12:00:00 UTC".into(),
                revoked: String::new(),
                reason: None,
                basis: crate::revocation::Basis::Claimed,
                moment: "2026-09-26 18:20:13 UTC".into(),
                after_moment: false,
            },
            false,
        )),
        revocation_chain: Some(super::verify::chain_report(&sample_chain(), false)),
        pades_level: Some(crate::pades::Level::Lta),
        pades: Some(words::pades_sentence(crate::pades::Level::Lta)),
        timestamp: Some(super::verify::timestamp_report(
            &crate::docinfo::Timestamp {
                when: "2026-09-26 18:20:14 UTC".into(),
                authority: Some(crate::docinfo::Certificate {
                    subject: "CN=Acme Time Authority".into(),
                    subject_cn: "Acme Time Authority".into(),
                    ..crate::docinfo::Certificate::default()
                }),
                integrity: Some(Integrity {
                    verdict: Verdict::Intact,
                    why: None,
                    digest: "SHA-256".into(),
                    method: "ECDSA P-256".into(),
                }),
                trust: Some(Trust {
                    standing: Standing::Untrusted,
                    why: Some(Doubt::Root),
                    store: Some(TrustStore::Mac),
                    attested_at: String::new(),
                }),
                attested: true,
                revocation: Some(crate::revocation::Revocation {
                    basis: crate::revocation::Basis::Stated,
                    moment: "2026-09-26 18:20:14 UTC".into(),
                    ..crate::revocation::Revocation::default()
                }),
                // The authority's certificate issued straight by a root: a
                // chain of one, whose row the dialog does not show.
                revocation_chain: Some(crate::revocation::chain::Chain {
                    certificates: vec![crate::revocation::chain::Judged {
                        subject: "CN=Acme Time Authority".into(),
                        subject_cn: "Acme Time Authority".into(),
                        serial: "0B".into(),
                        revocation: crate::revocation::Revocation {
                            basis: crate::revocation::Basis::Stated,
                            moment: "2026-09-26 18:20:14 UTC".into(),
                            ..crate::revocation::Revocation::default()
                        },
                    }],
                    standing: crate::revocation::Status::None,
                    decided_by: Some(0),
                    ..crate::revocation::chain::Chain::default()
                }),
            },
            false,
        )),
    }
}

/// The signer's chain in the sample: the signer good and its issuing
/// authority good, from OCSP responses in the document.
fn sample_chain() -> crate::revocation::chain::Chain {
    let good = crate::revocation::Revocation {
        standing: crate::revocation::Status::Good,
        why: None,
        source: Some(crate::revocation::Source::Ocsp),
        issued: "2026-09-26 12:00:00 UTC".into(),
        next: "2026-09-27 12:00:00 UTC".into(),
        revoked: String::new(),
        reason: None,
        basis: crate::revocation::Basis::Claimed,
        moment: "2026-09-26 18:20:13 UTC".into(),
        after_moment: false,
    };
    crate::revocation::chain::combine(
        vec![
            crate::revocation::chain::Judged {
                subject: "CN=First Signer".into(),
                subject_cn: "First Signer".into(),
                serial: "05".into(),
                revocation: good.clone(),
            },
            crate::revocation::chain::Judged {
                subject: "CN=tpdf test issuing CA".into(),
                subject_cn: "tpdf test issuing CA".into(),
                serial: "07".into(),
                revocation: good,
            },
        ],
        0,
        crate::revocation::chain::End::Root,
    )
}

fn bare_signature() -> report::Signature {
    let integrity = integrity(Verdict::Unchecked, Some(Why::Format), "", "");
    report::Signature {
        document_timestamp: false,
        field: "Signature2".into(),
        signer: String::new(),
        signer_sha256: None,
        issuer: String::new(),
        claimed_time: String::new(),
        covers_whole_file: true,
        appended_bytes: 0,
        appendix: None,
        lock: 0,
        integrity: report::IntegrityReport {
            verdict: integrity.verdict,
            why: integrity.why,
            digest: String::new(),
            method: String::new(),
            sentence: words::integrity_sentence(&integrity, 0, false),
        },
        trust: None,
        timestamp: None,
        revocation: None,
        revocation_chain: None,
        pades_level: None,
        pades: None,
    }
}

/// One sample of each JSON document, every optional field both ways.
fn samples() -> Vec<(&'static str, String)> {
    let pretty = |value: &dyn erased::Json| value.pretty();
    let usable = report::Usable {
        id: "2a144cdb0facc6919f9163d7776c3c2f7f35bbd23021c002d61c29c7f0819c74".into(),
        sha1: "9f1c0d3b7a52e84c6d10b2a4f3e85c7791d0a6be".into(),
        subject: "A. Signer".into(),
        issuer: "An Issuing CA".into(),
        expires: "2027-09-26 00:00:00 UTC".into(),
        method: "RSA 3072".into(),
    };
    let identities = report::Identities {
        schema: report::SCHEMA,
        command: "identities".into(),
        usable: vec![usable.clone()],
        not_usable: vec![report::NotUsable {
            id: "f526049003c94827b7f211c5f5bfecb156d4fdb300ed41ea722431d109b75531".into(),
            sha1: "4be07d19c2a3f6508e1d9b47a6c05f3e2d81b7c0".into(),
            subject: "Developer ID Application: A. Signer (TEAMID1234)".into(),
            why: "it is issued for code signing, not for signing documents".into(),
        }],
    };
    let verify = verified(vec![
        report::File {
            path: "contract.pdf".into(),
            error: None,
            signatures: vec![full_signature(), bare_signature()],
            signatures_complete: true,
        },
        report::File {
            path: "locked.pdf".into(),
            error: Some(report::FileError {
                kind: ErrorKind::Locked,
                message: "locked.pdf is encrypted with a password, and its signatures cannot be \
                          read without it --- open it in tpdf to check them"
                    .into(),
            }),
            signatures: Vec::new(),
            signatures_complete: false,
        },
    ]);
    let summary = words::after_signing(
        "contract-signed.pdf",
        "Signature2",
        false,
        &[
            (
                "Signature1".into(),
                false,
                Some(integrity(Verdict::Intact, None, "SHA-256", "RSA")),
            ),
            (
                "Signature2".into(),
                true,
                Some(integrity(Verdict::Intact, None, "SHA-256", "RSA")),
            ),
        ],
        None,
        &[],
    );
    let sign = report::Signed {
        schema: report::SCHEMA,
        command: "sign".into(),
        input: "contract.pdf".into(),
        output: "contract-signed.pdf".into(),
        field: "Signature2".into(),
        identity: usable,
        visible: true,
        appearance: Some(report::Appearance {
            page: 2,
            rect: [72.0, 600.0, 220.0, 70.0],
            image: Some([78.0, 610.0, 98.0, 49.0]),
            font_size: 8.512,
            lines: vec![report::DrawnLine {
                text: "Digitally signed by".into(),
                rect: [185.149, 622.064, 74.851, 9.84],
                baseline: 629.989,
            }],
        }),
        signatures: vec![full_signature(), bare_signature()],
        summary,
    };
    // A signature, and an archive timestamp an earlier run added.
    let covered = vec!["Signature1".to_string(), "Signature2".to_string()];
    let kinds = [
        ("Signature1".to_string(), false),
        ("Signature2".to_string(), true),
    ];
    let long_term = report::LongTerm {
        schema: report::SCHEMA,
        command: "long-term".into(),
        input: "contract-signed.pdf".into(),
        output: "contract-kept.pdf".into(),
        summary: words::after_long_term("contract-kept.pdf", &kinds, "Signature3"),
        covered,
        archive: "Signature3".into(),
        signatures: vec![full_signature(), bare_signature()],
    };
    // A document timestamp, then validation data and an archive timestamp.
    let timestamp = report::Timestamp {
        schema: report::SCHEMA,
        command: "timestamp".into(),
        input: "invoice.pdf".into(),
        output: "invoice-kept.pdf".into(),
        timestamp: "Signature1".into(),
        archive: Some("Signature2".into()),
        signatures: vec![full_signature(), bare_signature()],
        summary: super::timestamp::summary(
            "invoice-kept.pdf",
            "Signature1",
            Some(&words::after_long_term(
                "invoice-kept.pdf",
                &[("Signature1".to_string(), true)],
                "Signature2",
            )),
        ),
    };
    vec![
        (
            "print",
            pretty(&report::Printed {
                schema: report::SCHEMA,
                command: "print".into(),
                input: "report.pdf".into(),
                printer: "Office".into(),
                pages: 3,
                job: Some(42),
            }),
        ),
        (
            "render",
            pretty(&report::Rendered {
                schema: report::SCHEMA,
                command: "render".into(),
                input: "source.pdf".into(),
                output: "page.png".into(),
                page: 1,
                dpi: 144,
                width_px: 1200,
                height_px: 1600,
            }),
        ),
        (
            "ocr",
            pretty(&report::Ocr {
                schema: report::SCHEMA,
                command: "ocr".into(),
                input: "scan.pdf".into(),
                output: "searchable.pdf".into(),
                engine: "vision (26A428)".into(),
                pages: vec![
                    report::OcrPage {
                        page: 1,
                        words: 412,
                    },
                    report::OcrPage { page: 4, words: 7 },
                ],
                already_text: vec![2],
                nothing_read: vec![3],
                refused: vec![5],
                signatures_invalidated: 1,
                signatures_unknown: false,
            }),
        ),
        (
            "hidden",
            pretty(&report::Hidden {
                schema: report::SCHEMA,
                command: "hidden".into(),
                input: "released.pdf".into(),
                pages: 12,
                found: vec![
                    report::HiddenText {
                        page: 2,
                        text: "Jane Example".into(),
                        rect: [100.3, 103.4, 175.5, 114.4],
                        characters: 11,
                        off_page: false,
                    },
                    report::HiddenText {
                        page: 5,
                        text: "Draft 3, not for release".into(),
                        rect: [-240.0, 20.0, -96.5, 31.0],
                        characters: 20,
                        off_page: true,
                    },
                ],
                compared: 18_240,
                unjudged: 310,
                without_text: vec![7, 8],
                not_compared: vec![12],
            }),
        ),
        (
            "images",
            pretty(&report::ImagesMade {
                schema: report::SCHEMA,
                command: "images".into(),
                output: "album.pdf".into(),
                pages: vec![
                    report::ImagePage {
                        page: 1,
                        source: "front.jpg".into(),
                        width_pt: 595.0,
                        height_pt: 842.0,
                    },
                    report::ImagePage {
                        page: 2,
                        source: "plan.png".into(),
                        width_pt: 842.0,
                        height_pt: 595.0,
                    },
                ],
            }),
        ),
        (
            "protect",
            pretty(&report::Protected {
                schema: report::SCHEMA,
                command: "protect".into(),
                input: "report.pdf".into(),
                output: "report protected.pdf".into(),
                pages: 12,
                protected: true,
                was_protected: false,
                signatures_invalidated: 0,
                signatures_unknown: false,
            }),
        ),
        (
            "compress",
            pretty(&report::Compressed {
                schema: report::SCHEMA,
                command: "compress".into(),
                input: "scan.pdf".into(),
                output: Some("scan smaller.pdf".into()),
                written: true,
                pages: 12,
                preset: Some("balanced".into()),
                dpi: Some(150),
                quality: Some(75),
                jpeg: Some(true),
                bytes_before: 8_412_330,
                bytes_after: 1_902_118,
                saved_percent: 77,
                pictures_total: Some(14),
                pictures_changed: Some(9),
                preview: Some("scan preview.png".into()),
                signatures_invalidated: 0,
                signatures_unknown: false,
            }),
        ),
        (
            "form",
            pretty(&report::FormAdded {
                schema: report::SCHEMA,
                command: "form".into(),
                input: "letter.pdf".into(),
                output: "letter form.pdf".into(),
                pages: 2,
                added: vec![
                    report::AddedField {
                        name: "Name".into(),
                        kind: report::FieldKind::Text,
                        multiline: false,
                        page: 1,
                        rect: [72.0, 100.0, 250.0, 20.0],
                    },
                    report::AddedField {
                        name: "Agree".into(),
                        kind: report::FieldKind::Checkbox,
                        multiline: false,
                        page: 2,
                        rect: [72.0, 240.5, 14.0, 14.0],
                    },
                ],
                fields_before: 0,
                fields_after: 2,
                signatures_invalidated: 0,
                signatures_unknown: false,
            }),
        ),
        ("annotation-error", {
            let mut out = Vec::new();
            let status = search::annotation_refusal(
                true,
                "This match contains turned text",
                &mut out,
                &mut Vec::new(),
            );
            assert_eq!(status, Exit::Refused);
            String::from_utf8(out).unwrap().trim_end().to_owned()
        }),
        (
            "command-error",
            pretty(&report::Failed {
                schema: report::SCHEMA,
                command: "extract".into(),
                error: report::CommandError {
                    kind: "usage".into(),
                    exit_code: 2,
                    message: "extract needs --pages".into(),
                },
            }),
        ),
        (
            "pages",
            pretty(&report::Pages {
                schema: report::SCHEMA,
                command: "split".into(),
                inputs: vec!["input.pdf".into()],
                complete: true,
                outputs: vec![
                    report::PageOutput {
                        path: "part-1.pdf".into(),
                        pages: 2,
                    },
                    report::PageOutput {
                        path: "part-2.pdf".into(),
                        pages: 1,
                    },
                ],
                signatures_invalidated: 0,
                signatures_unknown: false,
                error: None,
            }),
        ),
        (
            "edit",
            pretty(&report::Edited {
                schema: report::SCHEMA,
                command: "edit".into(),
                input: "input.pdf".into(),
                output: "edited.pdf".into(),
                written: true,
                operations: 2,
                pages: vec![crate::render::PageSize {
                    width_pt: 300.,
                    height_pt: 400.,
                }],
                annotations: 1,
                signatures_invalidated: 0,
                signatures_unknown: false,
                fonts: vec![report::FontUsed {
                    operation: 2,
                    font: "Noto Sans (the document's font does not permit editing)".into(),
                }],
                replacements: vec![report::Replacements {
                    operation: 1,
                    replaced: 3,
                    kept: vec![crate::findreplace::Kept {
                        count: 1,
                        reason: "it runs over more than one line".into(),
                    }],
                }],
            }),
        ),
        (
            "comments",
            pretty(&report::Comments {
                schema: report::SCHEMA,
                command: "comments".into(),
                input: "edited.pdf".into(),
                complete: false,
                comments: vec![crate::annots::Comment {
                    styles: vec![],
                    id: 0,
                    page: 1,
                    kind: crate::annots::Kind::Text,
                    author: "Synthetic author".into(),
                    body: "Synthetic note".into(),
                    body_clipped: true,
                    locked: true,
                    contents_locked: true,
                    subject: String::new(),
                    date: Some("2026-09-29 12:00".into()),
                    rect: [10., 20., 30., 40.],
                    quads: vec![],
                    reply_to: None,
                    hidden: false,
                    color: Some([1., 0., 0.]),
                    object: Some((8, 0)),
                }],
                limits: crate::annots::Limits {
                    bodies_clipped: 1,
                    ..Default::default()
                },
            }),
        ),
        (
            "text-runs",
            pretty(&report::TextRuns {
                schema: report::SCHEMA,
                command: "text-runs".into(),
                input: "input.pdf".into(),
                page: 1,
                revision: vec![1; 32],
                runs: vec![crate::textedit::Run {
                    operator: 3,
                    text: "Synthetic".into(),
                    font: "Helvetica".into(),
                    size: 12.,
                    matrix: [1., 0., 0., 1., 30., 100.],
                    advance: 55.,
                    display_rect: [30., 288., 85., 300.],
                    minimum_height: Some(15.),
                }],
            }),
        ),
        ("identities", pretty(&identities)),
        ("verify", pretty(&verify)),
        ("sign", pretty(&sign)),
        ("long-term", pretty(&long_term)),
        ("timestamp", pretty(&timestamp)),
        ("wording", pretty(&wording())),
        ("info", pretty(&info_sample())),
        ("text", pretty(&text_sample())),
        ("search", pretty(&search_sample())),
        ("compare", pretty(&compare_sample())),
        ("page-numbers", pretty(&text_added_sample(false))),
        ("watermark", pretty(&text_added_sample(true))),
        ("reading", pretty(&reading_sample())),
        ("fields", pretty(&super::form_tests::fields_sample())),
        ("fill", pretty(&super::form_tests::fill_samples().0)),
        ("fill-refused", pretty(&super::form_tests::fill_samples().1)),
        ("redact", pretty(&super::redact_tests::redact_samples().0)),
        (
            "redact-dry-run",
            pretty(&super::redact_tests::redact_samples().1),
        ),
        ("regions", pretty(&super::regions::sample())),
    ]
}

/// `serde_json::to_string_pretty` over the shapes, behind one call.
mod erased {
    pub trait Json {
        fn pretty(&self) -> String;
    }
    impl<T: serde::Serialize> Json for T {
        fn pretty(&self) -> String {
            serde_json::to_string_pretty(self).expect("serialises")
        }
    }
}

#[test]
fn every_json_shape_and_the_wording_match_their_committed_samples() {
    let at = samples_dir();
    if writing() {
        std::fs::create_dir_all(&at).expect("the samples directory");
    }
    let mut wrong = Vec::new();
    for (name, json) in samples() {
        let path = at.join(format!("{name}.json"));
        let text = format!("{json}\n");
        if writing() {
            std::fs::write(&path, &text).expect("write a sample");
            continue;
        }
        match std::fs::read_to_string(&path) {
            Err(why) => wrong.push(format!("{name}.json could not be read: {why}")),
            Ok(found) if found != text => wrong.push(format!(
                "{name}.json is not what the command-line tool writes now.\n\
                 --- committed ---\n{found}\n--- now ---\n{text}"
            )),
            Ok(_) => {}
        }
    }
    assert!(
        wrong.is_empty(),
        "{} sample(s) disagree. A changed JSON sample is a changed schema: add a field \
         freely, but a renamed or removed one moves `report::SCHEMA`. A changed wording \
         sample must agree with `src/lib/integrity.ts`, `properties.ts`, `signing.ts` and \
         `recovery.ts`, \
         which `cliwording.test.ts` checks, and the regions sample with the viewer's \
         search, text and selection code, which `cliregions.test.ts` checks. \
         Regenerate with TPDF_CLI_SAMPLES=write.\n\n{}",
        wrong.len(),
        wrong.join("\n\n")
    );
}

#[test]
fn the_samples_directory_holds_one_file_per_sample_and_nothing_else() {
    let at = samples_dir();
    let mut found: Vec<String> = std::fs::read_dir(&at)
        .unwrap_or_else(|why| panic!("the samples directory at {at:?}: {why}"))
        .map(|entry| {
            entry
                .expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    found.sort();
    let mut want: Vec<String> = samples()
        .iter()
        .map(|(name, _)| format!("{name}.json"))
        .collect();
    want.sort();
    assert_eq!(want.len(), 33, "the sample table itself");
    assert_eq!(found, want);
}

/// Every object key in a JSON value, at every depth.
fn keys(value: &serde_json::Value, into: &mut std::collections::BTreeSet<String>) {
    match value {
        serde_json::Value::Object(map) => {
            for (key, inner) in map {
                into.insert(key.clone());
                keys(inner, into);
            }
        }
        serde_json::Value::Array(items) => items.iter().for_each(|item| keys(item, into)),
        _ => {}
    }
}

#[test]
fn every_json_key_is_described_in_the_readme() {
    let readme =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../README.md"))
            .expect("README.md");
    let start = readme
        .find("## Command-line tool")
        .expect("README.md has a `## Command-line tool` section");
    let section = &readme[start..];
    let section = &section[..section[3..]
        .find("\n## ")
        .map_or(section.len(), |end| end + 3)];

    let mut all = std::collections::BTreeSet::new();
    for (name, json) in samples() {
        if name == "wording" || name == "reading" || name == "regions" {
            continue;
        }
        keys(
            &serde_json::from_str(&json).expect("a sample parses"),
            &mut all,
        );
    }
    // The emptiness control: the walk found the keys it must.
    for known in [
        "schema",
        "strict_passed",
        "sentence",
        "not_usable",
        "claimed_time",
        "page_sizes",
        "opened_without_password",
        "encoding",
        "custom_text",
        "not_editable",
        "problem",
        "written",
        "signatures_invalidated",
        "form_text_removals",
        "attested",
    ] {
        assert!(
            all.contains(known),
            "the key walk missed `{known}`: {all:?}"
        );
    }
    let missing: Vec<&String> = all
        .iter()
        .filter(|key| !section.contains(&format!("`{key}`")))
        .collect();
    assert!(
        missing.is_empty(),
        "README.md's command-line section does not describe {missing:?}"
    );
    // And the exit codes, which a script depends on as much as on a key.
    for code in 0..=4 {
        assert!(
            section.contains(&format!("| {code} |")),
            "README.md's exit-code table has no row for {code}"
        );
    }
}

#[test]
fn the_identifier_is_the_applications() {
    let config =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tauri.conf.json"))
            .expect("tauri.conf.json");
    let config: serde_json::Value = serde_json::from_str(&config).expect("json");
    assert_eq!(config["identifier"].as_str(), Some(IDENTIFIER));
}

// --- info and text ------------------------------------------------------------

/// `info` for one described document, one whose form is XFA, and one locked.
fn info_sample() -> report::Info {
    let form = super::info::form_report(Ok(crate::forms::Form::default()));
    let document = report::Document {
        version: "1.7".into(),
        bytes: 19_252,
        pages: 3,
        page_sizes: super::info::page_sizes(&[
            crate::render::PageSize {
                width_pt: 595.2756,
                height_pt: 841.8898,
            },
            crate::render::PageSize {
                width_pt: 595.2756,
                height_pt: 841.8898,
            },
            crate::render::PageSize {
                width_pt: 841.8898,
                height_pt: 595.2756,
            },
        ]),
        revisions: 3,
        metadata: vec![
            crate::docinfo::Field {
                name: "Title".into(),
                value: "Quarterly review".into(),
                standard: true,
            },
            crate::docinfo::Field {
                name: "Producer".into(),
                value: "pyHanko 0.37.0".into(),
                standard: true,
            },
            crate::docinfo::Field {
                name: "Department".into(),
                value: "Compliance".into(),
                standard: false,
            },
        ],
        language: "en-GB".into(),
        encryption: Some(crate::docinfo::Encryption {
            method: "AES-256".into(),
            revision: 6,
            opened_without_password: true,
            permissions: vec![
                crate::docinfo::Permission {
                    what: "print".into(),
                    allowed: true,
                },
                crate::docinfo::Permission {
                    what: "modify".into(),
                    allowed: false,
                },
            ],
        }),
        tagged: Some(true),
        conformance: Some(report::Conformance {
            claimed: vec!["PDF/A-3B".into(), "PDF/UA-1".into()],
            unread: false,
        }),
        attachments: Some(1),
        form,
        signatures: vec![full_signature()],
        unsigned_signature_fields: 1,
        limits: crate::docinfo::Limits::default(),
    };
    let xfa = report::Document {
        tagged: None,
        encryption: None,
        conformance: None,
        attachments: None,
        signatures: Vec::new(),
        unsigned_signature_fields: 0,
        form: super::info::form_report(Err(crate::forms::XFA_REFUSAL.into())),
        ..document.clone()
    };
    report::Info {
        schema: report::SCHEMA,
        command: "info".into(),
        files: vec![
            report::Described {
                path: "contract.pdf".into(),
                error: None,
                document: Some(document),
            },
            report::Described {
                path: "xfa.pdf".into(),
                error: None,
                document: Some(xfa),
            },
            report::Described {
                path: "locked.pdf".into(),
                error: Some(report::FileError {
                    kind: ErrorKind::Locked,
                    message: "locked.pdf is encrypted with a password --- give it with \
                              --password-env to describe it"
                        .into(),
                }),
                document: None,
            },
        ],
    }
}

/// `text` over every `order` and every `encoding`.
fn text_sample() -> report::Text {
    let page = |page, order, encoding, text: &str| report::PageText {
        page,
        order,
        encoding,
        text: text.into(),
    };
    report::Text {
        schema: report::SCHEMA,
        command: "text".into(),
        path: "report.pdf".into(),
        pages: vec![
            page(
                1,
                report::Order::Tagged,
                report::Encoding::Stated,
                "Quarterly review\nThe first paragraph.",
            ),
            page(
                2,
                report::Order::Geometric,
                report::Encoding::Guessed,
                "alpha one\nbeta one",
            ),
            page(3, report::Order::None, report::Encoding::Unknown, ""),
        ],
    }
}

/// Every reading-order case, with the order `reading.rs` gives it --- what
/// `clireading.test.ts` asks `reading.ts` to agree with.
fn reading_sample() -> serde_json::Value {
    let cases: Vec<serde_json::Value> = crate::reading::tests::cases()
        .into_iter()
        .map(|case| {
            let reading = crate::reading::read(&case.text);
            let mut text = case.text;
            text.extract_ms = 0.0;
            // Through the serializer, as `commands::read::page_text` sends it to
            // the webview, and not through `json!`: a `Value` widens each `f32`
            // to the `f64` a cast gives, which is not the number the viewer
            // holds --- `reading.rs`'s module note, and the `f32-tie` case.
            let text: serde_json::Value =
                serde_json::from_str(&serde_json::to_string(&text).expect("serialises"))
                    .expect("parses");
            serde_json::json!({
                "name": case.name,
                "text": text,
                "route": reading.route,
                "lines": reading.lines,
                "order": reading.order(),
            })
        })
        .collect();
    serde_json::json!({ "cases": cases })
}

fn text_line(line: &str) -> super::text::Text {
    let args = argv(line);
    assert!(
        matches!(parse(&args), Ok(Line::Run(_))),
        "`{line}` was not accepted"
    );
    super::text::parse(&args[1..]).unwrap_or_else(|why| panic!("`{line}`: {why}"))
}

#[test]
fn a_page_list_is_read_as_the_palette_reads_one() {
    assert_eq!(
        super::text::page_list("1-3,7").expect("ok"),
        vec![1, 2, 3, 7]
    );
    // Merged and in document order, whatever order it was typed in.
    assert_eq!(
        super::text::page_list("7, 2-3,1-2").expect("ok"),
        vec![1, 2, 3, 7]
    );
    assert_eq!(text_line("text a.pdf --pages 4").pages, Some(vec![4]));
    assert_eq!(text_line("text a.pdf").pages, None);
    for (raw, says) in [
        ("0", "count from 1"),
        ("3-1", "runs backwards"),
        ("1,,2", "empty part"),
        ("1,", "empty part"),
        ("two", "not a page number"),
        ("1-", "not a page number"),
        ("-2", "not a page number"),
        ("1-2-3", "not a page number"),
    ] {
        let why = super::text::page_list(raw).expect_err(raw);
        assert!(why.contains(says), "{raw}: {why}");
    }
}

#[test]
fn a_page_past_the_end_is_refused_by_number() {
    assert_eq!(super::text::selected(None, 3).expect("all"), vec![1, 2, 3]);
    assert_eq!(
        super::text::selected(Some(&[1, 3]), 3).expect("ok"),
        vec![1, 3]
    );
    let why = super::text::selected(Some(&[2, 4]), 3).expect_err("4 of 3");
    assert!(
        why.contains("no page 4") && why.contains("3 pages"),
        "{why}"
    );
}

#[test]
fn every_malformed_text_or_info_line_is_refused_with_its_reason() {
    for (line, says) in [
        ("text", "needs the document"),
        ("text a.pdf b.pdf", "second"),
        ("text a.pdf -o a.pdf", "names the document being read"),
        ("text a.pdf -o ./a.pdf", "names the document being read"),
        ("text a.pdf --force", "there is no `-o`"),
        ("text a.pdf --pages", "needs a value"),
        ("text a.pdf --pages 0", "count from 1"),
        ("text a.pdf --password swordfish", "no option `--password`"),
        ("text a.pdf --password-env A=b", "environment variable name"),
        ("info", "at least one document"),
        ("info a.pdf --pages 1", "no option `--pages`"),
        ("info a.pdf --password-env", "needs a value"),
    ] {
        let why = refused(line);
        assert!(why.contains(says), "`{line}`: {why}");
    }
    let info = super::info::parse(&argv("a.pdf b.pdf --password-env PW --json")).expect("info");
    assert_eq!(info.files.len(), 2);
    assert_eq!(info.password_env.as_deref(), Some("PW"));
    assert!(info.json);
}

#[test]
fn a_password_variable_that_is_not_set_is_a_malformed_line() {
    let name = "TPDF_CLI_TEST_A_VARIABLE_NOBODY_SETS";
    assert!(
        std::env::var_os(name).is_none(),
        "the control: {name} is unset"
    );
    let failure = super::text::password(Some(name)).expect_err("unset");
    assert_eq!(failure.exit, Exit::Usage);
    assert!(failure.message.contains(name), "{}", failure.message);
    assert_eq!(super::text::password(None).expect("none"), None);
    // Run end to end, the refusal comes before any worker is asked for.
    let store = Soft256(Vec::new());
    for command in ["text", "info"] {
        let (code, out, err) = ran(
            &line(&[command, "missing.pdf", "--password-env", name]),
            &store,
        );
        assert_eq!(code, 2, "{command}: {err}");
        assert!(out.is_empty(), "{command}: {out}");
    }
}

#[test]
fn text_refusals_that_need_no_worker_exit_before_one_is_asked_for() {
    // `library_dir` names nothing: a refusal that reached a worker would be 4.
    let dir = scratch("text-refusals");
    let input = dir.join("in.pdf");
    std::fs::write(&input, crate::sign_cms::testkeys::plain_pdf()).expect("input");
    let store = Soft256(Vec::new());
    let s = |p: &Path| p.display().to_string();

    let out = dir.join("out.txt");
    std::fs::write(&out, b"keep me").expect("existing");
    let (code, _, err) = ran(&line(&["text", &s(&input), "-o", &s(&out)]), &store);
    assert_eq!(code, 3, "{err}");
    assert!(err.contains("--force"), "{err}");
    assert_eq!(std::fs::read(&out).expect("kept"), b"keep me");

    let alias = dir.join("alias.pdf");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&input, &alias).expect("link");
    #[cfg(windows)]
    std::fs::hard_link(&input, &alias).expect("link");
    let (code, _, err) = ran(
        &line(&["text", &s(&input), "-o", &s(&alias), "--force"]),
        &store,
    );
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("under another name"), "{err}");
    assert_eq!(
        std::fs::read(&input).expect("input"),
        crate::sign_cms::testkeys::plain_pdf()
    );

    let (code, _, err) = ran(&line(&["text", &s(&dir.join("missing.pdf"))]), &store);
    assert_eq!(code, 3, "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_locked_document_is_reported_by_info_and_exits_0() {
    let file = |kind: Option<ErrorKind>| report::Described {
        path: "a.pdf".into(),
        error: kind.map(|kind| report::FileError {
            kind,
            message: String::new(),
        }),
        document: None,
    };
    let info = |files| report::Info {
        schema: report::SCHEMA,
        command: "info".into(),
        files,
    };
    use super::info::info_exit;
    assert_eq!(info_exit(&info(vec![file(None)])), Exit::Ok);
    assert_eq!(
        info_exit(&info(vec![file(Some(ErrorKind::Locked))])),
        Exit::Ok
    );
    assert_eq!(
        info_exit(&info(vec![
            file(Some(ErrorKind::Locked)),
            file(Some(ErrorKind::Refused))
        ])),
        Exit::Refused
    );
    assert_eq!(
        info_exit(&info(vec![
            file(Some(ErrorKind::Failed)),
            file(Some(ErrorKind::Unreadable))
        ])),
        Exit::Internal
    );
}

#[test]
fn a_form_is_counted_by_field_and_an_xfa_refusal_is_named() {
    use super::info::form_report;
    let widget = |object: u32, widget: u32| crate::forms::Widget {
        unit: 1.0,
        object: (object, 0),
        widget: (widget, 0),
        page: 0,
        rect: [0.0; 4],
        display_rect: [0.0; 4],
        name: format!("f{object}"),
        value: crate::forms::Value::Text(String::new()),
        control: crate::forms::Control::Text,
        multiline: false,
        max_length: None,
        reason: None,
        hidden: false,
        tooltip: String::new(),
        required: false,
        read_only: false,
        align: crate::forms::Align::Left,
        text_size: None,
        default_value: String::new(),
        turns: 0,
    };
    let two = form_report(Ok(crate::forms::Form {
        // One field with two widgets --- a radio group, or a name shown twice.
        widgets: vec![widget(1, 101), widget(1, 102), widget(2, 103)],
    }));
    assert_eq!(
        (two.readable, two.fields, two.widgets, two.xfa),
        (true, 2, 3, false)
    );
    let xfa = form_report(Err(crate::forms::XFA_REFUSAL.into()));
    assert!(!xfa.readable && xfa.xfa, "{xfa:?}");
    let bound = form_report(Err("This form exceeds the field-tree limit".into()));
    assert!(!bound.readable && !bound.xfa, "{bound:?}");
}

#[test]
fn page_sizes_are_counted_by_displayed_size_first_seen_first() {
    let size = |w, h| crate::render::PageSize {
        width_pt: w,
        height_pt: h,
    };
    let sizes = super::info::page_sizes(&[
        size(612.0, 792.0),
        size(595.2756, 841.8898),
        size(612.0, 792.0),
        size(792.0, 612.0),
    ]);
    let seen: Vec<(f64, f64, usize)> = sizes
        .iter()
        .map(|s| (s.width_pt, s.height_pt, s.count))
        .collect();
    assert_eq!(
        seen,
        vec![(612.0, 792.0, 2), (595.28, 841.89, 1), (792.0, 612.0, 1)]
    );
}

#[test]
fn a_page_says_which_order_it_was_read_in_and_whether_its_fonts_say_what_they_mean() {
    use super::text::ordered;
    use crate::encoding::PageMapping;
    let cases = crate::reading::tests::cases();
    let find = |name: &str| {
        cases
            .iter()
            .find(|c| c.name == name)
            .map(|c| c.text.clone())
            .expect(name)
    };
    let stated = PageMapping::default();
    let guessed = PageMapping {
        composite: 1,
        guessing: 1,
        truncated: false,
    };
    let unsure = PageMapping {
        composite: 1,
        guessing: 0,
        truncated: true,
    };

    let tagged = ordered(1, &find("tagged"), Some(&stated));
    assert_eq!(tagged.order, report::Order::Tagged);
    assert_eq!(tagged.text, "body one\nbody two\nnote");
    assert_eq!(tagged.encoding, report::Encoding::Stated);
    let geometric = ordered(1, &find("tagged-stripped"), Some(&guessed));
    assert_eq!(geometric.order, report::Order::Geometric);
    assert_eq!(geometric.text, "note\nbody one\nbody two");
    assert_eq!(geometric.encoding, report::Encoding::Guessed);
    let empty = ordered(3, &find("empty"), Some(&unsure));
    assert_eq!(
        (empty.order, empty.text.as_str()),
        (report::Order::None, "")
    );
    assert_eq!(empty.encoding, report::Encoding::Unknown);
    assert_eq!(
        ordered(1, &find("empty"), None).encoding,
        report::Encoding::Unknown
    );
    // PDFium's line breaks are not the lines: none survives into the text.
    let separated = ordered(1, &find("tagged-separators"), None);
    assert!(!separated.text.contains('\r'), "{:?}", separated.text);
    assert_eq!(separated.text, "body one\nbody two\nnote");
}

#[test]
fn a_line_break_pdfium_put_inside_a_line_is_not_kept() {
    // Two runs close enough to be one line, which PDFium nonetheless separated
    // with `\r\n`: the break is inside the line, where trimming cannot reach it.
    let mut text = crate::text::PageText::default();
    let mut put = |code: u32, quad: [f32; 4]| {
        text.codes.push(code);
        text.boxes.extend_from_slice(&quad);
    };
    for (at, c) in "one".chars().enumerate() {
        let left = 72.0 + at as f32 * 5.5;
        put(c as u32, [left, 100.0, left + 5.5, 111.3]);
    }
    put(13, [0.0; 4]);
    put(10, [0.0; 4]);
    for (at, c) in "two".chars().enumerate() {
        let left = 94.0 + at as f32 * 5.5;
        put(c as u32, [left, 100.0, left + 5.5, 111.3]);
    }
    assert_eq!(super::text::ordered(1, &text, None).text, "onetwo");
}

#[test]
fn text_output_budget_counts_the_encoded_report_and_separators() {
    let mut report = text_sample();
    report.pages.truncate(1);
    report.pages[0].text = "é😀\u{1b}".into();
    let plain = "é😀\u{fffd}\n\u{c}".to_string();
    let json = format!("{}\n", super::ascii_json(&report).unwrap());
    assert!(json.contains(r"\u00e9\ud83d\ude00\u001b"));
    for (structured, expected) in [(false, plain), (true, json)] {
        let limit = expected.len();
        assert_eq!(
            super::text::format_output(&report, structured, limit).unwrap(),
            expected
        );
        assert_eq!(
            super::text::format_output(&report, structured, limit - 1)
                .unwrap_err()
                .exit,
            Exit::Refused
        );
    }
}

#[test]
fn plain_text_ends_every_page_with_a_form_feed() {
    assert_eq!(
        super::text::plain(&text_sample()),
        "Quarterly review\nThe first paragraph.\n\u{c}alpha one\nbeta one\n\u{c}\u{c}"
    );
}

/// A string the document chose reaches a terminal without the characters a
/// terminal acts on, and `--json` still carries it whole.
#[test]
fn plain_output_carries_no_escape_from_a_document_string() {
    // U+001B and U+009B both begin a control sequence; this one would clear
    // the screen. A title stored as UTF-16 can hold either.
    let title = "Quarterly\u{1b}[2J \u{9b}2J review";
    let mut report = info_sample();
    let document = report.files[0].document.as_mut().expect("described");
    document.metadata[0].value = title.into();
    let written = |json: bool| {
        let mut out = Vec::new();
        if json {
            super::json(&mut out, &report);
        } else {
            say(&mut out, &super::info::info_text(&report));
        }
        String::from_utf8(out).expect("utf-8")
    };

    let plain = written(false);
    assert!(
        !plain.contains('\u{1b}') && !plain.contains('\u{9b}'),
        "{plain:?}"
    );
    assert!(
        plain.contains("  Title: Quarterly\u{fffd}[2J \u{fffd}2J review\n"),
        "{plain:?}"
    );
    // The lines are still lines: a newline is not among what is replaced.
    assert!(plain.lines().count() > 5, "{plain:?}");

    let json = written(true);
    assert!(
        json.contains(r"Quarterly\u001b[2J \u009b2J review"),
        "{json}"
    );
    let back: serde_json::Value = serde_json::from_str(&json).expect("one JSON document");
    assert_eq!(back["files"][0]["document"]["metadata"][0]["value"], title);

    // Every C0 control but the newline and the tab, DEL, and every C1
    // control; nothing else, and nothing at all in a string with none.
    for code in (0..=0x9f_u32).chain([0xa0, 0xfc, 0x2028]) {
        let c = char::from_u32(code).expect("a character");
        let replaced = super::printable(&format!("a{c}b")) == "a\u{fffd}b";
        let control = (code < 0x20 && c != '\n' && c != '\t') || (0x7f..=0x9f).contains(&code);
        assert_eq!(replaced, control, "U+{code:04X}");
    }
    assert!(matches!(
        super::printable("Größe\tzwei\n"),
        std::borrow::Cow::Borrowed(_)
    ));

    // The text of a page keeps its lines and its tabs and nothing else of
    // the kind, and the form feed that ends a page is the command's own.
    let mut text = text_sample();
    text.pages.truncate(1);
    text.pages[0].text = "one\ttwo\n\u{1b}]0;title\u{7}three\u{c}".into();
    assert_eq!(
        super::text::plain(&text),
        "one\ttwo\n\u{fffd}]0;title\u{fffd}three\u{fffd}\n\u{c}"
    );
    // What `search` prints quotes the document too.
    let found = super::printable("a.pdf:1: an \u{1b}[31minvoice\n").into_owned();
    assert_eq!(found, "a.pdf:1: an \u{fffd}[31minvoice\n");
}

/// `--help` and `--json` are options where an option stands, and a value
/// where a value does.
#[test]
fn a_help_or_json_word_that_is_an_options_value_is_the_value() {
    // The control: in option position each is what it was.
    for line in ["redact -h", "redact --help", "search --help --json"] {
        assert!(matches!(parse(&argv(line)), Ok(Line::HelpFor(_))), "{line}");
    }
    // Beside anything else it is refused: `verify --strict *` over a file named
    // `--help` read no document and exited 0, which is what a pass exits.
    for line in [
        "redact in.pdf -o out.pdf --text x -h",
        "redact --help in.pdf",
        "search in.pdf --text x --help",
        "verify --strict --help",
        "verify a.pdf --help b.pdf",
    ] {
        let why = parse(&argv(line)).expect_err(line);
        assert!(why.contains("did not run"), "{line}: {why}");
    }
    // As the value of the option before it, it is that option's value, and
    // the command runs: this one looks for `-h` in the document.
    for line in [
        "redact in.pdf -o out.pdf --text -h",
        "redact in.pdf -o out.pdf --text --help",
        "search in.pdf --text -h",
        "search in.pdf --pattern --help",
        "fill in.pdf -o out.pdf --values --help",
        "sign in.pdf -o --help --identity x",
    ] {
        assert!(matches!(parse(&argv(line)), Ok(Line::Run(_))), "{line}");
    }
    // A value is skipped once: the word after it is an option again.
    assert!(parse(&argv("search in.pdf --text -h -h")).is_err());
    // After `--` nothing is an option, as before.
    assert!(matches!(
        parse(&argv("search --text x -- -h")),
        Ok(Line::Run(_))
    ));

    use super::args::wants_json;
    for (line, wanted) in [
        ("search in.pdf --text x --json", true),
        ("search --json in.pdf --text x", true),
        ("search in.pdf --text --json", false),
        ("search in.pdf --text --json --json", true),
        ("extract in.pdf --pages --json -o out.pdf", false),
        ("extract -o out.pdf -- --json", false),
        // No command to ask: every word before `--` counts, as it did.
        ("help --json", true),
        ("unknown --json", true),
        ("--json", true),
        ("help -- --json", false),
        ("", false),
    ] {
        assert_eq!(wants_json(&argv(line)), wanted, "{line}");
    }
    // What that decides: a refused line prints a JSON document only when
    // `--json` was asked for. `--pages --json` is a page list that is not one.
    let store = Soft256(Vec::new());
    let (code, out, err) = ran(&argv("extract in.pdf --pages --json -o out.pdf"), &store);
    assert_eq!(code, 2, "{err}");
    assert!(out.is_empty(), "{out}");
    let (code, out, _) = ran(&argv("extract in.pdf --pages x -o out.pdf --json"), &store);
    assert_eq!(code, 2);
    assert!(
        serde_json::from_str::<report::Failed>(&out).is_ok(),
        "{out}"
    );

    // Every option a command's usage shows with a value after it is one its
    // parser reads a value for, which is what the walk above asks the parser.
    let mut valued = 0;
    for command in COMMANDS {
        let words: Vec<&str> = command.usage.split_whitespace().collect();
        for pair in words.windows(2) {
            let option = pair[0].trim_start_matches(['[', '(']);
            let after = pair[1];
            if !option.starts_with('-') || option.ends_with([']', ')']) || option == "-" {
                continue;
            }
            // `-o <out.pdf>`, `--pages 1-3,7`, `--password-env VAR`: a value
            // follows unless the next word opens or closes a group, alternates
            // or is an option.
            if after.starts_with(['[', '(', '|', '-', ')', ']']) {
                continue;
            }
            valued += 1;
            let line = format!("{} {option} --help", command.name);
            assert!(
                !matches!(parse(&argv(&line)), Ok(Line::HelpFor(_))),
                "`{line}`: the usage shows `{option}` with a value"
            );
        }
    }
    // The usage lines were read: a loop that found no option proves nothing.
    assert!(valued > 60, "{valued} options with a value");
}

/// After `--` every word names a file, `-` among them.
#[test]
fn a_dash_after_the_separator_is_a_file_and_not_standard_input() {
    let stdin = Path::new("-");
    let file = Path::new(".").join("-");
    assert_ne!(file.as_path(), stdin);
    // The control: before `--` it is standard input, as it was.
    assert_eq!(super::text::parse(&argv("-")).unwrap().input, stdin);
    assert_eq!(super::info::parse(&argv("-")).unwrap().files, [stdin]);
    assert_eq!(super::fields::parse(&argv("-")).unwrap().input, stdin);
    assert_eq!(
        super::search::parse(&argv("- --text x")).unwrap().files,
        [stdin]
    );

    assert_eq!(super::text::parse(&argv("-- -")).unwrap().input, file);
    assert_eq!(
        super::info::parse(&argv("a.pdf -- - b.pdf")).unwrap().files,
        [Path::new("a.pdf"), file.as_path(), Path::new("b.pdf")]
    );
    assert_eq!(super::fields::parse(&argv("-- -")).unwrap().input, file);
    assert_eq!(
        super::search::parse(&argv("--text x -- -")).unwrap().files,
        [file.as_path()]
    );
    // Every other word after `--` is the path it was.
    assert_eq!(
        super::text::parse(&argv("-- --force")).unwrap().input,
        Path::new("--force")
    );

    // And it is opened as a file: one that is not there is "could not open",
    // where standard input would have been read (and found empty).
    let why = super::opened_or_stdin(&file).expect_err("no such file");
    assert!(why.contains("could not open"), "{why}");
}

/// Two names on one line that must not be one file.
#[test]
fn an_output_that_names_another_file_of_the_line_is_refused() {
    // The controls: each line with three different names parses.
    for line in [
        "compress in.pdf -o out.pdf --pictures screen --preview before-after.png",
        "edit in.pdf --plan plan.json -o out.pdf",
        "edit in.pdf --plan - -o out.pdf",
    ] {
        assert!(matches!(parse(&argv(line)), Ok(Line::Run(_))), "{line}");
    }
    assert!(
        refused("compress in.pdf -o out.pdf --pictures screen --preview ./out.pdf")
            .contains("the preview names the output")
    );
    assert!(refused("edit in.pdf --plan plan.json -o ./plan.json").contains("names the plan file"));
    // `-` is standard input for a plan and a file for an output.
    assert!(matches!(
        parse(&argv("edit in.pdf --plan - -o -")),
        Ok(Line::Run(_))
    ));

    // One file under two names, which only the filesystem can say: exit 2
    // before a worker is asked for anything (`library_dir` names nothing, so
    // a line that reached one would be 4).
    let dir = scratch("two-names");
    let s = |p: &Path| p.display().to_string();
    let store = Soft256(Vec::new());
    let input = dir.join("in.pdf");
    std::fs::write(&input, crate::sign_cms::testkeys::plain_pdf()).expect("input");
    let plan = dir.join("plan.json");
    std::fs::write(&plan, br#"{"schema":1,"operations":[]}"#).expect("plan");
    let alias = dir.join("alias.pdf");
    std::fs::hard_link(&plan, &alias).expect("a second name");
    let (code, _, err) = ran(
        &line(&[
            "edit",
            &s(&input),
            "--plan",
            &s(&plan),
            "-o",
            &s(&alias),
            "--force",
        ]),
        &store,
    );
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("plan file under another name"), "{err}");
    assert_eq!(
        std::fs::read(&plan).expect("plan"),
        br#"{"schema":1,"operations":[]}"#
    );

    let output = dir.join("out.pdf");
    std::fs::write(&output, b"yesterday's copy").expect("output");
    let preview = dir.join("preview.png");
    std::fs::hard_link(&output, &preview).expect("a second name");
    let (code, _, err) = ran(
        &line(&[
            "compress",
            &s(&input),
            "-o",
            &s(&output),
            "--pictures",
            "screen",
            "--preview",
            &s(&preview),
            "--force",
        ]),
        &store,
    );
    assert_eq!(code, 2, "{err}");
    assert!(
        err.contains("preview is the output under another name"),
        "{err}"
    );
    assert_eq!(std::fs::read(&output).expect("output"), b"yesterday's copy");
    let _ = std::fs::remove_dir_all(&dir);
}

/// `text -o` holds its output to the rule every writing command does.
#[test]
fn text_does_not_write_through_a_link_or_onto_a_directory() {
    let dir = scratch("text-target");
    let s = |p: &Path| p.display().to_string();
    let store = Soft256(Vec::new());
    let input = dir.join("in.pdf");
    std::fs::write(&input, crate::sign_cms::testkeys::plain_pdf()).expect("input");
    let directory = dir.join("a-directory");
    std::fs::create_dir(&directory).expect("directory");
    // Only a Unix build has a link to add.
    #[cfg_attr(windows, allow(unused_mut))]
    let mut targets = vec![directory];
    #[cfg(unix)]
    {
        let victim = dir.join("victim.txt");
        std::fs::write(&victim, b"not this run's").expect("victim");
        let link = dir.join("link.txt");
        std::os::unix::fs::symlink(&victim, &link).expect("link");
        targets.push(link);
    }
    for target in &targets {
        // Exit 3 before a worker: `library_dir` names nothing, so a line
        // that had gone on to read the document would be 4.
        let (code, _, err) = ran(
            &line(&["text", &s(&input), "-o", &s(target), "--force"]),
            &store,
        );
        assert_eq!(code, 3, "{}: {err}", target.display());
        assert!(err.contains("--force for a regular file"), "{err}");
    }
    #[cfg(unix)]
    assert_eq!(
        std::fs::read(dir.join("victim.txt")).expect("victim"),
        b"not this run's"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn json_output_is_ascii_and_means_the_same_text() {
    // A German path, the dash the verdict sentences use, and a character
    // outside the Basic Multilingual Plane, which needs a surrogate pair.
    let value = serde_json::json!({ "path": "C:\\Prüfung Größe.pdf", "sentence": "intact — 𝄞" });
    let text = super::ascii_json(&value).expect("encodes");
    assert!(text.is_ascii(), "{text}");
    assert!(text.contains("Pr\\u00fcfung"), "{text}");
    assert!(text.contains("\\ud834\\udd1e"), "{text}");
    let back: serde_json::Value = serde_json::from_str(&text).expect("decodes");
    assert_eq!(back, value);
}

/// `long-term` names its document, its output and its authority, and asks
/// nobody that was not named: each missing one is a malformed line, before
/// any worker or socket.
#[test]
fn long_term_needs_its_output_and_an_authority_it_was_told_to_ask() {
    use super::long_term::parse;
    let line = |rest: &[&str]| parse(&rest.iter().map(ToString::to_string).collect::<Vec<_>>());
    let parsed =
        line(&["a.pdf", "-o", "b.pdf", "--timestamp", "sectigo", "--force"]).expect("parsed");
    assert_eq!(parsed.input, PathBuf::from("a.pdf"));
    assert_eq!(parsed.output, PathBuf::from("b.pdf"));
    assert_eq!(parsed.timestamp.host_str(), Some("timestamp.sectigo.com"));
    assert!(parsed.force && !parsed.json);

    for (rest, said) in [
        (&["a.pdf", "-o", "b.pdf"][..], "needs `--timestamp`"),
        (
            &["a.pdf", "--timestamp", "digicert"][..],
            "needs `-o <out.pdf>`",
        ),
        (
            &["-o", "b.pdf", "--timestamp", "digicert"][..],
            "needs the signed document",
        ),
        (
            &["a.pdf", "-o", "a.pdf", "--timestamp", "digicert"][..],
            "the output names the input",
        ),
        (
            &["a.pdf", "c.pdf", "-o", "b.pdf", "--timestamp", "digicert"][..],
            "takes one document",
        ),
        (
            &[
                "a.pdf",
                "-o",
                "b.pdf",
                "--timestamp",
                "digicert",
                "--identity",
                "A",
            ][..],
            "--identity",
        ),
    ] {
        let why = line(rest).expect_err("refused");
        assert!(why.contains(said), "{rest:?}: {why}");
    }
    // An address tpdf does not ask is refused here, as `sign --timestamp`'s is.
    for address in ["ftp://example.com/tsa", "https://user:secret@example.com/"] {
        assert!(
            line(&["a.pdf", "-o", "b.pdf", "--timestamp", address]).is_err(),
            "{address}"
        );
    }
}

/// `timestamp` names its document, its output and its authority, as
/// `long-term` does, and `--long-term` is its own flag.
#[test]
fn timestamp_needs_its_output_and_an_authority_it_was_told_to_ask() {
    use super::timestamp::parse;
    let line = |rest: &[&str]| parse(&rest.iter().map(ToString::to_string).collect::<Vec<_>>());
    let parsed = line(&["a.pdf", "-o", "b.pdf", "--timestamp", "digicert"]).expect("parsed");
    assert_eq!(parsed.input, PathBuf::from("a.pdf"));
    assert_eq!(parsed.output, PathBuf::from("b.pdf"));
    assert_eq!(parsed.timestamp.host_str(), Some("timestamp.digicert.com"));
    assert!(!parsed.long_term && !parsed.force && !parsed.json);
    let both = line(&[
        "a.pdf",
        "-o",
        "b.pdf",
        "--timestamp",
        "sectigo",
        "--long-term",
        "--json",
    ])
    .expect("parsed");
    assert!(both.long_term && both.json);

    for (rest, said) in [
        (&["a.pdf", "-o", "b.pdf"][..], "needs `--timestamp`"),
        (
            &["a.pdf", "--timestamp", "digicert"][..],
            "needs `-o <out.pdf>`",
        ),
        (
            &["-o", "b.pdf", "--timestamp", "digicert"][..],
            "needs the document",
        ),
        (
            &["a.pdf", "-o", "a.pdf", "--timestamp", "digicert"][..],
            "the output names the input",
        ),
        (
            &["a.pdf", "c.pdf", "-o", "b.pdf", "--timestamp", "digicert"][..],
            "takes one document",
        ),
        (
            &[
                "a.pdf",
                "-o",
                "b.pdf",
                "--timestamp",
                "ftp://example.com/tsa",
            ][..],
            "",
        ),
    ] {
        let why = line(rest).expect_err("refused");
        assert!(why.contains(said), "{rest:?}: {why}");
    }
}

/// What `timestamp` refuses before any worker or socket: an existing output,
/// a missing or empty input, and the input under a second name.
#[test]
fn timestamp_refuses_an_existing_output_and_a_missing_input_before_any_worker() {
    let dir = scratch("timestamp");
    let s = |p: &Path| p.display().to_string();
    let input = dir.join("in.pdf");
    let out = dir.join("out.pdf");
    std::fs::write(&input, b"%PDF-1.7").expect("an input");
    std::fs::write(&out, b"already here").expect("an output");
    let store = Soft256(Vec::new());
    let stamp = |input: &Path, out: &Path, extra: &[&str]| {
        let mut words = vec![
            "timestamp".to_string(),
            s(input),
            "-o".into(),
            s(out),
            "--timestamp".into(),
            "http://127.0.0.1:9/".into(),
        ];
        words.extend(extra.iter().map(ToString::to_string));
        ran(&words, &store)
    };
    let (code, _, err) = stamp(&input, &out, &[]);
    assert_eq!(code, 3, "{err}");
    assert!(err.contains("already exists"), "{err}");
    assert_eq!(std::fs::read(&out).expect("kept"), b"already here");

    let (code, _, err) = stamp(&dir.join("missing.pdf"), &dir.join("x.pdf"), &[]);
    assert_eq!(code, 3, "{err}");
    assert!(err.contains("could not read"), "{err}");

    let empty = dir.join("empty.pdf");
    std::fs::write(&empty, b"").expect("an empty file");
    let (code, _, err) = stamp(&empty, &dir.join("x.pdf"), &[]);
    assert_eq!(code, 3, "{err}");
    assert!(err.contains("is empty"), "{err}");

    let link = dir.join("same.pdf");
    std::fs::hard_link(&input, &link).expect("a second name");
    let (code, _, err) = stamp(&input, &link, &["--force"]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("under another name"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// What can be refused without a worker is: an output that exists, an input
/// that does not, and the two being one file.
#[test]
fn long_term_refuses_an_existing_output_and_a_missing_input_before_any_worker() {
    let dir = scratch("long-term");
    let s = |p: &Path| p.display().to_string();
    let input = dir.join("in.pdf");
    let out = dir.join("out.pdf");
    std::fs::write(&input, b"%PDF-1.7").expect("an input");
    std::fs::write(&out, b"already here").expect("an output");
    let store = Soft256(Vec::new());
    let long_term = |input: &Path, out: &Path, extra: &[&str]| {
        let mut words = vec![
            "long-term".to_string(),
            s(input),
            "-o".into(),
            s(out),
            "--timestamp".into(),
            "http://127.0.0.1:9/".into(),
        ];
        words.extend(extra.iter().map(ToString::to_string));
        ran(&words, &store)
    };
    let (code, _, err) = long_term(&input, &out, &[]);
    assert_eq!(code, 3, "{err}");
    assert!(err.contains("already exists"), "{err}");
    assert_eq!(std::fs::read(&out).expect("kept"), b"already here");

    let (code, _, err) = long_term(&input, &dir, &["--force"]);
    assert_eq!(code, 3, "{err}");
    assert!(err.contains("regular file"), "{err}");

    let (code, _, err) = long_term(&dir.join("missing.pdf"), &dir.join("x.pdf"), &[]);
    assert_eq!(code, 3, "{err}");
    assert!(err.contains("could not read"), "{err}");

    let empty = dir.join("empty.pdf");
    std::fs::write(&empty, b"").expect("an empty file");
    let (code, _, err) = long_term(&empty, &dir.join("x.pdf"), &[]);
    assert_eq!(code, 3, "{err}");
    assert!(err.contains("is empty"), "{err}");

    let link = dir.join("same.pdf");
    std::fs::hard_link(&input, &link).expect("a second name");
    let (code, _, err) = long_term(&input, &link, &["--force"]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("under another name"), "{err}");

    // Without `--timestamp` the line is malformed: 2, and with `--json` the
    // failure is one JSON document.
    let (code, out_json, _) = ran(
        &line(&[
            "long-term",
            &s(&input),
            "-o",
            &s(&dir.join("y.pdf")),
            "--json",
        ]),
        &store,
    );
    assert_eq!(code, 2);
    let failed: serde_json::Value = serde_json::from_str(&out_json).expect("one document");
    assert_eq!(failed["command"], "long-term");
    let _ = std::fs::remove_dir_all(&dir);
}

/// How a run that stopped ends: 4 where the failure is tpdf's own, 3 for a
/// refusal of the document's or an authority's and for a copy that could not
/// be written.
#[test]
fn a_long_term_run_that_stopped_is_4_only_when_the_failure_is_tpdfs() {
    use super::long_term::stopped_failure;
    use crate::longterm::existing::Refusal;
    use crate::validation_data::Stopped;
    for (stopped, exit) in [
        (Stopped::Refused(Refusal::Unsigned), Exit::Refused),
        (Stopped::Refused(Refusal::Budget), Exit::Refused),
        (
            Stopped::Refused(Refusal::Failed("a worker died".into())),
            Exit::Internal,
        ),
        (
            Stopped::Refused(Refusal::About {
                field: None,
                why: crate::longterm::Refusal::Written("no".into()),
            }),
            Exit::Internal,
        ),
        (
            Stopped::Refused(Refusal::About {
                field: Some("Signature1".into()),
                why: crate::longterm::Refusal::NotPublished("the signer's certificate".into()),
            }),
            Exit::Refused,
        ),
        (Stopped::Unwritten("the disk is full".into()), Exit::Refused),
        (Stopped::Unread("gone".into()), Exit::Internal),
        (
            Stopped::ReadBack(Refusal::Archive("it is not in it".into())),
            Exit::Internal,
        ),
    ] {
        let failure = stopped_failure(&stopped, "kept.pdf");
        assert_eq!(failure.exit, exit, "{}", failure.message);
    }
}

#[test]
fn long_term_data_is_asked_for_only_with_a_timestamp() {
    let line = |extra: &[&str]| {
        let mut args: Vec<String> = ["a.pdf", "-o", "b.pdf", "--identity", "x"]
            .iter()
            .map(|a| (*a).to_string())
            .collect();
        args.extend(extra.iter().map(|a| (*a).to_string()));
        super::sign::parse(&args)
    };
    let why = line(&["--long-term"]).expect_err("refused");
    assert!(why.contains("--timestamp"), "{why}");
    let sign = line(&["--timestamp", "digicert", "--long-term"]).expect("parsed");
    assert!(sign.long_term && sign.timestamp.is_some());
    assert!(
        !line(&["--timestamp", "digicert"])
            .expect("parsed")
            .long_term
    );
}

#[test]
fn json_errors_cover_usage_refusal_and_internal_failure() {
    struct BrokenStore;
    impl Store for BrokenStore {
        fn identities(&self) -> Result<Vec<Held>, String> {
            Err("store unavailable".into())
        }
        fn saved_image(&self) -> Result<Option<crate::signature::Image>, String> {
            Ok(None)
        }
    }
    for (line, code, kind) in [
        ("extract missing.pdf --json", 2, "usage"),
        ("unknown --json", 2, "usage"),
        ("text /no-such-tpdf-input.pdf --json", 3, "refused"),
        ("identities --json", 4, "failed"),
    ] {
        let (actual, out, err) = ran(&argv(line), &BrokenStore);
        assert_eq!(actual, code, "{err}");
        let value: report::Failed = serde_json::from_str(&out).expect("one complete JSON document");
        assert_eq!(value.error.kind, kind);
        assert_eq!(value.error.exit_code, code);
        assert!(!value.error.message.is_empty() && !err.is_empty());
    }
    let (code, out, _) = ran(&argv("extract missing.pdf"), &BrokenStore);
    assert_eq!(code, 2);
    assert!(out.is_empty(), "plain errors stay on stderr");
    let (code, out, _) = ran(&argv("extract -o out.pdf -- --json"), &BrokenStore);
    assert_eq!(code, 2);
    assert!(out.is_empty(), "a filename after -- is not a JSON flag");
    for line in ["merge", "merge a.pdf -o b.pdf"] {
        assert!(refused(line).contains("at least two input documents"));
    }
}

#[test]
fn json_help_discovers_every_registered_command() {
    let (code, out, err) = ran(&argv("help --json"), &Soft256(Vec::new()));
    assert_eq!(code, 0, "{err}");
    let help: report::Help = serde_json::from_str(&out).expect("help JSON");
    assert_eq!(help.schema, 1);
    assert_eq!(help.version, env!("CARGO_PKG_VERSION"));
    assert_eq!(help.commands.len(), COMMANDS.len());
    for (item, command) in help.commands.iter().zip(COMMANDS) {
        assert_eq!(item.name, command.name);
        assert_eq!(item.usage, command.usage);
        assert_eq!(item.summary, command.summary);
    }
}

#[test]
fn signing_treats_flags_after_separator_as_literal_input_paths() {
    let parsed = sign::parse(&argv("-o out.pdf --identity synthetic -- --force")).unwrap();
    assert_eq!(parsed.input, PathBuf::from("--force"));
    assert!(!parsed.force);
    assert!(sign::parse(&argv("-o out.pdf --identity synthetic -- a.pdf b.pdf")).is_err());
}

/// `help <command>` and `<command> --help` answer with that command alone.
///
/// Every command, because the parser reaches `--help` before the command's own
/// parser does and a command whose parser was asked first would refuse it.
#[test]
fn every_command_explains_itself_when_asked() {
    for command in COMMANDS {
        for line in [
            format!("help {}", command.name),
            format!("help --json {}", command.name),
            format!("{} --help", command.name),
            format!("{} -h", command.name),
        ] {
            match parse(&argv(&line)) {
                Ok(Line::HelpFor(found)) => assert_eq!(found.name, command.name, "{line}"),
                other => panic!("`{line}` gave {other:?}"),
            }
        }
        let text = usage_for("tpdf", command);
        assert!(text.starts_with(&format!("tpdf {} --- ", command.name)));
        assert!(
            text.contains(&format!("\n  tpdf {}", command.usage)),
            "{}",
            command.name
        );
        // One command's help names no other command's synopsis.
        for other in COMMANDS.iter().filter(|c| c.name != command.name) {
            assert!(
                !text.contains(&format!("  tpdf {}", other.usage)),
                "{}",
                other.name
            );
        }
    }
    // After `--` a word is a path, even this one.
    assert!(!matches!(
        parse(&argv("verify -- --help")),
        Ok(Line::HelpFor(_))
    ));
    assert!(refused("help frobnicate").contains("not a command"));
}

/// A mistyped command is answered with the one it most likely meant.
#[test]
fn a_mistyped_command_is_offered_the_nearest_one() {
    let cases = [
        ("infoo a.pdf", Some("info")),
        ("verfy a.pdf", Some("verify")),
        ("text-run a.pdf", Some("text-runs")),
        ("ident", Some("identities")),
        ("singn a.pdf", Some("sign")),
        // Nobody's typo, so no guess.
        ("encrypt a.pdf", None),
        ("frobnicate", None),
        // Too short to guess from: two letters are near half the list.
        ("fi", None),
    ];
    for (line, meant) in cases {
        let why = refused(line);
        assert!(why.contains("is not a command"), "{line}");
        match meant {
            Some(name) => assert!(
                why.contains(&format!("did you mean `{name}`?")),
                "`{line}` gave `{why}`"
            ),
            None => assert!(!why.contains("did you mean"), "`{line}` gave `{why}`"),
        }
        // The full list is there either way.
        assert!(why.contains("sign, verify, identities"), "{line}");
    }
}

/// `search` over a match, a match across a page break, a document with a page
/// that has no text, and one that could not be read.
fn search_sample() -> report::Searched {
    let hit =
        |page, end_page: Option<u32>, query, before: &str, hit: &str, after: &str| report::Hit {
            page,
            end_page,
            query,
            before: before.into(),
            hit: hit.into(),
            after: after.into(),
            partial_geometry: end_page.is_some(),
            // One rectangle on the page it starts on, and one more on the page it
            // ends on when it runs over a break.
            rects: std::iter::once(page)
                .chain(end_page)
                .map(|page| report::HitRect {
                    page,
                    rect: [72.0, 96.5, 61.25, 13.0],
                })
                .collect(),
        };
    report::Searched {
        schema: report::SCHEMA,
        command: "search".into(),
        queries: vec![
            report::Query {
                kind: report::SearchKind::Text,
                query: "North Pier".into(),
            },
            report::Query {
                kind: report::SearchKind::Pattern,
                query: r"\d\.\d\d m".into(),
            },
        ],
        files: vec![
            report::SearchedFile {
                path: "survey.pdf".into(),
                error: None,
                pages_searched: 3,
                pages_without_text: vec![3],
                pages_with_guessed_encoding: vec![1],
                pages_with_unknown_encoding: vec![2],
                matches: vec![
                    hit(
                        1,
                        None,
                        0,
                        "water was 4.82 m at the ",
                        "North Pier",
                        ", which is",
                    ),
                    hit(
                        1,
                        None,
                        1,
                        "The highest water was ",
                        "4.82 m",
                        " at the North",
                    ),
                    hit(
                        1,
                        Some(2),
                        0,
                        "readings taken at the ",
                        "North Pier",
                        " in March",
                    ),
                ],
            },
            report::SearchedFile {
                path: "locked.pdf".into(),
                error: Some(report::FileError {
                    kind: ErrorKind::Locked,
                    message:
                        "locked.pdf is encrypted with a password --- give it with --password-env"
                            .into(),
                }),
                pages_searched: 0,
                pages_without_text: Vec::new(),
                pages_with_guessed_encoding: Vec::new(),
                pages_with_unknown_encoding: Vec::new(),
                matches: Vec::new(),
            },
        ],
    }
}

fn text_added_sample(watermark: bool) -> report::TextAdded {
    report::TextAdded {
        schema: report::SCHEMA,
        command: if watermark {
            "watermark"
        } else {
            "page-numbers"
        }
        .into(),
        input: "report.pdf".into(),
        output: if watermark {
            "draft.pdf"
        } else {
            "numbered.pdf"
        }
        .into(),
        pages: 4,
        written: if watermark {
            vec![1, 2, 3, 4]
        } else {
            vec![2, 3, 4]
        },
        text: if watermark {
            "DRAFT"
        } else {
            "Page {page} of {pages}"
        }
        .into(),
        position: if watermark {
            crate::addedtext::Position::Center
        } else {
            crate::addedtext::Position::BottomCenter
        },
        first: if watermark { "DRAFT" } else { "Page 1 of 3" }.into(),
        signatures_invalidated: 0,
        signatures_unknown: false,
    }
}

fn compare_sample() -> report::Compared {
    let rect = |page| report::HitRect {
        page,
        rect: [72.0, 96.5, 18.5, 13.0],
    };
    let change = |kind, pages: (u32, u32), removed: &str, added: &str, context: (&str, &str)| {
        report::ComparedChange {
            kind,
            old_page: pages.0,
            new_page: pages.1,
            removed: removed.into(),
            added: added.into(),
            before: context.0.into(),
            after: context.1.into(),
            old_rects: if removed.is_empty() {
                Vec::new()
            } else {
                vec![rect(pages.0)]
            },
            new_rects: if added.is_empty() {
                Vec::new()
            } else {
                vec![rect(pages.1)]
            },
        }
    };
    use crate::compare::Kind;
    report::Compared {
        schema: report::SCHEMA,
        command: "compare".into(),
        old: report::ComparedFile {
            path: "survey-v1.pdf".into(),
            pages: 3,
            pages_without_text: vec![3],
            words: 412,
            words_not_compared: 0,
        },
        new: report::ComparedFile {
            path: "survey-v2.pdf".into(),
            pages: 2,
            pages_without_text: Vec::new(),
            words: 446,
            words_not_compared: 37,
        },
        removed_words: 5,
        added_words: 2,
        total_changes: 3,
        unaligned: 0,
        changes: vec![
            change(
                Kind::Replaced,
                (1, 1),
                "4.82",
                "4.91",
                ("The highest water was", "m at the North"),
            ),
            change(
                Kind::Added,
                (1, 1),
                "",
                "South",
                ("at the", "Pier, which is 0.31"),
            ),
            change(
                Kind::Removed,
                (2, 2),
                "Highest water by month",
                "",
                ("0.52 m 2.61 m", "Method Each station carried"),
            ),
        ],
    }
}

#[test]
fn compare_sample_accounts_for_every_word_and_change() {
    let sample = compare_sample();
    let matched =
        |side: &report::ComparedFile, changed| side.words - changed - side.words_not_compared;
    assert_eq!(
        matched(&sample.old, sample.removed_words),
        matched(&sample.new, sample.added_words)
    );
    assert_eq!(sample.total_changes as usize, sample.changes.len());
    let words = |quote: &str| {
        assert!(!quote.ends_with('…'), "sample quotes are complete");
        quote.split_whitespace().count()
    };
    assert_eq!(
        sample.removed_words as usize,
        sample
            .changes
            .iter()
            .map(|c| words(&c.removed))
            .sum::<usize>()
    );
    assert_eq!(
        sample.added_words as usize,
        sample
            .changes
            .iter()
            .map(|c| words(&c.added))
            .sum::<usize>()
    );
}

#[test]
fn compare_reads_two_documents_and_refuses_any_other_number() {
    use super::compare::{parse, plain, Compare};
    assert_eq!(
        parse(&argv("old.pdf new.pdf --password-env PW --json")).expect("compare"),
        Compare {
            old: PathBuf::from("old.pdf"),
            new: PathBuf::from("new.pdf"),
            password_env: Some("PW".into()),
            json: true,
        }
    );
    // One may come from standard input, as every other command's input may.
    assert_eq!(
        parse(&argv("- new.pdf")).expect("stdin").old,
        PathBuf::from("-")
    );
    for (line, said) in [
        ("old.pdf", "was given 1"),
        ("a.pdf b.pdf c.pdf", "was given 3"),
        ("- -", "only one of the two"),
        ("a.pdf b.pdf --pages 1", "--pages"),
    ] {
        let why = parse(&argv(line)).expect_err(line);
        assert!(why.contains(said), "{line}: {why}");
    }

    // wdiff's notation, the older document's context around each change.
    assert_eq!(
        plain(&compare_sample()),
        "1 -> 1: The highest water was [-4.82-]{+4.91+} m at the North\n\
         1 -> 1: at the {+South+} Pier, which is 0.31\n\
         2 -> 2: 0.52 m 2.61 m [-Highest water by month-] Method Each station carried\n"
    );
}

#[test]
fn search_reads_its_line_and_refuses_one_with_nothing_to_find() {
    use super::search::{parse, Search};
    assert_eq!(
        parse(&argv("a.pdf b.pdf --text invoice --text total --pattern x+ --case-sensitive --whole-word --pages 2-3 --json")).expect("search"),
        Search {
            files: vec![PathBuf::from("a.pdf"), PathBuf::from("b.pdf")],
            texts: vec!["invoice".into(), "total".into()],
            patterns: vec!["x+".into()],
            case_sensitive: true,
            whole_word: true,
            pages: Some(vec![2, 3]),
            password_env: None,
            json: true,
            annotate: None,
            color: None,
        }
    );
    let marking = parse(&argv(
        "a.pdf --text x --annotate squiggly --color 1,0.9,0.2 --json",
    ))
    .expect("marking");
    assert_eq!(marking.annotate, Some(super::search::Markup::Squiggly));
    assert_eq!(marking.color, Some([1.0, 0.9, 0.2]));
    let cases = [
        (
            "search a.pdf --text x --annotate box",
            "highlight, underline, strikeout and squiggly",
        ),
        (
            "search a.pdf b.pdf --text x --annotate highlight",
            "there are several",
        ),
        (
            "search a.pdf --text x --color 1,0,0",
            "there is no `--annotate`",
        ),
        (
            "search a.pdf --text x --annotate highlight --color 2,0,0",
            "from 0 to 1",
        ),
        (
            "search a.pdf --text x --annotate highlight --color 1,0",
            "from 0 to 1",
        ),
        // A part that does not parse, or is out of range, refuses the value:
        // the three that remain are not taken for it.
        (
            "search a.pdf --text x --annotate highlight --color 1,x,0,0.5",
            "from 0 to 1",
        ),
        (
            "search a.pdf --text x --annotate highlight --color 2,1,0,0.5",
            "from 0 to 1",
        ),
        ("search --text x", "needs a document"),
        ("search a.pdf", "needs something to find"),
        ("search a.pdf --text", "needs a value"),
        ("search a.pdf --pattern (", "--pattern ("),
        ("search a.pdf --text x --regex", "has no option `--regex`"),
        ("search a.pdf --text x --pages 3-1", "runs backwards"),
    ];
    for (line, expected) in cases {
        let why = refused(line);
        assert!(why.contains(expected), "`{line}` gave `{why}`");
    }
    // After `--` a word is a document, even one that looks like an option.
    let dashed = parse(&argv("--text x -- --odd.pdf")).expect("dashed");
    assert_eq!(dashed.files, vec![PathBuf::from("--odd.pdf")]);
}

#[test]
fn search_prints_one_line_per_match_and_names_the_document_only_among_several() {
    use super::search::{plain, search_exit, textless};
    let report = search_sample();
    assert_eq!(
        plain(&report),
        "survey.pdf:1: water was 4.82 m at the North Pier, which is\n\
         survey.pdf:1: The highest water was 4.82 m at the North\n\
         survey.pdf:1: readings taken at the North Pier in March\n"
    );
    let mut one = report.clone();
    one.files.truncate(1);
    assert!(plain(&one).starts_with("1: water was"), "{}", plain(&one));
    assert_eq!(search_exit(&one), Exit::Ok);
    // A document that could not be read outranks the matches beside it.
    assert_eq!(search_exit(&report), Exit::Refused);

    assert_eq!(
        textless(&one.files[0]).as_deref(),
        Some("survey.pdf: page 3 has no text to search")
    );
    one.files[0].pages_without_text = vec![1, 3];
    assert_eq!(
        textless(&one.files[0]).as_deref(),
        Some("survey.pdf: 2 pages have no text to search (1, 3)")
    );
    one.files[0].pages_without_text = vec![1, 2, 3];
    assert!(textless(&one.files[0])
        .expect("all")
        .contains("none of the selected pages has text"));
    one.files[0].pages_without_text.clear();
    assert_eq!(textless(&one.files[0]), None);

    // Nothing found is exit 1, as grep's is, and prints nothing.
    one.files[0].matches.clear();
    assert_eq!(search_exit(&one), Exit::Strict);
    assert_eq!(plain(&one), "");
}

#[test]
fn plain_search_keeps_wrapped_matches_and_filenames_on_one_line() {
    let mut sample = search_sample();
    let file = &mut sample.files[0];
    file.matches.truncate(1);
    file.path = "two\nlines.pdf".into();
    let hit = &mut file.matches[0];
    hit.before = "before\r".into();
    hit.hit = "wrapped\r\nphrase".into();
    hit.after = "\u{2028}after".into();
    assert_eq!(
        super::search::plain(&sample),
        "two lines.pdf:1: before wrapped phrase after\n"
    );
    let json = serde_json::to_value(&sample).unwrap();
    assert_eq!(json["files"][0]["matches"][0]["hit"], "wrapped\r\nphrase");
    assert_eq!(json["files"][0]["path"], "two\nlines.pdf");
}

#[test]
fn search_orders_matches_by_page_and_position_whichever_query_found_them() {
    use super::redact::search_pages;
    use super::search::searched;
    use crate::search::{Options, Prepared};
    let page = |words: &str| crate::text::PageText {
        codes: words.chars().map(u32::from).collect(),
        ..crate::text::PageText::default()
    };
    let compile = |query: &str, regex| {
        Prepared::new(
            query,
            Options {
                regex,
                ..Options::default()
            },
        )
        .expect("compiles")
    };
    let queries = vec![
        (
            report::SearchKind::Text,
            "pier".to_string(),
            compile("pier", false),
        ),
        (
            report::SearchKind::Pattern,
            "t.de".to_string(),
            compile("t.de", true),
        ),
    ];
    let texts = [
        page("The tide at the North Pier"),
        page(""),
        page("pier and tide"),
    ];
    let mut empty = Vec::new();
    let found = search_pages(&queries, &[1, 2, 3], |at| {
        let text = texts[at as usize].clone();
        if text.codes.is_empty() {
            empty.push(at + 1);
        }
        Ok(text)
    })
    .expect("searched");
    let file = searched("a.pdf", 3, empty, &found);
    let order: Vec<(u32, usize, &str)> = file
        .matches
        .iter()
        .map(|hit| (hit.page, hit.query, hit.hit.as_str()))
        .collect();
    assert_eq!(
        order,
        vec![
            (1, 1, "tide"),
            (1, 0, "Pier"),
            (3, 0, "pier"),
            (3, 1, "tide")
        ]
    );
    assert_eq!(file.pages_without_text, vec![2]);
    assert_eq!(file.pages_searched, 3);
}

/// `-` is standard input for the commands that only read, and a file of that
/// name for the ones that write.
#[test]
fn a_reading_command_takes_its_document_from_standard_input() {
    for line in [
        "info -",
        "verify - --strict",
        "text - --pages 1",
        "search - --text x",
        "fields -",
        // Since 2026-10-16, for the Explorer handler (`shellext/`), which has
        // a stream and no path.
        "render - -o - --fit 256x256",
    ] {
        assert!(matches!(parse(&argv(line)), Ok(Line::Run(_))), "{line}");
    }
    // `rotate` writes a copy and compares it with its input by path, so it is
    // one of the commands that do not.
    assert!(refused("rotate - --degrees 90 -o b.pdf").contains("`-`"));

    use std::io::Read;
    let document = b"%PDF-1.7 not really, and that is not this function's business".to_vec();
    let (mut file, len) = super::spooled(&mut document.as_slice()).expect("spooled");
    assert_eq!(len, document.len());
    let mut back = Vec::new();
    file.read_to_end(&mut back)
        .expect("read back from the start");
    assert_eq!(back, document);
    // Two in a row are two files: the name is a counter, not the clock.
    let (mut second, _) = super::spooled(&mut b"second".as_slice()).expect("second");
    let mut other = String::new();
    second.read_to_string(&mut other).expect("read");
    assert_eq!(other, "second");

    // Nothing on the pipe, which is also what a second `-` finds.
    let why = super::spooled(&mut std::io::empty()).expect_err("empty");
    assert!(why.contains("standard input is empty"), "{why}");
    assert!(why.contains("cannot be given twice"), "{why}");

    // No file is left behind under a name.
    let left: Vec<_> = std::fs::read_dir(std::env::temp_dir())
        .expect("temp dir")
        .filter_map(Result::ok)
        .filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with(&format!("tpdf-stdin-{}-", std::process::id()))
        })
        .collect();
    #[cfg(unix)]
    assert!(left.is_empty(), "{left:?}");
    // On Windows the two handles above are still open, and close with them.
    #[cfg(windows)]
    assert!(left.len() <= 2, "{left:?}");
}

#[test]
fn a_search_plan_marks_every_rectangle_of_every_match_and_refuses_one_it_cannot_place() {
    use super::search::{plan, Markup, MAX_PLAN_OPERATIONS};
    let mut report = search_sample();
    let file = &mut report.files[0];
    assert!(file.matches.last().unwrap().partial_geometry);
    assert!(plan(file, &[7; 32], Markup::Underline, None)
        .unwrap_err()
        .contains("only in part"));
    file.matches.last_mut().unwrap().partial_geometry = false;
    let value = |plan: &super::search::Plan| serde_json::to_value(plan).expect("json");
    let made =
        value(&plan(file, &[7; 32], Markup::Underline, Some([0.0, 0.5, 1.0])).expect("plan"));
    assert_eq!(made["schema"], 1);
    assert_eq!(made["source_sha256"], "07".repeat(32));
    let operations = made["operations"].as_array().expect("operations");
    // Three matches, the last over a page break: four rectangles.
    assert_eq!(operations.len(), 4);
    assert_eq!(
        operations[0],
        serde_json::json!({
            "op": "annotate", "page": 1, "kind": "underline",
            "rect": [72.0, 96.5, 61.25, 13.0], "color": [0.0, 0.5, 1.0],
        })
    );
    let pages: Vec<u64> = operations
        .iter()
        .map(|o| o["page"].as_u64().expect("page"))
        .collect();
    assert_eq!(pages, vec![1, 1, 1, 2]);
    // No colour asked for: `edit`'s own default applies, so none is written.
    let plain = value(&plan(file, &[7; 32], Markup::Highlight, None).expect("plan"));
    assert!(plain["operations"][0].get("color").is_none());
    // As the shortest decimal, not the float widened: 0.9, not 0.8999999761581421.
    let yellow = plan(file, &[7; 32], Markup::Highlight, Some([1.0, 0.9, 0.2])).expect("plan");
    let text = serde_json::to_string(&yellow).expect("json");
    assert!(text.contains(r#""color":[1.0,0.9,0.2]"#), "{text}");
    assert_eq!(plain["operations"][0]["kind"], "highlight");

    // A match with no position would be silently left unmarked.
    let mut placeless = file.clone();
    placeless.matches[1].rects.clear();
    let why = plan(&placeless, &[7; 32], Markup::Highlight, None).expect_err("refused");
    assert!(
        why.contains("have no position") && why.contains("4.82 m"),
        "{why}"
    );

    // More than one plan holds.
    let mut many = file.clone();
    let one = many.matches[0].clone();
    many.matches = vec![one; MAX_PLAN_OPERATIONS + 1];
    let why = plan(&many, &[7; 32], Markup::Highlight, None).expect_err("too many");
    assert!(why.contains("1001 rectangles"), "{why}");
    many.matches.truncate(MAX_PLAN_OPERATIONS);
    assert!(plan(&many, &[7; 32], Markup::Highlight, None).is_ok());
}

#[test]
fn every_shell_completes_every_command_and_every_option_its_usage_names() {
    use super::completions::{options, parse, script, Shell};
    // The options come out of the usage line, so the control is that reading:
    // known options found, and a hyphen inside a word not taken for one.
    let of = |name: &str| options(COMMANDS.iter().find(|c| c.name == name).expect(name));
    assert_eq!(
        of("search"),
        [
            "--annotate",
            "--case-sensitive",
            "--color",
            "--help",
            "--json",
            "--pages",
            "--password-env",
            "--pattern",
            "--text",
            "--whole-word"
        ]
    );
    assert!(of("text").contains(&"-o".to_string()));
    assert!(of("sign").contains(&"--long-term".to_string()));
    assert_eq!(of("identities"), ["--add", "--help", "--json"]);
    // `text-runs` is a command and `--page` its option; `-runs` is nothing.
    assert_eq!(
        of("text-runs"),
        ["--help", "--json", "--page", "--password-env"]
    );

    for shell in [Shell::Bash, Shell::Zsh, Shell::Fish, Shell::PowerShell] {
        let text = script(shell);
        for command in COMMANDS {
            assert!(
                text.contains(command.name),
                "{shell:?} lacks {}",
                command.name
            );
            let flags = options(command);
            let name = command.name;
            match shell {
                Shell::Fish => {
                    for opt in flags {
                        let flag = opt.strip_prefix("--").map_or_else(
                            || format!("-s {}", opt.trim_start_matches('-')),
                            |long| format!("-l {long}"),
                        );
                        for program in ["tpdf", "tpdf-cli"] {
                            let expected = format!("complete -c {program} -n '__fish_seen_subcommand_from {name}' {flag}");
                            assert!(text.lines().any(|line| line == expected), "{expected}");
                        }
                    }
                }
                _ => {
                    let row = match shell {
                        Shell::Bash => format!("{name}) options=\"{}\" ;;", flags.join(" ")),
                        Shell::Zsh => format!("{name}) options=({}) ;;", flags.join(" ")),
                        Shell::PowerShell => format!(
                            "'{name}' = @({})",
                            flags
                                .iter()
                                .map(|f| format!("'{f}'"))
                                .collect::<Vec<_>>()
                                .join(", ")
                        ),
                        Shell::Fish => unreachable!(),
                    };
                    assert!(
                        text.lines().any(|line| line.trim() == row),
                        "{shell:?}: {row}"
                    );
                }
            }
        }
        // Both names the tool is run by.
        assert!(text.contains("tpdf-cli"), "{shell:?}");
    }
    // What running the script in fish 4.9 found: an apostrophe in a description
    // was dropped, file names were offered where a command belongs, and `help`
    // completed file names only.
    let fish = script(Shell::Fish);
    assert!(
        fish.contains("each command\\'s options"),
        "an apostrophe is escaped, not dropped"
    );
    assert!(fish.contains("complete -c tpdf -n __fish_use_subcommand -f\n"));
    assert!(fish.contains("complete -c tpdf -n '__fish_seen_subcommand_from help' -f -a '"));
    assert_eq!(parse(&argv("pwsh")).expect("pwsh").shell, Shell::PowerShell);
    for (line, expected) in [
        ("completions", "needs a shell"),
        (
            "completions tcsh",
            "the shells are bash, zsh, fish and powershell",
        ),
        ("completions bash zsh", "takes one shell"),
        ("completions --install", "has no option"),
    ] {
        let why = refused(line);
        assert!(why.contains(expected), "`{line}` gave `{why}`");
    }
}

/// The deb's layout, `/usr/bin` beside `/usr/lib/tpdf`, and a checks build's,
/// a folder with nothing beside it.
#[test]
fn the_linux_resources_are_beside_the_bin_folder_when_there_are_any() {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let root = std::env::temp_dir().join(format!(
        "tpdf-resources-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    let bin = root.join("usr/bin");
    let lib = root.join("usr/lib/tpdf");
    std::fs::create_dir_all(&bin).expect("bin");
    std::fs::create_dir_all(&lib).expect("lib");
    let installed = super::linux_resources(&bin);
    let alone = root.join("target/release");
    std::fs::create_dir_all(&alone).expect("release");
    let built = super::linux_resources(&alone);
    let lib = lib.canonicalize().expect("canonical");
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(installed, lib);
    assert_eq!(built, alone);
}

#[test]
fn print_needs_one_document_a_printer_and_pages_that_count_from_one() {
    assert!(refused("print a.pdf").contains("--printer NAME"));
    assert!(refused("print a.pdf --printer").contains("--printer"));
    assert!(refused("print a.pdf b.pdf --printer Office").contains("exactly one document"));
    assert!(refused("print a.pdf --printer Office --pages 0").contains("count from 1"));
    assert!(refused("print a.pdf --printer Office --copies 2").contains("--copies"));
    assert!(matches!(
        parse(&argv("print a.pdf --printer Office --pages 2-3")),
        Ok(Line::Run(_))
    ));
}

#[test]
fn signing_preserves_a_destination_created_after_preflight_unless_forced() {
    let dir = crate::testutil::TempDir::new("signed-publication");
    let source = dir.join("input.pdf");
    let output = dir.join("output.pdf");
    std::fs::write(&source, b"source").unwrap();
    assert!(!output.exists());
    std::fs::write(&output, b"other signer").unwrap();
    assert!(sign::publish_signed(&source, &[], &output, b"signed", false).is_err());
    assert_eq!(std::fs::read(&output).unwrap(), b"other signer");
    assert!(sign::publish_signed(
        &source,
        std::slice::from_ref(&output),
        &output,
        b"signed",
        true
    )
    .is_err());
    sign::publish_signed(&source, &[], &output, b"signed", true).unwrap();
    assert_eq!(std::fs::read(&output).unwrap(), b"signed");
    assert_eq!(std::fs::read(&source).unwrap(), b"source");
}

#[test]
fn a_final_input_collision_preserves_the_previous_output() {
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("out.pdf");
    std::fs::write(&output, b"original input").unwrap();
    let checked = std::cell::Cell::new(false);
    let result = pages::publish_copy_checked(
        &[],
        &[],
        &output,
        true,
        |staged| {
            std::fs::write(staged, b"new copy").unwrap();
            Ok((false, ()))
        },
        |_, ()| {
            checked.set(true);
            Ok(())
        },
        || {
            assert!(checked.get());
            Err(Failure::new(Exit::Usage, "input collision"))
        },
    );
    assert_eq!(result.unwrap_err().exit, Exit::Usage);
    assert_eq!(std::fs::read(output).unwrap(), b"original input");
}

#[test]
fn a_budget_stop_gets_a_chain_row_for_both_signer_and_authority() {
    let chain = crate::revocation::chain::Chain {
        standing: crate::revocation::Status::Unchecked,
        end: crate::revocation::chain::End::Budget,
        ..Default::default()
    };
    for authority in [false, true] {
        let report = super::verify::chain_report(&chain, authority);
        assert!(super::verify::chain_shown(&report));
        assert!(report.sentence.contains("budget"));
    }
}
