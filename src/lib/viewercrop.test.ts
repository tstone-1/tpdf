/**
 * Where a rectangle lands once the reader has cropped the page.
 *
 * The differential this repository has learnt to write: a comment, a link and
 * one of the reader's own marks all arrive measured from the **file's**
 * displayed corner, and all three must be drawn at the same place on a cropped
 * page. One subsystem left out of the crop is a mark that no longer sits on its
 * words --- and it looks like a rendering bug rather than a missing translation,
 * which is exactly the failure the page-turn increment already paid for once.
 *
 * The control beside it is that the placement must **move** when the crop is
 * applied. Three subsystems agreeing about an unchanged number agree by
 * construction; what says the crop is honoured is that the agreed number is not
 * the uncropped one.
 *
 * Every test below was checked by mutating `viewer.ts`, `crop.ts` or
 * `scroller.ts` and confirming it went red; `scripts/mutate_frontend.py` holds
 * the mutations.
 */

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { Comment } from "./comments";
import type { CropGeometry } from "./crop";
import { pageId, type MarkView, type PageView } from "./pages";
import { installFakeDom, settle, type FakeDom } from "./testdom";
import { Viewer, type Placed, type Region } from "./viewer";
import { INK_WIDTH } from "./markband";

const core = vi.hoisted(() => ({ invoke: vi.fn() }));
const tiles = vi.hoisted(() => ({
  fetchTile: vi.fn(),
  cancelTile: vi.fn(),
  nextRequestId: vi.fn(),
}));

vi.mock("@tauri-apps/api/core", () => core);
vi.mock("./tiles", () => tiles);

/** The page's own box, and the crop the reader takes out of the middle of it. */
const PAGE = { width_pt: 600, height_pt: 800 };
const CROP: readonly [number, number, number, number] = [100, 150, 500, 650];
/**
 * What the backend answers for {@link CROP}.
 *
 * Written out rather than derived, because deriving it here would be a second
 * implementation of the arithmetic `render.rs` does --- and one that agreed with
 * a wrong one. On an unrotated 600x800 page the crop is 400x500 and its top-left
 * sits 100 points in and 150 down from the file's own corner.
 */
const GEOMETRY: CropGeometry = { width_pt: 400, height_pt: 500, left: 100, top: 150 };

let dom: FakeDom;

beforeEach(() => {
  dom = installFakeDom();
  cropped = [];
  redacted = [];
  core.invoke.mockImplementation((command: string, args?: { crop?: readonly number[] }) =>
    command === "page_geometry"
      ? Promise.resolve(args?.crop ? GEOMETRY : { ...PAGE, left: 0, top: 0 })
      : Promise.resolve(null),
  );
  tiles.fetchTile.mockRejectedValue(new Error("no tile"));
  let rid = 0;
  tiles.nextRequestId.mockImplementation(() => ++rid);
});

afterEach(() => {
  dom.restore();
  vi.clearAllMocks();
});

function build(onPageGeometryChanged: (slot: number) => void = () => {}): Viewer {
  return new Viewer(dom.root as unknown as HTMLElement, {
    onPageGeometryChanged,
    doc: 1,
    pageCount: 2,
    pages: [PAGE],
    onCropped: (page, rect) => cropped.push({ page, rect }),
    onRedacted: (page, rect) => redacted.push({ page, rect }),
  });
}

/** Every crop the reader dragged out, in order. */
let cropped: { page: number; rect: [number, number, number, number] }[] = [];

/**
 * Every region the reader dragged out to redact, in order.
 *
 * Beside `cropped` rather than one list with a label, because what these tests
 * are for is that a drag reaches exactly one of the two: a single list would
 * record the same entry whichever callback fired.
 */
let redacted: { page: number; rect: [number, number, number, number] }[] = [];

/** Presses, drags and releases, in the root's client coordinates. */
function drag(from: { x: number; y: number }, to: { x: number; y: number }, release = true): void {
  dom.root.dispatch("pointerdown", {
    button: 0,
    pointerId: 1,
    clientX: from.x,
    clientY: from.y,
    target: dom.root,
  });
  dom.root.dispatch("pointermove", { pointerId: 1, clientX: to.x, clientY: to.y });
  if (release) {
    dom.root.dispatch("pointerup", { pointerId: 1, clientX: to.x, clientY: to.y });
  }
}

/** An Escape, shaped the way `matches` reads a key event. */
function escape(): void {
  dom.root.dispatch("keydown", {
    key: "Escape",
    shiftKey: false,
    altKey: false,
    metaKey: false,
    ctrlKey: false,
    target: dom.root,
  });
}

/** The pages of a two-page document, with page 1 cropped or not. */
function pages(crop: boolean): PageView[] {
  return [
    crop
      ? { id: pageId(1), source: { baseline: 0 }, turns: 0, crop: CROP }
      : { id: pageId(1), source: { baseline: 0 }, turns: 0 },
    { id: pageId(2), source: { baseline: 1 }, turns: 0 },
  ];
}

/** One comment on page 0, at a rectangle in the file's display space. */
function comment(rect: [number, number, number, number]): Comment {
  return {
    id: 1,
    page: 0,
    kind: "text",
    author: "",
    body: "",
    subject: "",
    date: null,
    rect,
    quads: [],
    object: null,
    reply_to: null,
    hidden: false,
    color: null,
  };
}

/** One mark on page id 1, over the same rectangle. */
function mark(rect: [number, number, number, number]): MarkView {
  return {
    id: 10,
    kind: "highlight",
    stamp: null,
    page: pageId(1),
    quads: [...rect],
    strokes: [],
    color: [1, 0.9, 0.2],
    width: INK_WIDTH,
    note: "",
    lines: [],
  };
}

/** What the viewer keeps private, for reading a placement back. */
interface Placing {
  anchorFor(comment: Comment): { left: number; top: number };
  anchorForMark(mark: MarkView): { left: number; top: number } | null;
  viewQuadsOf(mark: MarkView): { slot: number; quads: { left: number; top: number }[] } | null;
  cropAt(page: number): CropGeometry;
}

/**
 * Where a comment and a mark over one rectangle each say they are.
 *
 * `note` and `anchor` are both in the **window**, and they reach it by different
 * routes --- `anchorOn` for a comment, `anchorForMark` for a mark --- which is
 * what makes comparing them a differential rather than a tautology. `drawn` is
 * the same mark in the page's own points, which is where a movement is visible:
 * a window coordinate also moves when the page is re-centred, and on a crop
 * inset from the left by half its width reduction the two cancel exactly.
 */
