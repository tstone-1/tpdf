/**
 * The sidebar: the outline, and a strip of page thumbnails.
 *
 * `docs/PLAN.md` §8 wants four tabs here --- thumbnails, outline, annotations,
 * search results --- and all four now exist. The chrome was built with the first
 * one for exactly this reason: the *second* tab is otherwise the one that has to
 * introduce it, by which point something else is positioned against its absence.
 *
 * There are eight. The fifth lists the reader's *own* marks, and it is not one of
 * the four because when they were specified the reader could not make any; see
 * `marklist.ts` for why it is not the comments panel with a different source.
 * The sixth lists the regions marked for removal, and it is `docs/PLAN.md` §6
 * step 2 --- a review of what a redaction is about to take, which is a different
 * subject from what the reader has drawn on the page and a different type all
 * the way down; see `redactlist.ts`. The seventh lists text that is in the
 * file and that its pages do not show, which a check the reader asks for finds;
 * see `hiddenlist.ts`. The eighth lists what changed in the words between this
 * document and another one, which *Compare with* finds; see `changelist.ts`.
 *
 * ## The tabs are not equals, and the code says so
 *
 * An outline is read once, bounded at 10,000 entries, and costs nothing to
 * produce. A thumbnail is a Pdfium render call --- 1.5 s each on the A0 sheet ---
 * on the single thread that also draws the page in front of the reader. So the
 * strip is told when it is hidden and told when the viewer is busy, and stops in
 * both cases; the outline needs neither. See `thumbnails.ts`.
 *
 * ## It is a tree, and that has to be true for a screen reader too
 *
 * A list of indented rows *looks* like a tree and is announced as a flat list
 * unless it says otherwise. So the rows carry `role="treeitem"` with
 * `aria-level`, `aria-expanded` where there is something to expand, and the
 * whole thing is one tab stop with a roving `tabindex` --- Tab into it once,
 * then arrow around. Tabbing through a thousand headings is the alternative,
 * and it is why so many outline panels are unusable without a mouse.
 *
 * ## Rows that do nothing say why
 *
 * `outline.rs` refuses to follow `/Launch`, `/URI` and `/GoToR` actions, and
 * reports destinations that resolve to no page. A row for one of those is drawn
 * and marked `aria-disabled`, with the reason next to it, rather than being
 * dropped: an entry silently missing from a table of contents reads as a bug in
 * tpdf, and an entry that ignores clicks reads as a worse one.
 *
 * ## The list is bounded, not virtualized
 *
 * Every visible row is a real element. The walk is capped at 10,000 entries
 * (`outline.rs`), which is what makes that affordable, and a collapsed subtree
 * costs nothing because its rows are never built. Bounding the input is the
 * honest version of a windowing implementation that does not exist --- and the
 * cap is reported, so a document that hits it is not shown a silently truncated
 * table of contents.
 */

import { catalog } from "./i18n";
import { iconElement, type IconName } from "./icons";
import { placeholder } from "./panelrow";
import {
  Expansion,
  allRows,
  currentIdIn,
  flatten,
  isNavigable,
  openFlagOf,
  reachOrder,
  reasonFor,
  type Outline,
  type DestinationEdges,
  type Reached,
  type Row,
  type WebTarget,
} from "./outline";
import { ChangeList, type ChangeListOptions } from "./changelist";
import type { Compared } from "./comparison";
import { CommentList, type CommentListOptions } from "./commentlist";
import { HiddenList, type HiddenListOptions } from "./hiddenlist";
import type { HiddenText } from "./hiddentext";
import type { Comments } from "./comments";
import { MarkList, type MarkListOptions } from "./marklist";
import { RedactList, type RedactListOptions } from "./redactlist";
import type { MarkRow, RedactionRow } from "./pages";
import { Results, type ResultsOptions } from "./results";
import { Thumbnails, type ThumbnailOptions } from "./thumbnails";

/** Indent per level, in CSS pixels. */
const INDENT = 14;

/** Panel width, in CSS pixels. Not resizable yet. */
const WIDTH = 260;

/** Which panel is showing. */
export type Tab =
  "outline" | "pages" | "results" | "comments" | "marks" | "redactions" | "hidden" | "changes";

