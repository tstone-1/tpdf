import { pathKey } from "./paths";
import { CoveredWords } from "./coveredwords";
import type { RetainedInteraction } from "./viewer";
import { Measurements } from "./measure";
import type { DocumentInfo } from "./ipc";
import type { Edits } from "./edits";
import type { Place } from "./session";
import type { Tab } from "./sidebar";
import { PLAIN_SEARCH, type SearchOptions, type ScopeRange } from "./search";
import { labelsFor } from "./recents";
import type { Offer } from "./recovery";
import type { MessageTone } from "./messagelines";
import type { PageId } from "./pages";
import type { ViewId } from "./views";

/** Keyboard movement stays inside the row the reader is navigating. */
export function tabForKey<T>(strip: readonly T[], current: T, key: string): T | undefined {
  const index = strip.indexOf(current);
  if (index < 0) return undefined;
  switch (key) {
    case "ArrowRight":
      return strip[(index + 1) % strip.length];
    case "ArrowLeft":
      return strip[(index + strip.length - 1) % strip.length];
    case "Home":
      return strip[0];
    case "End":
      return strip.at(-1);
    default:
      return undefined;
  }
}

/** State kept while a document has no mounted viewer. Backend handles stay open. */
export interface DocumentTab {
  /**
   * What this tab is named by. The document's handle for the first view of a
   * document, which is every tab unless a document is shown twice (`views.ts`).
   */
  view: ViewId;
  doc: DocumentInfo;
  path: string;
  edits: Edits;
  place: (Place & { pageId?: PageId }) | null;
  covered: CoveredWords;
  query: string;
  findShown: boolean;
  searchOptions: SearchOptions;
  searchScope: KeptScope | null;
  sidebarTab: Tab;
  error: string | null;
  messageTone: MessageTone;
  offers: Offer[];
  notice: string | null;
  redactedCopyPath: string | null;
  /** The lines and scales drawn on this document, which outlive its viewer. */
  measures: Measurements;
  interaction: RetainedInteraction | null;
}

/**
 * A search confined to a selection, as a tab keeps it: the ranges, and the
 * pages the document had, in order, when they were taken.
 *
 * A `ScopeRange` names a page by its slot, and a tab that is not mounted has
 * no viewer to be told that the slots moved: the document's other view deletes
 * a page, and the ranges this tab kept are then about other pages. So the
 * order is kept beside them and {@link scopeToRestore} compares it.
 */
export interface KeptScope {
  ranges: readonly ScopeRange[];
  order: readonly PageId[];
}

/** What a tab keeps of a search's scope, or null for a search of the whole document. */
export function keepScope(
  ranges: readonly ScopeRange[] | null,
  pages: readonly { id: PageId }[],
): KeptScope | null {
  return ranges ? { ranges, order: pages.map((page) => page.id) } : null;
}

/**
 * The ranges a tab being returned to confines its search to, or null.
 *
 * Null as well when the document's pages are no longer the ones the scope was
 * kept with, in that order. The same rule a mounted viewer follows
 * (`Viewer.setPages`): any change of order drops the scope, and it is not
 * followed to where its pages went, because the selection it was taken from
 * is not one the reader made on the pages as they are now.
 */
export function scopeToRestore(
  kept: KeptScope | null,
  pages: readonly { id: PageId }[],
): readonly ScopeRange[] | null {
  if (!kept) return null;
  if (kept.order.length !== pages.length) return null;
  return kept.order.every((id, slot) => pages[slot]?.id === id) ? kept.ranges : null;
}

/**
 * Everything a tab keeps beyond which file it is: what {@link keepState}
 * writes when the reader switches away and what `openDocument` reads back.
 *
 * **Typed here so a field cannot be kept on one side only.** Both halves used
 * to be written out in `App.svelte`, the one file no gate reaches: an
 * `Object.assign` of a literal on the way out, and nine `retained?.x ?? default`
 * reads spread through `openDocument` on the way back. A field added to
 * {@link DocumentTab} and to one of them compiled, and leaked across tabs.
 * Now `keepState` takes a whole {@link TabState} and {@link freshState} is a
 * whole {@link FreshState}, so a new field is a compile error in both until it
 * is written in both.
 */