function placed(viewer: Viewer, rect: [number, number, number, number]) {
  const inner = viewer as unknown as Placing;
  return {
    note: inner.anchorFor(comment(rect)),
    lines: [],
    anchor: inner.anchorForMark(mark(rect)),
    drawn: inner.viewQuadsOf(mark(rect))?.quads[0],
  };
}

describe("a cropped page", () => {
  it("removes a cropped-away link from the walk and restores it on undo", async () => {
    const viewer = build();
    try {
      viewer.setLinks([{ id: 1, rect: [530, 350, 550, 370], page: 0, target: { kind: "none" } }]);
      viewer.setPages(pages(true));
      await settle();
      expect(viewer.stepLink(1)).toBe(false);
      viewer.setPages(pages(false));
      await settle();
      expect(viewer.stepLink(1)).toBe(true);
      expect(viewer.linkFocus).toBe(1);
    } finally {
      viewer.destroy();
    }
  });

  it("can focus a surviving link at the top edge of the first cropped page", async () => {
    const viewer = build();
    try {
      viewer.setLinks([{ id: 1, page: 0, rect: [200, 130, 270, 170], target: { kind: "none" } }]);
      viewer.setPages(pages(true));
      await settle();
      viewer.goToStart();
      expect(viewer.stepLink(-1)).toBe(false);
      expect(viewer.stepLink(1)).toBe(true);
      expect(viewer.linkFocus).toBe(1);
    } finally {
      viewer.destroy();
    }
  });

  it("walks from the viewport in file coordinates after a top crop", async () => {
    const viewer = build();
    try {
      viewer.setPages(pages(true));
      await settle();
      viewer.setZoom(2);
      const boxes: [number, number, number, number][] = [
        [200, 200, 250, 220],
        [200, 400, 250, 420],
      ];
      viewer.setMarks(boxes.map((rect, id) => ({ ...mark(rect), id })));
      viewer.setLinks(
        boxes.map((rect, id) => ({
          rect,
          id,
          page: 0,
          target: { kind: "page", page: 1, top_pt: null },
        })),
      );
      const view = viewer as unknown as {
        scrollTo(px: number): void;
        scroller: { pageTopOf(slot: number): number };
      };
      const position = () => {
        view.scrollTo(view.scroller.pageTopOf(0) + 2 * 150);
        expect(viewer.position.top).toBeCloseTo(150);
      };
      for (const direction of [1, -1] as const) {
        position();
        expect(viewer.stepLink(direction)).toBe(true);
        expect(viewer.linkFocus).toBe(direction === 1 ? 1 : 0);
        viewer.clearLinkFocus();
        position();
        expect(viewer.stepMark(direction)).toBe(true);
        expect(viewer.markOpen).toBe(direction === 1 ? 1 : 0);
        viewer.closeMark();
      }
    } finally {
      viewer.destroy();
    }
  });

  it("places a comment and a mark at the same point, and not where they were", async () => {
    const rect: [number, number, number, number] = [200, 300, 260, 320];
    const viewer = build();
    await settle();

    viewer.setPages(pages(false));
    await settle();
    const before = placed(viewer, rect);

    viewer.setPages(pages(true));
    await settle();
    const after = placed(viewer, rect);

    // Both subsystems moved by the crop's corner, and by the same amount.
    expect(after.drawn?.left).toBeCloseTo(rect[0] - GEOMETRY.left, 5);
    expect(after.drawn?.top).toBeCloseTo(rect[1] - GEOMETRY.top, 5);
    // The differential: the comment subsystem and the mark subsystem put one
    // rectangle in one place. Two routes to the window, and a crop applied by
    // only one of them separates them.
    expect(after.anchor?.left).toBeCloseTo(after.note.left, 5);
    expect(after.anchor?.top).toBeCloseTo(after.note.top, 5);
    // The control: the placement moved at all. Three subsystems agreeing about
    // an unchanged number agree by construction.
    expect(after.drawn?.left).not.toBeCloseTo(before.drawn?.left ?? 0, 5);
    viewer.destroy();
  });

  it("leaves an uncropped page alone", async () => {
    // The other control, and the one that catches a crop applied to every page:
    // page 1 of this document is not cropped and its rectangles must not move.
    const viewer = build();
    await settle();
    viewer.setPages(pages(true));
    await settle();

    const inner = viewer as unknown as Placing;
    // The offset, not the size: an uncropped page whose size nothing has learnt
    // is laid out from the scroller's estimate, which the cropped page beside it
    // moves. What must be zero is the shift, since that is what places every
    // rectangle on it.
    expect(inner.cropAt(1).left).toBe(0);
    expect(inner.cropAt(1).top).toBe(0);
    expect(inner.cropAt(0).left).toBe(GEOMETRY.left);
    viewer.destroy();
  });

  it("updates only the edited thumbnail for a crop, a half turn and an undo", async () => {
    const changed = vi.fn();
    const viewer = build(changed);
    await settle();
    viewer.setPages(pages(true));
    await settle();
    expect(viewer.thumbnailGeometry(0)).toMatchObject({
      turns: 0,
      crop: CROP,
      size: { width_pt: 400, height_pt: 500 },
    });
    const turned = pages(true);
    turned[0]!.turns = 2;
    viewer.setPages(turned);
    expect(viewer.thumbnailGeometry(0)?.turns).toBe(2);
    expect(viewer.thumbnailGeometry(1)?.turns).toBe(0);
    viewer.setPages(pages(false));
    await settle();
    expect(viewer.thumbnailGeometry(0)).toEqual({ turns: 0, crop: undefined, size: PAGE });
    expect(changed.mock.calls.map(([slot]) => slot)).toEqual([0, 0, 0, 0]);
    viewer.destroy();
  });

  it("takes the geometry back off when the crop is cleared", async () => {
    // A crop the reader undoes. Without this the map keeps the old geometry and
    // every rectangle stays shifted on a page that is no longer cropped --- the
    // failure that looks least like the thing that caused it.
    const viewer = build();
    await settle();
    viewer.setPages(pages(true));
    await settle();
    expect((viewer as unknown as Placing).cropAt(0).left).toBe(GEOMETRY.left);

    viewer.setPages(pages(false));
    await settle();
    expect((viewer as unknown as Placing).cropAt(0).left).toBe(0);
    viewer.destroy();
  });

  it("measures a cropped page inserted from another file against that file", async () => {
    // Its crop box is in its own page space and turned by its own `/Rotate`,
    // which only the worker holding that file knows. Asked of the opened
    // document, the answer would be the geometry of whatever page of it has
    // the same number.
    const asked: [number, number][] = [];
    core.invoke.mockImplementation((command: string, args: { doc: number; page: number }) => {
      if (command !== "page_geometry") return Promise.resolve(null);
      asked.push([args.doc, args.page]);
      return Promise.resolve(GEOMETRY);
    });
    const viewer = build();
    await settle();
    viewer.setPages([
      {
        id: pageId(9),
        source: { imported: { source: 1, page: 4 } },
        turns: 0,
        crop: CROP,
        from: 40,
      },
      { id: pageId(2), source: { baseline: 1 }, turns: 0 },
    ]);
    await settle();
    expect(asked).toEqual([[40, 4]]);
    expect((viewer as unknown as Placing).cropAt(0).left).toBe(GEOMETRY.left);
    viewer.destroy();
  });

  it("lays the page out at the size the backend reported", async () => {
    const viewer = build();
    await settle();
    viewer.setPages(pages(true));
    await settle();
    // Not the crop rectangle's own width: the two agree on an unrotated page and
    // differ at every quarter turn, and this is the one the layout must use.
    expect(viewer.pageSizeOf(0)).toEqual({
      width_pt: GEOMETRY.width_pt,
      height_pt: GEOMETRY.height_pt,
    });
    viewer.destroy();
  });

  it("asks nothing again, and redraws nothing, for an edit that leaves the crop alone", async () => {
    // A state reply follows every command, so a crop re-measured on each one
    // costs a round trip and a re-render of every cropped page per edit.
    const viewer = build();
    await settle();
    viewer.setPages(pages(true));
    await settle();
    const geometry = () =>
      core.invoke.mock.calls.filter(([command]) => command === "page_geometry").length;
    const inner = viewer as unknown as { scroller: { invalidatePage(slot: number): void } };
    const invalidated = vi.spyOn(inner.scroller, "invalidatePage");
    const asked = geometry();
    expect(asked).toBe(1);

    // A fresh array with the same crop, as the next state reply carries.
    viewer.setPages(pages(true));
    await settle();
    expect(geometry()).toBe(asked);
    expect(invalidated).not.toHaveBeenCalled();
    expect((viewer as unknown as Placing).cropAt(0).left).toBe(GEOMETRY.left);

    // The control: a different box is asked about and redrawn.
    viewer.setPages([{ ...pages(true)[0]!, crop: [110, 150, 500, 650] }, pages(true)[1]!]);
    await settle();
    expect(geometry()).toBe(asked + 1);
    expect(invalidated).toHaveBeenCalledWith(0);
    viewer.destroy();
  });

  it("lands a file destination against the current crop and the displayed rectangle edge", async () => {
    const viewer = build();
    const edges = { left: 170, right: 220, bottom: 330, width: 600, height: 800 };
    await settle();
    viewer.goToFileDestination(0, 300, edges);
    expect(viewer.position.top).toBeCloseTo(294);
    viewer.setPages(pages(true));
    await settle();
    viewer.goToFileDestination(0, 300, edges);
    expect(viewer.position.top).toBeCloseTo(144);

    // The rectangle in crop space is [70,150,120,180] on a 400 by 500 page.
    for (const [turns, top] of [
      [1, 70],
      [2, 320],
      [3, 280],
    ] as const) {
      viewer.setPageTurns(0, turns);
      expect(viewer.fileDestinationTop(0, 300, edges)).toBe(top);
      viewer.goToFileDestination(0, 300, edges);
      const actual = viewer.offset;
      viewer.goToPage(0);
      expect((actual - viewer.offset) / viewer.currentZoom).toBeCloseTo(top - 6);
    }
    // No x coordinate to turn into a vertical position.
    expect(viewer.fileDestinationTop(0, 300)).toBeNull();
    viewer.destroy();
  });

  it("scrolls a rotated field into view at its displayed offset", async () => {
    const viewer = build();
    try {
      viewer.setPages(pages(false));
      await settle();
      viewer.setPageTurns(0, 1);
      viewer.setZoom(2);
      viewer.goToPage(0);
      const start = viewer.offset;
      viewer.showForm({ page: 0, display_rect: [400, 110, 450, 125] });
      expect((viewer.offset - start) / viewer.currentZoom).toBeCloseTo(394);
    } finally {
      viewer.destroy();
    }
  });

  it("clips a passage at the crop and clears the ring beyond its page", async () => {
    const viewer = build();
    try {
      viewer.setPages(pages(true));
      await settle();
      viewer.showRegion(0, [200, 600, 300, 650]);
      const inside = viewer.regionRingBox;
      expect(inside).not.toBeNull();
      viewer.showRegion(0, [200, 600, 300, 750]);
      expect(viewer.regionRingBox).toEqual(inside);
      viewer.showRegion(0, [200, 775, 300, 790]);
      expect(viewer.regionRingBox).toBeNull();
    } finally {
      viewer.destroy();
    }
  });

  it("scrolls a form field to where it is on the cropped page, as a region is", async () => {
    // A field's rectangle is the file's displayed one. Its raw top is the
    // crop's own top further down than the field is on the cropped page.
    const viewer = build();
    await settle();
    viewer.setPages(pages(true));
    await settle();
    const rect: [number, number, number, number] = [200, 600, 300, 620];
    viewer.showRegion(0, rect);
    const region = viewer.position;
    viewer.goToDestination(1, 0);
    viewer.showForm({ page: 0, display_rect: rect });
    expect(viewer.position).toEqual(region);
    // And the region is not at the raw top, so the equality says something.
    expect(region.top).toBeLessThan(rect[1] - 1);
    viewer.destroy();
  });

  it("marks a forward search's boxes on the file's page, wherever an edit moved it", async () => {
    const viewer = build();
    await settle();
    viewer.setPages(pages(false));
    await settle();
    const boxes = [{ x: 100, top: 200, width: 50, height: 10 }];

    viewer.showSourceBoxes(1, boxes);
    expect(viewer.sourceMarks?.page).toBe(1);

    // The file's first page deleted: its second page is now in slot 0, and the
    // boxes follow it there.
    viewer.setPages([pages(false)[1]!]);
    await settle();
    expect(viewer.sourceMarks?.page).toBe(0);
    viewer.showSourceBoxes(1, boxes);
    expect(viewer.sourceMarks?.page).toBe(0);
    // And a page the edit removed marks nothing, rather than the page that
    // took its slot.
    viewer.showSourceBoxes(0, boxes);
    expect(viewer.sourceMarks).toBeNull();
    viewer.destroy();
  });

  it("lands a forward search under the crop, as its boxes are painted", async () => {
    const viewer = build();
    await settle();
    viewer.setPages(pages(true));
    await settle();
    const box = { x: 200, top: 600, width: 50, height: 10 };
    viewer.showSourceBoxes(0, [box]);
    const landed = viewer.position;
    viewer.goToDestination(1, 0);
    // A region at the same rectangle, less the forward search's margin.
    viewer.showRegion(0, [box.x, box.top, box.x + box.width, box.top + box.height]);
    expect(landed.page).toBe(0);
    expect(landed.top).toBeLessThan(viewer.position.top);
    expect(landed.top).toBeLessThan(box.top - GEOMETRY.top);
    viewer.destroy();
  });
});

