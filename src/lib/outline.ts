/**
 * The document outline, as a list of rows a sidebar can draw.
 *
 * The tree arrives from `src-tauri/src/outline.rs` already bounded, already
 * cycle-free and with every refused action labelled --- everything hostile
 * about a PDF outline has been dealt with by the time it reaches here. What is
 * left is genuinely a UI problem: which rows are visible given what is
 * collapsed, and which row the reader is currently inside.
 *
 * Both are pure functions of the tree and a small amount of state, which is why
 * they are here rather than inside the sidebar. `outline.test.ts` exercises
 * them without a DOM.
 */

import { catalog } from "./i18n";

/**
 * Why an entry goes nowhere. Each is a verb phrase, since `links.ts` puts it
 * after "This link".
 */
const TEXT = catalog({
  "en-US": {
    broken: "points at a page this document does not have",
    none: "no destination",
    launch: "opens a program — not followed",
    uri: "opens a web link — not followed",
    remote: "opens another document — not followed",
    embedded: "opens an embedded file — not followed",
    unsupported: "unsupported action — not followed",
  },
  "de-DE": {
    broken: "verweist auf eine Seite, die dieses Dokument nicht hat",
    none: "hat kein Ziel",
    launch: "öffnet ein Programm (wird nicht ausgeführt)",
    uri: "öffnet einen Weblink (wird nicht geöffnet)",
    remote: "öffnet ein anderes Dokument (wird nicht geöffnet)",
    embedded: "öffnet eine eingebettete Datei (wird nicht geöffnet)",
    unsupported: "löst eine nicht unterstützte Aktion aus (wird nicht ausgeführt)",
  },
  "tr-TR": {
    broken: "bu belgede olmayan bir sayfayı gösteriyor",
    none: "bir hedefe gitmiyor",
    launch: "program açıyor — izlenmiyor",
    uri: "web bağlantısı açıyor — izlenmiyor",
    remote: "başka bir belge açıyor — izlenmiyor",
    embedded: "gömülü bir dosya açıyor — izlenmiyor",
    unsupported: "desteklenmeyen bir işlem yapıyor — izlenmiyor",
  },
});

/** File-display edges beyond the top: left, right and bottom, where known. */
export interface DestinationEdges {
  left: number | null;
  right: number | null;
  bottom: number | null;
  width: number;
  height: number;
}

type PageTarget = {
  kind: "page";
  page: number;
  top_pt: number | null;
  other_edges?: DestinationEdges;
};

/** Where an entry points, mirroring `outline.rs`'s `Target`. */
export type Target =
  | PageTarget
  | { kind: "broken" }
  /**
   * A web address, split into the two halves a reader is shown.
   *
   * `token` is an index into a list the app process keeps and this side never
   * receives, so nothing here can construct an address --- see `Target::Web` in
   * `outline.rs` for why that is the shape. `host` is punycode and `rest` is
   * already truncated; neither decision is remakeable here, and neither should
   * be re-derived, because a second opinion about a host is how the punycode
   * guarantee would quietly stop holding.
   *
   * **`doc` is never on the wire.** A token is an index into *one* scan, and
   * which scan is the pair `(document handle, source)` --- `webopen::Source` is
   * the second half and has been a named type from the start for exactly this
   * reason. The first half was supplied implicitly by `App.svelte` as "the
   * document that is open", which was true of everything the backend sends and
   * stopped being true when a page could come from another file: that file's
   * links are scanned through *its* handle, so its tokens index *its* list.
   * `importedLinksIn` writes the handle on, and it is the only writer; absent
   * means the opened document's own scan. Opening through the wrong list would
   * open somebody else's address rather than fail, which is why this is carried
   * rather than guessed.
   */
  | { kind: "web"; token: number; host: string; rest: string; doc?: number }
  | { kind: "refused"; action: string }
  | { kind: "none" };

/** One entry, and everything under it. */
export interface OutlineItem {
  title: string;
  open: boolean;
  target: Target;
  children: OutlineItem[];
}