export interface SidebarOptions {
  /** Called when a row is activated. `top` is points from the page's top. */
  onNavigate: (page: number, top: number | null, edges?: DestinationEdges) => void;
  /** Offset in the layout currently on screen, for the active chapter. */
  destinationTop?: (page: number, top: number | null, edges?: DestinationEdges) => number | null;
  /**
   * Called when an activated row is a web link rather than a destination.
   *
   * **Required, not optional**, for the reason {@link SidebarOptions.onTab}
   * gives: this interface has no wiring gate behind it, so the type is the only
   * thing that can refuse a caller who forgot. `ViewerOptions.onWebLink` is
   * optional precisely because `scripts/check_viewer_wiring.py` does cover
   * that one.
   */
  onWebLink: (target: WebTarget) => void;
  /** What the results tab needs. */
  results: ResultsOptions;
  /** What the comments tab needs. */
  comments: CommentListOptions;
  /**
   * Called whenever the showing tab changes, including the initial one.
   *
   * Exists so a panel's owner can do work only while somebody is looking at it
   * --- the comments panel's covered words are an extraction per page, and a
   * document nobody opens that tab on should pay none of it. Required rather
   * than optional so that leaving it out is a type error: an optional callback
   * that nothing supplies is the defect `scripts/check_viewer_wiring.py` exists
   * for, and this interface has no such gate.
   *
   * Fired for the initial `outline` too, from the constructor, so a caller sees
   * every state the tab is ever in rather than every state but the first.
   */
  onTab: (tab: Tab) => void;
  /** Resume a paused word lookup when this pane's Comments panel becomes visible again. */
  onCommentsShown?: () => void;
  /** What the marks tab needs. */
  marks: MarkListOptions;
  /** What the redactions tab needs. */
  redactions: RedactListOptions;
  /** What the tab listing text the pages do not show needs. */
  hidden: HiddenListOptions;
  /** What the tab listing the changes from a comparison needs. */
  changes: ChangeListOptions;
  /**
   * What the page strip needs, or absent for no strip at all.
   *
   * Optional because the sidebar outlives no document while the strip is about
   * one: everything it needs --- the document id, the page count, the geometry,
   * the cache to borrow from --- arrives with the file being opened.
   */
  pages?: ThumbnailOptions;
}

/**
 * The class on the sidebar's own element.
 *
 * Exported because a check counts these to find out how many sidebars are in
 * the document, and a second copy of the string would agree with this one right
 * up until somebody renamed one of them --- at which point the count becomes
 * zero and the check reports the good news that nothing was duplicated.
 */
export const SIDEBAR_CLASS = "tpdf-sidebar";

export class Sidebar {
  private static nextId = 0;
  private readonly prefix = `tpdf-sidebar-${++Sidebar.nextId}`;
  private readonly host: HTMLElement;
  private readonly opts: SidebarOptions;
  private readonly tablist: HTMLElement;
  private readonly tabs = new Map<Tab, HTMLButtonElement>();
  private readonly panels = new Map<Tab, HTMLElement>();
  private readonly notice: HTMLElement;
  private readonly tree: HTMLElement;
  private readonly strip: Thumbnails | null = null;
  private readonly hits: Results;
  private readonly notes: CommentList;
  private readonly mine: MarkList;
  private readonly pending: RedactList;
  private readonly unshown: HiddenList;
  private readonly differences: ChangeList;
  private showing: Tab = "outline";
  private visibleNow = true;

  private outline: Outline | null = null;
  private outlineSource: Outline | null = null;
  /** Whether an answer has arrived, as distinct from an empty one having. */
  private loaded = false;
  private expansion = new Expansion();
  private rows: Row[] = [];
  /**
   * Every row, collapse ignored, computed once per outline.
   *
   * `setPosition` runs on every frame of a scroll, and rebuilding this there
   * would walk the whole tree sixty times a second on a document with ten
   * thousand entries.
   */
  private ordered: Row[] = [];
  /**
   * The navigable rows in destination order, for {@link setPosition}.
   *
   * Built with {@link ordered} rather than derived on each call: the question
   * is asked on every frame the reader moves, and a long manual's outline is
   * thousands of rows. See `outline.ts`'s `reachOrder`.
   */
  private reach: Reached[] = [];
  private destinationGeometry = -1;
  private readonly elements = new Map<string, HTMLElement>();
  /** Last position asked about, so an unchanged frame costs one comparison. */
  private lastPosition: { page: number; top: number; geometry: number } | null = null;
  private asked = { page: -1, top: -1 };

  /** Row the roving tabindex is on. */
  private focused: string | null = null;
  /** Row the reader is currently inside, from the scroll position. */
  private current: string | null = null;

