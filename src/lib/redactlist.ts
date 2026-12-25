/**
 * The redactions tab: every region the reader has marked for removal.
 *
 * `docs/PLAN.md` §6's workflow is mark, review, apply, verify, and this is step
 * 2 --- *"every mark listed with page, extracted text and thumbnail. The last
 * chance to catch an over- or under-selection."* Until it existed the marking
 * step had nowhere to be reviewed: a pending region is a red wash on a page, so
 * checking six of them across a forty-page document meant scrolling the document
 * and trusting your eyes about which words were under each one.
 *
 * ## Two things this panel says that no other panel has to
 *
 * **Nothing has been removed yet.** That is the standing fact about every row
 * here, it is the difference between this list and a redacted file, and §6's
 * thesis is that a redaction which looks done and is not is worse than none. So
 * it is written in the panel rather than left to be inferred from the tab being
 * called *Redactions*.
 *
 * An empty text selection can still cover an image, a drawing or a form.
 * Each row distinguishes pending, unreadable, empty and readable text.
 * The removal plan reports which objects it can remove.
 *
 * ## What the words are, and what they are not
 *
 * They come from {@link touchedText}, which takes every character the rectangle
 * touches rather than every character whose centre it contains --- the rule
 * `text.ts` argues at length, and the short version is that a highlight's
 * rectangle is drawn generously around its words while a dragged region is a
 * claim about what disappears.
 *
 * They are **what the region covers, not what applying would remove**. Route B
 * deletes a whole text-showing operation when any of its glyphs is inside, so an
 * apply takes at least these words and commonly the rest of the line. The panel
 * is a review of the selection, which is what step 2 asks for; the report of
 * what a removal would actually take belongs to step 3, where the plan is
 * computed against the page's own objects.
 *
 * ## Nothing here builds markup from a string
 *
 * Every word on a row is the document's, lifted off a page by
 * {@link touchedText}. `textContent` and nothing else, `docs/THREAT-MODEL.md`
 * T8, and `scripts/check_webview_sinks.py` is the gate.
 */

import { placeholder } from "./panelrow";
import { flatten } from "./rowline";
import { pairPlans } from "./pages";
import type { FilePage, PageId, RedactionRow, RedactionView, RegionPlan } from "./pages";
import { touchedText } from "./reading";
import { FillPicker, type FillPreference } from "./redactfill";
import type { PageText } from "./text";
import { catalog, type UiLocale } from "./i18n";

