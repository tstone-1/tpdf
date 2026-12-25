/**
 * The find bar's *Replace* and *Replace all*: what is sent for the matches the
 * search found, where the search goes on after one, and what the reader is told.
 *
 * The replacing itself is `findreplace.rs`. It is given the matches by their
 * place in the page's text rather than the query alone, so what is replaced is
 * what the reader saw marked: the current match, or the matches of a search
 * confined to a selection.
 */

import type { EditState } from "./edits";
import { catalog } from "./i18n";
import type { PageId } from "./pages";
import { spoken } from "./said";
import type { Match, SearchScope } from "./search";

/** The matches to replace on one page, by its id in the working document. */
export interface FoundOn {
  page: PageId;
  /** `over` when the match goes on at the top of the next page. */
  hits: { start: number; end: number; over: boolean }[];
}

/** What `text_replace_found` answers. `findreplace::Replaced`. */
export interface Replaced {
  state: EditState;
  replaced: number;
  kept: { count: number; reason: string }[];
}

const TEXT = catalog({
  "en-US": {
    replaced: (count: number) => (count === 1 ? "1 match replaced." : `${count} matches replaced.`),
    kept: (count: number, why: string) => `${count} not replaced: ${why}`,
  },
  "de-DE": {
    replaced: (count: number) => `${count} Treffer ersetzt.`,
    kept: (count: number, why: string) => `${count} nicht ersetzt: ${why}`,
  },
  "tr-TR": {
    replaced: (count: number) => `${count} eşleşme değiştirildi.`,
    kept: (count: number, why: string) => `${count} eşleşme değiştirilemedi: ${why}`,
  },
});

/** The matches by page, in the order the search has them. */
export function foundOn(
  matches: readonly Match[],
  idOf: (slot: number) => PageId | undefined,
): FoundOn[] {
  const pages = new Map<PageId, FoundOn>();
  for (const match of matches) {
    const page = idOf(match.page);
    if (page === undefined) continue;
    const on = pages.get(page) ?? { page, hits: [] };
    on.hits.push({ start: match.start, end: match.end, over: match.endPage !== undefined });
    pages.set(page, on);
  }
  return [...pages.values()];
}

/** What to tell the reader; `whole` when every match was replaced. */
export function replacedMessage(done: Pick<Replaced, "replaced" | "kept">): {
  text: string;
  whole: boolean;
} {
  const kept = done.kept.map(({ count, reason }) => {
    const why = spoken(reason);
    return TEXT().kept(count, /[.!?]$/.test(why) ? why : `${why}.`);
  });
  return {
    text: [
      ...(done.replaced || !kept.length ? [TEXT().replaced(done.replaced)] : []),
      ...kept,
    ].join(" "),
    whole: kept.length === 0,
  };
}

/** A place in a page's text: its slot, and a character index. */
export interface TextPlace {
  page: number;
  at: number;
}

/**
 * Where the search goes on after `match` became `replacement`: past the new
 * words, so a replacement that holds the query is not found again.
 */
export function placeAfter(match: Match, replacement: string): TextPlace {
  return { page: match.page, at: match.start + [...replacement].length };
}

/**
 * The first match at or after `from`, or -1 while the scan may still find one.
 *
 * `matches` starts on `from`'s page and wraps, so a match on another page is
 * after it, and only those before it on its own page are passed over. When
 * nothing else is left the search has come round to the first of those.
 */
export function matchFrom(matches: readonly Match[], from: TextPlace, running: boolean): number {
  const next = matches.findIndex((match) => match.page !== from.page || match.start >= from.at);
  return next < 0 && !running && matches.length > 0 ? 0 : next;
}

/** A selection's range on the page a replacement made longer or shorter. */
export function scopeAfter(
  scope: SearchScope | null,
  matches: readonly Match[],
  replacement: string,
): SearchScope | null {
  if (!scope) return null;
  const length = [...replacement].length;
  const growth = new Map<number, number>();
  for (const match of matches) {
    const delta = length - (match.end - match.start);
    growth.set(match.page, (growth.get(match.page) ?? 0) + delta);
  }
  return scope.map((range) => {
    const grown = growth.get(range.page) ?? 0;
    return { ...range, to: Math.max(range.from, range.to + grown) };
  });
}
