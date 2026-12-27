/**
 * The page after the screen's scale factor changed: a window moved to another
 * monitor, or the system setting changed with a document open.
 *
 * The tiles asked for are the evidence, because the resolution of the page is
 * decided there. `scripts/scale_check.py` compares the drawn pixels.
 */

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { Spread } from "./scroller";
import { installFakeDom, settle, type FakeDom, type FakeElement } from "./testdom";
import type { TileRequest } from "./tiles";
import { Viewer } from "./viewer";

const core = vi.hoisted(() => ({ invoke: vi.fn() }));
const tiles = vi.hoisted(() => ({
  fetchTile: vi.fn(),
  cancelTile: vi.fn(),
  nextRequestId: vi.fn(),
}));

vi.mock("@tauri-apps/api/core", () => core);
vi.mock("./tiles", () => tiles);

const PAGES = 400;
const PAGED: Spread = { columns: 1, coverAlone: false, rightToLeft: false, continuous: false };

let dom: FakeDom;
let viewer: Viewer;

beforeEach(() => {
  dom = installFakeDom();
  core.invoke.mockResolvedValue(null);
  let rid = 0;
  tiles.nextRequestId.mockImplementation(() => ++rid);
  tiles.fetchTile.mockImplementation((req: TileRequest) =>
    Promise.resolve({
      bitmap: { width: req.width, height: req.height, close() {} },
      bytes: 4,
      renderUs: 1,
      decodeMs: 1,
    }),
  );
  viewer = new Viewer(dom.root as unknown as HTMLElement, {
    doc: 1,
    pageCount: PAGES,
    // A height that rounds differently at each factor, so that offsets far down
    // the document move when it changes.
    pages: Array.from({ length: PAGES }, () => ({ width_pt: 300.3, height_pt: 400.3 })) as [
      { width_pt: number; height_pt: number },
    ],
  });
  viewer.setZoomFixed(1);
});

afterEach(() => {
  viewer.destroy();
  dom.restore();
  vi.clearAllMocks();
});

async function draw(): Promise<void> {
  for (let round = 0; round < 12; round++) {
    dom.runFrames();
    await settle();
  }
}

/** The scales of the sharp tiles asked for since the last look. */
function scales(): number[] {
  // A placeholder is one small image of the whole page, at a scale below 1.
  const asked = tiles.fetchTile.mock.calls.map(([req]) => (req as TileRequest).scale);
  tiles.fetchTile.mockClear();
  return [...new Set(asked)].filter((scale) => scale >= 1);
}

/** The page and overlay canvases: device pixels and size on screen. */
function canvases(): { width: number; height: number; style: string }[] {
  const found: FakeElement[] = [];
  const walk = (node: FakeElement): void => {
    if (node.tagName === "canvas") found.push(node);
    node.children.forEach(walk);
  };
  walk(dom.root);
  return found.map((node) => {
    const canvas = node as unknown as HTMLCanvasElement;
    return { width: canvas.width, height: canvas.height, style: canvas.style.height };
  });
}

/** Where a page has its top in the window, in CSS pixels. */
function topOf(page: number): number {
  return viewer.screenPoint(page, 0, 0).y;
}

describe("a change of the screen's scale factor", () => {
  it("asks for the page's tiles at the new factor, in both directions", async () => {
    await draw();
    expect(scales()).toEqual([1]);
    for (const scale of [1.25, 1.5, 2, 1.5, 1.25, 1]) {
      dom.setScreenScale(scale);
      await draw();
      expect(scales()).toEqual([scale]);
    }
  });

  it("gives the page and the overlay the same device pixels", () => {
    dom.setScreenScale(2);
    const [page, overlay] = canvases();
    expect(canvases()).toHaveLength(2);
    expect(page).toMatchObject({ height: 1400, style: "700px" });
    expect(overlay).toEqual(page);
  });

  it("keeps the zoom and what is in the middle of the window", async () => {
    viewer.goToDestination(PAGES - 10, 40);
    await draw();
    const { page, top } = viewer.position;
    const y = topOf(page);
    expect(page).toBe(PAGES - 10);
    expect(top).toBeGreaterThan(10);
    for (const scale of [1.25, 1.5, 2, 1]) {
      dom.setScreenScale(scale);
      expect(viewer.position.page).toBe(page);
      expect(topOf(page)).toBeCloseTo(y, 6);
      expect(viewer.screenPoint(page, 0, 100).y - topOf(page)).toBeCloseTo(100, 6);
    }
  });

  it("stays on its row with one row at a time", async () => {
    viewer.setSpread(PAGED);
    viewer.goToPage(200);
    await draw();
    const { page } = viewer.position;
    const y = topOf(page);
    dom.setScreenScale(1.5);
    expect(viewer.position.page).toBe(page);
    expect(topOf(page)).toBeCloseTo(y, 6);
  });

  it("is not followed by a viewer that was closed", () => {
    expect(dom.scaleListeners()).toBe(1);
    viewer.destroy();
    expect(dom.scaleListeners()).toBe(0);
  });
});