describe("a page edited away under a drag", () => {
  it("commits nothing, for a redaction or a box", async () => {
    const viewer = build();
    await settle();
    viewer.setPages(pages(false));
    await settle();

    viewer.armRedact();
    drag({ x: 120, y: 140 }, { x: 320, y: 340 }, false);
    expect(viewer.cropPreview).not.toBe(null);
    // The page the drag is on is deleted while the button is down; the page
    // after it moves into the slot the drag is measured against.
    viewer.setPages([pages(false)[1]!]);
    await settle();
    dom.root.dispatch("pointerup", { pointerId: 1, clientX: 320, clientY: 340 });
    expect(redacted).toEqual([]);
    expect(viewer.cropPreview).toBe(null);
    viewer.destroy();
  });

  it("forgets Back and Forward, which name slots the edit renumbered", async () => {
    const viewer = build();
    await settle();
    viewer.setPages(pages(false));
    await settle();
    viewer.goToDestination(1, 0);
    expect(viewer.historyDepths.back).toBe(1);
    viewer.setPages([pages(false)[1]!]);
    await settle();
    expect(viewer.historyDepths).toEqual({ back: 0, forward: 0 });
    viewer.destroy();
  });
});

describe("a crop's geometry answered after the viewer closed", () => {
  it("is dropped, and redraws nothing", async () => {
    let answer: (geometry: CropGeometry) => void = () => {};
    core.invoke.mockImplementation((command: string) =>
      command === "page_geometry"
        ? new Promise<CropGeometry>((resolve) => {
            answer = resolve;
          })
        : Promise.resolve(null),
    );
    const viewer = build();
    await settle();
    viewer.setPages(pages(true));
    await settle();
    const inner = viewer as unknown as { scroller: { invalidatePage(slot: number): void } };
    const invalidated = vi.spyOn(inner.scroller, "invalidatePage");
    viewer.destroy();
    answer(GEOMETRY);
    await settle();
    expect(invalidated).not.toHaveBeenCalled();
    expect((viewer as unknown as Placing).cropAt(0).left).toBe(0);
  });
});

