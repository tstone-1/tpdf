/**
 * *Compare with*, from the window: the pages it sends, what it says when the
 * answer is back, and where each change is on each side.
 *
 * `App.svelte` keeps the `invoke` and the two viewers; what is decided is here,
 * so it has tests. The comparison itself is `src-tauri/src/compare.rs`, which
 * `tpdf compare` runs too, so the window and the command line list the same
 * changes. The list is `changelist.ts`.
 *
 * **Text only.** What is compared is the words the text extraction reads out
 * of each page --- the characters search and selection read. A changed picture,
 * drawing, colour or layout is no change of words, and {@link sentences}
 * always says so: "no changes" is a statement about the words.
 *
 * **Pages are the window's slots.** Each document is sent in the order the
 * reader sees its pages, so a document with pages moved, inserted or deleted
 * is compared as it is shown and every span comes back on the slot it is
 * painted on.
 */

import { catalog } from "./i18n";
import type { PageId } from "./pages";
import type { PageText } from "./text";

/** One page's characters, as `compare_texts` takes them. `PageCodes` in `compare.rs`. */
export interface PageCodes {
  /** The slot, counted from 0. */
  page: number;
  codes: number[];
}

/** A run of changed characters on one page. `Span` in `compare.rs`. */
interface Span {
  page: number;
  start: number;
  end: number;
}

/** Where a change sits on a side that has none of its words. `Place` in `compare.rs`. */
export interface Place {
  page: number;
  index: number;
}

type ChangeKind = "removed" | "added" | "replaced";

/** One change, from the left document to the right. `Change` in `compare.rs`. */
export interface Change {
  kind: ChangeKind;
  left: Span[];
  right: Span[];
  left_at: Place;
  right_at: Place;
  removed: string;
  added: string;
  before: string;
  after: string;
}

/** What `compare_texts` answers. `Comparison` in `compare.rs`. */
export interface Comparison {
  left_words: number;
  right_words: number;
  removed_words: number;
  added_words: number;
  changes: Change[];
  total_changes: number;
  unaligned: number;
  /** Left words not compared: they stand where the right has a page with no text. */
  left_unread: number;
  /** Right words not compared, against a page of the left. */
  right_unread: number;
  /** Slots with no words after the backend tokenizer removed separators and soft hyphens. */
  left_without_words: number[];
  right_without_words: number[];
}

/** Which of the two documents. The left is the older: what was removed is on it. */
export type Side = "left" | "right";

/** A finished comparison, with what the panel says about the two documents. */
export interface Compared {
  result: Comparison;
  /** The two file names, as their tabs show them. */
  names: Record<Side, string>;
}

/** A count as the window writes it: `1,234` in English, `1.234` in German. */
const count = (n: number, locale: string) => n.toLocaleString(locale);

