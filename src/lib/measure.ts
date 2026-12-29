/**
 * Measuring on a page: lines the reader drags, and the scale one of them sets.
 *
 * On screen only, and that is a decision: nothing here reaches the edit model, so
 * a measurement cannot make a document dirty and cannot invalidate a digital
 * signature. The tab keeps them while it is not on screen, since a tab switch
 * rebuilds the viewer; closing, saving or reloading drops them, because each of
 * those opens the file afresh and its page ids start again. Saving one as a `/Line` annotation
 * with a `/Measure` dictionary is a later step, and this module's shape does not
 * stand in its way.
 *
 * **A line is held in the file's display space and keyed by a page's id**, as a
 * mark is. The id survives a deletion that renumbers every later slot, and the
 * space survives a turn or a crop, so a line stays on the paper it was drawn on.
 * Length is the same in that space as in the laid-out one, because a turn and a
 * crop move a line without stretching it, and it has no zoom in it at all.
 *
 * **The scale is per page**, since the sheets of one drawing set are often at
 * different scales, and a scale carried silently onto another page would print a
 * wrong number that looks exactly like a right one. So one crosses pages only when
 * the reader asks for it, a page with a scale of its own keeps that, and every line
 * read in another page's scale names that page.
 *
 * **A shared scale is a reference to its page, not a copy.** Correcting the scale
 * there corrects every page that uses it; copies would go on showing the old
 * numbers under the name of a page that says something else. It is given to the
 * pages the document has at that moment, by id: a page inserted later starts in
 * points, and a move or a turn changes nothing.
 *
 * **It is carried over as a size on paper.** A page may state how large its units
 * are (`/UserUnit`), and a drawing at 1:50 is 1:50 by the paper, so the same number
 * of page units is another real length on a page whose units are another size.
 * Until both sizes are known the length is blank rather than a guess.
 */
import { catalog, UI_LOCALE, type UiLocale } from "./i18n";
import type { PageId } from "./pages";

const TEXT = catalog({
  "en-US": {
    scaleMark: (length: string) => `${length} (scale)`,
    sharedMark: (length: string, page: number | undefined) =>
      `${length} (scale: ${page === undefined ? "other page" : `p. ${page}`})`,
    noScale: (page: number) =>
      `Page ${page} has no scale. This command takes the scale of the page in view.`,
    shared: (page: number, using: number) =>
      `The scale of page ${page} now applies to ${using === 1 ? "1 other page" : `${using} other pages`}.`,
    sharedNone: (page: number) => `No other page uses the scale of page ${page}.`,
    kept: (count: number) =>
      count === 1 ? " 1 page kept its own scale." : ` ${count} pages kept their own scale.`,
  },
  "de-DE": {
    scaleMark: (length: string) => `${length} (Maßstab)`,
    sharedMark: (length: string, page: number | undefined) =>
      `${length} (Maßstab: ${page === undefined ? "andere Seite" : `S. ${page}`})`,
    noScale: (page: number) =>
      `Seite ${page} hat keinen Maßstab. Dieser Befehl übernimmt den Maßstab der angezeigten Seite.`,
    shared: (page: number, using: number) =>
      `Der Maßstab von Seite ${page} gilt jetzt auch für ${using === 1 ? "1 weitere Seite" : `${using} weitere Seiten`}.`,
    sharedNone: (page: number) => `Keine andere Seite verwendet den Maßstab von Seite ${page}.`,
    kept: (count: number) =>
      count === 1
        ? " 1 Seite behält ihren eigenen Maßstab."
        : ` ${count} Seiten behalten ihren eigenen Maßstab.`,
  },
  "tr-TR": {
    scaleMark: (length) => `${length} (ölçek)`,
    sharedMark: (length, page) =>
      `${length} (ölçek: ${page === undefined ? "başka sayfa" : `s. ${page}`})`,
    noScale: (page) =>
      `${page}. sayfanın ölçeği yok. Bu komut görüntülenen sayfanın ölçeğini kullanır.`,
    shared: (page, using) => `${page}. sayfanın ölçeği artık ${using} sayfada daha geçerli.`,
    sharedNone: (page) => `${page}. sayfanın ölçeğini başka hiçbir sayfa kullanmıyor.`,
    kept: (count) => ` ${count} sayfa kendi ölçeğini korudu.`,
  },
});

/** A point on a page, in points. */
export interface MeasurePoint {
  x: number;
  y: number;
}

/** One line a reader dragged, its ends in the file's display space. */
export interface MeasureLine {
  id: number;
  page: PageId;
  from: MeasurePoint;
  to: MeasurePoint;
}

/** A length as the reader typed it. */
export interface KnownLength {
  value: number;
  unit: string;
  /** Digits typed after the decimal mark, which is how precise later labels are. */
  decimals: number;
}

/** What one page's scale says. */
export interface PageScale {
  /** Real length per point of the page's own coordinates, before any `/UserUnit`. */
  unitsPerPoint: number;
  unit: string;
  decimals: number;
  /** The line the reader named. */
  line: number;
}