const TEXT = catalog({
  "en-US": {
    reading: "Reading the page…",
    noText: "No text in this region",
    unreadable: "Could not read the page",
    marked: (count: number) => (count === 1 ? "1 region marked" : `${count} regions marked`),
    nothingRemoved: (marked: string) => `${marked}. Nothing has been removed yet.`,
    lost: (said: string, count: number) =>
      count === 1 ? `${said} 1 is not on any page.` : `${said} ${count} are not on any page.`,
    many: (count: number, several: string) => `${count} ${several}`,
    drawnTimes: (what: string, drawn: number) => `${what} drawn ${drawn} times`,
    and: "and",
    alsoCovers: (said: string) => `Also covers ${said}, which a removal cannot take`,
    image: "a picture",
    images: "pictures",
    path: "a drawing",
    paths: "drawings",
    clipPath: "a drawing that also limits where the things after it are drawn",
    clipPaths: "drawings that also limit where the things after them are drawn",
    unplacedPath: "a drawing tpdf could not find in the page's content",
    unplacedPaths: "drawings tpdf could not find in the page's content",
    shading: "a color gradient",
    shadings: "color gradients",
    form: "a reusable block of content",
    forms: "reusable blocks of content",
    unsupported: "something of a kind tpdf cannot read",
    unsupporteds: "things of a kind tpdf cannot read",
    other: "something else",
    others: "other things",
    unmeasured:
      "Also covers text a removal leaves in place: it is written in a way tpdf cannot measure, " +
      "such as vertically or right to left, and taking it out would move the text after it on its line",
    pictures: (count: number) =>
      count === 1 ? "a picture it covers, whole" : `${count} pictures it covers, whole`,
    drawings: (count: number) =>
      count === 1 ? "a drawing inside it" : `${count} drawings inside it`,
    cuts: (count: number) => (count === 1 ? "a line at its edge" : `${count} lines at its edge`),
    cutsOnly: (cut: string) => `Cuts ${cut}`,
    alsoRemoves: (said: string) => `Also removes ${said}`,
    andCuts: (removes: string, cut: string) => `${removes}, and cuts ${cut}`,
    staysOne: "The picture is also drawn elsewhere in this document and stays there",
    staysMany: (count: number) =>
      count === 1
        ? "1 of the pictures is also drawn elsewhere in this document and stays there"
        : `${count} of the pictures are also drawn elsewhere in this document and stay there`,
    regions: "Regions marked for removal",
    nothingMarked: "You have not marked anything for removal in this document.",
    removeRegion: "Remove region",
  },
  "en-GB": {
    shading: "a colour gradient",
    shadings: "colour gradients",
  },
  "de-DE": {
    reading: "Seite wird gelesen…",
    noText: "Kein Text in diesem Bereich",
    unreadable: "Die Seite konnte nicht gelesen werden",
    marked: (count: number) => (count === 1 ? "1 Bereich markiert" : `${count} Bereiche markiert`),
    nothingRemoved: (marked: string) => `${marked}. Noch wurde nichts entfernt.`,
    lost: (said: string, count: number) =>
      count === 1
        ? `${said} 1 liegt auf keiner Seite.`
        : `${said} ${count} liegen auf keiner Seite.`,
    many: (count: number, several: string) => `${count} ${several}`,
    drawnTimes: (what: string, drawn: number) => `${what}, ${drawn}-mal gezeichnet`,
    and: "und",
    alsoCovers: (said: string) =>
      `Deckt auch ab, was eine Schwärzung nicht entfernen kann: ${said}`,
    image: "ein Bild",
    images: "Bilder",
    path: "eine Zeichnung",
    paths: "Zeichnungen",
    clipPath: "eine Zeichnung, die auch begrenzt, wo das danach Gezeichnete erscheint",
    clipPaths: "Zeichnungen, die auch begrenzen, wo das danach Gezeichnete erscheint",
    unplacedPath: "eine Zeichnung, die tpdf im Inhalt der Seite nicht finden konnte",
    unplacedPaths: "Zeichnungen, die tpdf im Inhalt der Seite nicht finden konnte",
    shading: "ein Farbverlauf",
    shadings: "Farbverläufe",
    form: "ein wiederverwendbarer Inhaltsblock",
    forms: "wiederverwendbare Inhaltsblöcke",
    unsupported: "etwas einer Art, die tpdf nicht lesen kann",
    unsupporteds: "Dinge einer Art, die tpdf nicht lesen kann",
    other: "etwas anderes",
    others: "andere Dinge",
    unmeasured:
      "Deckt auch Text ab, den eine Schwärzung stehen lässt: Er ist so geschrieben, dass tpdf ihn nicht vermessen kann, " +
      "etwa senkrecht oder von rechts nach links, und ihn zu entfernen würde den Text danach in seiner Zeile verschieben",
    pictures: (count: number) =>
      count === 1
        ? "ein Bild, das er abdeckt, vollständig"
        : `${count} Bilder, die er abdeckt, vollständig`,
    drawings: (count: number) =>
      count === 1 ? "eine Zeichnung darin" : `${count} Zeichnungen darin`,
    cuts: (count: number) =>
      count === 1 ? "eine Linie an seinem Rand" : `${count} Linien an seinem Rand`,
    cutsOnly: (cut: string) => `Schneidet ${cut}`,
    alsoRemoves: (said: string) => `Entfernt auch ${said}`,
    andCuts: (removes: string, cut: string) => `${removes} und schneidet ${cut}`,
    staysOne: "Das Bild ist auch an anderer Stelle in diesem Dokument gezeichnet und bleibt dort",
    staysMany: (count: number) =>
      count === 1
        ? "1 der Bilder ist auch an anderer Stelle in diesem Dokument gezeichnet und bleibt dort"
        : `${count} der Bilder sind auch an anderer Stelle in diesem Dokument gezeichnet und bleiben dort`,
    regions: "Zum Schwärzen markierte Bereiche",
    nothingMarked: "Du hast in diesem Dokument nichts zum Schwärzen markiert.",
    removeRegion: "Bereich entfernen",
  },
  "tr-TR": {
    reading: "Sayfa okunuyor…",
    noText: "Bu alanda metin yok",
    unreadable: "Sayfa okunamadı",
    marked: (count) => `${count} alan işaretli`,
    nothingRemoved: (marked) => `${marked}. Henüz hiçbir şey silinmedi.`,
    lost: (said, count) => `${said} ${count} tanesi hiçbir sayfada değil.`,
    many: (count, several) => `${count} ${several}`,
    drawnTimes: (what, drawn) => `${what}, ${drawn} kez çizilmiş`,
    and: "ve",
    alsoCovers: (said) => `Silmenin alamayacağı şunları da kapsıyor: ${said}`,
    image: "resim",
    images: "resim",
    path: "çizim",
    paths: "çizim",
    clipPath: "ardından çizilenlerin yerini de sınırlayan çizim",
    clipPaths: "ardından çizilenlerin yerini de sınırlayan çizim",
    unplacedPath: "tpdf’nin sayfa içeriğinde bulamadığı çizim",
    unplacedPaths: "tpdf’nin sayfa içeriğinde bulamadığı çizim",
    shading: "renk geçişi",
    shadings: "renk geçişi",
    form: "yeniden kullanılabilir içerik bloğu",
    forms: "yeniden kullanılabilir içerik bloğu",
    unsupported: "tpdf’nin okuyamadığı türde öğe",
    unsupporteds: "tpdf’nin okuyamadığı türde öğe",
    other: "başka bir şey",
    others: "başka öğe",
    unmeasured:
      "Silmenin yerinde bıraktığı metni de kapsıyor: metin, dikey ya da sağdan sola gibi tpdf’nin ölçemediği bir biçimde yazılmış; çıkarmak satırda ardından gelen metni kaydırırdı",
    pictures: (count) => `kapsadığı ${count} resmin tamamı`,
    drawings: (count) => `içindeki ${count} çizim`,
    cuts: (count) => `kenarındaki ${count} çizgi`,
    cutsOnly: (cut) => `Kesilecek: ${cut}`,
    alsoRemoves: (said) => `Ayrıca silinecek: ${said}`,
    andCuts: (removes, cut) => `${removes}; kesilecek: ${cut}`,
    staysOne: "Resim bu belgede başka bir yerde de çiziliyor ve orada kalacak",
    staysMany: (count) =>
      `Resimlerin ${count} tanesi bu belgede başka yerde de çiziliyor ve orada kalacak`,
    regions: "Silinmek üzere işaretlenen alanlar",
    nothingMarked: "Bu belgede silinmek üzere hiçbir şey işaretlemediniz.",
    removeRegion: "Alanı kaldır",
  },
  "de-DE-formal": {
    nothingMarked: "Sie haben in diesem Dokument nichts zum Schwärzen markiert.",
  },
});