const TEXT = catalog({
  "en-US": {
    tooManyWords: "The document exceeds the word limit for comparison.",
    tooLong: "The document exceeds the character limit for comparison.",
    starting: "Reading both documents...",
    comparing: "Comparing the words...",
    notCompared:
      "Not compared yet. “Compare with...” lists what changed in the words between " +
      "this document and another open one.",
    textOnly:
      "Only the words were compared. Pictures, drawings, colors, fonts and the position of text were not.",
    outOfDate:
      "One of the documents has changed since it was compared. Compare them again to see what differs now.",
    noText: (name: string) =>
      `${name}: none of its pages has text, so there are no words to compare. A scan has to be recognized first.`,
    nothingCompared: "Neither document has any text, so nothing was compared.",
    sameAsFarAsRead:
      "Incomplete: no change in the words that were read, but some pages have no text and were not compared.",
    sameWords: "The two documents have the same words.",
    changes: (changes: number, removed: number, added: number) =>
      `${count(changes, "en-US")} ${changes === 1 ? "change" : "changes"}: ` +
      `${count(removed, "en-US")} ${removed === 1 ? "word" : "words"} removed and ` +
      `${count(added, "en-US")} ${added === 1 ? "word" : "words"} added.`,
    fromTo: (left: string, right: string) => `From ${left}, in red, to ${right}, in green.`,
    showing: (rows: number, total: number) =>
      `Showing the first ${count(rows, "en-US")} of ${count(total, "en-US")}.`,
    unaligned: (passages: number) =>
      `${count(passages, "en-US")} ${passages === 1 ? "passage" : "passages"} could not be matched word by word. ` +
      "Each counts as one replacement.",
    pagesWithoutText: (name: string, pages: number) =>
      `${name} has ${count(pages, "en-US")} ${pages === 1 ? "page" : "pages"} with no text, which ` +
      `${pages === 1 ? "was" : "were"} not compared. A scanned page has to be recognized first.`,
    unread: (words: number, name: string, other: string) =>
      `${count(words, "en-US")} ${words === 1 ? "word" : "words"} of ${name} ${words === 1 ? "stands" : "stand"} where ` +
      `${other} has a page with no text, and ${words === 1 ? "was" : "were"} not compared: ` +
      "the change may be on that page.",
    samePage: (page: number) => `Page ${page}`,
    movedPage: (left: number, right: number) => `Page ${left} → page ${right}`,
    removed: "removed",
    added: "added",
    replaced: "changed",
  },
  "en-GB": {
    textOnly:
      "Only the words were compared. Pictures, drawings, colours, fonts and the position of text were not.",
    noText: (name: string) =>
      `${name}: none of its pages has text, so there are no words to compare. A scan has to be recognised first.`,
    pagesWithoutText: (name: string, pages: number) =>
      `${name} has ${count(pages, "en-GB")} ${pages === 1 ? "page" : "pages"} with no text, which ` +
      `${pages === 1 ? "was" : "were"} not compared. A scanned page has to be recognised first.`,
  },
  "de-DE": {
    tooManyWords: "Das Dokument überschreitet die Wortgrenze für den Vergleich.",
    tooLong: "Das Dokument überschreitet die Zeichengrenze für den Vergleich.",
    starting: "Beide Dokumente werden gelesen...",
    comparing: "Die Wörter werden verglichen...",
    notCompared:
      "Noch nicht verglichen. „Vergleichen mit...“ listet auf, was sich an den Wörtern zwischen " +
      "diesem Dokument und einem anderen geöffneten geändert hat.",
    textOnly:
      "Verglichen wurden nur die Wörter, nicht Bilder, Zeichnungen, Farben, Schriftarten oder die Position des Texts.",
    outOfDate:
      "Eines der Dokumente hat sich seit dem Vergleich geändert. Vergleiche sie erneut, um zu sehen, was sich jetzt unterscheidet.",
    noText: (name: string) =>
      `${name}: Keine seiner Seiten enthält Text, daher gibt es keine Wörter zum Vergleichen. Ein Scan muss zuerst erkannt werden.`,
    nothingCompared: "Keines der Dokumente enthält Text, daher wurde nichts verglichen.",
    sameAsFarAsRead:
      "Unvollständig: keine Änderung in den gelesenen Wörtern, aber einige Seiten haben keinen Text und wurden nicht verglichen.",
    sameWords: "Die beiden Dokumente haben dieselben Wörter.",
    changes: (changes: number, removed: number, added: number) =>
      `${count(changes, "de-DE")} ${changes === 1 ? "Änderung" : "Änderungen"}: ` +
      `${count(removed, "de-DE")} ${removed === 1 ? "Wort" : "Wörter"} entfernt und ` +
      `${count(added, "de-DE")} ${added === 1 ? "Wort" : "Wörter"} hinzugefügt.`,
    fromTo: (left: string, right: string) => `Von ${left}, in Rot, zu ${right}, in Grün.`,
    showing: (rows: number, total: number) =>
      `Die ersten ${count(rows, "de-DE")} von ${count(total, "de-DE")} werden gezeigt.`,
    unaligned: (passages: number) =>
      `${count(passages, "de-DE")} ${passages === 1 ? "Abschnitt konnte" : "Abschnitte konnten"} nicht Wort für Wort ` +
      "zugeordnet werden. Jeder zählt als eine Ersetzung.",
    pagesWithoutText: (name: string, pages: number) =>
      `${name} hat ${count(pages, "de-DE")} ${pages === 1 ? "Seite" : "Seiten"} ohne Text, ` +
      `die nicht verglichen ${pages === 1 ? "wurde" : "wurden"}. ` +
      "Eine gescannte Seite muss zuerst erkannt werden.",
    unread: (words: number, name: string, other: string) =>
      `${count(words, "de-DE")} ${words === 1 ? "Wort" : "Wörter"} von ${name} ${words === 1 ? "steht" : "stehen"} dort, ` +
      `wo ${other} eine Seite ohne Text hat, und ${words === 1 ? "wurde" : "wurden"} nicht verglichen: ` +
      "Die Änderung kann auf dieser Seite liegen.",
    samePage: (page: number) => `Seite ${page}`,
    movedPage: (left: number, right: number) => `Seite ${left} → Seite ${right}`,
    removed: "entfernt",
    added: "hinzugefügt",
    replaced: "geändert",
  },
  "tr-TR": {
    tooManyWords: "Belge, karşılaştırmanın sözcük sınırını aşıyor.",
    tooLong: "Belge, karşılaştırmanın karakter sınırını aşıyor.",
    starting: "İki belge okunuyor...",
    comparing: "Sözcükler karşılaştırılıyor...",
    notCompared:
      "Henüz karşılaştırılmadı. “Karşılaştır...”, bu belge ile açık başka bir belge arasında sözcüklerde neyin değiştiğini listeler.",
    textOnly:
      "Yalnız sözcükler karşılaştırıldı. Resimler, çizimler, renkler, yazı tipleri ve metnin konumu karşılaştırılmadı.",
    outOfDate:
      "Belgelerden biri karşılaştırmadan sonra değişti. Şimdi neyin farklı olduğunu görmek için yeniden karşılaştırın.",
    noText: (name) =>
      `${name}: hiçbir sayfasında metin yok, bu yüzden karşılaştırılacak sözcük yok. Taranmış belgede önce metin tanınmalı.`,
    nothingCompared: "İki belgede de metin yok, bu yüzden hiçbir şey karşılaştırılmadı.",
    sameAsFarAsRead:
      "Eksik: okunan sözcüklerde değişiklik yok, ancak bazı sayfalarda metin yok ve karşılaştırılmadı.",
    sameWords: "İki belgenin sözcükleri aynı.",
    changes: (changes, removed, added) =>
      `${count(changes, "tr-TR")} değişiklik: ${count(removed, "tr-TR")} sözcük silinmiş, ${count(added, "tr-TR")} sözcük eklenmiş.`,
    fromTo: (left, right) => `Kırmızı: ${left} (eski). Yeşil: ${right} (yeni).`,
    showing: (rows, total) =>
      `İlk ${count(rows, "tr-TR")} gösteriliyor (toplam ${count(total, "tr-TR")}).`,
    unaligned: (passages) =>
      `${count(passages, "tr-TR")} bölüm sözcük sözcük eşleştirilemedi. Her biri tek bir değiştirme sayılır.`,
    pagesWithoutText: (name, pages) =>
      `${name}: metni olmayan ${count(pages, "tr-TR")} sayfa karşılaştırılmadı. Taranmış sayfada önce metin tanınmalı.`,
    unread: (words, name, other) =>
      `${name} belgesinden ${count(words, "tr-TR")} sözcük karşılaştırılmadı, çünkü karşılığındaki sayfada metin yok (${other}). Değişiklik o sayfada olabilir.`,
    samePage: (page) => `Sayfa ${page}`,
    movedPage: (left, right) => `Sayfa ${left} → sayfa ${right}`,
    removed: "silindi",
    added: "eklendi",
    replaced: "değişti",
  },
  "de-DE-formal": {
    outOfDate:
      "Eines der Dokumente hat sich seit dem Vergleich geändert. Vergleichen Sie sie erneut, um zu sehen, was sich jetzt unterscheidet.",
  },
});