describe("cropping by dragging", () => {
  it("reports nothing until the tool is armed", async () => {
    // The control for every test below. A viewer that reported a crop on any
    // drag would pass all of them, and this is the only assertion saying that
    // arming is what decides --- which matters more here than for a mark,
    // because a stray crop removes something the reader can see.
    const viewer = build();
    await settle();
    viewer.setPages(pages(false));
    await settle();

    drag({ x: 120, y: 140 }, { x: 320, y: 340 });

    expect(cropped).toEqual([]);
    expect(viewer.cropArmed).toBe(false);
    viewer.destroy();
  });

  it("is spent by one rectangle", async () => {
    const viewer = build();
    await settle();
    viewer.setPages(pages(false));
    await settle();

    viewer.armCrop();
    expect(viewer.cropArmed).toBe(true);
    drag({ x: 120, y: 140 }, { x: 320, y: 340 });
    expect(viewer.cropArmed).toBe(false);

    drag({ x: 130, y: 150 }, { x: 330, y: 350 });
    expect(cropped).toHaveLength(1);
    viewer.destroy();
  });

  it("is dropped by Escape mid-drag, without cropping", async () => {
    const viewer = build();
    await settle();
    viewer.setPages(pages(false));
    await settle();

    viewer.armCrop();
    drag({ x: 120, y: 140 }, { x: 320, y: 340 }, false);
    expect(viewer.cropPreview).not.toBe(null);

    escape();
    dom.root.dispatch("pointerup", { pointerId: 1, clientX: 320, clientY: 340 });

    expect(cropped).toEqual([]);
    expect(viewer.cropPreview).toBe(null);
    expect(viewer.cropArmed).toBe(false);
    viewer.destroy();
  });

  it("keeps the tool armed when the reader clicks instead of dragging", async () => {
    // A press that never moved is a reader who has not started, not a crop of
    // no size. Spending the tool here would cost them the command with nothing
    // on screen to say why --- `boxQuad`'s `MIN_BOX` is what decides.
    const viewer = build();
    await settle();
    viewer.setPages(pages(false));
    await settle();

    viewer.armCrop();
    drag({ x: 120, y: 140 }, { x: 121, y: 141 });

    expect(cropped).toEqual([]);
    expect(viewer.cropArmed).toBe(true);
    viewer.destroy();
  });

  it("reports the rectangle in the file's space and not the page's", async () => {
    // **The test this gesture exists to pass.** A crop is dragged out on the
    // page the reader can see, which on an already-cropped page is inset from
    // the file's own corner by `GEOMETRY.left`/`top` --- and the crop box the
    // model holds is absolute. Reporting the laid-out rectangle gives a crop
    // that walks further into the page every time it is used, which on an
    // uncropped page is indistinguishable from the right answer.
    //
    // **Read against the preview, which is a second observable of the same
    // gesture.** The preview comes off `cropDrawing` untouched and the report
    // goes through `fileRectOn`, so neither is derived from the other; comparing
    // them says the translation happened, and comparing the report against a
    // number written here would only say it equals a number written here.
    const viewer = build();
    await settle();
    viewer.setPages(pages(true));
    await settle();

    viewer.armCrop();
    drag({ x: 200, y: 100 }, { x: 500, y: 400 }, false);
    const preview = viewer.cropPreview;
    expect(preview).not.toBe(null);
    const laidLeft = Math.min(preview?.from.x ?? 0, preview?.to.x ?? 0);
    const laidTop = Math.min(preview?.from.y ?? 0, preview?.to.y ?? 0);
    const laidRight = Math.max(preview?.from.x ?? 0, preview?.to.x ?? 0);
    const laidBottom = Math.max(preview?.from.y ?? 0, preview?.to.y ?? 0);
    // **A precondition, asserted rather than assumed.** These client
    // coordinates are chosen so that the drag lands wholly inside the laid-out
    // page and `boxQuad`'s clamp does not fire --- a clamped corner would make
    // the comparison below about the clamp instead of about the translation.
    // Where the page sits on screen is the fake DOM's business and could move,
    // so this fails loudly and says which half went wrong rather than turning
    // the real assertion into a statement about clamping.
    expect(laidLeft).toBeGreaterThanOrEqual(0);
    expect(laidTop).toBeGreaterThanOrEqual(0);
    expect(laidRight).toBeLessThanOrEqual(GEOMETRY.width_pt);
    expect(laidBottom).toBeLessThanOrEqual(GEOMETRY.height_pt);
    dom.root.dispatch("pointerup", { pointerId: 1, clientX: 500, clientY: 400 });

    const onCropped = cropped.at(-1);
    expect(onCropped).toBeDefined();
    expect(onCropped?.rect[0]).toBeCloseTo(laidLeft + GEOMETRY.left, 5);
    expect(onCropped?.rect[1]).toBeCloseTo(laidTop + GEOMETRY.top, 5);
    // The control, and it is the defect rather than a restatement: the reported
    // corner must **not** be the one the reader dragged to on screen. Without it
    // both assertions above pass on a page whose crop happens to sit at the
    // origin, which is every page nobody has cropped.
    expect(onCropped?.rect[0]).not.toBeCloseTo(laidLeft, 5);
    expect(onCropped?.rect[1]).not.toBeCloseTo(laidTop, 5);
    viewer.destroy();
  });

  it("orders the corners whichever way the drag went", async () => {
    // Four drags between the same two points. A rectangle built by subtracting
    // in arrival order is inside out for three of them, and an inside-out crop
    // box is one the model refuses --- so a reader who drags up and to the left
    // gets an error rather than a crop.
    const viewer = build();
    await settle();
    viewer.setPages(pages(false));
    await settle();

    const pairs = [
      [
        { x: 120, y: 140 },
        { x: 320, y: 340 },
      ],
      [
        { x: 320, y: 340 },
        { x: 120, y: 140 },
      ],
      [
        { x: 320, y: 140 },
        { x: 120, y: 340 },
      ],
      [
        { x: 120, y: 340 },
        { x: 320, y: 140 },
      ],
    ];
    for (const pair of pairs) {
      viewer.armCrop();
      drag(pair[0] ?? { x: 0, y: 0 }, pair[1] ?? { x: 0, y: 0 });
    }

    expect(cropped).toHaveLength(4);
    const shapes = cropped.map((one) => [one.rect[2] - one.rect[0], one.rect[3] - one.rect[1]]);
    expect(shapes[0]?.[0]).toBeGreaterThan(0);
    expect(shapes[0]?.[1]).toBeGreaterThan(0);
    for (const shape of shapes) expect(shape).toEqual(shapes[0]);
    viewer.destroy();
  });

  it("puts the drawing tool away, and the drawing tool puts it away", async () => {
    // Both directions in one test, because either alone passes with the code
    // half right --- and a viewer with two tools armed has a press that has to
    // ask which was meant, which is the state the `erasing` flag already exists
    // to keep impossible.
    const viewer = build();
    await settle();

    viewer.armDraw("square");
    viewer.armCrop();
    expect(viewer.drawArmed).toBe(null);
    expect(viewer.cropArmed).toBe(true);

    viewer.armDraw("square");
    expect(viewer.cropArmed).toBe(false);
    expect(viewer.drawArmed).toBe("square");
    viewer.destroy();
  });
});