  constructor(root: HTMLElement, opts: SidebarOptions) {
    this.opts = opts;

    this.host = document.createElement("aside");
    this.host.className = SIDEBAR_CLASS;
    this.host.setAttribute("aria-label", TEXT().sidebar);
    this.host.style.cssText =
      "display:flex;flex-direction:column;height:100%;box-sizing:border-box;" +
      `flex:none;width:${WIDTH}px;` +
      "border-right:1px solid color-mix(in srgb, currentColor 15%, transparent);" +
      "font:13px/1.5 system-ui,-apple-system,sans-serif;overflow:hidden;";

    this.tablist = document.createElement("div");
    this.tablist.setAttribute("role", "tablist");
    this.tablist.setAttribute("aria-label", TEXT().sidebar);
    // **Eight pictures in one row, each named by its `aria-label` and `title`.**
    // They were words until 2026-10-02, and the words did not fit: measured in a
    // real window on 2026-08-25 with five tabs, the buttons wanted 318 px
    // against 247 available, so the row wrapped to two and took the list's
    // space. An icon is 16 px; with 0.3rem either side a tab is 25.6 px, and
    // eight with their gaps are 227 px of the 246 the row has. At 0.4rem, which
    // was the padding with seven, the eighth wrapped by arithmetic (254 px).
    //
    // `flex-wrap` stays, because it is correct at every width: a tab that does
    // not fit goes to a second row, where without it the host's
    // `overflow:hidden` clips it --- still in the DOM, still `role="tab"`, and
    // unreachable by a pointer. `viewer_check.py`'s "every sidebar tab fits
    // inside the panel" is what says so, and it needs a screen.
    this.tablist.style.cssText =
      "flex:none;display:flex;flex-wrap:wrap;gap:0.2rem;padding:0.3rem 0.4rem;" +
      "border-bottom:1px solid color-mix(in srgb, currentColor 10%, transparent);";
    this.tablist.addEventListener("keydown", this.onTabKey);

    // A live region rather than static text: it appears after the tree has been
    // read, and a reader who has already moved on should still hear that the
    // outline they are navigating is not all of it.
    this.notice = document.createElement("div");
    this.notice.setAttribute("role", "status");
    this.notice.style.cssText = "flex:none;padding:0.3rem 0.7rem;opacity:0.7;display:none;";

    this.tree = document.createElement("div");
    this.tree.setAttribute("role", "tree");
    this.tree.setAttribute("aria-label", TEXT().documentOutline);
    this.tree.style.cssText = "flex:1;min-height:0;overflow:auto;padding:0.2rem 0;";
    this.tree.addEventListener("keydown", this.onKeyDown);
    // Focus can arrive without going through `focus(id)` --- a Tab into the
    // tree, a click the browser handled, a programmatic `element.focus()` ---
    // and a roving tabindex that does not follow it then aims every key at
    // whichever row happened to be tracked. The symptom is that arrow keys
    // silently operate on the wrong row, which is what made "collapsing a row
    // hides its children" report 7 rows before and 7 rows after.
    this.tree.addEventListener("focusin", (event) => {
      const id = (event.target as HTMLElement | null)?.dataset?.id;
      if (id !== undefined) this.focus(id);
    });

    const text = TEXT();
    const outlinePanel = this.panel("outline", text.outline, "outline");
    outlinePanel.append(this.notice, this.tree);
    this.host.append(this.tablist, outlinePanel);

    const pagesPanel = this.panel("pages", text.pages, "thumbnails");
    this.host.appendChild(pagesPanel);
    if (opts.pages) this.strip = new Thumbnails(pagesPanel, opts.pages);

    const resultsPanel = this.panel("results", text.results, "results");
    this.host.appendChild(resultsPanel);
    this.hits = new Results(resultsPanel, opts.results);

    const commentsPanel = this.panel("comments", text.comments, "comment");
    this.host.appendChild(commentsPanel);
    this.notes = new CommentList(commentsPanel, opts.comments);

    const marksPanel = this.panel("marks", text.marks, "highlight");
    this.host.appendChild(marksPanel);
    this.mine = new MarkList(marksPanel, opts.marks);

    const redactionsPanel = this.panel("redactions", text.redactions, "redact");
    this.host.appendChild(redactionsPanel);
    this.pending = new RedactList(redactionsPanel, opts.redactions);

    // Last, and beside the redactions: it is the same subject from the other
    // side, what a redaction somebody else made left in the file.
    const hiddenPanel = this.panel("hidden", text.hidden, "unshown");
    this.host.appendChild(hiddenPanel);
    this.unshown = new HiddenList(hiddenPanel, opts.hidden);

    const changesPanel = this.panel("changes", text.changes, "compare");
    this.host.appendChild(changesPanel);
    this.differences = new ChangeList(changesPanel, opts.changes);

    root.appendChild(this.host);
    this.selectTab("outline");
  }