/** The line shown while the pages are being read. */
export const STARTING = TEXT().starting;

/** The line shown while the words are being compared. */
export const COMPARING = TEXT().comparing;

/** What the panel says before a comparison has been made. */
export const NOT_COMPARED = TEXT().notCompared;

/** Said under every result, because a result is about the words alone. */
export const TEXT_ONLY = TEXT().textOnly;

/** What the panel says once either document has changed since it was compared. */
export const OUT_OF_DATE = TEXT().outOfDate;

/** Rows drawn at once. Beyond this the panel says how many it is not showing. */
export const MAX_ROWS = 2000;

/**
 * Every page's characters, in slot order, read through `load`.
 *
 * `load` is the viewer's: it answers `null` for a page tpdf made, which has no
 * characters, and that page is sent as empty rather than left out, so the slot
 * numbers stay those of the document shown.
 */
export async function gather(
  name: string,
  slots: number,
  load: (slot: number) => Promise<PageText | null>,
  maxCharacters = 16_000_000, // MAX_CHARACTERS per side in compare.rs
  maxWords = 2_000_000, // MAX_WORDS
): Promise<PageCodes[]> {
  const pages: PageCodes[] = [];
  let characters = 0;
  let words = 0;
  let continues = false;
  try {
    for (let slot = 0; slot < slots; slot++) {
      const text = await load(slot);
      const codes = text?.codes ?? [];
      characters += codes.length;
      if (characters > maxCharacters) throw new Error(TEXT().tooLong);
      // A word may continue directly onto the next page after a soft hyphen.
      const first = codes[0];
      let inWord =
        continues &&
        first !== undefined &&
        first <= 0x10ffff &&
        /[\p{Alphabetic}\p{N}]/u.test(String.fromCodePoint(first));
      let lastContent = codes.length - 1;
      while (lastContent >= 0 && (codes[lastContent] === 13 || codes[lastContent] === 10))
        lastContent--;
      continues = false;
      for (let i = 0; i < codes.length; i++) {
        const code = codes[i]!;
        if (code === 0xad) {
          if (inWord && i === lastContent) continues = true;
          // Preserve a word across an explicit discretionary line break.
          const next = i + 1;
          const end =
            codes[next] === 13 && codes[next + 1] === 10
              ? next + 2
              : codes[next] === 13 || codes[next] === 10
                ? next + 1
                : next;
          const suffix = codes[end];
          if (
            inWord &&
            end > next &&
            suffix !== undefined &&
            suffix <= 0x10ffff &&
            /[\p{Alphabetic}\p{N}]/u.test(String.fromCodePoint(suffix))
          )
            i = end - 1;
          continue;
        }
        if (
          code < 33 ||
          code === 127 ||
          code > 0x10ffff ||
          (code >= 0xd800 && code <= 0xdfff) ||
          (code > 127 && /[\p{White_Space}\p{Cc}]/u.test(String.fromCodePoint(code)))
        ) {
          inWord = false;
        } else if (!inWord) {
          inWord = true;
          if (++words > maxWords) throw new Error(TEXT().tooManyWords);
        }
      }
      pages.push({ page: slot, codes });
    }
  } catch (error) {
    throw new Error(`${name}: ${error instanceof Error ? error.message : String(error)}`, {
      cause: error,
    });
  }
  return pages;
}