/** What giving one page's scale to the others came to, that page not counted. */
export interface SharedScale {
  /** Pages now read in it. */
  using: number;
  /** Pages with a scale of their own, which they kept. */
  kept: number;
}

/** The number a page shows, or `undefined` for one no longer in the document. */
type NumberOf = (page: PageId) => number | undefined;

/** What the window says once page `page` was asked to share its scale; `null` if it has none. */
export function sharedNotice(
  page: number,
  shared: SharedScale | null,
  locale: UiLocale = UI_LOCALE,
): string {
  const text = TEXT(locale);
  if (!shared) return text.noScale(page);
  const { using, kept } = shared;
  return (
    (using > 0 ? text.shared(page, using) : text.sharedNone(page)) +
    (kept > 0 ? text.kept(kept) : "")
  );
}

/** The most digits a typed length keeps; `Intl` refuses more than 20 and nobody means 7. */
const MOST_DECIMALS = 6;

/**
 * A number with an optional decimal mark, then a unit of letters or a foot or
 * inch sign.
 *
 * The unit is only ever shown, so any word will do: `Fuß` and `km` are as good as
 * `cm`, and a list of units would refuse the one a surveyor uses. A unit is still
 * required, because "195" on a line would look like a measurement of nothing.
 *
 * One decimal mark, either kind, for the German comma. A thousands separator is
 * not accepted: `1.234,5` is refused, and the palette's preview shows how a single
 * mark was read before Enter is pressed.
 */