  /** Builds one tab and its panel, wired to each other by id. */
  private panel(tab: Tab, label: string, icon: IconName): HTMLElement {
    const button = document.createElement("button");
    button.setAttribute("role", "tab");
    button.id = `${this.prefix}-tab-${tab}`;
    button.dataset.sidebarTab = tab;
    button.setAttribute("aria-controls", `${this.prefix}-panel-${tab}`);
    // The picture is the face and the word is the name: a screen reader and a
    // hovering pointer both get the label, and the SVG is `aria-hidden`.
    button.setAttribute("aria-label", label);
    button.title = label;
    button.appendChild(iconElement(icon));
    button.style.cssText =
      "font:inherit;flex:1;display:flex;justify-content:center;align-items:center;" +
      "padding:0.35rem 0.3rem;border:0;background:none;" +
      "color:inherit;cursor:default;border-radius:4px;";
    button.addEventListener("click", () => this.selectTab(tab));
    this.tablist.appendChild(button);
    this.tabs.set(tab, button);

    const element = document.createElement("div");
    element.setAttribute("role", "tabpanel");
    element.id = `${this.prefix}-panel-${tab}`;
    element.dataset.sidebarPanel = tab;
    element.setAttribute("aria-labelledby", button.id);
    element.style.cssText = "flex:1;min-height:0;display:flex;flex-direction:column;";
    this.panels.set(tab, element);
    return element;
  }

  destroy(): void {
    this.strip?.destroy();
    this.pending.destroy();
    this.host.remove();
  }

  /** Which panel is showing. */
  get tab(): Tab {
    return this.showing;
  }

  /** Whether the panel itself is on screen. */
  get shown(): boolean {
    return this.visibleNow;
  }

  /**
   * Shows or hides the whole panel.
   *
   * Not the caller's job to also tell the strip: a hidden panel and a hidden tab
   * are the same thing to it, and splitting the two across two call sites is how
   * one of them ends up forgotten and a strip renders behind a closed sidebar.
   */
  setVisible(shown: boolean): void {
    const resumeComments = shown && !this.visibleNow && this.showing === "comments";
    this.visibleNow = shown;
    this.host.style.display = shown ? "flex" : "none";
    this.strip?.setActive(shown && this.showing === "pages");
    if (resumeComments) this.opts.onCommentsShown?.();
  }

  /** The page strip, or `null` when the sidebar was built without one. */
  get thumbnails(): Thumbnails | null {
    return this.strip;
  }

  /** The search-results panel. */
  get results(): Results {
    return this.hits;
  }

  /** The comments panel. */
  get comments(): CommentList {
    return this.notes;
  }

  /** The panel listing the reader's own marks. */
  get marks(): MarkList {
    return this.mine;
  }

  /** The panel listing the regions marked for removal. */
  get redactions(): RedactList {
    return this.pending;
  }

  /** The panel listing text the pages do not show. */
  get hiddenText(): HiddenList {
    return this.unshown;
  }

  /** Shows a check's result, or with `null` that none has been run. */
  setHiddenText(checked: HiddenText | null): void {
    this.unshown.setChecked(checked);
  }

  /** The panel listing the changes from a comparison. */
  get changes(): ChangeList {
    return this.differences;
  }

  /** Shows a comparison, or with `null` that none has been made. */
  setCompared(compared: Compared | null): void {
    this.differences.setCompared(compared);
  }

  /**
   * Replaces the regions shown, already ordered and placed.
   *
   * Rows rather than `RedactionView`s for {@link setMarks}'s reason: placing one
   * needs the page order and the sidebar does not hold it.
   */
  setRedactions(rows: readonly RedactionRow[]): void {
    this.pending.setRedactions(rows);
  }

  /** Redraws the regions against words that have since arrived. */
  setRedactionWords(): void {
    this.pending.setWords();
  }

  /**
   * Replaces the marks shown, already ordered and placed.
   *
   * Rows rather than `MarkView`s, because placing a mark needs the page order
   * and the sidebar does not hold it --- `pages.ts`'s `markRows` does that with
   * the map the application has, exactly as `commentsIn` does for the panel
   * above.
   */
  setMarks(rows: readonly MarkRow[]): void {
    this.mine.setMarks(rows);
  }

  /** Supplies the words some comments cover; see {@link CommentList.setWords}. */
  setCommentWords(words: ReadonlyMap<number, string>): void {
    this.notes.setWords(words);
  }