/** Side of the swatch standing for the region, in CSS pixels. */
const SWATCH = 9;

/**
 * The wash a pending region is drawn in, as the panel's swatch.
 *
 * The same red `viewer.ts` paints, written here as its own constant rather than
 * imported: that one is a canvas fill string built for `globalAlpha`, this is a
 * CSS colour on a 9-pixel square, and a shared value would have one of the two
 * change for the other's reasons. What has to match is the reader's impression
 * that the row and the wash are the same thing, which a hex pair does.
 */
const SWATCH_COLOR = "rgba(190, 30, 45, 0.55)";

/** What a row says while the page it is on has not been read yet. */
const READING = TEXT().reading;

/**
 * What a row says once the page has been read and the region covers no words.
 *
 * Not *"No text"*, which reads as a property of the row. The region is the
 * subject: the reader dragged a rectangle and there are no words in it, which is
 * either exactly what they meant or the reason nothing will come out of it.
 */
const NO_TEXT = TEXT().noText;

/** What a row says when the page it is on could not be read at all. */
const UNREADABLE = TEXT().unreadable;

/**
 * The panel's standing line above the rows, or "" when there are none.
 *
 * Two sentences at most, and the second only when it applies. The first is the
 * count and the fact that binds every row --- see the module note on why that is
 * written down rather than implied. The second names regions nothing could
 * place, which `pages.ts` explains cannot happen from the model as it stands and
 * which this panel lists anyway.
 */
export function noticeFor(rows: readonly RedactionRow[]): string {
  if (rows.length === 0) return "";
  const lost = rows.filter((row) => row.page === null).length;
  const said = TEXT().nothingRemoved(TEXT().marked(rows.length));
  if (lost === 0) return said;
  return TEXT().lost(said, lost);
}

/**
 * What a row's line says, and whether it is the document's own words.
 *
 * **Four answers, because there are four things that can be true**, and the
 * three that are not words say different things to a reader deciding whether to
 * destroy something:
 *
 * - `undefined` --- the page has not been read yet. Still arriving.
 * - `null` --- the page could not be read. Nothing is known about this region.
 * - `""` --- the page was read and the rectangle holds no words. A finding: a
 *   removal will take no text out of it.
 * - anything else --- the words the region covers.
 *
 * Collapsing any pair of the first three is the obvious simplification and is
 * what `marklist.ts` does, correctly, because there an absent note is not
 * alarming. Here the whole panel exists so that a reader can tell *nothing is
 * there* from *I do not know yet*, and §6 forbids reporting the second as the
 * first anywhere in this subsystem.
 */
export function rowLineFor(words: string | null | undefined): {
  text: string;
  own: boolean;
} {
  if (words === undefined) return { text: READING, own: false };
  if (words === null) return { text: UNREADABLE, own: false };
  const said = flatten(words);
  if (said) return { text: said, own: true };
  return { text: NO_TEXT, own: false };
}

/**
 * The next region whose words still have to be read, or `undefined`.
 *
 * The walk that fills the panel is a loop over this, and what it is keyed on
 * decides whether the loop ever finishes. It is a **region**, by id: a region
 * with no entry in `words` is a row saying *reading* and there is nothing else
 * that can produce one for it.
 *
 * Keyed by *page* until 2026-09-06, on the reasoning that one extraction
 * answers every region on a page, which is true --- and it is the reason the
 * caller answers them all at once rather than the reason to select by page. The
 * two come apart the moment a second region is drawn on a page that has already
 * been read: the page is recorded, so the walk never picks the new region, its
 * entry stays absent and its row says *reading* for the rest of the session,
 * with no plan behind it either. Every one of `rowLineFor`'s four answers is
 * about a region, so what has been answered has to be counted the same way.
 *
 * A page that could not be read is still answered, as `null` for each of its
 * regions --- which is what stops the walk asking about it again for ever, the
 * job the page set used to do.
 */
export function nextUnreadRegion<T extends { id: number }>(
  regions: readonly T[],
  words: ReadonlyMap<number, string | null>,
): T | undefined {
  return regions.find((region) => !words.has(region.id));
}

/**
 * What {@link fillRedactionRegions} needs from the document it walks.
 *
 * Every page lookup is a call rather than a value, and that is the point of
 * the shape: a reader's edit replaces the page order *in place* while a round
 * is waiting on the worker, and a slot read before the wait names whatever
 * page sits there afterwards.
 */
export interface RedactionWalk {
  /** Whether the document the walk started on is still the open one. */
  current(): boolean;
  /** The pending regions, as the model has them now. */
  regions(): readonly RedactionView[];
  /** The slot a page id is in now, or `undefined` once it is gone. */
  slotOf(page: PageId): number | undefined;
  /** The page of the opened file in a slot now, or `undefined` for a made page. */
  sourceOf(slot: number): FilePage | undefined;
  /** The page's text as the viewer has it, unturned. */
  text(slot: number): Promise<PageText | null>;
  /** What a removal of each area would take from a page of the file. */
  plans(page: FilePage, areas: RedactionView["area"][]): Promise<RegionPlan[]>;
  /** The words each region covers; see {@link nextUnreadRegion}. */
  words: Map<number, string | null>;
  /** What a removal would take from each region, by redaction id. */
  planned: Map<number, RegionPlan>;
  /** Called after each page's answers are recorded. */
  answered(): void;
  /** Called when the plans could not be read; the rows then say nothing. */
  failed(error: unknown): void;
}