export type TabState = Omit<DocumentTab, "view" | "doc" | "path">;

/**
 * The part of a tab that has a value before the reader has done anything.
 *
 * `edits` and `place` are not in it: the first is a model built for the file
 * and the second is the remembered or clamped place, and both are computed by
 * the opener rather than defaulted.
 */
export type FreshState = Omit<TabState, "edits" | "place">;

/** The state of a document nobody has touched yet. New containers each call. */
export function freshState(): FreshState {
  return {
    covered: new CoveredWords(),
    query: "",
    findShown: false,
    searchOptions: PLAIN_SEARCH,
    searchScope: null,
    sidebarTab: "outline",
    error: null,
    messageTone: "problem",
    offers: [],
    notice: null,
    redactedCopyPath: null,
    measures: new Measurements(),
    interaction: null,
  };
}

/** Records what the reader leaves behind when they switch away from `tab`. */
export function keepState(tab: DocumentTab, state: TabState): void {
  Object.assign(tab, state);
  const page = state.place && state.edits.state.pages[state.place.page];
  if (page && state.place) tab.place = { ...state.place, pageId: page.id };
}

/**
 * What a tab being reopened restores, or {@link freshState} for a document
 * that was never kept.
 *
 * Applied at three points of an open rather than at one (`openDocument` and
 * its steps `adoptModel` and `showModel`), because the order is load-bearing
 * there: the status line before the viewer mounts, the
 * covered words beside the model, the search and sidebar tab after the panels
 * exist. What this owns is that every one of them comes from the same record;
 * {@link restore} owns that every field of it is applied.
 */
export function restoredState(tab: DocumentTab | undefined): FreshState {
  if (!tab) return freshState();
  const {
    covered,
    query,
    findShown,
    searchOptions,
    searchScope,
    sidebarTab,
    error,
    messageTone,
    offers,
    notice,
    redactedCopyPath,
    measures,
    interaction,
  } = tab;
  return {
    covered,
    query,
    findShown,
    searchOptions,
    searchScope,
    sidebarTab,
    error,
    messageTone,
    offers,
    notice,
    redactedCopyPath,
    measures,
    interaction,
  };
}

/**
 * The three points of an open at which restored state can be applied, in the
 * order an open reaches them: before the viewer exists, when the document's
 * model is in place, and once the viewer and the panels are mounted.
 */
export const RESTORE_POINTS = ["unmounted", "model", "mounted"] as const;
export type RestorePoint = (typeof RESTORE_POINTS)[number];

/**
 * When each restored field is applied, and in what order within its point.
 *
 * Typed over every field, so a field added to {@link DocumentTab} does not
 * compile until it is given a point here. The order of the lines is the order
 * of application and one pair depends on it: showing the message clears the
 * path of the redacted copy, so the path is put back after it.
 */
const RESTORED_AT: { readonly [K in keyof FreshState]: RestorePoint } = {
  query: "unmounted",
  findShown: "unmounted",
  error: "unmounted",
  messageTone: "unmounted",
  offers: "unmounted",
  notice: "unmounted",
  redactedCopyPath: "unmounted",
  covered: "model",
  searchOptions: "mounted",
  searchScope: "mounted",
  sidebarTab: "mounted",
  measures: "mounted",
  interaction: "mounted",
};

/**
 * One function for every restored field, each handed its value and the whole
 * record it came from.
 *
 * **This is the half {@link restoredState}'s typing could not reach.** That a
 * field is kept and read back is a compile error to get wrong; that anything
 * *applies* what was read back was three hand-written places in
 * `openDocument`, in the one file no gate reaches, and a field nothing applied
 * compiled. Supplied as an object of this type, a new field has no entry and
 * the window does not build until someone has said what restoring it means.
 *
 * The record comes too because some fields are one fact shown together: a
 * message with its buttons, a search with its options and its scope. The
 * field that takes the others along reads them from it, and each of the
 * others says so with {@link restoredWith}.
 */
