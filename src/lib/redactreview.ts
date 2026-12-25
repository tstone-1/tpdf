/**
 * The reasons a redaction is *not verified*, grouped by what each asks of the
 * reader.
 *
 * Until 26.11.11 the reasons were one run of text joined by semicolons, and
 * after a copy the window showed only "Redaction not verified. Create an
 * image-only copy" with the reasons folded under *Technical details*. A reader
 * could not tell a copy of the name still on page 4, which they can fix, from a
 * part of the file the check cannot read, which they cannot. An external review
 * of 26.11.10 named that as the gap between a verdict and a document the reader
 * can share.
 *
 * ## The kind comes from Rust, never from the sentence
 *
 * `redact::ReasonKind` is set by the reader that produced each reason
 * (`redaction_steps::judge`), and `redact::Applied::kinds` carries one per
 * reason in `why`. A reason is translated and reworded over time, so a pattern
 * over its words would drift; the reader that wrote it knows what it found.
 *
 * ## A reply without kinds keeps the old sentence
 *
 * `kinds` is absent from an older reply and from the command-line tool's
 * report, and `cliwording.test.ts` holds the window's sentence equal to the
 * tool's for those. {@link reviewGroups} answers `null` whenever the kinds do
 * not pair one for one with the reasons, and the caller then says what it
 * always said. A list that does not pair is never guessed at.
 *
 * ## The lines are message-bar lines
 *
 * Each group is one `Label: advice — reasons` line, which `messagelines.ts`
 * lays out with the label in a column of its own. The advice comes before the
 * first ` — ` because a reason can hold one (the German of several does); the
 * split is at the first, so the reasons stay whole.
 */

import { catalog, type UiLocale } from "./i18n";
import { DETAIL_START, LABEL_END } from "./messagelines";

/** Mirrors `redact::ReasonKind`. */
export type ReasonKind = "found" | "pictures" | "unchecked";

/** The order the groups are shown in: what the reader can fix comes first. */
const REVIEW_ORDER: readonly ReasonKind[] = ["found", "pictures", "unchecked"];

/** The reasons of one kind, in the order they arrived. */
export interface ReviewGroup {
  kind: ReasonKind;
  reasons: string[];
}

const TEXT = catalog({
  "en-US": {
    foundLabel: "Still in the file",
    foundAdvice:
      "check the details below; if you can locate the content on a page, mark it for redaction",
    picturesLabel: "Pictures and drawings to review",
    picturesAdvice: "look at these yourself",
    likewise: (objects: string[]) =>
      ` (likewise ${objects.length === 1 ? "object" : "objects"} ${objects.join(", ")})`,
    uncheckedLabel: "Could not be checked",
    uncheckedAdvice:
      "the marked regions were removed, but the check cannot read this part of the file",
  },
  "de-DE": {
    foundLabel: "Noch in der Datei",
    foundAdvice:
      "prüfe die Angaben unten; wenn du den Inhalt auf einer Seite findest, markiere ihn zum Schwärzen",
    picturesLabel: "Zu prüfende Bilder und Zeichnungen",
    picturesAdvice: "sieh sie dir selbst an",
    likewise: (objects: string[]) =>
      ` (ebenso ${objects.length === 1 ? "Objekt" : "Objekte"} ${objects.join(", ")})`,
    uncheckedLabel: "Nicht prüfbar",
    uncheckedAdvice:
      "die markierten Bereiche wurden entfernt, aber diesen Teil der Datei kann die Prüfung nicht lesen",
  },
  "tr-TR": {
    foundLabel: "Hâlâ dosyada",
    foundAdvice:
      "aşağıdaki ayrıntılara bakın; içeriği bir sayfada bulabilirseniz karartmak için işaretleyin",
    picturesLabel: "Gözden geçirilecek resim ve çizimler",
    picturesAdvice: "bunlara kendiniz bakın",
    likewise: (objects) => ` (aynı durumdaki nesne: ${objects.join(", ")})`,
    uncheckedLabel: "Denetlenemedi",
    uncheckedAdvice: "işaretli alanlar silindi, ancak denetim dosyanın bu bölümünü okuyamıyor",
  },
  "de-DE-formal": {
    foundAdvice:
      "prüfen Sie die Angaben unten; wenn Sie den Inhalt auf einer Seite finden, markieren Sie ihn zum Schwärzen",
    picturesAdvice: "sehen Sie sie sich selbst an",
  },
});

const KNOWN = new Set<string>(REVIEW_ORDER);

/**
 * `why` grouped by `kinds`, in {@link REVIEW_ORDER}, with empty groups left
 * out; `null` when the two do not pair one for one, or a kind is not one this
 * window knows.
 */
export function reviewGroups(
  why: readonly string[],
  kinds: readonly string[] | undefined,
): ReviewGroup[] | null {
  if (kinds === undefined || kinds.length !== why.length || why.length === 0) return null;
  if (!kinds.every((kind) => KNOWN.has(kind))) return null;
  return REVIEW_ORDER.map((kind) => ({
    kind,
    reasons: why.filter((_, at) => kinds[at] === kind),
  })).filter((group) => group.reasons.length > 0);
}

/** A reason about one numbered object, as Rust writes it: the page, the number, the rest. */
const ABOUT_OBJECT = /^(page \d+: )?object (\d+) (.+)$/s;

/**
 * `reasons` as sentences for the reader, with those that differ only in the
 * object's number said once: the first in full, the other numbers after it.
 *
 * A chart behind a mark is dozens of drawings, each left for the same reason,
 * and until 26.12.6 each had the whole sentence to itself. The reasons are
 * compared as Rust wrote them and `say` puts the first one into the window's
 * language, so a translation cannot part two that belong together.
 */
export function saidReasons(
  reasons: readonly string[],
  say: (reason: string) => string,
  locale?: UiLocale,
): string[] {
  const alike = new Map<string, { first: string; others: string[] }>();
  for (const reason of reasons) {
    const [, page = "", object, rest] = ABOUT_OBJECT.exec(reason) ?? [];
    // A reason about no object is its own key, and so is said as it is.
    const key = object === undefined ? reason : `${page}object # ${rest}`;
    const seen = alike.get(key);
    if (seen === undefined) alike.set(key, { first: reason, others: [] });
    else if (object !== undefined && reason !== seen.first && !seen.others.includes(object))
      seen.others.push(object);
  }
  return [...alike.values()].map(
    ({ first, others }) => say(first) + (others.length > 0 ? TEXT(locale).likewise(others) : ""),
  );
}

/** One message-bar line per group: `Label: advice — reason; reason`. */
export function reviewLines(groups: readonly ReviewGroup[], locale?: UiLocale): string[] {
  const text = TEXT(locale);
  const words: Record<ReasonKind, [string, string]> = {
    found: [text.foundLabel, text.foundAdvice],
    pictures: [text.picturesLabel, text.picturesAdvice],
    unchecked: [text.uncheckedLabel, text.uncheckedAdvice],
  };
  return groups.map((group) => {
    const [label, advice] = words[group.kind];
    return `${label}${LABEL_END}${advice}${DETAIL_START}${group.reasons.join("; ")}`;
  });
}