/**
 * Fills in the words and the removal plan for every pending region, one page
 * per round, until each region has an answer.
 *
 * **The slot is resolved again after each wait**, and a round whose page has
 * moved is thrown away and asked again. The text is requested by slot and the
 * plan by file page, and between the two the reader may delete or move a page
 * above this one: `sourceOf(slot)` then names a different page of the file,
 * and the plan for this region's rectangles is computed against somebody
 * else's content. Nothing asks again once a region has words --- see
 * {@link nextUnreadRegion} --- so a wrong plan stored here stays on the row for
 * the session. `fillCommentWords` re-slots every round for the same reason.
 *
 * A page that could not be read is still answered, as `null` for each of its
 * regions. A region whose page is in no slot is answered the same way; the
 * model cannot produce one, and a row with no entry says *reading* for ever.
 */
export async function fillRedactionRegions(walk: RedactionWalk): Promise<void> {
  for (;;) {
    if (!walk.current()) return;
    const next = nextUnreadRegion(walk.regions(), walk.words);
    if (!next) return;
    const slot = walk.slotOf(next.page);
    const text = slot === undefined ? null : ((await walk.text(slot)) ?? null);
    if (!walk.current()) return;
    // Moved or deleted while its text was read: ask again from the top.
    if (walk.slotOf(next.page) !== slot) continue;
    const asked = walk.regions().filter((region) => region.page === next.page);
    for (const region of asked)
      walk.words.set(region.id, text === null ? null : touchedText(text, region.area));
    // The page of the *file*, which is what the backend means by a page
    // number: a deletion above this page makes it differ from `slot`.
    const source = slot === undefined ? undefined : walk.sourceOf(slot);
    if (source !== undefined) {
      try {
        const plans = await walk.plans(
          source,
          asked.map((region) => region.area),
        );
        if (!walk.current()) return;
        // A file page does not move when another page does, so this differs
        // only when this region's page itself was deleted or replaced.
        const now = walk.slotOf(next.page);
        if (now === undefined || walk.sourceOf(now) !== source) {
          for (const region of asked) walk.words.delete(region.id);
          continue;
        }
        for (const [id, plan] of pairPlans(asked, plans)) walk.planned.set(id, plan);
      } catch (e) {
        walk.failed(e);
      }
    }
    walk.answered();
  }
}

/**
 * What one document's region walk keeps: the words each pending region
 * covers, what a removal would take from it, and whether a walk is running.
 *
 * Both maps are by redaction id. `null` words are a region whose page could
 * not be read, which is a different thing to tell a reader than an empty
 * string (see {@link rowLineFor}); a region with no entry has not been looked
 * at yet. The two answer different questions and come from different places:
 * the words are geometry this process already holds, the plan a reading of the
 * page's content stream that only a worker can do.
 *
 * One per mounted document (`LiveDocument.redactionWords`), so that a change of
 * side swaps the maps and the flag together, and a walk that waits holds the
 * one it began with.
 */
export class RegionWords {
  /** The words each region covers; see {@link nextUnreadRegion}. */
  readonly words = new Map<number, string | null>();
  /** What a removal would take from each region. */
  readonly plans = new Map<number, RegionPlan>();
  /** Whether {@link fill} is walking, so a second call stands down. */
  filling = false;

  /** Runs {@link fillRedactionRegions} over these maps, unless a walk already is. */
  async fill(walk: Omit<RedactionWalk, "words" | "planned">): Promise<void> {
    if (this.filling) return;
    this.filling = true;
    try {
      await fillRedactionRegions({ ...walk, words: this.words, planned: this.plans });
    } finally {
      this.filling = false;
    }
  }
}

/** What a redaction row needs from whoever owns the document. */
export interface RedactListOptions {
  /** Called when a row is activated, with the redaction's id. */
  onPick: (id: number) => void;
  /**
   * Called when a row's remove control is used, with the redaction's id.
   *
   * This panel is the **only** way to take a pending region off other than
   * undo, and undo is chronological: a reader who drew six regions and wants
   * the second one back cannot get there by undoing. That is why the control is
   * on every row, including a row nothing could place --- see
   * {@link RedactionRow.page}.
   */
  onRemove: (id: number) => void;
  /**
   * The colour of the boxes drawn over what is removed, and where a new
   * choice goes. Absent for a panel with no picker, which is what the tests of
   * the rows build.
   */
  fill?: FillPreference;
  /**
   * The words a region covers, by id. See {@link rowLineFor} for the four
   * answers and what each one means.
   *
   * A lookup rather than a field on {@link RedactionRow} for `marklist.ts`'s
   * reason: nothing in the model holds this and no byte of a file carries it.
   * It is read out of the page as it is now, and the scheduling --- one page at
   * a time, only while somebody is looking --- belongs to the caller, exactly as
   * it does for the comments panel's covered words.
   */
  wordsFor: (id: number) => string | null | undefined;
  /**
   * What a removal would take from a region, or `undefined` before the backend
   * has been asked.
   *
   * Separate from {@link wordsFor} because they answer different questions and
   * arrive by different routes: the words are geometry the frontend already
   * holds, and this is a reading of the page's content stream that only the
   * worker can do. What it is *for* is the second line of a row --- the objects
   * a removal cannot take, which is the one thing a reader must know before
   * they destroy anything.
   */
  planFor: (id: number) => RegionPlan | undefined;
}