describe("the redaction tool shares the crop's drag and nothing else", () => {
  it("uses the release coordinates even when they differ from the last move", async () => {
    const viewer = build();
    viewer.setPages(pages(false));
    await settle();
    viewer.armRedact();
    drag({ x: 120, y: 140 }, { x: 220, y: 240 }, false);
    dom.root.dispatch("pointerup", { pointerId: 1, clientX: 320, clientY: 340 });
    drag({ x: 120, y: 140 }, { x: 320, y: 340 });
    expect(redacted).toHaveLength(2);
    expect(redacted[0]!.rect).toEqual(redacted[1]!.rect);
    viewer.destroy();
  });

  it("clips pending redactions to the owning page and restores them on uncrop", async () => {
    const viewer = build();
    viewer.setPages(pages(true));
    await settle();
    viewer.setZoom(0.75);
    viewer.setRedactions([
      { id: 8, page: pageId(1), area: [210, 640, 230, 660] },
      { id: 9, page: pageId(1), area: [210, 760, 230, 780] },
    ]);
    // Record vertical intersections with the current canvas clip. A missing
    // clip would draw the second region over the next page.
    const stack: number[] = [];
    let bottom = Infinity;
    let pathBottom = Infinity;
    const heights: number[] = [];
    const ctx = {
      save() {
        stack.push(bottom);
      },
      restore() {
        bottom = stack.pop()!;
      },
      beginPath() {
        pathBottom = Infinity;
      },
      rect(_x: number, y: number, _w: number, height: number) {
        pathBottom = y + height;
      },
      clip() {
        bottom = Math.min(bottom, pathBottom);
      },
      fillRect(_x: number, y: number, _w: number, height: number) {
        heights.push(Math.max(0, Math.min(y + height, bottom) - y));
      },
      strokeRect() {},
    } as unknown as CanvasRenderingContext2D;
    viewer["paintRedactions"](ctx, 1, [0, 1]);
    expect(heights).toEqual([7.5, 0]);
    const next = viewer["scroller"].pageOrigin(1);
    expect(viewer.redactionAt({ clientX: next.left + 85, clientY: next.top + 67 })).toBeNull();
    viewer.setPages(pages(false));
    await settle();
    viewer.setZoom(0.75);
    heights.length = 0;
    viewer["paintRedactions"](ctx, 1, [0, 1]);
    expect(heights).toEqual([15, 15]);
    viewer.destroy();
  });

  it("sends a dragged region to the redaction callback and not the crop's", async () => {
    // **The test the shared drag exists to pass.** One `PointerDrag` serves both
    // tools, so the only thing separating a crop from a redaction is which flag
    // was set when the pointer went down -- and getting that branch backwards
    // crops a page the reader asked to redact, with an undo they have to know
    // to reach for. Both lists are asserted, because either alone passes with
    // the branch inverted and the other callback missing.
    const viewer = build();
    await settle();
    viewer.setPages(pages(false));
    await settle();

    viewer.armRedact();
    expect(viewer.redactArmed).toBe(true);
    drag({ x: 120, y: 140 }, { x: 320, y: 340 });

    expect(cropped).toEqual([]);
    expect(redacted).toHaveLength(1);
    expect(redacted[0]?.page).toBe(1);
    viewer.destroy();
  });

  it("reports the region in the same space a crop is reported in", async () => {
    // Both gestures hand back the file's display rectangle, from the same clamp
    // -- so the two are compared against each other rather than against a
    // transcribed number. A redaction that came back in the laid-out page's
    // space would be inset by the crop on every cropped page, which is the
    // defect `reports the rectangle in the file's space` pins for the crop.
    const viewer = build();
    await settle();
    viewer.setPages(pages(true));
    await settle();

    viewer.armCrop();
    drag({ x: 120, y: 140 }, { x: 320, y: 340 });
    viewer.armRedact();
    drag({ x: 120, y: 140 }, { x: 320, y: 340 });

    expect(cropped).toHaveLength(1);
    expect(redacted).toHaveLength(1);
    expect(redacted[0]?.rect).toEqual(cropped[0]?.rect);
    // And the control: the number is not the laid-out one. Two callbacks
    // agreeing about an untranslated rectangle agree by construction.
    expect(redacted[0]?.rect[0]).toBeGreaterThan(0);
    viewer.destroy();
  });

  it("stays armed for the next region, like the eraser, until Escape", async () => {
    const viewer = build();
    await settle();
    viewer.setPages(pages(false));
    await settle();

    viewer.armRedact();
    drag({ x: 120, y: 140 }, { x: 320, y: 340 });
    expect(viewer.redactArmed).toBe(true);

    drag({ x: 130, y: 150 }, { x: 330, y: 350 });
    expect(redacted).toHaveLength(2);

    // Escape is the way out, and a drag after it marks nothing.
    escape();
    expect(viewer.redactArmed).toBe(false);
    drag({ x: 140, y: 160 }, { x: 340, y: 360 });
    expect(redacted).toHaveLength(2);
    viewer.destroy();
  });

  it("keeps a region that ends inside the next page at the first page's bottom", async () => {
    // A drag ending *past the document's end* cannot tell the two ways of
    // measuring the moving end apart; one ending a little way into the next
    // page can. Measured in that page's space, 30 points into it is 30 points
    // down the first, and the region silently becomes most of the first page
    // above where the drag started.
    const viewer = build();
    await settle();
    viewer.setPages(pages(false));
    await settle();

    const inner = viewer as unknown as {
      scroller: { pageOrigin(slot: number): { left: number; top: number } };
      zoom: number;
      scrollTop: number;
    };
    const on = (slot: number, x: number, y: number) => {
      const origin = inner.scroller.pageOrigin(slot);
      return { x: origin.left + x * inner.zoom, y: origin.top + y * inner.zoom - inner.scrollTop };
    };
    viewer.armRedact();
    drag(on(0, 100, 700), on(1, 300, 30));

    expect(redacted).toHaveLength(1);
    expect(redacted[0]?.page).toBe(1);
    const [, top, , bottom] = redacted[0]!.rect;
    // From where the drag began down to the page's own bottom edge.
    expect(Math.min(top, bottom)).toBeCloseTo(700, 3);
    expect(Math.max(top, bottom)).toBeCloseTo(800, 3);
    viewer.destroy();
  });

  it("is dropped by Escape mid-drag, marking nothing", async () => {
    const viewer = build();
    await settle();
    viewer.setPages(pages(false));
    await settle();

    viewer.armRedact();
    drag({ x: 120, y: 140 }, { x: 320, y: 340 }, false);
    expect(viewer.cropPreview).not.toBe(null);

    escape();
    dom.root.dispatch("pointerup", { pointerId: 1, clientX: 320, clientY: 340 });

    expect(redacted).toEqual([]);
    expect(viewer.redactArmed).toBe(false);
    viewer.destroy();
  });

  it("and the crop tool each put the other away", async () => {
    // Both directions, for the reason the drawing tool's own test gives: either
    // alone passes with the code half right, and a viewer with both armed has a
    // press that has to ask which was meant -- which for these two is the press
    // that either crops or destroys.
    const viewer = build();
    await settle();

    viewer.armCrop();
    viewer.armRedact();
    expect(viewer.cropArmed).toBe(false);
    expect(viewer.redactArmed).toBe(true);

    viewer.armCrop();
    expect(viewer.redactArmed).toBe(false);
    expect(viewer.cropArmed).toBe(true);

    // And the drawing tool clears it too, which is the third pair: `armDraw`
    // has to put away both of the region tools, not whichever one it was
    // written beside.
    viewer.armRedact();
    viewer.armDraw("square");
    expect(viewer.redactArmed).toBe(false);
    expect(viewer.drawArmed).toBe("square");
    viewer.destroy();
  });
});

