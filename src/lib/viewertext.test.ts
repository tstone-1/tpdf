/**
 * Which page's text the viewer reads, and when it asks for it again.
 *
 * Two defects, found together and sharing a subject: `TextCache` is keyed by a
 * number the viewer does not work in, and the viewer kept a record of what it
 * had asked for in a place that could not see the cache discard an answer.
 *
 * `TextCache` is keyed by page of the **file**, deliberately --- a page's text
 * is a property of the document, so deleting a page above it must not make it
 * be fetched again. Everything in `viewer.ts` works in **slots**, because a slot
 * is where the pointer went and where the scroller laid a page out. The two are
 * equal on every document nobody has edited, which is why fifteen call sites
 * passed a slot straight into the cache for months and every gate stayed green.
 *
 * What that cost is measurable and is the first test below: the same drag
 * selects `"ab"` on an untouched document and nothing at all once the first page
 * is deleted, because the loader stored the text under the page's number and the
 * paint path looked under the slot's. Text selection, select-all-on-page, the
 * copy path and the search highlights were all dead on any document with an
 * edit in it.
 *
 * Every test here therefore comes in a pair: the untouched document, which
 * passes with or without the fix and is the control, and the edited one, which
 * is the assertion. A test on an edited document alone could not tell a viewer
 * that translates from one that has no text at all.
 *
 * The edit is always **deleting the first page**, because it is the smallest one
 * that makes every slot differ from its page, and `sources: [1, 2]` is then
 * readable as what it is.
 *
 * The second defect --- a cropped page never fetched again --- has its last two
 * tests here and needs no edit at all. Its evidence is a measurement rather than
 * a mutation, and the reason is worth stating: the record lived in `viewer.ts`,
 * where nothing could clear it, and it now lives beside the extraction it is
 * about, where `forget` clears it. No one-line edit reproduces "kept somewhere
 * that cannot see the answer being discarded", so what was measured is the code
 * before the move --- the same drag, on the same page, after a crop: `asked`
 * stayed `[0]` and the selection was `""`. The rules the move rests on are
 * mutated in `textcache.test.ts`'s terms instead.
 */

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { gather } from "./comparison";
import { pageId, type PageView } from "./pages";
import { installFakeDom, settle, type FakeDom } from "./testdom";
import { type PageText } from "./text";
import { Viewer, type ViewerStatus } from "./viewer";

const core = vi.hoisted(() => ({ invoke: vi.fn() }));
const tiles = vi.hoisted(() => ({
  fetchTile: vi.fn(),
  cancelTile: vi.fn(),
  nextRequestId: vi.fn(),
}));

vi.mock("@tauri-apps/api/core", () => core);
vi.mock("./tiles", () => tiles);

/**
 * Two characters side by side, spelling **which page of the file this is**.
 *
 * Page 0 is `"ab"`, page 1 `"cd"`, page 2 `"ef"`. Two characters is enough to
 * place a caret between and to drag across; that they differ per page is what
 * makes the assertions below about the answer rather than about the question.
 * A fixture whose pages all read the same would let a viewer asking for the
 * wrong page pass every content assertion, and select-all on an edited document
 * really did hand back the deleted page's characters --- not nothing.
 *
 * The boxes are identical on every page, so the pointer arithmetic is the same
 * wherever the drag lands.
 */
function pageText(page: number): PageText {
  const first = 97 + page * 2;
  return {
    codes: [first, first + 1],
    boxes: [10, 10, 20, 22, 20, 10, 30, 22],
    width_pt: 600,
    height_pt: 800,
    quarter_turns: 0,
    extract_ms: 0,
  };
}

/** What {@link pageText} spells for a page of the file. */
function said(page: number): string {
  return String.fromCodePoint(97 + page * 2, 98 + page * 2);
}

/** Which pages `page_text` was asked for, in order. */
let asked: number[] = [];
/** The same requests with the document each one named, as `[doc, page]`. */
let askedOf: [number, number][] = [];
/** The last status the viewer reported. */
let status: ViewerStatus | null = null;
/** Everything the viewer reported to the reader as an error. */
let errors: string[] = [];
/** Everything written to the clipboard. */
let written: string[] = [];

