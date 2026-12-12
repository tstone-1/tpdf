//! `timestamp`: a first document timestamp over a document nobody signed,
//! through the real worker --- the survey, the document timestamp's revision
//! and, with `--long-term`, the `/DSS` revision and the archive timestamp are
//! each built by a sandboxed child of this process, and the written file is
//! read back by one.
//!
//! The injected roots govern timestamp acceptance. Read-back separately
//! reports system trust for the written signatures.
use super::test_tsa::{self, Pki, Plan, Serve};
use super::{authority_by, plain_pdf, read_back, scratch, signs_under, tool, Answer, Report};
use std::path::Path;

fn s(path: &Path) -> String {
    path.display().to_string()
}

/// `timestamp <input> -o <out> --timestamp <url>` in this process, trusting
/// `roots` and no others.
fn timestamp(
    input: &Path,
    out: &Path,
    url: &str,
    extra: &[&str],
    roots: &[Vec<u8>],
) -> (i32, String, String) {
    // No identity is asked for: a store that would fail if it were.
    struct NoStore;
    impl tpdf_lib::cli::Store for NoStore {
        fn identities(&self) -> Result<Vec<tpdf_lib::cli::Held>, String> {
            Err("timestamp asked the key store for an identity".into())
        }
        fn saved_image(&self) -> Result<Option<tpdf_lib::signature::Image>, String> {
            Err("timestamp asked for the saved signature image".into())
        }
    }
    let mut args: Vec<String> = ["timestamp", &s(input), "-o", &s(out), "--timestamp", url]
        .iter()
        .map(ToString::to_string)
        .collect();
    args.extend(extra.iter().map(ToString::to_string));
    signs_under(
        &args,
        &NoStore,
        super::now(),
        tpdf_lib::trust::Anchors::Only(roots),
    )
}