/**
 * The row's second line: what a removal of this region would not take.
 *
 * `""` when there is nothing to say, which is the ordinary case and includes
 * every region whose plan has not arrived yet. **Silence is the right default
 * here and is not the right default for the first line**: a row with no words
 * says so because a reader is waiting for them, and a row with no warning is
 * simply a row with no warning.
 *
 * Grouped by kind and counted, because a page with three pictures on it reports
 * three findings and a reader reading three identical sentences cannot tell
 * that from one printed thrice. `redact::Unhandled` carries the position for
 * exactly that reason; this panel has no room for it and the count says the
 * same thing.
 *
 * **An object that stays because the document repeats it says so**, and that is
 * a different finding wearing the same kind. A logo on every page and a shading
 * tpdf cannot draw are both *not taken*, and only the first has a reason a
 * reader can act on --- crop the page, or redact a document that does not share
 * its header. So the repeat count joins the grouping key: `a picture drawn 22
 * times` is not the same row as `a picture`.
 *
 * **No kind is printed as the backend spells it.** Each has words in
 * {@link UNHANDLED_KINDS}, and one that is not there, which is a kind a later
 * backend added, is said as {@link UNKNOWN_KIND}: something is there and
 * stays, and the identifier is kept off the screen.
 */
export function warningFor(plan: RegionPlan | undefined): string {
  if (!plan || plan.unhandled.length === 0) return "";
  // Keyed by the kind's place in the table and the repeat count, so the order
  // of the sentence is the table's and does not depend on the file.
  const kinds = new Map<string, { place: number; drawn: number; many: number }>();
  let unmeasured = false;
  for (const object of plan.unhandled) {
    // Not a thing with a name a reader knows, so it gets its own sentence
    // below and stays out of the list of kinds.
    if (object.kind === UNMEASURED_TEXT) {
      unmeasured = true;
      continue;
    }
    const known = UNHANDLED_KINDS.findIndex(([kind]) => kind === object.kind);
    // Every kind the table does not hold is one row: two names a reader is
    // not shown cannot be told apart by them.
    const place = known < 0 ? UNHANDLED_KINDS.length : known;
    // The count is part of what the row says, so two pictures repeated
    // different numbers of times are two rows rather than one wrong one.
    const drawn = object.drawn ?? 0;
    const key = `${place} ${drawn}`;
    const row = kinds.get(key) ?? { place, drawn, many: 0 };
    row.many += 1;
    kinds.set(key, row);
  }
  const said = [...kinds.values()]
    .sort((a, b) => a.place - b.place || a.drawn - b.drawn)
    // Both forms come from the table, so `a picture drawn 22 times` becomes
    // `2 pictures drawn 22 times` and a phrase with a verb in it agrees.
    .map(({ place, drawn, many }) => {
      const [, one, several] = UNHANDLED_KINDS[place] ?? UNKNOWN_KIND;
      const what = many === 1 ? one : TEXT().many(many, several);
      return drawn > 0 ? TEXT().drawnTimes(what, drawn) : what;
    })
    .join(` ${TEXT().and} `);
  return [
    ...(kinds.size > 0 ? [TEXT().alsoCovers(said)] : []),
    ...(unmeasured ? [UNMEASURED_TEXT_WARNING] : []),
  ].join(". ");
}

/**
 * What a row calls each kind of object a removal leaves: the kind as the
 * backend spells it, then the words for one and for several.
 *
 * A table, where this was a rule that put an article in front of the kind. The
 * rule printed "a clip-path", "an unplaced-path", "a form" and "a shading",
 * which are the backend's words; a reader has to be told what is there. The
 * kinds are `kind_of`'s in `objects.rs` and the constants beside
 * `Unhandled::sentence` in `redact.rs`, and `redactlist.test.ts` holds this
 * list equal to those two, both ways. {@link UNMEASURED_TEXT} is not here: it
 * has a sentence of its own.
 *
 * What each is, from the backend: an `image` is a picture; a `path` is a
 * drawing the removal could neither take whole nor cut at the region's edge; a
 * `clip-path` is a drawing inside the region that also sets the clip, so the
 * things drawn after it show only inside its outline; an `unplaced-path` is a
 * drawing inside the region whose operators could not be matched to it by
 * position; a `shading` is an area filled with a gradient; a `form` is a Form
 * XObject, content the file keeps once and can draw in several places; and
 * `unsupported` is whatever PDFium gives no type for.
 */
export const UNHANDLED_KINDS = unhandledKinds();

/**
 * {@link UNHANDLED_KINDS} in one locale. British English is the backend's own
 * wording, which is what `redactlist.test.ts` holds it equal to.
 */
export function unhandledKinds(
  locale?: UiLocale,
): readonly (readonly [kind: string, one: string, several: string])[] {
  const text = TEXT(locale);
  return [
    ["image", text.image, text.images],
    ["path", text.path, text.paths],
    ["clip-path", text.clipPath, text.clipPaths],
    ["unplaced-path", text.unplacedPath, text.unplacedPaths],
    ["shading", text.shading, text.shadings],
    ["form", text.form, text.forms],
    ["unsupported", text.unsupported, text.unsupporteds],
  ];
}

/**
 * What a row calls an object of a kind {@link UNHANDLED_KINDS} does not hold.
 *
 * Shaped as a row of that table with no kind in it. It says the one thing that
 * is known, that something is there and stays, and never the identifier.
 */
const UNKNOWN_KIND: readonly [kind: string, one: string, several: string] = [
  "",
  TEXT().other,
  TEXT().others,
];

/**
 * The kind `redact.rs` reports text under when it would be taken whole and
 * could not be measured (`UNMEASURED_TEXT` there; `redactlist.test.ts` holds
 * the two spellings equal).
 */
export const UNMEASURED_TEXT = "unmeasured-text";