  /** Replaces the comments shown. `null` is a document that could not be read. */
  setComments(comments: Comments | null): void {
    this.notes.setComments(comments);
  }

  /**
   * Shows one panel and hides the others.
   *
   * The strip is told, and that is not cosmetic: a hidden strip that carried on
   * rendering would spend the render thread on pictures nobody can see, in
   * front of the tiles for the page they are actually reading. The results panel
   * needs no such call --- it costs nothing to hold and nothing to update, since
   * the work behind it is a scan that runs whether or not anybody is looking.
   */
  selectTab(tab: Tab): void {
    this.showing = tab;
    this.opts.onTab(tab);
    for (const [name, button] of this.tabs) {
      const on = name === tab;
      button.setAttribute("aria-selected", String(on));
      // A tablist is one tab stop, like the tree inside it.
      button.tabIndex = on ? 0 : -1;
      button.style.background = on
        ? "color-mix(in srgb, currentColor 12%, transparent)"
        : // **`none`, not the empty string.** Clearing the inline value hands the
          // button back to the web view's own grey face, which is darker than
          // the selected tint and made every tab but the selected one look
          // pressed.
          "none";
      // No weight to change now that the face is a picture; the dimmed ones
      // are what make the selected tab read as selected in both themes.
      button.style.opacity = on ? "1" : "0.6";
      const panel = this.panels.get(name);
      if (panel) panel.style.display = on ? "flex" : "none";
    }
    this.strip?.setActive(this.visibleNow && tab === "pages");
  }

  /** Tells the page strip whether the viewer has work outstanding. */
  setViewerBusy(busy: boolean): void {
    this.strip?.setViewerBusy(busy);
  }

  /** Rotates the page strip to match the view. */
  setTurns(turns: number): void {
    this.strip?.setTurns(turns);
  }

  /** Inverts the thumbnails with the page, so the strip is not the odd one out. */
  setInvert(invert: boolean): void {
    this.strip?.setInvert(invert);
  }

  private readonly onTabKey = (event: KeyboardEvent): void => {
    const order: Tab[] = [...this.tabs.keys()];
    const at = order.indexOf(this.showing);
    let next: number;
    if (event.key === "ArrowRight") next = (at + 1) % order.length;
    else if (event.key === "ArrowLeft") next = (at + order.length - 1) % order.length;
    else return;
    event.preventDefault();
    const tab = order[next];
    if (!tab) return;
    this.selectTab(tab);
    this.tabs.get(tab)?.focus();
  };

  /** The panel element, so a caller can show or hide it. */
  get element(): HTMLElement {
    return this.host;
  }

  /** Titles of the rows currently drawn, in order. For the check harness. */
  get visible(): string[] {
    return this.rows.map((row) => row.title);
  }

  /** Id of the row the reader is inside, or "". For the check harness. */
  get currentRow(): string {
    return this.current ?? "";
  }

  /** Id of the row holding the roving tabindex, or "". For the check harness. */
  get focusedRow(): string {
    return this.focused ?? "";
  }

  /** The row elements, keyed by id. For the check harness. */
  elementFor(id: string): HTMLElement | null {
    return this.elements.get(id) ?? null;
  }

  /**
   * Replaces the outline shown.
   *
   * Three states, and they say three different things. Before this is called at
   * all, the outline has not arrived yet. An outline with no items is a
   * document that genuinely has none. `null` is a document whose outline could
   * not be read. Collapsing the first two --- the obvious simplification ---
   * makes a slow document look like an outline-less one for as long as it takes
   * to arrive, which is exactly when someone would be looking.
   */
  setOutline(outline: Outline | null, source = outline): void {
    this.loaded = true;
    this.outline = outline;
    if (source !== this.outlineSource) {
      this.outlineSource = source;
      this.expansion = new Expansion();
      this.focused = null;
    }
    this.ordered = outline ? allRows(outline.items) : [];
    this.destinationGeometry = -1;
    this.current = null;
    this.asked = { page: -1, top: -1 };
    this.paint();
    if (this.lastPosition) {
      const { page, top, geometry } = this.lastPosition;
      this.setPosition(page, top, geometry);
    }
  }

