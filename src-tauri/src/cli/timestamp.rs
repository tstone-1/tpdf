//! `tpdf timestamp <in.pdf> -o <out.pdf> --timestamp <authority> [--long-term]`:
//! a first document timestamp over the whole of a document nobody has signed
//! --- a worker's survey, the authority's token, a worker's revision, the
//! application's writer, a worker's read-back.
//!
//! **A command of its own, not a mode of `long-term`.** `long-term` covers
//! signatures and timestamps a document already holds, and refuses one that
//! holds none; this adds the first timestamp to exactly such a document, and
//! refuses one that holds anything signed (`longterm::existing::stamp`). With
//! `--long-term` it goes on to what `long-term` adds, in the same run and
//! with one file written.

use std::io::Write;
use std::path::PathBuf;

use super::args::{lexically_same, unknown, value};
use super::long_term::{read_whole, stopped_failure};
use super::report::{self, SCHEMA};
use super::verify::signature_report;
use super::{json, say, Env, Exit, Failure, Registered, Subcommand};
use crate::save;
use crate::validation_data::{asking_the_world, name_of, stamp};

/// `timestamp`, registered.
pub const COMMAND: Registered = Registered {
    name: "timestamp",
    usage: "timestamp <in.pdf> -o <out.pdf>\n        --timestamp digicert|sectigo|globalsign|<url> [--long-term] [--force] [--json]",
    summary: "Adds a document timestamp over the whole of a document that holds\n            no signature and no timestamp yet, from the authority --timestamp\n            names: it attests the document existed as it is at that moment,\n            and names no signer. No key is used. The original is never\n            changed; the copy is written to -o. The authority's answer is\n            checked as sign --timestamp checks it, and an authority this\n            computer does not trust for timestamps is refused. A document\n            that already holds a signature or timestamp is refused: long-term\n            is for that. --long-term goes on to what long-term adds, in the\n            same run.",
    parse: boxed,
};

/// `tpdf timestamp <in.pdf> -o <out.pdf> --timestamp <authority>`.
#[derive(Debug, Clone, PartialEq)]
pub struct Timestamp {
    /// The document. It is never written.
    pub input: PathBuf,
    /// Where the copy goes.
    pub output: PathBuf,
    /// The timestamp authority `--timestamp` names, already judged by
    /// `tsa::authority`.
    pub timestamp: url::Url,
    /// `--long-term`: go on to validation data and an archive timestamp.
    pub long_term: bool,
    /// `--json`.
    pub json: bool,
    /// `--force`: replace an existing output file.
    pub force: bool,
}

fn boxed(args: &[String]) -> Result<Box<dyn Subcommand>, String> {
    parse(args).map(|c| Box::new(c) as Box<dyn Subcommand>)
}

/// Reads the arguments after `timestamp`.
///
/// # Errors
///
/// The sentence for exit code 2.
pub fn parse(args: &[String]) -> Result<Timestamp, String> {
    let mut input: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut timestamp: Option<url::Url> = None;
    let mut long_term = false;
    let mut json = false;
    let mut force = false;

    let mut rest = args.iter();
    let mut positional = false;
    while let Some(arg) = rest.next() {
        match (positional, arg.as_str()) {
            (false, "--") => positional = true,
            (false, "-o" | "--output") => output = Some(PathBuf::from(value(arg, &mut rest)?)),
            // Judged here, as `sign --timestamp` is: an address tpdf will not
            // ask is a malformed line and exit 2, before any worker or socket.
            (false, "--timestamp") => {
                timestamp = Some(
                    crate::tsa::authority(value(arg, &mut rest)?)
                        .map_err(|why| why.sentence(""))?,
                );
            }
            (false, "--long-term") => long_term = true,
            (false, "--json") => json = true,
            (false, "--force") => force = true,
            (false, flag) if flag.starts_with('-') && flag != "-" => {
                return Err(unknown("timestamp", flag))
            }
            (_, path) => {
                if input.is_some() {
                    return Err(format!(
                        "`timestamp` takes one document, and `{path}` is a second --- give \
                         them one at a time"
                    ));
                }
                input = Some(PathBuf::from(path));
            }
        }
    }

    let input = input.ok_or("`timestamp` needs the document to add a timestamp to")?;
    let output = output.ok_or(
        "`timestamp` needs `-o <out.pdf>`: the document with the timestamp added is written \
         as a new file, and the original is never changed",
    )?;
    if lexically_same(&input, &output) {
        return Err(
            "the output names the input --- the document with the timestamp added is written \
             as a new file, so choose another name for it"
                .into(),
        );
    }
    let timestamp = timestamp.ok_or(
        "`timestamp` needs `--timestamp`: the authority that issues the timestamp, as tpdf \
         asks no authority you did not name",
    )?;
    Ok(Timestamp {
        input,
        output,
        timestamp,
        long_term,
        json,
        force,
    })
}

/// What `timestamp` says once the copy `name` is written and read back, with
/// `field` the timestamp's and `long_term` what `long-term`'s path said after
/// it (`words::after_long_term`). It claims what the read-back established
/// and nothing else.
#[must_use]
pub fn summary(name: &str, field: &str, long_term: Option<&str>) -> String {
    match long_term {
        None => format!(
            "Added the document timestamp {field} over the whole document and saved the result \
             to {name}. Read back after writing: the timestamp is intact and covers the whole \
             file."
        ),
        Some(then) => {
            format!("Added the document timestamp {field} over the whole document. {then}")
        }
    }
}

impl Subcommand for Timestamp {
    fn run(
        &self,
        env: &Env<'_>,
        out: &mut dyn Write,
        _err: &mut dyn Write,
    ) -> Result<Exit, Failure> {
        // What can be refused without a worker or a socket, first.
        if save::same_file(&self.input, &self.output) {
            return Err(Failure::new(
                Exit::Usage,
                "the output is the input under another name --- the document with the \
                 timestamp added is written as a new file, so choose another name for it",
            ));
        }
        super::pages::check_target(&[], &self.output, self.force)?;
        let original = read_whole(&self.input)?;

        let worker = env.worker();
        let stamped = asking_the_world(env.anchors, &self.timestamp, |asking| {
            stamp(
                &original,
                &self.output,
                env.now,
                &worker,
                asking,
                self.long_term,
                &|bytes| {
                    super::sign::publish_signed(&self.input, &[], &self.output, bytes, self.force)
                },
            )
        })
        .map_err(|stopped| stopped_failure(&stopped, &name_of(&self.output)))?;

        let summary = summary(
            &name_of(&self.output),
            &stamped.timestamp,
            stamped.long_term.as_ref().map(|f| f.summary.as_str()),
        );
        let report = report::Timestamp {
            schema: SCHEMA,
            command: "timestamp".into(),
            input: self.input.display().to_string(),
            output: self.output.display().to_string(),
            timestamp: stamped.timestamp.clone(),
            archive: stamped.long_term.as_ref().map(|f| f.archive.clone()),
            signatures: stamped
                .signatures
                .iter()
                .filter(|signature| signature.signed)
                .map(signature_report)
                .collect(),
            summary: summary.clone(),
        };
        if self.json {
            json(out, &report);
        } else {
            say(out, &summary);
        }
        Ok(Exit::Ok)
    }
}
