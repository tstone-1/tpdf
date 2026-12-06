import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { Outline, OutlineItem, WebTarget } from "./outline";
import { Sidebar } from "./sidebar";
import { installFakeDom, type FakeDom, type FakeElement } from "./testdom";
import { pageId, redactionRows, unedited } from "./pages";

/** What the redactions panel is told each region covers, by id. */
const covered = new Map<number, string>();

const tiles = vi.hoisted(() => ({
  fetchTile: vi.fn(),
  cancelTile: vi.fn(),
  nextRequestId: vi.fn(),
}));

vi.mock("./tiles", () => tiles);

/** One outline entry pointing at a page, with no children. */
function item(title: string, page: number): OutlineItem {
  return { title, open: false, target: { kind: "page", page, top_pt: null }, children: [] };
}

/** An outline of `n` top-level entries, entry `i` pointing at page `i`. */
function outline(n: number): Outline {
  return {
    items: Array.from({ length: n }, (_, at) => item(`Section ${at + 1}`, at)),
    total: n,
    limits: { cycles: 0, too_deep: 0, over_budget: false, titles_clipped: 0 },
    walk_ms: 0,
    page_labels: [],
    clipped_labels: [],
  };
}

describe("Sidebar keyboard activation", () => {
  let dom: FakeDom;

  beforeEach(() => {
    dom = installFakeDom();
    tiles.fetchTile.mockReset();
    tiles.cancelTile.mockReset();
    tiles.nextRequestId.mockImplementation(() => 1);
    covered.clear();
    tiles.fetchTile.mockImplementation(() => new Promise(() => {}));
  });

  afterEach(() => {
    dom.restore();
  });

  function tree(
    navigated: number[],
    tabs: string[] = [],
    webbed: WebTarget[] = [],
    destinationTop?: (page: number, top: number | null) => number | null,
    onCommentsShown = () => {},
  ): Sidebar {
    const bar = new Sidebar(dom.root as unknown as HTMLElement, {
      ...(destinationTop ? { destinationTop } : {}),
      onNavigate: (page: number) => navigated.push(page),
      onWebLink: (target: WebTarget) => webbed.push(target),
      results: { onPick: () => {} },
      comments: { onPick: () => {} },
      marks: { onPick: () => {}, onRemove: () => {}, coveredFor: () => "" },
      redactions: {
        onPick: () => {},
        onRemove: () => {},
        wordsFor: (id) => covered.get(id),
        planFor: () => undefined,
      },
      hidden: { onPick: () => {} },
      changes: { onPick: () => {} },
      onTab: (tab) => tabs.push(tab),
      onCommentsShown,
      pages: {
        doc: 1,
        pageCount: 40,
        page: { width_pt: 600, height_pt: 800 },
        tier1: { placeholderFor: () => null },
        // The strip is built beside the tree and is not what these tests drive;
        // it is here because a sidebar without one is a different object.
        onNavigate: () => {},
      },
    });
    bar.setOutline(outline(5));
    return bar;
  }

  it("links tabs to their own panels across two mounted sidebars", () => {
    tree([]);
    tree([]);
    const all = (node: FakeElement): FakeElement[] => [node, ...node.children.flatMap(all)];
    const ids = new Set<string>();
    for (const side of dom.root.children) {
      const nodes = all(side);
      const tabs = nodes.filter((n) => n.dataset.sidebarTab);
      expect(tabs.length).toBeGreaterThan(0);
      for (const tab of tabs) {
        const panel = nodes.find((n) => n.dataset.sidebarPanel === tab.dataset.sidebarTab)!;
        const id = (n: FakeElement) => (n as unknown as HTMLElement).id;
        expect(tab.getAttribute("aria-controls")).toBe(id(panel));
        expect(panel.getAttribute("aria-labelledby")).toBe(id(tab));
        for (const key of [id(tab), id(panel)]) {
          expect(ids.has(key)).toBe(false);
          ids.add(key);
        }
      }
    }
  });

  it("reports the tab that is showing, including the first one", () => {
    // The seam `App.svelte` hangs the comments panel's word lookup off. The
    // initial `outline` is reported too, so a caller sees every state the tab
    // is ever in rather than every state but the one it starts in.
    const tabs: string[] = [];
    const bar = tree([], tabs);
    expect(tabs).toEqual(["outline"]);
    bar.selectTab("comments");
    bar.selectTab("marks");
    expect(tabs).toEqual(["outline", "comments", "marks"]);
    expect(bar.tab).toBe("marks");
  });

  it("resumes a selected comments tab once when its sidebar becomes visible", () => {
    const resumed = vi.fn();
    const tabs: string[] = [];
    const bar = tree([], tabs, [], undefined, resumed);
    bar.selectTab("comments");
    bar.setVisible(false);
    bar.setVisible(true);
    bar.setVisible(true);
    expect(resumed).toHaveBeenCalledTimes(1);
    bar.selectTab("marks");
    bar.setVisible(false);
    bar.setVisible(true);
    expect(resumed).toHaveBeenCalledTimes(1);
    expect(tabs).toEqual(["outline", "comments", "marks"]);
  });

  it("has a tab for text the pages do not show, and hands a check's result to it", () => {
    const tabs: string[] = [];
    const bar = tree([], tabs);
    bar.selectTab("hidden");
    expect(bar.tab).toBe("hidden");
    expect(tabs).toEqual(["outline", "hidden"]);
    expect(bar.hiddenText.rowCount).toBe(0);
    bar.setHiddenText({
      found: [
        { page: 2, text: "Jane Example", rect: [1, 2, 3, 4], characters: 11, offPage: false },
      ],
      summary: "1 passage is in the file and not visible on the page, on 1 page.",
      notLookedAt: "Not looked at: comments.",
      unsaved: false,
    });
    expect(bar.hiddenText.rowCount).toBe(1);
    expect(bar.hiddenText.rowText(0).words).toBe("Jane Example");
    // And to no other panel.
    expect(bar.redactions.rowCount).toBe(0);
    bar.setHiddenText(null);
    expect(bar.hiddenText.rowCount).toBe(0);
  });

  it("puts the regions in the redactions panel and nothing in the marks one", () => {
    // Two panels rather than one with two sources, for the reason `docmodel.rs`
    // gives about the two id types: a mark is written into a saved file as an
    // annotation and a region marked for removal must never be. A single panel
    // holding both would be the first place a reader could confuse them, and a
    // single setter would be the first place the code could --- so the second
    // half of this is the assertion with teeth.
    const tabs: string[] = [];
    const bar = tree([], tabs);
    bar.selectTab("redactions");
    expect(bar.tab).toBe("redactions");
    expect(tabs).toEqual(["outline", "redactions"]);
    bar.setRedactions(
      redactionRows([{ id: 4, page: pageId(1), area: [10, 20, 30, 40] }], unedited(2)),
    );
    expect(bar.redactions.rowCount).toBe(1);
    expect(bar.marks.rowCount).toBe(0);
  });

  it("redraws the regions when words arrive, without being given the list again", () => {
    // The two setters are separate because the rows and the words change for
    // different reasons: a region is listed the moment it is dragged, and the
    // page under it is extracted afterwards. A forwarder that dropped this
    // would leave every row saying it was still reading, for ever.
    const bar = tree([]);
    bar.setRedactions(
      redactionRows([{ id: 4, page: pageId(1), area: [10, 20, 30, 40] }], unedited(2)),
    );
    expect(bar.redactions.rowText(4).words).toBe("Reading the page…");
    covered.set(4, "clause 4");
    bar.setRedactionWords();
    expect(bar.redactions.rowText(4).words).toBe("clause 4");
  });

  /**
   * A web row reports rather than navigating, and is not drawn as inert.
   *
   * Two assertions and both are load-bearing. `isNavigable` answers "is a page
   * in this document", which a web target is not, so the natural writing of
   * both `build` and `activate` greys the row out and then swallows its click
   * --- which is exactly the shape `docs/TRAPS.md` records as a feature that
   * ships inert with the tests green.
   */
  it("reports an outline web link instead of navigating, and does not grey it", () => {
    const navigated: number[] = [];
    const webbed: WebTarget[] = [];
    const bar = tree(navigated, [], webbed);
    bar.setOutline({
      items: [
        {
          title: "Further reading",
          open: false,
          target: { kind: "web", token: 4, host: "example.org", rest: "/spec" },
          children: [],
        },
      ],
      total: 1,
      limits: { cycles: 0, too_deep: 0, over_budget: false, titles_clipped: 0 },
      walk_ms: 0,
      page_labels: [],
      clipped_labels: [],
    });

    const row = bar.elementFor("0") as unknown as (FakeElement & { parent: FakeElement }) | null;
    expect(row).not.toBeNull();
    // Not disabled: a row that does something must not be drawn as one that
    // does not.
    expect(row!.getAttribute("aria-disabled")).toBeNull();
    row!.dispatch("pointerdown", { button: 2 });
    expect(webbed).toEqual([]);

    row!.parent.dispatch("keydown", { key: "Enter", target: row });

    expect(webbed).toEqual([{ kind: "web", token: 4, host: "example.org", rest: "/spec" }]);
    expect(navigated).toEqual([]);
    bar.destroy();
  });

  it("activates the row the key reached, not the one it last tracked", () => {
    // The same defect the page strip had, in the class beside it: `focused` is
    // a mirror of the DOM's focus kept by the `focusin` listener, and a
    // document without system focus moves `activeElement` without delivering
    // that event. The mirror then names a row the key never touched, and the
    // reader is sent somewhere they did not ask for.
    const navigated: number[] = [];
    const bar = tree(navigated);
    const row = bar.elementFor("2") as unknown as {
      parent: { dispatch: (t: string, e: unknown) => void };
    } | null;
    expect(row).not.toBeNull();

    row!.parent.dispatch("keydown", { key: "Enter", target: row });

    expect(navigated).toEqual([2]);
    bar.destroy();
  });

  /** A parent holding `kids` children, drawn expanded. */
  function nested(kids: number): Outline {
    const children = Array.from({ length: kids }, (_, at) => item(`Child ${at + 1}`, at + 1));
    return {
      items: [
        { title: "Parent", open: true, target: { kind: "page", page: 0, top_pt: null }, children },
        item("After", kids + 1),
      ],
      total: kids + 2,
      limits: { cycles: 0, too_deep: 0, over_budget: false, titles_clipped: 0 },
      walk_ms: 0,
      page_labels: [],
      clipped_labels: [],
    };
  }

  it("keeps a branch collapsed when the same document's destinations refresh", () => {
    const bar = tree([]);
    const source = nested(2);
    bar.setOutline(source);
    bar.setAllExpanded(false);
    bar.setOutline({ ...source, items: [...source.items] }, source);
    expect(bar.elementFor("0.0")).toBeNull();
    bar.setOutline(nested(2));
    expect(bar.elementFor("0.0")).not.toBeNull();
    bar.destroy();
  });

  it("updates the current chapter when a new crop changes its displayed offset", () => {
    let crop = 0;
    const bar = tree([], [], [], (_page, top) => (top === null ? null : top - crop));
    const doc = outline(1);
    doc.items[0]!.target = { kind: "page", page: 0, top_pt: 300 };
    bar.setOutline(doc);
    bar.setPosition(0, 144, 0);
    expect(bar.currentRow).toBe("");
    crop = 150;
    bar.setPosition(0, 144, 1);
    expect(bar.currentRow).toBe("0");
    bar.destroy();
  });

  it("reveals the chapter when the outline arrives after the last position", () => {
    const bar = tree([]);
    bar.setPosition(1, 0);
    const source = nested(2);
    bar.setOutline(source);
    bar.revealCurrent();
    expect(bar.elementFor("0.0")?.tabIndex).toBe(0);
    bar.setOutline({ ...source, items: [...source.items] }, source);
    expect(bar.currentRow).toBe("0.0");
    bar.destroy();
  });

  it("leaves a visible tab stop when the current child is collapsed", () => {
    const bar = tree([]);
    bar.setOutline(nested(2));
    bar.setPosition(1, 0);
    bar.revealCurrent();
    expect(bar.elementFor("0.0")?.tabIndex).toBe(0);
    bar.setAllExpanded(false);
    expect(bar.elementFor("0.0")).toBeNull();
    expect(bar.elementFor("0")?.tabIndex).toBe(0);
    expect(bar.elementFor("1")?.tabIndex).toBe(-1);
    bar.destroy();
  });

  function nestedTree(): Sidebar {
    const bar = new Sidebar(dom.root as unknown as HTMLElement, {
      onNavigate: () => {},
      onWebLink: () => {},
      results: { onPick: () => {} },
      comments: { onPick: () => {} },
      marks: { onPick: () => {}, onRemove: () => {}, coveredFor: () => "" },
      redactions: {
        onPick: () => {},
        onRemove: () => {},
        wordsFor: (id) => covered.get(id),
        planFor: () => undefined,
      },
      hidden: { onPick: () => {} },
      changes: { onPick: () => {} },
      onTab: () => {},
      pages: {
        doc: 1,
        pageCount: 40,
        page: { width_pt: 600, height_pt: 800 },
        tier1: { placeholderFor: () => null },
        onNavigate: () => {},
      },
    });
    bar.setOutline(nested(2));
    return bar;
  }

  /**
   * Sends `key` to the tree as though it arrived on row `id`.
   *
   * The element is re-read every time because toggling repaints the tree, so a
   * row held from before is detached and its parent is null.
   */
  function sendTo(bar: Sidebar, id: string, key: string): void {
    const row = bar.elementFor(id) as unknown as {
      parent: { dispatch: (t: string, e: unknown) => void };
    } | null;
    expect(row).not.toBeNull();
    row!.parent.dispatch("keydown", { key, target: row });
  }

  it("collapses the row the key reached, not the one it last tracked", () => {
    // The same stale-mirror defect as the Enter case above, fixed there and
    // left in place for the arrows. The `focusin` listener keeps the mirror
    // current only when focus is *delivered*, and a document without system
    // focus moves `activeElement` without delivering it -- which is why this
    // presented as `viewer_check`'s "collapsing a row hides its children"
    // failing one run in three rather than as a bug.
    //
    // The mirror is moved off the parent first, deliberately: with it left
    // where `setOutline` puts it the target and the mirror name the same row,
    // and the assertion passes whichever one the code reads.
    const bar = nestedTree();
    expect(bar.visible.length).toBe(4);
    sendTo(bar, "0", "ArrowDown");
    expect(bar.focusedRow).toBe("0.0");

    sendTo(bar, "0", "ArrowLeft");

    expect(bar.visible.length).toBe(2);
    bar.destroy();
  });

  it("expands the row the key reached, so the collapse is not one-way", () => {
    // "Fewer rows afterwards" is also what a tree that lost its children would
    // report, so the same key has to bring them back. The mirror is moved off
    // the parent again for the same reason as above.
    const bar = nestedTree();
    sendTo(bar, "0", "ArrowDown");
    sendTo(bar, "0", "ArrowLeft");
    expect(bar.visible.length).toBe(2);
    sendTo(bar, "0", "ArrowDown");
    expect(bar.focusedRow).toBe("1");

    sendTo(bar, "0", "ArrowRight");

    expect(bar.visible.length).toBe(4);
    bar.destroy();
  });

  it("falls back to the tracked row when the key did not come from one", () => {
    // The control: without it, "use the event's row" is satisfied by a tree
    // that activates nothing at all. A key on the tree carries no id, and
    // nothing has been focused, so nothing should be activated either.
    const navigated: number[] = [];
    const bar = tree(navigated);
    const row = bar.elementFor("0") as unknown as {
      parent: { dispatch: (t: string, e: unknown) => void };
    };
    row.parent.dispatch("keydown", { key: "Enter", target: { dataset: {} } });

    expect(navigated).toEqual([0]);
    bar.destroy();
  });
});