  /**
   * Tells the sidebar where the reader is, so the right row is marked.
   *
   * Called from the viewer's frame loop, so it must be cheap when nothing has
   * changed: it recomputes an id from the row list and returns without touching
   * the DOM unless that id moved.
   */
  setPosition(page: number, top: number, geometry = 0): void {
    // Before the outline guard, and not inside it: the page strip has to follow
    // the reader on a document with no outline at all, which is most of them.
    this.lastPosition = { page, top, geometry };
    this.strip?.setCurrentPage(page);
    if (!this.outline) return;
    if (this.destinationGeometry !== geometry) {
      this.destinationGeometry = geometry;
      const project = this.opts.destinationTop;
      this.reach = reachOrder(
        this.ordered,
        project ? (target) => project(target.page, target.top_pt, target.other_edges) : undefined,
      );
      this.asked = { page: -1, top: -1 };
    }
    // Rounded, because the answer cannot change on a sub-point movement and
    // the scroll offset is a float that changes on every frame of a trackpad
    // flick.
    const rounded = Math.round(top);
    if (page === this.asked.page && rounded === this.asked.top) return;
    this.asked = { page, top: rounded };

    const next = currentIdIn(this.reach, page, top);
    if (next === this.current) return;

    if (this.current) this.mark(this.current, false);
    this.current = next;
    if (next) {
      this.mark(next, true);
      this.elements.get(next)?.scrollIntoView({ block: "nearest" });
    }
  }

  private mark(id: string, on: boolean): void {
    const element = this.elements.get(id);
    if (!element) return;
    if (on) element.setAttribute("aria-current", "true");
    else element.removeAttribute("aria-current");
    element.style.background = on ? "color-mix(in srgb, currentColor 10%, transparent)" : "";
  }

  private paint(): void {
    const hadFocus = this.tree.contains(document.activeElement);
    this.tree.replaceChildren();
    this.elements.clear();

    const limits = this.outline?.limits;
    const said = limits ? noticeFor(limits) : null;
    if (said !== null) {
      this.notice.style.display = "";
      this.notice.textContent = said;
    } else {
      this.notice.style.display = "none";
      this.notice.textContent = "";
    }

    if (!this.loaded) {
      this.tree.appendChild(placeholder(TEXT().reading));
      this.rows = [];
      return;
    }
    if (!this.outline) {
      this.tree.appendChild(placeholder(TEXT().unreadable));
      this.rows = [];
      return;
    }
    if (this.outline.items.length === 0) {
      this.tree.appendChild(placeholder(TEXT().noOutline));
      this.rows = [];
      return;
    }

    this.rows = flatten(this.outline.items, this.expansion);
    // The roving tabindex has to land somewhere before the first Tab, and the
    // row the reader is in beats the first row when there is one.
    if (!this.focused || !this.rows.some((row) => row.id === this.focused)) {
      this.focused =
        this.rows.find((row) => row.id === this.current)?.id ?? this.rows[0]?.id ?? null;
    }

    for (const row of this.rows) {
      const element = this.build(row);
      this.elements.set(row.id, element);
      this.tree.appendChild(element);
    }
    if (this.current) this.mark(this.current, true);
    if (hadFocus && this.focused) this.elements.get(this.focused)?.focus({ preventScroll: true });
  }

  private build(row: Row): HTMLElement {
    // A web row does something, so it must not be greyed or marked disabled ---
    // `isNavigable` answers "is a place in this document", which is the wrong
    // question for a row whose whole point is that it leaves the document.
    const navigable = isNavigable(row.target) || row.target.kind === "web";
    const element = document.createElement("div");
    element.setAttribute("role", "treeitem");
    element.setAttribute("aria-level", String(row.depth + 1));
    if (row.hasChildren) {
      element.setAttribute("aria-expanded", String(row.expanded));
    }
    if (!navigable) element.setAttribute("aria-disabled", "true");
    element.tabIndex = row.id === this.focused ? 0 : -1;
    element.dataset.id = row.id;
    element.style.cssText =
      "display:flex;align-items:baseline;gap:0.35rem;cursor:default;" +
      `padding:0.15rem 0.6rem 0.15rem ${6 + row.depth * INDENT}px;` +
      (navigable ? "" : "opacity:0.6;");

    const twisty = document.createElement("span");
    twisty.setAttribute("aria-hidden", "true");
    twisty.style.cssText = "width:0.8em;flex:none;opacity:0.6;";
    twisty.textContent = row.hasChildren ? (row.expanded ? "▾" : "▸") : "";
    if (row.hasChildren) {
      twisty.style.cursor = "pointer";
      twisty.addEventListener("pointerdown", (event) => {
        if (event.button !== 0) return;
        // Stops the row's own handler from also navigating: clicking the
        // twisty is a request to unfold, not to go there.
        event.preventDefault();
        event.stopPropagation();
        this.toggle(row.id);
      });
    }

    const title = document.createElement("span");
    title.style.cssText = "flex:1;overflow-wrap:anywhere;";
    title.textContent = row.title || TEXT().untitled;

    element.append(twisty, title);

    const reason = reasonFor(row.target);
    if (reason) {
      const note = document.createElement("span");
      note.textContent = reason;
      note.style.cssText = "opacity:0.7;font-size:0.85em;flex:none;";
      element.appendChild(note);
    }

    element.addEventListener("pointerdown", (event) => {
      if (event.button !== 0) return;
      event.preventDefault();
      this.focus(row.id);
      this.activate(row.id);
    });

    return element;
  }