/**
 * Why the two documents are not compared, or `null` when they are: a document
 * none of whose pages has text has no words to compare, and comparing it would
 * list every word of the other as removed or added. `tpdf compare` refuses the
 * same pair with exit 3.
 */
export function refusal(names: Record<Side, string>, result: Comparison): string | null {
  if (result.left_words === 0) return TEXT().noText(names.left);
  if (result.right_words === 0) return TEXT().noText(names.right);
  return null;
}

/** The first line when neither document has a word to compare. */
export const NOTHING_COMPARED = TEXT().nothingCompared;

/** The first line when no word changed but some pages were not read. */
export const SAME_AS_FAR_AS_READ = TEXT().sameAsFarAsRead;

/**
 * What the panel says above its rows, a sentence to a line.
 *
 * The count first, then which document is which, then the bounds that were
 * reached, then pages with no words, and last, always, {@link TEXT_ONLY}.
 *
 * "The same words" is said only when every page of both had text. With a page
 * of either unread, a result with no changes leads with that instead, so two
 * scans never open with a sentence a reader takes for "identical".
 */
export function sentences(compared: Compared): string[] {
  const { result, names } = compared;
  const withoutText = {
    left: result.left_without_words.length,
    right: result.right_without_words.length,
  };
  const said: string[] = [];
  if (result.total_changes === 0) {
    if (result.left_words === 0 && result.right_words === 0) {
      said.push(NOTHING_COMPARED);
    } else if (
      result.left_unread > 0 ||
      result.right_unread > 0 ||
      withoutText.left + withoutText.right > 0
    ) {
      said.push(SAME_AS_FAR_AS_READ);
    } else {
      said.push(TEXT().sameWords);
    }
  } else {
    said.push(TEXT().changes(result.total_changes, result.removed_words, result.added_words));
  }
  said.push(TEXT().fromTo(names.left, names.right));
  const rows = Math.min(result.changes.length, MAX_ROWS);
  if (result.total_changes > rows) {
    said.push(TEXT().showing(rows, result.total_changes));
  }
  if (result.unaligned > 0) {
    said.push(TEXT().unaligned(result.unaligned));
  }
  for (const side of ["left", "right"] as const) {
    const empty = withoutText[side];
    if (empty > 0) {
      said.push(TEXT().pagesWithoutText(names[side], empty));
    }
  }
  for (const [side, other] of [
    ["left", "right"],
    ["right", "left"],
  ] as const) {
    const unread = side === "left" ? result.left_unread : result.right_unread;
    if (unread > 0) {
      said.push(TEXT().unread(unread, names[side], names[other]));
    }
  }
  said.push(TEXT_ONLY);
  return said;
}