/** What the walk's bounds cut off. */
interface OutlineLimits {
  cycles: number;
  too_deep: number;
  over_budget: boolean;
  titles_clipped: number;
}

/** A document's outline, as `document_outline` returns it. */
export interface Outline {
  items: OutlineItem[];
  total: number;
  limits: OutlineLimits;
  walk_ms: number;
  /**
   * What the document says is printed on each page, in file order, or empty
   * when it states nothing. Read with the outline; `pagelabels.ts` decides
   * where one is shown.
   */
  page_labels: string[];
  clipped_labels: number[];
}

/** One drawable row. */
export interface Row {
  /**
   * Position in the tree, as dot-separated child indices --- `"2.0.1"`.
   *
   * Deliberately not the title: outline entries repeat ("Introduction" under
   * every chapter is normal), and a collapse keyed on a title would fold every
   * namesake at once.
   */
  id: string;
  title: string;
  depth: number;
  target: Target;
  /** Whether this row has children at all, so a twisty is drawn or not. */
  hasChildren: boolean;
  /** Whether those children are currently shown. */
  expanded: boolean;
}

/**
 * Air left above a heading when jumping to it, in points.
 *
 * Lives here rather than in `viewer.ts` because it is one half of a pair: this
 * and {@link REACHED_TOLERANCE_PT} are only correct *relative to each other*,
 * and a constant that has to stay below another one belongs next to it.
 *
 * Points rather than CSS pixels so the gap is a fixed distance in the
 * document's own units --- in pixels it would be 32 pt of the page at the
 * lowest zoom stop and 4 pt at the highest, and no single tolerance could
 * bound it.
 */
export const DESTINATION_MARGIN_PT = 6;

/**
 * How far below the viewport's top edge an entry still counts as reached, in
 * points.
 *
 * Not a fudge factor. Jumping to a destination deliberately leaves
 * {@link DESTINATION_MARGIN_PT} of air above the heading, so on arrival the
 * heading is *below* the top edge by exactly that much --- and without this,
 * clicking an outline entry highlights the entry **before** it, which is the
 * first thing anyone would notice. Caught by the viewer check, not by
 * reasoning: `"" -> "0", wanted "1"`.
 *
 * **It must strictly exceed the margin**, which is asserted in `outline.test.ts`
 * rather than left as a comment: raising the margin past it silently brings the
 * bug back, and nothing about either line would look wrong.
 */
export const REACHED_TOLERANCE_PT = 8;

/**
 * The web arm of {@link Target}, named so callbacks can take exactly it.
 *
 * Derived from the union rather than written out a second time: a hand-written
 * copy is free to drift from the arm it mirrors, and `docs/TRAPS.md` records
 * what a second copy of a shape costs when only one of them is maintained.
 */
export type WebTarget = Extract<Target, { kind: "web" }>;

/** Whether an entry can be navigated to. */
export function isNavigable(target: Target): target is PageTarget {
  return target.kind === "page";
}

/**
 * Why an entry does nothing, in words a reader can act on.
 *
 * A row that silently ignores a click is indistinguishable from a broken
 * viewer, and the three reasons are genuinely different: one is a heading, one
 * is a damaged file, and one is tpdf declining to open something.
 *
 * **A web target returns the empty string, and it is not a heading.** The empty
 * answer means "this does something" rather than "this does nothing", which is
 * the same thing `page` returns it for. Callers branch on the emptiness, so a
 * sentence here would make every web link report itself as inert while opening
 * perfectly well --- and `isNavigable` cannot be the thing that decides,
 * because a web target is not a place in this document to scroll to.
 */
export function reasonFor(target: Target): string {
  switch (target.kind) {
    case "page":
      return "";
    case "web":
      return "";
    case "broken":
      return TEXT().broken;
    case "refused":
      return refusalWording(target.action);
    case "none":
      return TEXT().none;
  }
}