  private toggle(id: string): void {
    if (!this.outline) return;
    this.expansion.toggle(id);
    this.focused = id;
    this.paint();
    this.elements.get(id)?.focus();
  }

  private focus(id: string): void {
    if (this.focused === id) return;
    const previous = this.focused ? this.elements.get(this.focused) : null;
    if (previous) previous.tabIndex = -1;
    this.focused = id;
    const element = this.elements.get(id);
    if (element) element.tabIndex = 0;
  }

  /** Moves focus by `delta` rows and puts the keyboard there. */
  private move(delta: number): void {
    if (this.rows.length === 0) return;
    const at = this.rows.findIndex((row) => row.id === this.focused);
    const next = Math.max(0, Math.min((at < 0 ? 0 : at) + delta, this.rows.length - 1));
    const target = this.rows[next];
    if (!target) return;
    this.focus(target.id);
    this.elements.get(target.id)?.focus();
  }

  /** Navigates to a row, or reports it as a web link, if it points anywhere. */
  private activate(id: string): void {
    const row = this.rows.find((candidate) => candidate.id === id);
    if (!row) return;
    // Before the navigable test, which a web target fails --- falling through
    // it would make an outline web entry the one place in tpdf where a click
    // does nothing and says nothing.
    if (row.target.kind === "web") {
      this.opts.onWebLink(row.target);
      return;
    }
    if (!isNavigable(row.target)) return;
    this.opts.onNavigate(row.target.page, row.target.top_pt, row.target.other_edges);
  }

  private readonly onKeyDown = (event: KeyboardEvent): void => {
    // The event's target is authoritative: it *is* the element the key landed
    // on, while `focused` is a mirror kept by the `focusin` listener, and a
    // document without system focus moves `activeElement` without delivering
    // that event. Enter derived this for itself and every other key read the
    // mirror, so whenever it was stale ArrowLeft collapsed nothing and
    // ArrowDown stepped from a row the reader was not on --- and because it
    // depends on whether the window holds system focus, it presented as a
    // check that failed one run in three rather than as a bug. Reconciled once
    // here instead, so `move`, `toParent` and `activate` all agree about which
    // row the key reached. The mirror stays as the fallback for a key that
    // arrived on the tree rather than on a row. See the trap.
    const from = (event.target as HTMLElement | null)?.dataset?.id ?? this.focused;
    if (from && from !== this.focused && this.elements.has(from)) this.focus(from);
    const row = this.rows.find((candidate) => candidate.id === from);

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
      case "ArrowRight":
        // Expand, or step into an already-expanded subtree. The two-step
        // behaviour is what every tree widget does and is why Right is not
        // simply "expand".
        if (row?.hasChildren && !row.expanded) this.toggle(row.id);
        else if (row?.hasChildren) this.move(1);
        else return;
        break;
      case "ArrowLeft":
        // Collapse, or step out to the parent.
        if (row?.hasChildren && row.expanded) this.toggle(row.id);
        else if (row) this.toParent(row);
        else return;
        break;
      case "Enter":
      case " ": {
        // `from` is resolved once at the top of this handler, for the reason
        // stated there. It used to be derived here and nowhere else, which is
        // how the arrows kept reading the stale mirror for as long as they did.
        if (from) this.activate(from);
        break;
      }
      default:
        return;
    }

    event.preventDefault();
    // The viewer underneath scrolls on arrows and Home/End; a tree that let
    // them through would move the page as well as the selection.
    event.stopPropagation();
  };

  /** Moves focus to the row's parent, if it has one. */
  private toParent(row: Row): void {
    const cut = row.id.lastIndexOf(".");
    if (cut < 0) return;
    const parent = row.id.slice(0, cut);
    this.focus(parent);
    this.elements.get(parent)?.focus();
  }

  /** Whether the document has an outline to open or close. */
  get hasOutline(): boolean {
    return (this.outline?.items.length ?? 0) > 0;
  }

  /** Opens or closes every entry of the outline that has entries under it. */
  setAllExpanded(expanded: boolean): void {
    if (!this.outline) return;
    this.expansion.setAll(this.outline.items, expanded);
    this.paint();
  }

  /** Opens the outline down to the entry the reader is in, and shows it. */
  revealCurrent(): void {
    if (this.current) this.reveal(this.current);
  }

  /** Expands every ancestor of `id` and focuses it. For "reveal in outline". */
  reveal(id: string): void {
    if (!this.outline) return;
    const items = this.outline.items;
    this.expansion.reveal(id, (ancestor) => openFlagOf(items, ancestor));
    this.focused = id;
    this.paint();
    this.elements.get(id)?.scrollIntoView({ block: "nearest" });
  }
}