/** What a row says before the words: `Page 2, changed`, or `Page 2 → page 3, added`. */
export function rowLabel(change: Change): string {
  const left = change.left_at.page + 1;
  const right = change.right_at.page + 1;
  const pages = left === right ? TEXT().samePage(left) : TEXT().movedPage(left, right);
  return `${pages}, ${TEXT()[change.kind]}`;
}

/**
 * Where `change` is on `side`, for scrolling there: the start of its first
 * span, or the place its words would stand when that side has none of them.
 */
export function placeOf(change: Change, side: Side): Place {
  const first = (side === "left" ? change.left : change.right)[0];
  if (first) return { page: first.page, index: first.start };
  return side === "left" ? change.left_at : change.right_at;
}

/** One side's spans, each with the index of the change it belongs to. */
export interface Painted extends Span {
  change: number;
}

/** Every span of `side`, for the viewer to paint. */
export function paintedOn(result: Comparison, side: Side): Painted[] {
  const out: Painted[] = [];
  result.changes.forEach((change, index) => {
    for (const span of side === "left" ? change.left : change.right) {
      out.push({ ...span, change: index });
    }
  });
  return out;
}

/**
 * The change after (`1`) or before (`-1`) `current`, wrapping; the first or the
 * last when none is current. `-1` when there are none.
 */
export function step(current: number, count: number, direction: 1 | -1): number {
  if (count <= 0) return -1;
  if (current < 0 || current >= count) return direction === 1 ? 0 : count - 1;
  return (current + direction + count) % count;
}

/**
 * What {@link ComparisonState.reopened} is told when the tab showing `before`
 * is opened again as `after`: that pair, and each other view of the document
 * named to itself, since those keep their names.
 */
export function reopenedViews<V>(before: V, after: V, others: readonly { view: V }[]): [V, V][] {
  return [[before, after], ...others.map((other): [V, V] => [other.view, other.view])];
}

/**
 * The comparison on screen: which two views it is about, the change the reader
 * is on, and whether either document has changed since.
 *
 * One for the window, not one per document: a comparison is about two of them.
 * `V` is the view id; a view that is closed ends it, and an edit to either
 * makes it out of date, which takes the paint off both pages (the spans name
 * characters an edit can have moved) and keeps the rows.
 */