const LENGTH = /^([0-9]+(?:[.,][0-9]+)?|[.,][0-9]+)\s*(\p{L}[\p{L}\p{N}]{0,7}|["'′″])$/u;

/** What the reader typed as a real length, or `null` when it is not one. */
export function parseKnownLength(raw: string): KnownLength | null {
  const found = LENGTH.exec(raw.trim());
  const digits = found?.[1];
  const unit = found?.[2];
  if (digits === undefined || unit === undefined) return null;
  const plain = digits.replace(",", ".");
  const value = Number(plain);
  if (!Number.isFinite(value) || value <= 0) return null;
  const decimals = Math.min(plain.length - plain.indexOf(".") - 1, MOST_DECIMALS);
  return { value, unit, decimals: plain.includes(".") ? decimals : 0 };
}

/** A length in the window's language: `82.4 cm`, or `82,4 cm` in German. */
export function formatLength(
  value: number,
  unit: string,
  decimals = 1,
  locale: UiLocale = UI_LOCALE,
): string {
  const digits = new Intl.NumberFormat(locale, {
    maximumFractionDigits: decimals,
  }).format(value);
  return /^["'′″]$/.test(unit) ? `${digits}${unit}` : `${digits} ${unit}`;
}

/**
 * The end of a line while Shift is held: exactly along whichever axis it is
 * nearer to. Without Shift, the point the pointer is at.
 *
 * In the laid-out space, so "horizontal" is what the reader sees as horizontal on
 * a turned page, which is the only sense they can mean.
 */
export function straighten(from: MeasurePoint, to: MeasurePoint, held: boolean): MeasurePoint {
  if (!held) return to;
  return Math.abs(to.x - from.x) >= Math.abs(to.y - from.y)
    ? { x: to.x, y: from.y }
    : { x: from.x, y: to.y };
}

/** A point kept on the page: a line belongs to the page its drag started on. */
export function keepOnPage(
  at: MeasurePoint,
  page: { width: number; height: number },
): MeasurePoint {
  return {
    x: Math.min(Math.max(at.x, 0), page.width),
    y: Math.min(Math.max(at.y, 0), page.height),
  };
}

/** The distance between two points, in whatever unit they are in. */
export function distance(from: MeasurePoint, to: MeasurePoint): number {
  return Math.hypot(to.x - from.x, to.y - from.y);
}

/**
 * The two short strokes across a line's ends, `size` long either side.
 *
 * They are what makes the ends readable: a thin line stopping on a dimension
 * line in a plan is otherwise impossible to tell apart from it. Empty for a line
 * of no length, which has no direction to be across.
 */
export function endTicks(
  from: MeasurePoint,
  to: MeasurePoint,
  size: number,
): [MeasurePoint, MeasurePoint][] {
  const length = distance(from, to);
  if (length === 0) return [];
  const across = { x: (-(to.y - from.y) / length) * size, y: ((to.x - from.x) / length) * size };
  return [from, to].map((end) => [
    { x: end.x - across.x, y: end.y - across.y },
    { x: end.x + across.x, y: end.y + across.y },
  ]);
}

/**
 * Every line and scale of one open document.
 *
 * A class with its state in one place because `viewer.ts` is the only owner and
 * has enough already; everything here is testable without a page, a canvas or a
 * pointer.
 */
export class Measurements {
  private lines: MeasureLine[] = [];
  private readonly scales = new Map<PageId, PageScale>();
  /** Pages reading in another page's scale, by the page whose own scale it is. */
  private readonly shared = new Map<PageId, PageId>();
  private nextId = 1;
  private readonly units = new Map<PageId, number | null>();
  private readonly loading = new Map<PageId, Promise<void>>();

  /** Read the physical scale once per measured page, including across its views. */
  prepareUnit(page: PageId, load: () => Promise<number>): Promise<void> {
    if (this.units.get(page) != null) return Promise.resolve();
    const pending = this.loading.get(page);
    if (pending) return pending;
    this.units.set(page, null);
    const ready = load()
      .then((unit) => {
        this.units.set(page, unit);
      })
      .finally(() => this.loading.delete(page));
    this.loading.set(page, ready);
    return ready;
  }

  /** Physical points per native coordinate once the page geometry is known. */
  pageUnit(page: PageId): number | undefined {
    return this.units.get(page) ?? undefined;
  }

  /** How many lines there are. */
  get count(): number {
    return this.lines.length;
  }

  /** Every line, oldest first. */
  get all(): readonly MeasureLine[] {
    return this.lines;
  }

  add(page: PageId, from: MeasurePoint, to: MeasurePoint): MeasureLine {
    const line = { id: this.nextId++, page, from, to };
    this.lines.push(line);
    return line;
  }

  /**
   * The newest line on a page still in the document, which is the one a scale
   * refers to: the line the reader has just drawn. A line on a deleted page is
   * passed over, as nothing on screen could say which line was meant.
   */
  latest(inDocument: (page: PageId) => boolean): MeasureLine | null {
    for (let at = this.lines.length - 1; at >= 0; at--) {
      const line = this.lines[at];
      if (line && inDocument(line.page)) return line;
    }
    return null;
  }

  /**
   * Says that `line` is really `known` long, for every line on its page.
   *
   * Refuses a line of no length, which would divide by zero into a label reading
   * `Infinity`. The viewer does not keep one; this is the last place it could
   * become a number on screen.
   */
  setScale(line: MeasureLine, known: KnownLength): boolean {
    const points = distance(line.from, line.to);
    if (points === 0) return false;
    this.scales.set(line.page, {
      unitsPerPoint: known.value / points,
      unit: known.unit,
      decimals: Math.max(known.decimals, 1),
      line: line.id,
    });
    return true;
  }

  /**
   * Gives the scale `page` reads in to every other page of `pages` that has
   * none of its own. `null` when `page` has no scale to give.
   *
   * A page that took a scale earlier takes this one instead: only a scale set on
   * the page itself is its own. `page` may itself be reading in another page's
   * scale, and then the others are pointed at that page, never at a chain.
   */
  shareScale(page: PageId, pages: readonly PageId[]): SharedScale | null {
    const source = this.scaleSource(page);
    if (source === undefined) return null;
    const counted = { using: 0, kept: 0 };
    for (const other of pages) {
      if (other === page) continue;
      if (other !== source && this.scales.has(other)) counted.kept++;
      else {
        this.shared.set(other, source);
        counted.using++;
      }
    }
    return counted;
  }

  /** The page whose scale `page` reads in: itself, another one, or none. */
  scaleSource(page: PageId): PageId | undefined {
    return this.scales.has(page) ? page : this.shared.get(page);
  }

  /** Whether a page has a scale, its own or another page's. */
  scaled(page: PageId): boolean {
    return this.scaleSource(page) !== undefined;
  }

  /** Whether any page has a scale. */
  get anyScale(): boolean {
    return this.scales.size > 0;
  }

  /**
   * What a length on a page reads: in the scale's unit once it has one, and in
   * points until then. A scale taken from another page is named with that page's
   * number. Worded in the window's language.
   */
  lengthLabel(
    page: PageId,
    points: number,
    locale: UiLocale = UI_LOCALE,
    numberOf: NumberOf = () => undefined,
  ): string {
    const unit = this.units.get(page);
    const source = this.scaleSource(page);
    const scale = source === undefined ? undefined : this.scales.get(source);
    if (source === undefined || !scale)
      return unit === null ? "" : formatLength(points * (unit ?? 1), "pt", 1, locale);
    if (source === page)
      return formatLength(points * scale.unitsPerPoint, scale.unit, scale.decimals, locale);
    const sourceUnit = this.units.get(source);
    if (unit == null || sourceUnit == null) return "";
    const length = (points * unit * scale.unitsPerPoint) / sourceUnit;
    return TEXT(locale).sharedMark(
      formatLength(length, scale.unit, scale.decimals, locale),
      numberOf(source),
    );
  }

  /** What a line reads, with the reference named as the scale. */
  label(line: MeasureLine, locale: UiLocale = UI_LOCALE, numberOf?: NumberOf): string {
    const length = this.lengthLabel(line.page, distance(line.from, line.to), locale, numberOf);
    return this.scales.get(line.page)?.line === line.id ? TEXT(locale).scaleMark(length) : length;
  }

  /** Drops every line and scale: a scale with nothing on screen to show it is a trap. */
  clear(): void {
    this.lines = [];
    this.scales.clear();
    this.shared.clear();
  }
}