describe("Reading a page's text, and asking for it again", () => {
  it("updates the accessible article on edit and undo while its page stays visible", async () => {
    let codes = [97, 98];
    core.invoke.mockImplementation(async (cmd) =>
      cmd === "page_text" ? { ...pageText(0), codes: [...codes] } : null,
    );
    const viewer = build();
    const spoken = async () => {
      await viewer.unturnedText(0);
      (viewer as unknown as { syncAccessibleText(slots: number[]): void }).syncAccessibleText([0]);
      return viewer.accessibleText.elementFor(0)?.firstChild?.firstChild?.textContent;
    };
    try {
      expect(await spoken()).toBe("ab");
      for (const replacement of ["AB", "ab", "AB"]) {
        codes = Array.from(replacement, (c) => c.charCodeAt(0));
        viewer.setTextEdits(
          replacement === "ab"
            ? []
            : [
                {
                  page: 0,
                  revision: [1],
                  operator: 3,
                  original: "ab",
                  replacement,
                },
              ],
        );
        expect(await spoken()).toBe(replacement);
      }
    } finally {
      viewer.destroy();
    }
  });
  let dom: FakeDom;
  /** Whatever `navigator` descriptor was there, for `afterEach` to put back. */
  let clipboardWas: PropertyDescriptor | undefined;

  beforeEach(() => {
    dom = installFakeDom();
    asked = [];
    askedOf = [];
    status = null;
    errors = [];
    written = [];
    clipboardWas = Object.getOwnPropertyDescriptor(globalThis, "navigator");
    Object.defineProperty(globalThis, "navigator", {
      value: {
        clipboard: {
          writeText: (text: string) => {
            written.push(text);
            return Promise.resolve();
          },
        },
      },
      configurable: true,
      writable: true,
    });
    core.invoke.mockReset();
    core.invoke.mockImplementation(
      (
        command: string,
        args: { doc: number; page: number; crop?: [number, number, number, number] | null },
      ) => {
        if (command === "page_text") {
          asked.push(args.page);
          askedOf.push([args.doc, args.page]);
          return Promise.resolve({
            ...pageText(args.page),
            width_pt: args.crop ? args.crop[2] - args.crop[0] : 600,
          });
        }
        if (command === "page_geometry") {
          return Promise.resolve({
            width_pt: 300,
            height_pt: 400,
            left_pt: 0,
            top_pt: 0,
          });
        }
        return Promise.resolve(null);
      },
    );
    tiles.fetchTile.mockReset();
    tiles.cancelTile.mockReset();
    let rid = 0;
    tiles.nextRequestId.mockImplementation(() => ++rid);
    // Every tile fails, so the frame loop can reach idle: an abandoned request
    // is deliberately not backed off, so a mock resolving to `null` would have
    // the scroller re-issue it on every frame.
    tiles.fetchTile.mockRejectedValue(new Error("no tile"));
  });

  afterEach(() => {
    // Put `navigator` back. It is a global, and a suite that left this one
    // behind would decide what the next one is testing.
    if (clipboardWas) {
      Object.defineProperty(globalThis, "navigator", clipboardWas);
    }
    dom.restore();
    vi.clearAllMocks();
  });

  it("keeps independent text geometry for two placements of one imported page", async () => {
    const viewer = build();
    const source = { imported: { source: 1, page: 0 } };
    const placements: PageView[] = [
      { id: pageId(1), source: { baseline: 0 }, turns: 0 },
      { id: pageId(8), source, turns: 0, from: 40 },
      { id: pageId(9), source, turns: 0, from: 40 },
    ];
    try {
      viewer.setPages(placements);
      viewer.setPageTurns(1, 1);
      const turns = await Promise.all([viewer.loadText(1), viewer.loadText(2)]);
      expect(turns.map((text) => text?.quarter_turns)).toEqual([1, 0]);

      const crop: [number, number, number, number] = [40, 30, 340, 430];
      viewer.setPages(
        placements.map((placement, slot) => (slot === 1 ? { ...placement, crop } : placement)),
      );
      await settle();
      const cropped = await Promise.all([viewer.loadText(1), viewer.loadText(2)]);
      expect(cropped.map((text) => text?.width_pt)).toEqual([300, 600]);
      const requests = core.invoke.mock.calls
        .filter(([name]) => name === "page_text")
        .map(([, args]) => args);
      expect(requests).toContainEqual({ doc: 40, page: 0, crop });
      expect(requests).toContainEqual({ doc: 40, page: 0, crop: null });
      expect((await viewer.loadText(2))?.quarter_turns).toBe(0);
    } finally {
      viewer.destroy();
    }
  });

  function build(
    onDoubleClickText: NonNullable<import("./viewer").ViewerOptions["onDoubleClickText"]> = vi.fn(),
  ): Viewer {
    return new Viewer(dom.root as unknown as HTMLElement, {
      doc: 1,
      onDoubleClickText,
      pageCount: 3,
      pages: [{ width_pt: 600, height_pt: 800 }],
      onStatus: (next) => {
        status = next;
      },
      onError: (message) => errors.push(message),
    });
  }

  /**
   * Deletes the document's first page, leaving two slots over pages 1 and 2.
   *
   * By hand rather than through `Edits`, which would need the whole model
   * behind it: what these tests need is a `PageMap` whose slots differ from its
   * pages, and this is the shortest thing that produces one.
   */
  function deleteFirstPage(viewer: Viewer): void {
    const pages: PageView[] = [
      { id: pageId(2), source: { baseline: 1 }, turns: 0 },
      { id: pageId(3), source: { baseline: 2 }, turns: 0 },
    ];
    viewer.setPages(pages);
  }

  it("keeps a created blank page but stops comparison when a file page cannot be read", async () => {
    const viewer = build();
    try {
      viewer.setPages([
        { id: pageId(9), source: { blank: { width: 600, height: 800 } }, turns: 0 },
        { id: pageId(1), source: { baseline: 0 }, turns: 0 },
      ]);
      expect(await viewer.loadText(0)).toBeNull();
      expect(await viewer.loadText(1)).toEqual(expect.objectContaining({ codes: [97, 98] }));
      viewer.setPages([{ id: pageId(2), source: { baseline: 1 }, turns: 0 }]);
      core.invoke.mockRejectedValue(new Error("worker read failed"));
      await expect(
        gather("revised/report.pdf", viewer.slotCount, (slot) => viewer.loadText(slot)),
      ).rejects.toThrow(
        "revised/report.pdf: Could not read the text on page 1. The comparison stopped.",
      );
    } finally {
      viewer.destroy();
    }
  });

  it("refuses comparison when the visible page uses guessed character codes", async () => {
    const viewer = build();
    try {
      const previous = core.invoke.getMockImplementation()!;
      core.invoke.mockImplementation((command, args) =>
        command === "document_mapping"
          ? Promise.resolve([{ guessing: 0 }, { guessing: 1 }])
          : previous(command, args),
      );
      deleteFirstPage(viewer);
      await expect(viewer.comparisonText()(0)).rejects.toThrow(
        "Page 1 has text with a guessed character encoding",
      );
    } finally {
      viewer.destroy();
    }
  });

  it.each([true, false])(
    "stops comparison with incomplete mappings, including empty extraction (%s)",
    async (empty) => {
      const viewer = build();
      try {
        const previous = core.invoke.getMockImplementation()!;
        core.invoke.mockImplementation((command, args) =>
          command === "document_mapping"
            ? Promise.resolve([{ guessing: 0, truncated: true }])
            : empty && command === "page_text"
              ? Promise.resolve({ ...pageText(0), codes: [] })
              : previous(command, args),
        );
        await expect(viewer.comparisonText()(0)).rejects.toThrow("could not be verified");
      } finally {
        viewer.destroy();
      }
    },
  );

  /** Presses inside a slot's first glyph, left of its midpoint. */
  function press(viewer: Viewer, slot: number): void {
    const at = viewer.screenPoint(slot, 12, 15);
    dom.root.dispatch("pointerdown", {
      button: 0,
      pointerId: 1,
      target: dom.root,
      clientX: at.x,
      clientY: at.y,
    });
  }

  /**
   * Drags across both characters of a slot's only line.
   *
   * The first press only asks for the text --- a caret cannot be placed until it
   * arrives --- so the drag is the second press onwards.
   */
  async function dragAcross(viewer: Viewer, slot: number): Promise<void> {
    press(viewer, slot);
    await settle();
    press(viewer, slot);
    const to = viewer.screenPoint(slot, 28, 15);
    dom.root.dispatch("pointermove", {
      pointerId: 1,
      target: dom.root,
      clientX: to.x,
      clientY: to.y,
    });
    dom.root.dispatch("pointerup", {
      pointerId: 1,
      target: dom.root,
      clientX: to.x,
      clientY: to.y,
    });
    await settle();
  }

  it.each(["click", "drag", "first drag", "cancel", "modified", "touch", "margin"])(
    "requests a text edit only for a plain double-click (%s)",
    async (mode) => {
      const hits: import("./doubleclickedit").EditTarget[] = [];
      const viewer = build((hit) => hits.push(hit));
      deleteFirstPage(viewer);
      await viewer.loadText(0);
      const at = viewer.screenPoint(0, mode === "margin" ? 150 : 12, 15);
      const event = {
        button: 0,
        pointerId: 1,
        pointerType: mode === "touch" ? "touch" : "mouse",
        target: dom.root,
        clientX: at.x,
        clientY: at.y,
        ctrlKey: mode === "modified",
      };
      dom.root.dispatch("pointerdown", event);
      if (mode === "first drag") dom.root.dispatch("pointermove", { ...event, clientX: at.x + 14 });
      dom.root.dispatch("pointerup", event);
      expect(hits).toHaveLength(0);
      dom.root.dispatch("pointerdown", event);
      if (mode === "drag") dom.root.dispatch("pointermove", { ...event, clientX: at.x + 14 });
      dom.root.dispatch(mode === "cancel" ? "pointercancel" : "pointerup", event);
      expect(hits).toHaveLength(mode === "click" ? 1 : 0);
      if (mode === "click") {
        expect(hits[0]?.page).toBe(pageId(2));
        expect(hits[0]?.current()).toBe(true);
        expect(viewer.selectedText).toBe(said(1));
        dom.root.dispatch("pointerdown", event);
        expect(hits[0]?.current()).toBe(false);
        dom.root.dispatch("pointerup", event);
        expect(hits).toHaveLength(1);
      }
      viewer.destroy();
    },
  );

  it("selects what the pointer dragged over, on an untouched document", async () => {
    const viewer = build();
    await dragAcross(viewer, 0);
    expect(asked).toEqual([0]);
    expect(viewer.selectedText).toBe(said(0));
  });

  it("selects what the pointer dragged over, after the page above went", async () => {
    const viewer = build();
    deleteFirstPage(viewer);
    await dragAcross(viewer, 0);
    // Slot 0 draws page 1, so that is what was fetched --- and the caret has to
    // find it under the same number. Both asserted: the request alone would be
    // satisfied by a viewer that asked correctly and then read the answer back
    // under the slot, and the text alone would be satisfied by one that asked
    // for the slot and got a self-consistent wrong page.
    expect(asked).toEqual([1]);
    expect(viewer.selectedText).toBe(said(1));
  });

  it("selects the text of a page inserted from another file, asked of that file", async () => {
    // Page 2 of the file open under handle 40, in front of the opened file's
    // pages. The document is the half the page number cannot show: page 2 of
    // the opened file spells the same two letters in this fixture, so the text
    // alone would pass a viewer that asked the wrong handle.
    const viewer = build();
    viewer.setPages([
      {
        id: pageId(9),
        source: { imported: { source: 1, page: 2 } },
        turns: 0,
        from: 40,
      },
      { id: pageId(1), source: { baseline: 0 }, turns: 0 },
    ]);
    await dragAcross(viewer, 0);
    expect(askedOf).toEqual([[40, 2]]);
    expect(viewer.selectedText).toBe(said(2));
  });

  it("re-extracts only the inserted page when its own text was edited", async () => {
    // Slot 0 is page 2 of the file under handle 40; slot 1 is page 2 of the
    // opened file. Same page number, two documents --- which is the pair that
    // collides, and the reason a replacement carries the file it belongs to.
    const viewer = build();
    viewer.setPages([
      {
        id: pageId(9),
        source: { imported: { source: 1, page: 2 } },
        turns: 0,
        from: 40,
      },
      { id: pageId(3), source: { baseline: 2 }, turns: 0 },
    ]);
    await viewer.unturnedText(0);
    await viewer.unturnedText(1);
    expect(askedOf).toEqual([
      [40, 2],
      [1, 2],
    ]);

    const opened = {
      page: 2,
      revision: [1],
      operator: 3,
      original: "ab",
      replacement: "AB",
    };
    const edit = { ...opened, source: 1 };
    expect(viewer.setTextEdits([edit])).toBe(true);
    await viewer.unturnedText(0);
    await viewer.unturnedText(1);
    expect(askedOf, "the edited page, of its own file, and nothing else").toEqual([
      [40, 2],
      [1, 2],
      [40, 2],
    ]);

    // And the mirror: adding an edit on the opened file's page 2 --- while
    // the inserted page's stands --- drops that page's words and only that
    // page's.
    expect(viewer.setTextEdits([edit, opened])).toBe(true);
    await viewer.unturnedText(0);
    await viewer.unturnedText(1);
    expect(askedOf).toEqual([
      [40, 2],
      [1, 2],
      [40, 2],
      [1, 2],
    ]);
  });

  it("repaints every slot drawn from a page whose fields changed, and no other", () => {
    const viewer = build();
    // Page 1 of the file twice, around page 0, and a page of another file.
    viewer.setPages([
      { id: pageId(4), source: { baseline: 1 }, turns: 0 },
      { id: pageId(5), source: { baseline: 0 }, turns: 0 },
      { id: pageId(6), source: { baseline: 1 }, turns: 0 },
      { id: pageId(9), source: { imported: { source: 1, page: 1 } }, turns: 0, from: 40 },
    ]);
    const repainted: number[] = [];
    const scroller = (viewer as unknown as { scroller: { invalidatePage(slot: number): void } })
      .scroller;
    const real = scroller.invalidatePage.bind(scroller);
    scroller.invalidatePage = (slot) => {
      repainted.push(slot);
      real(slot);
    };
    const widgets = [
      { object: [10, 0] as [number, number], widget: [11, 0] as [number, number], page: 1 },
      { object: [10, 0] as [number, number], widget: [12, 0] as [number, number], page: 0 },
    ];
    const moved = {
      object: [11, 0] as [number, number],
      page: 4,
      rect: [1, 2, 3, 4] as [number, number, number, number],
      removed: false,
    };

    expect(viewer.setFieldEdits(widgets, [moved])).toBe(true);
    expect(repainted).toEqual([0, 2]);
    // The same changes again are no change.
    expect(viewer.setFieldEdits(widgets, [moved])).toBe(false);
    expect(repainted).toEqual([0, 2]);
    // Undone: the same pages again, as the file has them.
    expect(viewer.setFieldEdits(widgets, [])).toBe(true);
    expect(repainted).toEqual([0, 2, 0, 2]);
    // Before the form is read the changes are remembered and nothing is
    // repainted, so they are not new when the form arrives.
    expect(viewer.setFieldEdits([], [moved])).toBe(false);
    expect(viewer.setFieldEdits(widgets, [moved])).toBe(false);
    expect(repainted).toEqual([0, 2, 0, 2]);
    repainted.length = 0;
    const sized = { object: widgets[0]!.object, page: 4, props: { text_size: 16 }, removed: false };
    expect(viewer.setFieldEdits(widgets, [sized])).toBe(true);
    expect(repainted).toEqual([0, 1, 2]);
    expect(viewer.setFieldEdits(widgets, [])).toBe(true);
    expect(repainted).toEqual([0, 1, 2, 0, 1, 2]);
  });

  it("selects a whole page, after the page above went", async () => {
    const viewer = build();
    deleteFirstPage(viewer);
    // The first call finds nothing and asks; the retry runs when it lands.
    viewer.selectPage();
    await settle();
    // The text matters more here than anywhere else on this page: select-all did
    // not fail on an edited document, it succeeded and handed back the *deleted*
    // page's characters, which a reader then copied.
    expect(asked).toEqual([1]);
    expect(viewer.selectedText).toBe(said(1));
  });

  it("counts the selected characters, after the page above went", async () => {
    const viewer = build();
    deleteFirstPage(viewer);
    await dragAcross(viewer, 0);
    dom.runFrames();
    await settle();
    expect(status?.selected).toBe(2);
  });

  it("answers a page's unturned text, after the page above went", async () => {
    const viewer = build();
    deleteFirstPage(viewer);
    const text = await viewer.unturnedText(0);
    expect(asked).toEqual([1]);
    expect(text?.codes.length).toBe(2);
  });

  it("hands back a selection's quads by page, after the page above went", async () => {
    const viewer = build();
    deleteFirstPage(viewer);
    await dragAcross(viewer, 0);
    const byPage = (await viewer.selectionQuadsByPage()) ?? [];
    // One entry, naming the page's **id** rather than either of the two page
    // numbers, with the characters page 1 actually spells. A mark is built from
    // this, so a wrong page here writes a highlight into the file over words
    // nobody selected.
    expect(byPage.map((entry) => [entry.page, entry.text])).toEqual([[2, said(1)]]);
  });

  it("drops the cropped page's extraction, not the extraction at its slot", async () => {
    const viewer = build();
    deleteFirstPage(viewer);
    await dragAcross(viewer, 0);
    expect(asked).toEqual([1]);
    expect(viewer.textOn(0)).not.toBeNull();

    // A crop on slot 0, which is page 1. Character boxes are measured from the
    // displayed page's corner and a crop moves that corner, so an extraction
    // taken under the old box is not stale --- it is in another space --- and
    // has to be dropped under the number it was stored under. A viewer that
    // dropped the *slot*'s number would leave page 1's boxes in the cache and
    // go on placing carets with them, which is what this asserts against: the
    // observable is the entry being gone, not a re-fetch.
    viewer.setPages([
      {
        id: pageId(2),
        source: { baseline: 1 },
        turns: 0,
        crop: [0, 0, 300, 400],
      },
      { id: pageId(3), source: { baseline: 2 }, turns: 0 },
    ]);
    await settle();
    expect(viewer.textOn(0)).toBeNull();
  });

  it("places a caret on a page after it has been cropped", async () => {
    // The other half of the crop, and a defect in its own right: the page's
    // extraction is dropped because it was measured in another space, so the
    // pointer needs a *new* one. The viewer used to keep its own record of what
    // had been asked for, which nothing cleared --- so it never asked again and
    // no caret could be placed on that page for the rest of the session.
    //
    // On an untouched document deliberately. This one is not about slots at
    // all: it was reachable by cropping any page of any document, and putting a
    // deletion in the fixture would suggest an edit was needed.
    const viewer = build();
    await dragAcross(viewer, 0);
    expect(asked).toEqual([0]);
    expect(viewer.selectedText).toBe(said(0));

    viewer.setPages([
      {
        id: pageId(1),
        source: { baseline: 0 },
        turns: 0,
        crop: [0, 0, 300, 400],
      },
      { id: pageId(2), source: { baseline: 1 }, turns: 0 },
      { id: pageId(3), source: { baseline: 2 }, turns: 0 },
    ]);
    await settle();
    viewer.clearSelection();

    await dragAcross(viewer, 0);
    // Asked a second time --- the extraction under the new box --- and the
    // caret placed from it. Both, because a viewer that re-asked and still
    // could not place a caret would pass the first assertion alone.
    expect(asked).toEqual([0, 0]);
    expect(viewer.selectedText).toBe(said(0));
  });

  it("copies a selection that runs across a page tpdf made", async () => {
    // A blank page has no text, which is not the same as a page whose text
    // could not be read --- and the copy path took the same `null` for both.
    // The status line and the copy therefore disagreed about one selection:
    // `"ab\ncd"` on screen, and "Some of the selected pages' text could not be
    // read, so nothing was copied" when the reader pressed Copy.
    const viewer = build();
    viewer.setPages([
      { id: pageId(1), source: { baseline: 0 }, turns: 0 },
      { id: pageId(9), source: { blank: { width: 600, height: 800 } }, turns: 0 },
      { id: pageId(2), source: { baseline: 1 }, turns: 0 },
    ]);

    // Both ends warmed, then dragged across the blank page between them.
    press(viewer, 0);
    await settle();
    press(viewer, 2);
    await settle();
    press(viewer, 0);
    const to = viewer.screenPoint(2, 28, 15);
    dom.root.dispatch("pointermove", {
      pointerId: 1,
      target: dom.root,
      clientX: to.x,
      clientY: to.y,
    });
    dom.root.dispatch("pointerup", {
      pointerId: 1,
      target: dom.root,
      clientX: to.x,
      clientY: to.y,
    });
    await settle();

    // What the reader sees, first --- a copy that matched a *broken* selection
    // would satisfy the rest of this test.
    expect(viewer.selectedText).toBe(`${said(0)}\n${said(1)}`);

    expect(await viewer.copySelection()).toBe(`${said(0)}\n${said(1)}`);
    expect(written).toEqual([`${said(0)}\n${said(1)}`]);
    // And no complaint about pages that were read without difficulty. Asserted
    // because the failure this replaced was a message rather than a silence.
    expect(errors).toEqual([]);
  });

  it("does not ask again for a page that could not be read", async () => {
    // What the record the viewer used to keep was protecting, and it has to
    // survive moving into the cache: a failure caches no text, so a frame loop
    // that took "not here" for "never asked" issues a fresh `page_text` every
    // frame for the life of the document.
    const viewer = build();
    core.invoke.mockImplementation((command: string) =>
      command === "page_text" ? Promise.reject(new Error("no text")) : Promise.resolve(null),
    );
    press(viewer, 0);
    await settle();
    for (let frame = 0; frame < 5; frame++) {
      dom.runFrames();
      await settle();
      press(viewer, 0);
      await settle();
    }
    expect(core.invoke.mock.calls.filter((call) => call[0] === "page_text").length).toBe(1);
  });
});