/**
 * What a row says of a region that covers such text.
 *
 * A sentence of its own, where every other kind is a few words inside the
 * sentence {@link warningFor} builds: as one of those it read "an
 * unmeasured-text", which is the backend's word and tells a reader nothing. What they need is that the text
 * stays and why: the text after it on its line begins where its pen stops, so
 * taking it out without knowing how far the pen moved would move that text.
 * Said once however many such objects there are, since the count is of
 * content-stream objects and not of anything on the page a reader can count.
 */
export const UNMEASURED_TEXT_WARNING = TEXT().unmeasured;

/**
 * What a region takes besides text, or `""` when it takes nothing else.
 *
 * **A different sentence from {@link warningFor}, and deliberately not folded
 * into it.** That one says what will *survive*; this says what will *go*. They
 * are opposite facts about the same region and a reader who saw them in one
 * line would have to work out which half was which --- and only one of the two
 * is a reason not to trust the result.
 *
 * A picture is removed whole, because removing part of one means decoding and
 * re-encoding it. That is worth a sentence before anything is written: the
 * region a reader dragged over a word can cover a figure they did not think
 * about, and afterwards there is no copy of it in the file.
 */
export function takesFor(plan: RegionPlan | undefined): string {
  // A picture is one to a reader whether the page draws it or a reusable block
  // on the page does, so the two are one count.
  const pictures = (plan?.images?.length ?? 0) + (plan?.form_images?.length ?? 0);
  // And a drawing is one whichever of the two draws it.
  const drawings = (plan?.paths?.length ?? 0) + (plan?.form_paths?.whole?.length ?? 0);
  // A drawing goes only when the region holds all of it, so it has no "whole"
  // to warn about: nothing of it was outside what the reader marked.
  const said: string[] = [];
  if (pictures > 0) {
    said.push(TEXT().pictures(pictures));
  }
  if (drawings > 0) {
    said.push(TEXT().drawings(drawings));
  }
  const cuts = (plan?.cuts?.length ?? 0) + (plan?.form_paths?.cuts?.length ?? 0);
  // A line or a rectangle that runs on past the region keeps what is outside.
  const cut = TEXT().cuts(cuts);
  if (said.length === 0) return cuts > 0 ? TEXT().cutsOnly(cut) : "";
  const removes = TEXT().alsoRemoves(said.join(` ${TEXT().and} `));
  const sentence = cuts > 0 ? TEXT().andCuts(removes, cut) : removes;
  // A picture the document draws elsewhere too goes from this page and stays
  // in the file, which a reader removing a logo needs to know before they
  // call the document clean. Its own sentence, because it is about what is
  // *not* removed.
  const elsewhere = pictures > 0 ? (plan?.shared?.length ?? 0) : 0;
  if (elsewhere === 0) return sentence;
  const stays = pictures === 1 ? TEXT().staysOne : TEXT().staysMany(elsewhere);
  return `${sentence}. ${stays}`;
}

/** The redactions panel: a row per pending region, in page order. */
export class RedactList {
  private readonly picker?: FillPicker;
  private readonly notice: HTMLElement;
  private readonly list: HTMLElement;
  private readonly opts: RedactListOptions;

  private rows: RedactionRow[] = [];
  private readonly elements = new Map<number, HTMLElement>();
  /** Id of the row the roving tabindex is on, or null. */
  private focused: number | null = null;
  /** What the notice last said, so an unchanged paint writes nothing. */
  private said = "";

  constructor(host: HTMLElement, opts: RedactListOptions) {
    this.opts = opts;

    this.notice = document.createElement("div");
    this.notice.setAttribute("role", "status");
    this.notice.style.cssText = "flex:none;padding:0.3rem 0.7rem;opacity:0.7;display:none;";

    this.list = document.createElement("div");
    this.list.setAttribute("role", "listbox");
    this.list.setAttribute("aria-label", TEXT().regions);
    this.list.style.cssText = "flex:1;min-height:0;overflow-y:auto;";
    this.list.addEventListener("keydown", this.onKeyDown);
    // Focus can arrive without going through `focus(id)`, and a roving tabindex
    // that does not follow it aims every later key at the wrong row. See the
    // trap about a mirror of the DOM's focus going stale.
    this.list.addEventListener("focusin", (event) => {
      const id = idOf(event.target);
      if (id !== null) this.focus(id);
    });

    host.append(this.notice, this.list);
    // Under the list, where it is in view while the reader checks what goes.
    if (opts.fill) {
      this.picker = new FillPicker(opts.fill);
      host.append(this.picker.element);
    }
    this.paint();
  }

  destroy(): void {
    this.picker?.destroy();
  }

  /**
   * Rows currently drawn. For the check harness and the tests.
   *
   * Counted out of the list element rather than off `this.rows`, for the reason
   * `marklist.ts` gives: the obvious version answers with the rows the panel was
   * *given*, which is the same number whether or not one element was built.
   */
  get rowCount(): number {
    return [...this.list.children].filter(
      (child) => (child as HTMLElement).dataset?.id !== undefined,
    ).length;
  }

  /** What the panel says above the list. For the check harness and the tests. */
  get status(): string {
    return this.said;
  }

  /** Id of the row holding the roving tabindex, or -1. For the tests. */
  get focusedId(): number {
    return this.focused ?? -1;
  }

  /** A row element, so the check harness can press it. */
  elementFor(id: number): HTMLElement | null {
    return this.elements.get(id) ?? null;
  }