export type Restore = {
  [K in keyof FreshState]: (value: FreshState[K], kept: FreshState) => void;
};

/**
 * The entry for a field that another field's entry applies along with its
 * own. Does nothing; `field` is there so the pairing is written down where the
 * next reader looks for what restores this one.
 */
export function restoredWith(_field: keyof FreshState): () => void {
  return () => {};
}

/** Applies every field of `kept` that belongs at `point`, in {@link RESTORED_AT}'s order. */
export function restore(kept: FreshState, point: RestorePoint, apply: Restore): void {
  const one = <K extends keyof FreshState>(key: K) => apply[key](kept[key], kept);
  for (const key of Object.keys(RESTORED_AT) as (keyof FreshState)[]) {
    if (RESTORED_AT[key] === point) one(key);
  }
}

/**
 * The open tabs, in order. A tab is named by its `view`; two tabs may show one
 * document, and the handle is then released when the last of them is removed.
 */
export class DocumentTabs<T extends { view: number; path: string }> {
  private entries: T[] = [];
  active: T["view"] = -1;

  get all(): readonly T[] {
    return this.entries;
  }

  find(id: T["view"]): T | undefined {
    return this.entries.find((tab) => tab.view === id);
  }

  /**
   * A tab showing the file at `path`. With the file shown in two tabs, the one
   * named `prefer` is the answer when it is one of them, and the first in the
   * row otherwise.
   */
  forPath(path: string, prefer?: T["view"]): T | undefined {
    const showing = this.entries.filter((tab) => pathKey(tab.path) === pathKey(path));
    return showing.find((tab) => tab.view === prefer) ?? showing[0];
  }

  async matchingPath(
    path: string,
    resolve: (path: string, candidates: string[]) => Promise<string | null>,
    prefer?: T["view"],
  ): Promise<T | undefined> {
    const exact = this.forPath(path, prefer);
    if (exact || !this.entries.length) return exact;
    const matched = await resolve(path, [...new Set(this.entries.map((tab) => tab.path))]);
    return matched === null ? undefined : this.forPath(matched, prefer);
  }

  keep(tab: T, replacing: T["view"] = tab.view): void {
    const index = this.entries.findIndex((entry) => entry.view === replacing);
    if (index < 0) this.entries.push(tab);
    else this.entries[index] = tab;
    this.active = tab.view;
  }

  /**
   * Adds a tab without bringing it to the front, for a document opened behind
   * the one the reader is looking at. A document already listed is left alone.
   */
  add(tab: T): void {
    if (!this.find(tab.view)) this.entries.push(tab);
  }

  /**
   * Adds a tab right after the tab named `after`, without bringing it to the
   * front: a second view of a document, beside the first in the row. At the
   * end when `after` is not a tab.
   */
  addAfter(tab: T, after: T["view"]): void {
    if (this.find(tab.view)) return;
    const index = this.entries.findIndex((entry) => entry.view === after);
    this.entries.splice(index < 0 ? this.entries.length : index + 1, 0, tab);
  }

  /**
   * Puts the tabs in the order of `paths`, which is the order they had when
   * the application was last closed. A tab `paths` does not name keeps its
   * place after the ones it does, in the order it already had.
   */
  arrange(paths: readonly string[]): void {
    const rank = (tab: T) => {
      const at = paths.indexOf(tab.path);
      return at < 0 ? paths.length : at;
    };
    // `sort` is stable, which is what keeps the unnamed tabs in their order.
    this.entries.sort((a, b) => rank(a) - rank(b));
  }

  /**
   * Moves a tab to the start or the end of the row. With two sides each row
   * shows its own tabs in this order, so the start of the whole order is the
   * start of the tab's own row.
   */
  moveTo(id: T["view"], where: "start" | "end"): void {
    const index = this.entries.findIndex((tab) => tab.view === id);
    if (index < 0) return;
    const [tab] = this.entries.splice(index, 1);
    if (!tab) return;
    if (where === "start") this.entries.unshift(tab);
    else this.entries.push(tab);
  }