export class ComparisonState<V> {
  private held: {
    left: V;
    right: V;
    compared: Compared;
    current: number;
    stale: boolean;
    pages: Record<Side, readonly PageId[]>;
  } | null = null;

  /** Holds a new comparison, `left` being the older document's view. */
  start(left: V, right: V, compared: Compared, pages: Record<Side, readonly PageId[]>): void {
    this.held = { left, right, compared, current: -1, stale: false, pages: { ...pages } };
  }

  /** The stable page identity at a compared position, invalid after reloading that side. */
  pageAt(side: Side, slot: number): PageId | undefined {
    return this.held?.pages[side][slot];
  }

  /** The comparison, or `null` with none. */
  get compared(): Compared | null {
    return this.held?.compared ?? null;
  }

  /** How many changes it lists; 0 with none. */
  get count(): number {
    return Math.min(this.held?.compared.result.changes.length ?? 0, MAX_ROWS);
  }

  /** The change the reader is on, or -1. */
  get current(): number {
    return this.held?.current ?? -1;
  }

  /** Whether either document has changed since it was compared. */
  get stale(): boolean {
    return this.held?.stale ?? false;
  }

  /** The two views, or `null` with no comparison. */
  get views(): { left: V; right: V } | null {
    return this.held ? { left: this.held.left, right: this.held.right } : null;
  }

  /** Which side `view` is, or `null` when the comparison is not about it. */
  sideOf(view: V): Side | null {
    if (!this.held) return null;
    if (this.held.left === view) return "left";
    if (this.held.right === view) return "right";
    return null;
  }

  /** Makes `index` current, when it is a change; answers whether it is. */
  pick(index: number): boolean {
    if (!this.held || index < 0 || index >= this.count) return false;
    this.held.current = index;
    return true;
  }

  /** Moves to the next or previous change and answers it, or -1 with none. */
  step(direction: 1 | -1): number {
    const next = step(this.current, this.count, direction);
    if (next >= 0 && this.held) this.held.current = next;
    return next;
  }

  /** Marks it out of date when it is about `view`; answers whether it was just marked. */
  invalidate(view: V): boolean {
    if (!this.held || this.sideOf(view) === null || this.held.stale) return false;
    this.held.stale = true;
    return true;
  }

  /**
   * Follows a document that was read again from its file, by a reload or a
   * save, and marks the comparison out of date when it is about it.
   *
   * `moved` names each view of the document as it was and as it is now: a
   * reload gives the tab it is shown in a new view, and its other views keep
   * theirs. Without this the comparison still named the old view, so the
   * document read again was no side of it and the other went on showing its
   * paint and its count as current, about words the file may no longer hold.
   * Kept rather than ended, as an edit keeps it: the rows still say what
   * differed, and the out-of-date line says to compare again.
   *
   * Answers whether it was about the document.
   */
  reopened(moved: readonly (readonly [V, V])[]): boolean {
    const held = this.held;
    if (!held) return false;
    const to = new Map(moved);
    const onLeft = to.has(held.left),
      onRight = to.has(held.right);
    if (!onLeft && !onRight) return false;
    if (onLeft) held.left = to.get(held.left) as V;
    if (onRight) held.right = to.get(held.right) as V;
    if (onLeft) held.pages.left = [];
    if (onRight) held.pages.right = [];
    held.stale = true;
    return true;
  }

  /** Ends it when it is about `view`, and answers the two views it was about. */
  end(view: V): { left: V; right: V } | null {
    if (!this.held || this.sideOf(view) === null) return null;
    const views = this.views;
    this.held = null;
    return views;
  }

  /**
   * What `view`'s viewer paints: its side's spans, as removed or added, and the
   * current change; `null` when it paints nothing, which an out-of-date
   * comparison is.
   */
  paintFor(view: V): { spans: Painted[]; side: "removed" | "added"; current: number } | null {
    const side = this.sideOf(view);
    if (!this.held || side === null || this.held.stale) return null;
    return {
      spans: paintedOn(this.held.compared.result, side),
      side: side === "left" ? "removed" : "added",
      current: this.held.current,
    };
  }
}