function refusalWording(action: string): string {
  const text = TEXT();
  switch (action) {
    case "launch":
      return text.launch;
    // Still reachable, and it means something narrower than it did: since
    // 2026-09-07 an `http` or `https` address becomes a `web` target, so a
    // refusal here is a scheme outside that allowlist --- `javascript:`,
    // `file:`, or whatever a local application registered. The wording is
    // unchanged on purpose: naming the scheme would put a string the document
    // wrote into a sentence tpdf speaks, which is the door `weburl.rs` closes.
    case "uri":
      return text.uri;
    case "remote":
      return text.remote;
    case "embedded":
      return text.embedded;
    default:
      return text.unsupported;
  }
}

/** What `flatten` consults to decide whether a row's children are shown. */
export interface ExpansionState {
  isExpanded(id: string, open: boolean): boolean;
}

/**
 * The expansion state of a tree.
 *
 * Stored as the *exceptions* to each entry's own `open` flag rather than as the
 * set of expanded ids, so a document whose producer marked everything open does
 * not need ten thousand entries in a set before anything is drawn.
 */
export class Expansion implements ExpansionState {
  private readonly toggled = new Set<string>();

  /** Whether the row at `id` shows its children. */
  isExpanded(id: string, open: boolean): boolean {
    return this.toggled.has(id) ? !open : open;
  }

  toggle(id: string): void {
    if (this.toggled.has(id)) this.toggled.delete(id);
    else this.toggled.add(id);
  }

  /** Forces a row open or closed. Returns whether anything changed. */
  set(id: string, open: boolean, expanded: boolean): boolean {
    if (this.isExpanded(id, open) === expanded) return false;
    this.toggle(id);
    return true;
  }

  /**
   * Opens or closes every entry that has entries under it, whatever the
   * document's own `open` flags said.
   */
  setAll(items: OutlineItem[], expanded: boolean): void {
    const walk = (nodes: OutlineItem[], prefix: string): void => {
      nodes.forEach((node, index) => {
        const id = prefix === "" ? String(index) : `${prefix}.${index}`;
        if (node.children.length === 0) return;
        this.set(id, node.open, expanded);
        walk(node.children, id);
      });
    };
    walk(items, "");
  }

  /** Expands every row on the path to `id`, so a deep row can be revealed. */
  reveal(id: string, openOf: (id: string) => boolean): void {
    const parts = id.split(".");
    // Every proper prefix, i.e. the ancestors --- not `id` itself, which does
    // not need to be expanded to be visible.
    for (let count = 1; count < parts.length; count++) {
      const ancestor = parts.slice(0, count).join(".");
      this.set(ancestor, openOf(ancestor), true);
    }
  }
}

/** Ignores collapse entirely. `allRows` is `flatten` through this. */
const EXPAND_ALL: ExpansionState = { isExpanded: () => true };

/** Flattens the tree into the rows that are currently visible. */
export function flatten(items: OutlineItem[], expansion: ExpansionState): Row[] {
  const rows: Row[] = [];

  const walk = (nodes: OutlineItem[], prefix: string, depth: number): void => {
    nodes.forEach((node, index) => {
      const id = prefix === "" ? String(index) : `${prefix}.${index}`;
      const hasChildren = node.children.length > 0;
      const expanded = hasChildren && expansion.isExpanded(id, node.open);
      rows.push({
        id,
        title: node.title,
        depth,
        target: node.target,
        hasChildren,
        expanded,
      });
      if (expanded) walk(node.children, id, depth + 1);
    });
  };

  walk(items, "", 0);
  return rows;
}

/** Looks up an entry's own `open` flag by row id. */
export function openFlagOf(items: OutlineItem[], id: string): boolean {
  let nodes = items;
  let found: OutlineItem | undefined;
  for (const part of id.split(".")) {
    found = nodes[Number(part)];
    if (!found) return true;
    nodes = found.children;
  }
  return found?.open ?? true;
}

/**
 * Every row in the tree, collapse ignored.
 *
 * Which row the reader is inside must not depend on what is folded away --- a
 * collapsed chapter is still the chapter they are in, and highlighting its
 * parent instead would make the highlight jump around as rows are folded.
 */