  /**
   * What a row displays, read back out of the DOM. For the check harness.
   *
   * Read back rather than reported from the row it was built from, for the
   * reason every sibling panel gives: a getter answering from the source agrees
   * with itself whatever the row actually contains.
   */
  rowText(id: number): {
    words: string;
    /**
     * The second line, or `null` where the row has none.
     *
     * **`null` rather than `""`**, because an empty warning element and no
     * warning element are different rows and read the same through a string: a
     * row that draws an empty line has a line of chrome nobody can see, and a
     * check that could not tell them apart let exactly that ship.
     */
    warning: string | null;
    page: string;
    own: boolean;
  } {
    const row = this.elements.get(id);
    if (!row) return { words: "", warning: null, page: "", own: false };
    const [, page, text] = [...row.children] as HTMLElement[];
    const parts = [...(text?.children ?? [])] as HTMLElement[];
    const words = parts.find((part) => part.dataset?.part === "words");
    const warning = parts.find((part) => part.dataset?.part === "warning");
    return {
      words: words?.textContent ?? "",
      warning: warning ? (warning.textContent ?? "") : null,
      page: page?.textContent ?? "",
      own: words?.dataset?.own === "yes",
    };
  }

  /**
   * Replaces the regions shown.
   *
   * One state rather than the comments panel's three, for `marklist.ts`'s
   * reason: the model is in this process and answers every time, so an empty
   * list means the reader has marked nothing rather than that an answer is
   * outstanding. The *words* on a row are the part that can still be arriving,
   * which is why they have three states and this does not.
   */
  setRedactions(rows: readonly RedactionRow[]): void {
    this.rows = [...rows];
    this.paint();
  }

  /**
   * Redraws the rows against whatever {@link RedactListOptions.wordsFor} now
   * says, without changing which regions are listed.
   *
   * Separate from {@link setRedactions} because the two change for different
   * reasons and at different rates: the list changes when the reader marks or
   * unmarks something, the words when a page finishes being extracted. A caller
   * with only the first would have to invent a list change to show a word.
   */
  setWords(): void {
    this.paint();
  }

  private paint(): void {
    const active = document.activeElement as HTMLElement | null;
    const hadFocus = active != null && this.list.contains(active);
    const onRemove = active?.dataset?.part === "remove";
    if (hadFocus) {
      const activeId = idOf(onRemove ? active.parentElement : active);
      if (activeId !== null) this.focused = activeId;
    }
    this.list.replaceChildren();
    this.elements.clear();

    this.say(noticeFor(this.rows));

    if (this.rows.length === 0) {
      this.list.appendChild(placeholder(TEXT().nothingMarked));
      this.focused = null;
      return;
    }

    // The roving tabindex has to land somewhere before the first Tab.
    if (this.focused === null || !this.rows.some((row) => row.redaction.id === this.focused)) {
      this.focused = this.rows[0]?.redaction.id ?? null;
    }
    for (const row of this.rows) {
      const element = this.build(row);
      this.elements.set(row.redaction.id, element);
      this.list.appendChild(element);
    }
    if (hadFocus && this.focused !== null) {
      const row = this.elements.get(this.focused);
      const target = onRemove ? row?.querySelector<HTMLElement>('[data-part="remove"]') : row;
      target?.focus({ preventScroll: true });
    }
  }

  private say(text: string): void {
    if (text === this.said) return;
    this.said = text;
    this.notice.textContent = text;
    this.notice.style.display = text ? "block" : "none";
  }