/**
 * What the limits banner says, naming the bound that fired, or `null` when
 * none did. The banner is shown on exactly a non-null answer, so a bound this
 * does not word cannot be shown as a banner with nothing in it either.
 */
export function noticeFor(limits: Outline["limits"]): string | null {
  const text = TEXT();
  const parts: string[] = [];
  if (limits.cycles) parts.push(text.loops);
  if (limits.too_deep) parts.push(text.tooDeep);
  if (limits.over_budget) parts.push(text.overBudget);
  // A clipped title is shown without a mark of its own, and one declined at
  // the byte bound is shown empty, so the row alone cannot say it.
  if (limits.titles_clipped) parts.push(text.titlesClipped(limits.titles_clipped));
  return parts.length === 0 ? null : text.incomplete(parts.join(", "));
}

const TEXT = catalog({
  "en-US": {
    sidebar: "Sidebar",
    documentOutline: "Document outline",
    outline: "Outline",
    pages: "Pages",
    results: "Results",
    comments: "Comments",
    marks: "Marks",
    redactions: "Redactions",
    hidden: "Text the pages do not show",
    changes: "Changes",
    reading: "Reading the outline…",
    unreadable: "The outline could not be read.",
    noOutline: "This document has no outline.",
    untitled: "(untitled)",
    loops: "loops back on itself",
    tooDeep: "nests deeper than tpdf will follow",
    overBudget: "has more entries than tpdf will show",
    titlesClipped: (count: number) =>
      count === 1
        ? "has 1 title tpdf shows only in part"
        : `has ${count} titles tpdf shows only in part`,
    incomplete: (parts: string) => `This outline ${parts} — what is shown is incomplete.`,
  },
  "de-DE": {
    sidebar: "Seitenleiste",
    documentOutline: "Gliederung des Dokuments",
    outline: "Gliederung",
    pages: "Seiten",
    results: "Ergebnisse",
    comments: "Kommentare",
    marks: "Markierungen",
    redactions: "Schwärzungen",
    hidden: "Text, den die Seiten nicht zeigen",
    changes: "Änderungen",
    reading: "Gliederung wird gelesen…",
    unreadable: "Die Gliederung konnte nicht gelesen werden.",
    noOutline: "Dieses Dokument hat keine Gliederung.",
    untitled: "(ohne Titel)",
    loops: "verweist auf sich selbst zurück",
    tooDeep: "ist tiefer verschachtelt, als tpdf folgt",
    overBudget: "hat mehr Einträge, als tpdf anzeigt",
    titlesClipped: (count: number) =>
      count === 1
        ? "hat 1 Titel, den tpdf nur teilweise anzeigt"
        : `hat ${count} Titel, die tpdf nur teilweise anzeigt`,
    incomplete: (parts: string) => `Diese Gliederung ${parts}; die Anzeige ist unvollständig.`,
  },
  "tr-TR": {
    sidebar: "Kenar çubuğu",
    documentOutline: "Belge içindekileri",
    outline: "İçindekiler",
    pages: "Sayfalar",
    results: "Sonuçlar",
    comments: "Yorumlar",
    marks: "İşaretler",
    redactions: "Karartmalar",
    hidden: "Sayfaların göstermediği metin",
    changes: "Değişiklikler",
    reading: "İçindekiler okunuyor…",
    unreadable: "İçindekiler okunamadı.",
    noOutline: "Bu belgede içindekiler yok.",
    untitled: "(başlıksız)",
    loops: "kendi içinde döngü oluşturuyor",
    tooDeep: "tpdf’nin izleyeceğinden daha derine iniyor",
    overBudget: "tpdf’nin göstereceğinden fazla girdi içeriyor",
    titlesClipped: (count) => `tpdf’nin yalnız bir bölümünü gösterdiği ${count} başlık içeriyor`,
    incomplete: (parts) => `Bu içindekiler listesi ${parts} — gösterilenler eksik.`,
  },
});