pub(super) fn adds_a_first_timestamp(report: &mut Report) {
    let dir = scratch("timestamp");
    let plain = dir.join("plain.pdf");
    std::fs::write(&plain, plain_pdf()).expect("input");
    let pki = Pki::start(Plan {
        authority_ocsp: Some(Serve::Good),
        ..Plan::default()
    });
    let url = authority_by(Answer::Token(test_tsa::Faults::default()), pki.tsa.clone());
    let roots = [pki.root.certificate.clone(), pki.tsa.root.clone()];
    let before = std::fs::read(&plain).unwrap_or_default();

    // The timestamp alone: no revocation data asked for.
    let stamped = dir.join("stamped.pdf");
    let (code, stdout, stderr) = timestamp(&plain, &stamped, &url, &["--json"], &roots);
    let said: serde_json::Value = serde_json::from_str(&stdout).unwrap_or_default();
    report.check(
        "timestamp on an unsigned document: exit 0, one JSON document naming the field",
        code == 0
            && said["schema"] == 1
            && said["command"] == "timestamp"
            && said["timestamp"] == "Signature1"
            && said["archive"].is_null()
            && said["signatures"].as_array().map(Vec::len) == Some(1)
            && said["signatures"][0]["trust"]["standing"] == "untrusted"
            && said["summary"]
                .as_str()
                .is_some_and(|text| text.contains("saved the result to stamped.pdf")),
        &format!("exit {code}: {stdout}{stderr}"),
    );
    let written = std::fs::read(&stamped).unwrap_or_default();
    report.check(
        "timestamp appends: the copy begins with the original, which is unchanged",
        written.len() > before.len()
            && written[..before.len()] == before[..]
            && std::fs::read(&plain).unwrap_or_default() == before,
        &format!("{} bytes after {}", written.len(), before.len()),
    );
    match read_back(&stamped) {
        Err(why) => report.check("timestamp: the built tool reads the copy", false, &why),
        Ok((_, json)) => {
            let stamp = &json["files"][0]["signatures"][0];
            report.check(
                "timestamp: one document timestamp over the whole file, intact",
                json["files"][0]["signatures"].as_array().map(Vec::len) == Some(1)
                    && stamp["trust"]["standing"] == said["signatures"][0]["trust"]["standing"]
                    && stamp["document_timestamp"] == true
                    && stamp["covers_whole_file"] == true
                    && stamp["integrity"]["verdict"] == "intact",
                &stamp.to_string(),
            );
        }
    }
    report.check(
        "timestamp: nothing was asked of the certificate authorities",
        pki.paths().is_empty(),
        &format!("{:?}", pki.paths()),
    );

    let (code, stdout, stderr) = tool(
        &[
            "verify",
            "--strict",
            "--accept-timestamps",
            "--json",
            &s(&stamped),
        ],
        &[],
    );
    let strict: serde_json::Value = serde_json::from_str(&stdout).unwrap_or_default();
    report.check(
        "accepting document timestamps still requires a trusted authority",
        code == 1
            && strict["strict_passed"] == false
            && strict["files"][0]["signatures"][0]["trust"]["standing"] == "untrusted",
        &format!("exit {code}: {stdout}{stderr}"),
    );

    // With --long-term: one file, the timestamp then validation data and an
    // archive timestamp, as long-term on the stamped copy would add.
    let kept = dir.join("kept.pdf");
    let (code, stdout, stderr) = timestamp(&plain, &kept, &url, &["--long-term", "--json"], &roots);
    let said: serde_json::Value = serde_json::from_str(&stdout).unwrap_or_default();
    report.check(
        "timestamp --long-term: exit 0, the timestamp and the archive named",
        code == 0
            && said["timestamp"] == "Signature1"
            && said["archive"] == "Signature2"
            && said["signatures"].as_array().map(Vec::len) == Some(2)
            && said["signatures"][0]["trust"]["standing"] == "untrusted"
            && said["signatures"][1]["trust"]["standing"] == "untrusted"
            && said["summary"].as_str().is_some_and(|text| {
                text.contains("document timestamp Signature1")
                    && text.contains("archive timestamp Signature2")
            }),
        &format!("exit {code}: {stdout}{stderr}"),
    );
    match read_back(&kept) {
        Err(why) => report.check(
            "timestamp --long-term: the tool reads the copy",
            false,
            &why,
        ),
        Ok((_, json)) => {
            let signatures = &json["files"][0]["signatures"];
            report.check(
                "timestamp --long-term: the first timestamp reads good, the archive covers all",
                signatures.as_array().map(Vec::len) == Some(2)
                    && signatures[0]["trust"]["standing"]
                        == said["signatures"][0]["trust"]["standing"]
                    && signatures[1]["trust"]["standing"]
                        == said["signatures"][1]["trust"]["standing"]
                    && signatures[0]["integrity"]["verdict"] == "intact"
                    && signatures[0]["revocation"]["standing"] == "good"
                    && signatures[1]["covers_whole_file"] == true
                    && signatures[1]["integrity"]["verdict"] == "intact",
                &signatures.to_string(),
            );
        }
    }
    report.check(
        "timestamp --long-term: the PKI was asked about the authority once",
        pki.paths() == ["/ocsp/authority"],
        &format!("{:?}", pki.paths()),
    );

    // Refusals: exit 3, nothing written.
    let out = dir.join("refused.pdf");
    let (code, stdout, stderr) = timestamp(&stamped, &out, &url, &[], &roots);
    report.check(
        "timestamp refuses a document that holds a timestamp, and points at long-term",
        code == 3
            && !out.exists()
            && stdout.is_empty()
            && stderr.contains("tpdf long-term")
            && stderr.contains("nothing was written"),
        &format!("exit {code}: {stderr}"),
    );
    let (code, _, stderr) = timestamp(
        &plain,
        &out,
        &url,
        &[],
        std::slice::from_ref(&pki.root.certificate),
    );
    report.check(
        "timestamp refuses an authority this computer does not trust",
        code == 3 && !out.exists() && stderr.contains("is not trusted by this computer"),
        &format!("exit {code}: {stderr}"),
    );

    // The built tool: a malformed line is 2.
    let (code, _, stderr) = tool(&["timestamp", &s(&plain), "-o", &s(&out)], &[]);
    report.check(
        "control: timestamp without --timestamp is exit 2 and nothing is written",
        code == 2 && !out.exists() && stderr.contains("--timestamp"),
        &format!("exit {code}: {stderr}"),
    );
    let _ = std::fs::remove_dir_all(&dir);
}