describe("right-clicking a region a reader dragged out", () => {
  it("finds the region under the point the drag covered, and nothing outside it", async () => {
    // **The defect this pair was written for.** A dragged region was reachable
    // only from the review panel and from undo, because nothing hit-tested one
    // --- so a right-click on it fell through to the selection menu.
    //
    // The rectangle is the one the drag itself produced, fed straight back as
    // the model would report it, so this is a round trip rather than a
    // transcribed number: the drag reports in the file's display space and this
    // asserts that the hit test reads that same space.
    const viewer = build();
    await settle();
    viewer.setPages(pages(false));
    await settle();

    viewer.armRedact();
    drag({ x: 120, y: 140 }, { x: 320, y: 340 });
    const area = redacted[0]?.rect;
    expect(area).toBeDefined();
    viewer.setRedactions([
      { id: 77, page: pageId(1), area: area as [number, number, number, number] },
    ]);

    expect(viewer.redactionAt({ clientX: 220, clientY: 240 })).toBe(77);
    // The control, and the half that fails if the hit test answers the first
    // region whatever the point: a press well outside the dragged rectangle.
    expect(viewer.redactionAt({ clientX: 420, clientY: 440 })).toBeNull();
    viewer.destroy();
  });

  it("answers nothing when no region has been marked", async () => {
    // The empty case, which is what a right-click on ordinary paper hits. A hit
    // test that answered an id here would put the region menu on every page.
    const viewer = build();
    await settle();
    viewer.setPages(pages(false));
    await settle();

    expect(viewer.redactionAt({ clientX: 220, clientY: 240 })).toBeNull();
    viewer.destroy();
  });

  it("reads the crop, like every other rectangle on the page", async () => {
    // The differential this file exists for, one subsystem later: the region is
    // stated in the file's display space and the page is cropped, so a hit test
    // that skipped the translation would answer for a point 100 points to the
    // left and 150 above the one the reader pressed. Both directions, because
    // the miss alone passes on a hit test that answers null for everything.
    const viewer = build();
    await settle();
    viewer.setPages(pages(true));
    await settle();

    // In the cropped page's own points, because the crop refits the zoom.
    const inner = viewer as unknown as {
      scroller: { pageOrigin(slot: number): { left: number; top: number } };
      zoom: number;
      scrollTop: number;
    };
    const on = (x: number, y: number) => {
      const origin = inner.scroller.pageOrigin(0);
      return { x: origin.left + x * inner.zoom, y: origin.top + y * inner.zoom - inner.scrollTop };
    };
    viewer.armRedact();
    drag(on(-20, 20), on(150, 220));
    const area = redacted[0]?.rect;
    expect(area).toBeDefined();
    // The drag starts left of the crop and is clamped to it, so this lands on
    // the crop's own left edge --- and it is `GEOMETRY.left` rather than 0,
    // which is what says the rectangle is stated in the file's space rather
    // than in the cropped page's.
    expect(area?.[0]).toBe(GEOMETRY.left);
    viewer.setRedactions([
      { id: 5, page: pageId(1), area: area as [number, number, number, number] },
    ]);

    const inside = on(70, 90);
    const outside = on(250, 330);
    expect(viewer.redactionAt({ clientX: inside.x, clientY: inside.y })).toBe(5);
    expect(viewer.redactionAt({ clientX: outside.x, clientY: outside.y })).toBeNull();
    viewer.destroy();
  });

  it("holds the picked region until it is cleared or the model drops it", async () => {
    // The pick is what `edit.removeRedaction` reads --- there is no note box to
    // open --- so all three transitions are asserted. The last one is the
    // interesting one: a pick left pointing at a region that has been removed
    // would make the command act on nothing while claiming to be available.
    const viewer = build();
    await settle();
    viewer.setPages(pages(false));
    await settle();

    const region = {
      id: 9,
      page: pageId(1),
      area: [10, 10, 100, 100] as [number, number, number, number],
    };
    viewer.setRedactions([region]);
    expect(viewer.redactionPicked).toBe(-1);

    viewer.pickRedaction(9);
    expect(viewer.redactionPicked).toBe(9);

    // A state that still lists the region leaves the pick alone, which is the
    // control: clearing on every state would take the pick off whenever some
    // unrelated edit landed.
    viewer.setRedactions([region]);
    expect(viewer.redactionPicked).toBe(9);

    viewer.setRedactions([]);
    expect(viewer.redactionPicked).toBe(-1);
    viewer.destroy();
  });

  it("keeps a pick of region 0, which a truthiness test would lose", async () => {
    // Redaction ids come from the model and the first one can be 0. Written as
    // `if (id)` the pick would be dropped on exactly the region a reader in a
    // fresh document is most likely to right-click.
    const viewer = build();
    await settle();
    viewer.setPages(pages(false));
    await settle();

    viewer.setRedactions([{ id: 0, page: pageId(1), area: [10, 10, 100, 100] }]);
    viewer.pickRedaction(0);
    expect(viewer.redactionPicked).toBe(0);
    viewer.destroy();
  });
});