export function allRows(items: OutlineItem[]): Row[] {
  return flatten(items, EXPAND_ALL);
}

/** One navigable row, reduced to where it lands and where it sits in the tree. */
export interface Reached {
  id: string;
  page: number;
  top: number;
  /** Position in document order, which is what breaks a tie. */
  at: number;
}

/**
 * The navigable rows sorted by where in the document they land.
 *
 * Built once per outline, for {@link currentIdIn}. `currentId` next door
 * answers the same question by walking every row, which is right for a single
 * call and wrong for the caller that has one: `sidebar.ts` asks on every frame
 * where the rounded scroll position moved, and a long technical manual has
 * thousands of entries --- so the walk was a few thousand comparisons per frame
 * for an answer that changes a handful of times a document.
 *
 * The sort is by `(page, top)` with document order breaking a tie, which is
 * exactly the order {@link currentId}'s comparison ranks its candidates in ---
 * so the answer is the last entry at or before the reader, and a binary search
 * finds it.
 */
export function reachOrder(
  rows: readonly Row[],
  topOf: (target: PageTarget) => number | null = (target) => target.top_pt,
): Reached[] {
  const reached: Reached[] = [];
  for (const [at, row] of rows.entries()) {
    if (!isNavigable(row.target)) continue;
    reached.push({ id: row.id, page: row.target.page, top: topOf(row.target) ?? 0, at });
  }
  reached.sort((a, b) => a.page - b.page || a.top - b.top || a.at - b.at);
  return reached;
}

/**
 * {@link currentId} against a prepared {@link reachOrder}.
 *
 * Same answer, in `log n` comparisons rather than `n`. The two are checked
 * against each other in `outline.test.ts` over a scrambled outline, because the
 * only thing that makes a second implementation safe here is that something
 * compares them --- and a rule stated twice is a rule that drifts, which this
 * repository has an entry about.
 */
export function currentIdIn(order: readonly Reached[], page: number, top: number): string | null {
  // The tolerance is only ever applied on the reader's own page: an entry on an
  // earlier page is behind them however far down it sits. That is what makes
  // the test below monotone along the order, and so searchable.
  const limit = top + REACHED_TOLERANCE_PT;
  let low = 0;
  let high = order.length;
  while (low < high) {
    const mid = (low + high) >> 1;
    const row = order[mid];
    const behind =
      row !== undefined && (row.page < page || (row.page === page && row.top <= limit));
    if (behind) low = mid + 1;
    else high = mid;
  }
  return low === 0 ? null : (order[low - 1]?.id ?? null);
}

/**
 * The entry the reader is currently inside, by id, or `null`.
 *
 * "The last navigable row at or before where we are" is the obvious rule and it
 * is wrong on any outline that is not monotonic --- and nothing requires one to
 * be. An entry that jumps backwards (an index, a foreword listed last) would
 * make every row after it the answer for the whole document.
 *
 * So the rule is *the row whose destination is furthest into the document among
 * those at or before the current position*, with document order breaking ties.
 * On a well-formed outline that is the same answer; on a scrambled one it is
 * the only defensible one.
 *
 * `top` is measured in points from the top of `page`, the same units the
 * destinations carry. An entry with no coordinate is treated as the top of its
 * page, which is what a `/Fit` destination means.
 */
export function currentId(rows: Row[], page: number, top: number): string | null {
  let best: { id: string; page: number; top: number } | null = null;

  for (const row of rows) {
    if (!isNavigable(row.target)) continue;
    const rowTop = row.target.top_pt ?? 0;
    if (row.target.page > page) continue;
    if (row.target.page === page && rowTop > top + REACHED_TOLERANCE_PT) continue;

    if (
      best === null ||
      row.target.page > best.page ||
      (row.target.page === best.page && rowTop >= best.top)
    ) {
      best = { id: row.id, page: row.target.page, top: rowTop };
    }
  }

  return best?.id ?? null;
}