  remove(id: T["view"]): T | undefined {
    const index = this.entries.findIndex((tab) => tab.view === id);
    if (index < 0) return undefined;
    const [removed] = this.entries.splice(index, 1);
    if (this.active === id)
      this.active = this.entries[Math.min(index, this.entries.length - 1)]?.view ?? -1;
    return removed;
  }

  neighbour(delta: number): T | undefined {
    if (!this.entries.length) return undefined;
    const index = this.entries.findIndex((tab) => tab.view === this.active);
    return this.entries[(index + delta + this.entries.length) % this.entries.length];
  }
}

/**
 * The other tabs showing the document `tab` shows.
 *
 * One document is one edit model, so the model is what two views of it have
 * in common. Not the path: a file saved under another name keeps its tab, and
 * not the handle, which a save replaces.
 */
export function twinsOf<T extends { edits: unknown }>(tabs: readonly T[], tab: T): T[] {
  return tabs.filter((other) => other !== tab && other.edits === tab.edits);
}

/** One tab for each document: a document shown twice is counted once. */
export function oneEach<T extends { edits: unknown }>(tabs: readonly T[]): T[] {
  return tabs.filter(
    (tab, index) => tabs.findIndex((other) => other.edits === tab.edits) === index,
  );
}

/**
 * What "Show side by side with..." chooses among: one tab for each document
 * other than the view the reader is in, and the name it is asked for by.
 *
 * A document on both sides is two tabs and one choice. Listed twice it was two
 * equal names, and the question that picks by name can be satisfied by neither.
 * The tab that stands for it is the one `across` says is already on the other
 * side, when there is one: that is the tab the command brings to the front
 * there, and moving the other would put both views on one side.
 *
 * The names are the basenames, lengthened where two files share one, as the
 * tab row's own labels are. The order is the tab row's.
 */
export function partnersOf<T extends { view: unknown; edits: unknown; path: string }>(
  tabs: readonly T[],
  active: T["view"],
  across: (tab: T) => boolean,
): { tab: T; name: string }[] {
  const others = tabs.filter((tab) => tab.view !== active);
  const chosen = oneEach([...others.filter(across), ...others.filter((tab) => !across(tab))]);
  const partners = others.filter((tab) => chosen.includes(tab));
  const names = labelsFor(partners.map((tab) => tab.path));
  return partners.map((tab, index) => ({ tab, name: names[index] ?? "" }));
}

/** A save may reopen its document; transitions wait outside their own queue. */
export class DocumentTasks {
  private pending: Promise<void> = Promise.resolve();
  private running = false;
  private holds = 0;

  constructor(private changed: (busy: boolean) => void = () => {}) {}

  /** Whether a task runs or a {@link hold} is raised: what refuses edits. */
  get busy(): boolean {
    return this.running || this.holds > 0;
  }

  run(body: () => Promise<void>): Promise<void> {
    if (this.busy) return this.pending;
    this.running = true;
    this.changed(true);
    this.pending = Promise.resolve()
      .then(body)
      .finally(() => {
        this.running = false;
        if (!this.busy) this.changed(false);
      });
    return this.pending;
  }

  /**
   * Makes the documents busy without a task, until the returned function is
   * called; a second call of it does nothing.
   *
   * For a step that ends the process (`update.ts`, `finishUpdate`), which is no
   * task of this queue: {@link idle} does not wait for a hold, so that the
   * window's close can still end the process while an installer downloads, as
   * it could before the hold existed.
   */
  hold(): () => void {
    const was = this.busy;
    this.holds += 1;
    if (!was) this.changed(true);
    let held = true;
    return () => {
      if (!held) return;
      held = false;
      this.holds -= 1;
      if (!this.busy) this.changed(false);
    };
  }

  async idle(): Promise<void> {
    while (this.running) await this.pending.catch(() => {});
  }
}