  private build(row: RedactionRow): HTMLElement {
    const { redaction } = row;
    const element = document.createElement("div");
    element.setAttribute("role", "option");
    element.setAttribute("aria-selected", "false");
    element.dataset.id = String(redaction.id);
    element.tabIndex = redaction.id === this.focused ? 0 : -1;
    element.style.cssText =
      "display:flex;gap:0.5rem;align-items:baseline;cursor:default;" +
      "padding:0.3rem 0.7rem 0.3rem 10px;";

    // The wash the region is drawn in, so the row and the rectangle on the page
    // read as one thing. Nothing is carried by it alone: every row in this
    // panel is the same kind, which is the whole point of the panel being
    // separate from the marks one.
    const swatch = document.createElement("span");
    swatch.setAttribute("aria-hidden", "true");
    swatch.style.cssText =
      `flex:none;width:${SWATCH}px;height:${SWATCH}px;border-radius:2px;` +
      `background:${SWATCH_COLOR};` +
      "border:1px solid color-mix(in srgb, currentColor 25%, transparent);";

    const page = document.createElement("span");
    // A region nothing could place has no page to name, and an em dash is what
    // that looks like next to a column of numbers.
    page.textContent = row.page === null ? "—" : String(row.page + 1);
    page.style.cssText =
      "flex:none;min-width:3ch;text-align:right;opacity:0.6;" +
      "font-variant-numeric:tabular-nums;";

    // A column rather than a line, because a row can have two things to say.
    const text = document.createElement("div");
    text.style.cssText = "flex:1;min-width:0;";

    const line = rowLineFor(this.opts.wordsFor(redaction.id));
    const words = document.createElement("div");
    words.dataset.part = "words";
    // Whether the line is the document's own words, said rather than left to be
    // read off the styling. Both come from `line.own`, so they cannot disagree.
    words.dataset.own = line.own ? "yes" : "no";
    words.textContent = line.text;
    // **The words are drawn plainly and only the fallbacks are dimmed**, which
    // inverts `marklist.ts`. There, dimmed-and-italic separates a sentence a
    // person typed from words the document supplied, and both appear. Here
    // nobody typed anything, so dimming the document's words would dim every
    // row that has any and leave the styling saying nothing at all.
    words.style.cssText =
      "overflow:hidden;text-overflow:ellipsis;white-space:nowrap;" +
      (line.own ? "" : "opacity:0.6;font-style:italic;");
    text.append(words);

    const remove = document.createElement("button");
    remove.type = "button";
    remove.dataset.part = "remove";
    remove.tabIndex = -1;
    // The name literal stays on the call's own line: `check_webview_sinks.py`
    // reads these a line at a time and flags a call whose arguments it cannot
    // parse.
    remove.setAttribute("aria-label", TEXT().removeRegion);
    remove.textContent = "×";
    remove.style.cssText =
      "flex:none;border:0;background:none;cursor:pointer;padding:0 0.2rem;" +
      "font-size:1.1em;line-height:1;opacity:0.55;color:inherit;";
    // Two listeners, and the split is `marklist.ts`'s: `click` carries Enter and
    // Space on a button for free, and `pointerdown` only stops the row's own
    // listener below from navigating away from the region being taken off.
    remove.addEventListener("pointerdown", (event) => event.stopPropagation());
    remove.addEventListener("click", (event) => {
      event.stopPropagation();
      this.opts.onRemove(redaction.id);
    });

    const plan = this.opts.planFor(redaction.id);
    const takes = takesFor(plan);
    if (takes) {
      // Above the warning, because it is the one that changes what the reader
      // gets rather than what they should distrust. Same weight otherwise, for
      // the reason the warning gives below: neither is an error, and a row that
      // shouts is a row nobody reads past the third one.
      const said = document.createElement("div");
      said.dataset.part = "takes";
      said.textContent = takes;
      said.style.cssText =
        "opacity:0.6;font-size:0.85em;overflow:hidden;text-overflow:ellipsis;" +
        "white-space:nowrap;";
      text.append(said);
    }
    const warning = warningFor(plan);
    if (warning) {
      // Under the words rather than beside them, and dimmed rather than red:
      // this is a fact about what will survive, not an error, and a row that
      // shouts is a row a reader stops reading after the third one. The
      // sentence is what carries the weight.
      const said = document.createElement("div");
      said.dataset.part = "warning";
      said.textContent = warning;
      // The row is one line and cuts what does not fit, and a sentence that
      // gives a reason is longer than a row is wide.
      said.title = warning;
      said.style.cssText =
        "opacity:0.6;font-size:0.85em;overflow:hidden;text-overflow:ellipsis;" +
        "white-space:nowrap;";
      text.append(said);
    }

    element.append(swatch, page, text, remove);

    if (row.page === null) {
      // Listed rather than dropped, and marked rather than left looking
      // ordinary: a row that cannot be pressed and does not say so reads as a
      // broken panel.
      element.setAttribute("aria-disabled", "true");
      element.style.opacity = "0.55";
      return element;
    }

    // `pointerdown`, not `click`: whatever had focus is blurred first, and that
    // can move the viewport under the row.
    element.addEventListener("pointerdown", (event) => {
      event.preventDefault();
      this.focus(redaction.id);
      element.focus({ preventScroll: true });
      this.opts.onPick(redaction.id);
    });

    return element;
  }

  private focus(id: number): void {
    if (this.focused === id) return;
    if (this.focused !== null) {
      const previous = this.elements.get(this.focused);
      if (previous) previous.tabIndex = -1;
    }
    this.focused = id;
    const element = this.elements.get(id);
    if (element) element.tabIndex = 0;
  }

  /** Moves focus by `delta` rows and puts the keyboard there. */
  private move(delta: number): void {
    if (this.rows.length === 0) return;
    const at = this.rows.findIndex((row) => row.redaction.id === this.focused);
    const next = Math.max(0, Math.min((at < 0 ? 0 : at) + delta, this.rows.length - 1));
    const target = this.rows[next];
    if (!target) return;
    this.focus(target.redaction.id);
    this.elements.get(target.redaction.id)?.focus();
  }

  /** Whether a row can be activated at all. */
  private placed(id: number): boolean {
    return this.rows.some((row) => row.redaction.id === id && row.page !== null);
  }

  private readonly onKeyDown = (event: KeyboardEvent): void => {
    // A key on the remove control is the control's. Without this, Enter there
    // reads as Enter on the row and the panel navigates instead of removing.
    const part = (event.target as HTMLElement | null)?.dataset?.part;
    if (part === "remove") return;

    // The event's target is authoritative and the mirror is the fallback: a
    // window without system focus moves `activeElement` without delivering
    // `focusin`, and every key then operates on a row the reader is not on.
    const from = idOf(event.target) ?? this.focused;
    if (from !== null && from !== this.focused && this.elements.has(from)) {
      this.focus(from);
    }

    switch (event.key) {
      case "ArrowDown":
        this.move(1);
        break;
      case "ArrowUp":
        this.move(-1);
        break;
      case "Home":
        this.move(-this.rows.length);
        break;
      case "End":
        this.move(this.rows.length);
        break;
      case "Enter":
      case " ":
        // The same refusal the pointer gets, written twice because the two
        // routes in are two listeners. A row with nowhere to go that answered
        // the keyboard would scroll the reader nowhere.
        if (from !== null && this.placed(from)) this.opts.onPick(from);
        break;
      case "Delete":
      case "Backspace":
        // Deliberately NOT guarded on `placed`, for `marklist.ts`'s reason:
        // this is the one thing an unplaceable row can still do.
        if (from !== null) this.opts.onRemove(from);
        break;
      default:
        return;
    }

    event.preventDefault();
    // The viewer underneath scrolls on arrows and Home/End; a list that let them
    // through would move the page as well as the selection.
    event.stopPropagation();
  };
}

/** The redaction id a row element carries, or `null` for anything else. */
function idOf(target: EventTarget | null): number | null {
  const raw = (target as HTMLElement | null)?.dataset?.id;
  if (raw === undefined) return null;
  const id = Number(raw);
  return Number.isFinite(id) ? id : null;
}