describe("a crop whose geometry lands after the pages have moved", () => {
  it("does not write the geometry into the slot the page has left", async () => {
    // A crop costs one round trip --- the model answers with the *box*, and the
    // displayed size and the offset inside the file's page can only be computed
    // by the backend --- so the walk that learns them awaits per page. What is
    // held across that await is a slot, and a slot belongs to whatever moves
    // into it: reorder the document while the geometry is in flight and the
    // cropped page's size is recorded against a page that was never cropped,
    // which lays that page out at the cropped page's dimensions.
    const geometries: ((at: CropGeometry) => void)[] = [];
    core.invoke.mockImplementation((command: string) =>
      command === "page_geometry"
        ? new Promise<CropGeometry>((resolve) => geometries.push(resolve))
        : Promise.resolve(null),
    );
    const viewer = new Viewer(dom.root as unknown as HTMLElement, {
      doc: 1,
      pageCount: 3,
      pages: [PAGE],
    });

    const one: PageView = { id: pageId(1), source: { baseline: 0 }, turns: 0 };
    const two: PageView = { id: pageId(2), source: { baseline: 1 }, turns: 0 };
    const three: PageView = {
      id: pageId(3),
      source: { baseline: 2 },
      turns: 0,
      crop: CROP,
    };
    viewer.setPages([one, two, three]);
    await settle();
    expect(geometries.length).toBe(1);

    // The cropped page moves to the front, so slot 2 now holds a page with no
    // crop and no known size.
    viewer.setPages([three, one, two]);
    await settle();
    expect(viewer.knowsPageSize(2)).toBe(false);

    geometries[0]?.(GEOMETRY);
    await settle();
    expect(viewer.knowsPageSize(2)).toBe(false);
    viewer.destroy();
  });
});

describe("placing a visible signature shares the crop's drag and nothing else", () => {
  /** Arms the placement and records what it answers, and when. */
  function arm(viewer: Viewer) {
    const answers: (Placed | null)[] = [];
    void viewer.armPlacement().then((placed) => answers.push(placed));
    return answers;
  }

  it("answers the dragged rectangle, in the space a crop is reported in, and crops nothing", async () => {
    // Compared against a crop of the same drag rather than a transcribed number,
    // for `reports the region in the same space`'s reason; on the cropped page,
    // so an untranslated rectangle would differ.
    const viewer = build();
    await settle();
    viewer.setPages(pages(true));
    await settle();

    viewer.armCrop();
    drag({ x: 120, y: 140 }, { x: 320, y: 340 });
    const answers = arm(viewer);
    expect(viewer.placeArmed).toBe(true);
    drag({ x: 120, y: 140 }, { x: 320, y: 340 });
    await settle();

    expect(answers).toEqual([{ page: 1, rect: cropped[0]?.rect }]);
    expect(cropped).toHaveLength(1);
    expect(redacted).toEqual([]);
    expect(viewer.placeArmed).toBe(false);
    expect(answers[0]?.rect[0]).toBeGreaterThan(0);
    viewer.destroy();
  });

  it("keeps waiting through a click, and answers nothing for Escape mid-drag", async () => {
    const viewer = build();
    await settle();
    viewer.setPages(pages(false));
    await settle();

    const answers = arm(viewer);
    drag({ x: 120, y: 140 }, { x: 121, y: 141 });
    await settle();
    expect(answers).toEqual([]);
    expect(viewer.placeArmed).toBe(true);

    drag({ x: 120, y: 140 }, { x: 320, y: 340 }, false);
    escape();
    dom.root.dispatch("pointerup", { pointerId: 1, clientX: 320, clientY: 340 });
    await settle();
    expect(answers).toEqual([null]);
    expect(cropped).toEqual([]);
    expect(viewer.placeArmed).toBe(false);
    viewer.destroy();
  });

  it("answers nothing when another tool takes the hand or the viewer goes", async () => {
    // A signing sequence waits on this with the document's task queue held, so
    // every way the tool can be taken away has to answer it. Three of them:
    // another tool, arming the placement again, and the viewer being destroyed.
    const viewer = build();
    await settle();

    const first = arm(viewer);
    viewer.armCrop();
    await settle();
    expect(first).toEqual([null]);

    const second = arm(viewer);
    const third = arm(viewer);
    await settle();
    expect(second).toEqual([null]);
    expect(third).toEqual([]);

    viewer.destroy();
    await settle();
    expect(third).toEqual([null]);
  });
});

describe("a region to copy or save shares the crop's drag and nothing else", () => {
  function arm(viewer: Viewer) {
    const answers: (Region | null)[] = [];
    void viewer.armRegion().then((region) => answers.push(region));
    return answers;
  }

  it("answers the dragged rectangle as the page is laid out, and what its tile is rendered from", async () => {
    // On an uncropped, unturned page the laid-out space is the file's, so the
    // region must be the rectangle a crop of the same drag reports.
    const viewer = build();
    await settle();
    viewer.setPages(pages(false));
    await settle();
    viewer.armCrop();
    drag({ x: 120, y: 140 }, { x: 320, y: 340 });

    const answers = arm(viewer);
    expect(viewer.regionArmed).toBe(true);
    drag({ x: 120, y: 140 }, { x: 320, y: 340 });
    await settle();

    const region = answers[0];
    expect(answers).toHaveLength(1);
    expect(
      region && [region.quad.left, region.quad.top, region.quad.right, region.quad.bottom],
    ).toEqual(cropped[0]?.rect);
    expect(region?.source).toEqual({ doc: 1, page: 0, turns: 0, crop: undefined, invert: false });
    expect(region?.pageNumber).toBe(1);
    expect(region?.screenScale).toBeGreaterThan(0);
    expect(cropped).toHaveLength(1);
    expect(viewer.regionArmed).toBe(false);
    viewer.destroy();
  });

  it("carries the page's crop, which the tile is rendered under, and keeps the region in the laid-out space", async () => {
    const viewer = build();
    await settle();
    viewer.setPages(pages(true));
    await settle();
    viewer.armCrop();
    drag({ x: 120, y: 140 }, { x: 320, y: 340 });
    const answers = arm(viewer);
    drag({ x: 120, y: 140 }, { x: 320, y: 340 });
    await settle();
    expect(answers[0]?.source.crop).toEqual(CROP);
    // The crop's rectangle is in the file's space, moved by the crop's corner;
    // the region's is not.
    expect(answers[0]?.quad.left).toBeLessThan(cropped[0]?.rect[0] ?? 0);
    viewer.destroy();
  });

  it("keeps waiting through a click, and answers nothing for Escape or another tool", async () => {
    const viewer = build();
    await settle();
    viewer.setPages(pages(false));
    await settle();

    const answers = arm(viewer);
    drag({ x: 120, y: 140 }, { x: 121, y: 141 });
    await settle();
    expect(answers).toEqual([]);
    expect(viewer.regionArmed).toBe(true);
    escape();
    await settle();
    expect(answers).toEqual([null]);

    const again = arm(viewer);
    viewer.armCrop();
    await settle();
    expect(again).toEqual([null]);
    expect(cropped).toEqual([]);
    viewer.destroy();
  });
});

describe("a crop on a long document whose other pages are still estimated", () => {
  it("keeps the reader on the cropped page, and the next drag on it", async () => {
    // A lazy open knows page 1's size and lays every other page out at the mean
    // of the known sizes. The crop's size is the second one known, so learning
    // it moves every estimated page, by tens of thousands of pixels on a long
    // document. On the second Mac on 2026-10-16 a region dragged just after
    // cropping the last page of text-heavy.pdf mapped to y 78,010 pt on a 492 pt
    // page and made nothing: the offset had been left where the old layout put
    // it.
    const count = 200;
    const last = count - 1;
    const viewer = new Viewer(dom.root as unknown as HTMLElement, {
      doc: 1,
      pageCount: count,
      pages: [PAGE],
    });
    await settle();
    viewer.goToEnd();
    await settle();
    expect(viewer.position.page).toBe(last);

    viewer.setPages(
      Array.from({ length: count }, (_, at): PageView => ({
        id: pageId(at + 1),
        source: { baseline: at },
        turns: 0,
        ...(at === last ? { crop: CROP } : {}),
      })),
    );
    await settle();
    expect(viewer.pageSizeOf(last)).toEqual({
      width_pt: GEOMETRY.width_pt,
      height_pt: GEOMETRY.height_pt,
    });
    expect(viewer.position.page).toBe(last);
    expect(viewer.offset).toBeLessThanOrEqual(viewer.maxOffset);

    // What the reader does next, and what the window check does.
    const answers: (Region | null)[] = [];
    void viewer.armRegion().then((region) => answers.push(region));
    drag({ x: 400, y: 300 }, { x: 460, y: 340 });
    await settle();
    expect(answers).toHaveLength(1);
    expect(answers[0]?.source.page).toBe(last);
    expect(answers[0]?.source.crop).toEqual(CROP);
    viewer.destroy();
  });

  it("keeps the reader on a cropped page in the middle, where the end cannot catch them", async () => {
    // The last page is the case the window check found, and the end of the
    // document clamps a lost offset back onto it. A page in the middle has no
    // such backstop: the reader stays on it only if the offset is put back.
    const count = 200;
    const middle = 100;
    const viewer = new Viewer(dom.root as unknown as HTMLElement, {
      doc: 1,
      pageCount: count,
      pages: [PAGE],
    });
    await settle();
    viewer.goToPage(middle);
    await settle();
    expect(viewer.position.page).toBe(middle);

    viewer.setPages(
      Array.from({ length: count }, (_, at): PageView => ({
        id: pageId(at + 1),
        source: { baseline: at },
        turns: 0,
        ...(at === middle ? { crop: CROP } : {}),
      })),
    );
    await settle();
    expect(viewer.pageSizeOf(middle).height_pt).toBe(GEOMETRY.height_pt);
    expect(viewer.position.page).toBe(middle);
    viewer.destroy();
  });
});
