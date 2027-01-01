/**
 * Tests for the scroller's use of the retry wait, and for the geometry it
 * shares with the page strip.
 *
 * `backoff.test.ts` pins what the wait *is*. This pins that the scroller
 * actually consults it, which is a separate claim and the one that failed
 * before: `request()` runs on every frame and re-issues anything that is not
 * cached and not in flight, so a failure that records nothing is a tile
 * requested at display cadence --- and under the worker backend, a sandboxed
 * process forked and killed at display cadence --- for as long as the document
 * stays open. A test of the class alone cannot see that.
 *
 * The clock is passed in rather than waited for. `frame()` takes the reading it
 * should use, which is also the fix for a request coming due between two
 * separate readings, so a test can step 250 ms without spending 250 ms.
 */

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import {
  blankFill,
  displayedSize,
  Scroller,
  TIER1_WIDTH,
  type PageSize,
  type ScrollerOptions,
} from "./scroller";
import { pageId } from "./pages";
import { installFakeDom, settle, type FakeDom } from "./testdom";
// The real class, not a stand-in supplied by the mock factory above: it
// lives outside the mocked module precisely so `instanceof` means the same
// thing here as in production. `tiles.test.ts` owns the other half of the
// chain --- that a 410 is what produces one.
import { DocumentGone } from "./tilestatus";

const tiles = vi.hoisted(() => ({
  fetchTile: vi.fn(),
  cancelTile: vi.fn(),
  nextRequestId: vi.fn(),
}));

vi.mock("./tiles", () => tiles);

/** One page, one tile, no prefetch --- the smallest thing that requests. */
function options(): ScrollerOptions {
  return {
    doc: 1,
    pageCount: 1,
    pages: [{ width_pt: 600, height_pt: 800 }],
    zoom: 1,
    turns: 0,
    invert: false,
    layout: "viewport",
    // Larger than the page, so there is exactly one tier-2 tile to reason about
    // beside the tier-1 placeholder.
    tilePx: 4096,
    dpr: 1,
    viewport: { width: 900, height: 900 },
    prefetchScreens: 0,
    cacheTiles: 48,
    maxInFlight: 4,
    cancel: false,
  };
}

describe("Scroller retries", () => {
  let dom: FakeDom;
  let scroller: Scroller;
  let warn: ReturnType<typeof vi.spyOn>;

  beforeEach(() => {
    dom = installFakeDom();
    tiles.fetchTile.mockReset();
    tiles.cancelTile.mockReset();
    let rid = 0;
    tiles.nextRequestId.mockImplementation(() => ++rid);
    // Every request fails, which is the case the wait exists for.
    tiles.fetchTile.mockImplementation(() => Promise.reject(new Error("boom")));
    warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    scroller = new Scroller(dom.root as unknown as HTMLElement, options());
  });

  afterEach(() => {
    warn.mockRestore();
    dom.restore();
  });

  it("does not re-issue a failed request on the next frame", async () => {
    // The whole of it. Two requests go out --- the tier-1 placeholder and the
    // one tile --- both fail, and the very next frame must ask for neither.
    const t0 = performance.now();
    scroller.frame(0, t0);
    expect(tiles.fetchTile).toHaveBeenCalledTimes(2);

    await settle();
    scroller.frame(0, t0 + 1);
    scroller.frame(0, t0 + 2);
    expect(tiles.fetchTile).toHaveBeenCalledTimes(2);
  });

  it("re-issues once the wait has elapsed", async () => {
    // The control for the test above, and not a formality: a scroller that
    // recorded a failure and never cleared it would pass that test perfectly
    // while leaving a tile that failed once permanently blank.
    const t0 = performance.now();
    scroller.frame(0, t0);
    await settle();
    scroller.frame(0, t0 + 10_000);
    expect(tiles.fetchTile).toHaveBeenCalledTimes(4);
  });

  it("clears the reader's warning when both failed requests recover", async () => {
    const start = performance.now();
    scroller.frame(0, start);
    await settle();
    expect(scroller.unresolvedFailures).toBe(2);
    tiles.fetchTile.mockImplementation(async (req) => ({
      bitmap: { width: req.width, height: req.height, close() {} },
      bytes: 32,
      renderUs: 1,
      decodeMs: 1,
    }));
    scroller.frame(0, start + 10_000);
    await settle();
    expect(scroller.frame(0, start + 10_001)).toMatchObject({ any: 1, sharp: 1 });
    expect(scroller.unresolvedFailures).toBe(0);
    expect(scroller.stats.failed).toBe(2);
  });

  it("counts a failure rather than swallowing it", async () => {
    const t0 = performance.now();
    scroller.frame(0, t0);
    await settle();
    expect(scroller.stats.failed).toBe(2);
  });

  it("says why a tile failed once, not on every retry", async () => {
    // The reason `tiles.ts` builds is the same on every attempt, and the
    // attempts go on for as long as the document is open --- so a warning per
    // attempt is a console nobody reads, which is where this started.
    const t0 = performance.now();
    scroller.frame(0, t0);
    await settle();
    expect(warn).toHaveBeenCalledTimes(2);
    expect(String(warn.mock.calls[0]?.[0])).toContain("boom");

    scroller.frame(0, t0 + 10_000);
    await settle();
    expect(tiles.fetchTile).toHaveBeenCalledTimes(4);
    expect(warn).toHaveBeenCalledTimes(2);
  });

  it("asks for a wake against the frame's own clock reading", async () => {
    // A second reading here is the defect: an entry that came due between the
    // frame and this call is not issued by the frame and gets no wake either.
    // Asked with the frame's own reading, a request that failed during it is
    // always still in the future.
    const t0 = performance.now();
    scroller.frame(0, t0);
    await settle();
    const wait = scroller.nextRetryMs(t0);
    expect(wait).not.toBeNull();
    expect(wait).toBeGreaterThan(0);
  });

  it("wants no wake when nothing has failed", async () => {
    tiles.fetchTile.mockImplementation(() => Promise.resolve(null));
    const t0 = performance.now();
    scroller.frame(0, t0);
    await settle();
    expect(scroller.nextRetryMs(t0)).toBeNull();
  });

  it("gives a reader who changes the view a fresh attempt", async () => {
    // Backoff is dropped by a zoom, a rotation or an inversion and by nothing
    // on the frame path --- someone who has just asked for a different picture
    // is owed an immediate try rather than the tail of a wait they cannot see.
    const t0 = performance.now();
    scroller.frame(0, t0);
    await settle();
    scroller.setZoom(2);
    scroller.frame(0, t0 + 1);
    expect(tiles.fetchTile).toHaveBeenCalledTimes(4);
  });
});

describe("Scroller when the document's file is gone", () => {
  let dom: FakeDom;
  let scroller: Scroller;
  let warn: ReturnType<typeof vi.spyOn>;
  let gone: string[];

  beforeEach(() => {
    dom = installFakeDom();
    tiles.fetchTile.mockReset();
    tiles.cancelTile.mockReset();
    let rid = 0;
    tiles.nextRequestId.mockImplementation(() => ++rid);
    tiles.fetchTile.mockImplementation(() =>
      Promise.reject(new DocumentGone("this file changed on disk")),
    );
    warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    gone = [];
    scroller = new Scroller(dom.root as unknown as HTMLElement, {
      ...options(),
      onGone: (message) => gone.push(message),
    });
  });

  afterEach(() => {
    warn.mockRestore();
    dom.restore();
  });

  it("stops asking altogether rather than backing off", async () => {
    // The distinction this whole mechanism exists for, and the reason the
    // ordinary backoff is not good enough: a wait *schedules a retry*, and every
    // retry of a vanished document is another refusal for as long as the reader
    // leaves the window open. The control is the neighbouring suite, where the
    // same two tiles do come back after 10 s.
    const t0 = performance.now();
    scroller.frame(0, t0);
    expect(tiles.fetchTile).toHaveBeenCalledTimes(2);

    await settle();
    scroller.frame(0, t0 + 10_000);
    scroller.frame(0, t0 + 100_000);
    await settle();
    expect(tiles.fetchTile).toHaveBeenCalledTimes(2);
  });

  it("wants no wake, because there is nothing to wake for", async () => {
    // A scroller that latched but still asked for a timer would wake the window
    // forever to do nothing --- which no coverage of the request count can see.
    const t0 = performance.now();
    scroller.frame(0, t0);
    await settle();
    expect(scroller.nextRetryMs(t0)).toBeNull();
  });

  it("reports once, however many tiles were in flight", async () => {
    // Two tiles fail here, and they are one piece of news: the file is gone. A
    // report per tile is a stack of identical messages at whatever the document
    // had outstanding, which on a real page is a dozen.
    const t0 = performance.now();
    scroller.frame(0, t0);
    await settle();
    expect(tiles.fetchTile).toHaveBeenCalledTimes(2);
    expect(gone).toEqual(["this file changed on disk"]);
  });

  it("says nothing to the console, having said it to the reader", async () => {
    // The per-tile warning is for a failure nobody is told about. This one is
    // reported to the window, so the same text in the console is noise --- and
    // it is the ordinary-failure path's warning, which would mean the latch had
    // not been taken.
    const t0 = performance.now();
    scroller.frame(0, t0);
    await settle();
    expect(warn).not.toHaveBeenCalled();
  });

  it("keeps what is already painted", async () => {
    // Not politeness. Those tiles are the last true picture of the document
    // there will be, and a scroller that cleared on the way to reporting would
    // replace something correct with a blank page.
    const t0 = performance.now();
    tiles.fetchTile.mockImplementationOnce(() => Promise.resolve(null));
    scroller.frame(0, t0);
    await settle();
    expect(scroller.stats.failed).toBeGreaterThan(0);
    expect(dom.root.children.length).toBeGreaterThan(0);
  });
});

describe("Scroller teardown", () => {
  let dom: FakeDom;
  let scroller: Scroller;

  /** A tile reply whose bitmap says whether anyone released it. */
  function delivery() {
    const bitmap = { close: vi.fn(), width: 64, height: 64 };
    return {
      bitmap: bitmap as unknown as ImageBitmap,
      close: bitmap.close,
      result: {
        bitmap: bitmap as unknown as ImageBitmap,
        bytes: 1,
        renderUs: 1,
        decodeMs: 1,
      },
    };
  }

  beforeEach(() => {
    dom = installFakeDom();
    tiles.fetchTile.mockReset();
    tiles.cancelTile.mockReset();
    let rid = 0;
    tiles.nextRequestId.mockImplementation(() => ++rid);
    scroller = new Scroller(dom.root as unknown as HTMLElement, options());
  });

  afterEach(() => {
    dom.restore();
  });

  it("releases a tile that lands after it was destroyed", async () => {
    // Withdrawal races the renderer: `destroy` cancels everything outstanding,
    // but a tile that had already finished still arrives, and the queue it used
    // to be pushed onto is drained by a frame loop that no longer runs. An
    // `ImageBitmap` is GPU-backed and freed only by `close`, so a continuation
    // that returned early here would leak exactly as much as one that queued it.
    const late: Array<(value: unknown) => void> = [];
    tiles.fetchTile.mockImplementation(() => new Promise((resolve) => late.push(resolve)));

    scroller.frame(0, performance.now());
    // Both of them, because the two arrivals are separate call sites --- the
    // tier-1 placeholder and the tier-2 tile --- and guarding one is what a
    // half-done fix looks like. Which goes first is not worth depending on.
    expect(late).toHaveLength(2);

    const arrivals = [delivery(), delivery()];
    scroller.destroy();
    // The control for the assertions below: nothing has released these *yet*,
    // so a `close` afterwards is the delivery's doing, not the teardown's.
    for (const arrival of arrivals) expect(arrival.close).not.toHaveBeenCalled();

    late[0]?.(arrivals[0]!.result);
    late[1]?.(arrivals[1]!.result);
    await settle();
    for (const arrival of arrivals) expect(arrival.close).toHaveBeenCalledTimes(1);
  });

  it("still keeps a tile that lands while it is alive", async () => {
    // The control for the test above, and not a formality: a scroller that
    // closed every arrival would pass that one perfectly while drawing nothing.
    const late: Array<(value: unknown) => void> = [];
    tiles.fetchTile.mockImplementation(() => new Promise((resolve) => late.push(resolve)));

    scroller.frame(0, performance.now());
    const tile = delivery();
    late[0]?.(tile.result);
    await settle();

    expect(tile.close).not.toHaveBeenCalled();
    expect(scroller.stats.bytes).toBe(1);
  });
});

/**
 * The three page sizes `testdata/mixed.pdf` is built from, in points.
 *
 * The same three, and for the same reasons its generator gives: A3 landscape
 * differs from A4 on the width axis **only**, so a failure there is the tile
 * grid and cannot be an offset; A5 is shorter, which is the axis that moves
 * every later page. A property with one value present is the same as none.
 */
const A4 = { width_pt: 595, height_pt: 842 };
const A3_LANDSCAPE = { width_pt: 1191, height_pt: 842 };
const A5 = { width_pt: 420, height_pt: 595 };

/** A tile request as the scroller issued it. */
interface Issued {
  page: number;
  scale: number;
  x: number;
  width: number;
}

/**
 * The tier-2 requests issued so far, in order.
 *
 * Tier-1 placeholders are filtered out by their scale: they are rendered to a
 * fixed 150 px, so their scale is `150 / width_pt` and never the view's own.
 * Counting them here would make "how many columns was this page asked for in"
 * answer a different question on every page size.
 */
function issuedTiles(zoom = 1): Issued[] {
  return tiles.fetchTile.mock.calls
    .map((call) => call[0] as Issued)
    .filter((request) => request.scale === zoom);
}

/** The device-pixel column the requests for a page reach, and how many. */
function reach(page: number): { right: number; columns: number } {
  const forPage = issuedTiles().filter((request) => request.page === page);
  return {
    right: Math.max(0, ...forPage.map((r) => r.x + r.width)),
    columns: new Set(forPage.map((r) => r.x)).size,
  };
}

describe("Scroller geometry on a mixed-size document", () => {
  let dom: FakeDom;

  /** Options laying out `pages` with every page of a `count`-page document. */
  function mixed(pages: [PageSize, ...PageSize[]], count = pages.length): ScrollerOptions {
    return {
      ...options(),
      pageCount: count,
      pages,
      // Small enough that the widest page needs three columns and the narrowest
      // two: a tile larger than every page cannot tell one grid from another.
      tilePx: 512,
      // Tall and wide enough to hold the whole document, so every page is in the
      // band and the assertions below are about the layout rather than about
      // which pages happened to be on screen.
      viewport: { width: 1400, height: 4000 },
      maxInFlight: 64,
    };
  }

  beforeEach(() => {
    dom = installFakeDom();
    tiles.fetchTile.mockReset();
    tiles.cancelTile.mockReset();
    let rid = 0;
    tiles.nextRequestId.mockImplementation(() => ++rid);
    tiles.fetchTile.mockImplementation(() => Promise.resolve(null));
  });

  afterEach(() => {
    dom.restore();
  });

  it("accumulates each page's own height into the next page's offset", () => {
    // The four-page shape of the fixture: A4, A3 landscape (same height), A5
    // (shorter), A4 again. The last one is what makes this discriminate --- a
    // layout that multiplies page 1's height by the index agrees about the first
    // three offsets in a document whose first three pages are 842 points tall.
    const scroller = new Scroller(
      dom.root as unknown as HTMLElement,
      mixed([A4, A3_LANDSCAPE, A5, A4]),
    );

    // Read rather than asserted: `PAGE_GAP` is the scroller's own constant and
    // nothing outside it should be pinning the number. What is pinned is that
    // the *same* gap separates every pair, and that the heights between them are
    // each page's own.
    const gap = scroller.pageTopOf(1) - A4.height_pt;
    expect(gap).toBeGreaterThan(0);

    expect(scroller.pageTopOf(0)).toBe(0);
    expect(scroller.pageTopOf(2)).toBe(2 * (A4.height_pt + gap));
    expect(scroller.pageTopOf(3)).toBe(2 * (A4.height_pt + gap) + A5.height_pt + gap);
    expect(scroller.documentHeight).toBe(scroller.pageTopOf(3) + A4.height_pt);
  });

  it("asks for an oversized page as far as its own right edge", () => {
    // The half the offsets cannot see, and the one that loses content: the tile
    // grid comes from the page's width, so a page laid out at page 1's width is
    // never *asked for* past it and is drawn cropped, with no error anywhere.
    const scroller = new Scroller(dom.root as unknown as HTMLElement, mixed([A4, A3_LANDSCAPE]));
    scroller.frame(0, performance.now());

    // The control first, and it is the half that says the reach is a property of
    // the page rather than of the document: page 1 must *not* be asked for past
    // its own edge either.
    expect(reach(0)).toEqual({ right: A4.width_pt, columns: 2 });
    expect(reach(1)).toEqual({ right: A3_LANDSCAPE.width_pt, columns: 3 });
  });

  it("lays an unknown page out at the mean of the sizes it knows", () => {
    // A lazy open carries page 1 alone, so this is the state every document
    // starts in. One known size makes the mean page 1's size, which is what
    // section 4 relies on: page sizes within a document are overwhelmingly
    // uniform, so the estimate is usually exact immediately.
    const scroller = new Scroller(dom.root as unknown as HTMLElement, mixed([A4], 3));
    expect(scroller.knowsPageSize(1)).toBe(false);
    expect(scroller.pageSize(1)).toEqual(A4);

    expect(scroller.notePageSize(1, A3_LANDSCAPE)).toBe(true);
    expect(scroller.knowsPageSize(1)).toBe(true);
    // And the estimate for what is *still* unknown follows what has been seen,
    // rather than staying pinned to page 1 for the life of the document.
    expect(scroller.pageSize(2).width_pt).toBe((A4.width_pt + A3_LANDSCAPE.width_pt) / 2);
  });

  it("reports no change when a learned size is the one already assumed", () => {
    // The control for the test above, and the case that matters for cost: every
    // page of every uniform document arrives here, and a scroller that relaid
    // out and threw its tiles away each time would repaint the screen once per
    // page on a document being read straight through.
    const scroller = new Scroller(dom.root as unknown as HTMLElement, mixed([A4], 3));
    const height = scroller.documentHeight;
    expect(scroller.notePageSize(1, { ...A4 })).toBe(false);
    expect(scroller.notePageSize(1, { ...A4 })).toBe(false);
    expect(scroller.documentHeight).toBe(height);
  });

  it("drops a tile rendered before its page was corrected, and keeps its neighbour's", async () => {
    const late: Array<(value: unknown) => void> = [];
    tiles.fetchTile.mockImplementation(() => new Promise((resolve) => late.push(resolve)));
    const scroller = new Scroller(dom.root as unknown as HTMLElement, mixed([A4], 2));
    scroller.frame(0, performance.now());

    // Which resolver belongs to which page, taken from the requests themselves.
    // A withdrawal cannot reach a render that has already finished, so this is
    // the race the epoch exists for and the tile has to arrive to exercise it.
    const calls = tiles.fetchTile.mock.calls.map((call) => call[0] as Issued);
    const stale = calls.findIndex((r) => r.page === 1 && r.scale === 1);
    const neighbour = calls.findIndex((r) => r.page === 0 && r.scale === 1);
    expect(stale).toBeGreaterThanOrEqual(0);
    expect(neighbour).toBeGreaterThanOrEqual(0);

    expect(scroller.notePageSize(1, A3_LANDSCAPE)).toBe(true);

    const bitmapFor = () => {
      const bitmap = { close: vi.fn(), width: 64, height: 64 };
      return {
        close: bitmap.close,
        result: {
          bitmap: bitmap as unknown as ImageBitmap,
          bytes: 1,
          renderUs: 1,
          decodeMs: 1,
        },
      };
    };
    const dropped = bitmapFor();
    const kept = bitmapFor();
    late[stale]?.(dropped.result);
    late[neighbour]?.(kept.result);
    await settle();
    scroller.frame(0, performance.now());

    expect(dropped.close).toHaveBeenCalledTimes(1);
    // The control, and not a formality: a scroller that closed every arrival
    // would pass the line above perfectly while drawing nothing at all.
    expect(kept.close).not.toHaveBeenCalled();
    // Counted as neither delivered nor discarded --- nothing about the scroll
    // invalidated it, so reporting it as a superseded tile would be a queue
    // failure that did not happen.
    expect(scroller.stats.discarded).toBe(0);
  });

  it("asks for the corrected page again, at its new width", async () => {
    const scroller = new Scroller(dom.root as unknown as HTMLElement, mixed([A4], 2));
    scroller.frame(0, performance.now());
    expect(reach(1)).toEqual({ right: A4.width_pt, columns: 2 });

    scroller.notePageSize(1, A3_LANDSCAPE);
    // Waited for on purpose. A withdrawal is a request to stop rather than proof
    // of having stopped, so the entries stay in flight until their replies land
    // and `request` will not issue a duplicate for one that is still on its way
    // --- a frame taken here would see the one genuinely new column and nothing
    // else, and report that as the whole answer.
    await settle();
    tiles.fetchTile.mockClear();
    scroller.frame(0, performance.now());
    expect(reach(1)).toEqual({ right: A3_LANDSCAPE.width_pt, columns: 3 });
  });

  it("lays the document out once for a screenful of learnt sizes", () => {
    // The viewer learns sizes on the frame path --- every visible page's text
    // carries its dimensions --- so the frames after a lazily opened document
    // correct a screenful of pages at once. One call each ran a whole-document
    // geometry pass and a relayout apiece, and every one of them but the last
    // was undone before anything reached the screen.
    const scroller = new Scroller(dom.root as unknown as HTMLElement, mixed([A4], 4));
    const inner = scroller as unknown as { computeGeometry(): void };
    const real = inner.computeGeometry.bind(scroller);
    let passes = 0;
    inner.computeGeometry = (): void => {
      passes++;
      real();
    };

    expect(
      scroller.notePageSizes([
        { page: 1, size: A3_LANDSCAPE },
        { page: 2, size: A5 },
        { page: 3, size: A3_LANDSCAPE },
      ]),
    ).toBe(true);
    expect(passes).toBe(1);

    // The control: the sizes actually landed, so the count above is about one
    // pass doing the work of three rather than about a call that did nothing.
    expect(scroller.pageTopOf(2) - scroller.pageTopOf(1)).toBeGreaterThan(A5.height_pt);
    expect(scroller.knowsPageSize(3)).toBe(true);
  });

  it("asks for no sharp tile while the zoom is still moving", async () => {
    // A trackpad pinch is a wheel event per frame and a window drag a resize per
    // frame, and each one is a new scale: the tiles on screen are dropped, a
    // screenful is asked for at the new zoom, and next frame all of it is
    // withdrawn for a scale the reader has already left. What reaches the
    // renderer is `maxInFlight` tiles a frame, none of which is ever drawn.
    const scroller = new Scroller(dom.root as unknown as HTMLElement, mixed([A4], 4));
    const now = performance.now();
    scroller.frame(0, now);
    await settle();
    // The control, and it is what says the fixture asks for tiles at all.
    expect(tiles.fetchTile).toHaveBeenCalled();

    tiles.fetchTile.mockClear();
    scroller.setZoom(1.4, 100);
    scroller.frame(0, now + 10);
    scroller.frame(0, now + 20);
    scroller.frame(0, now + 30);
    await settle();
    expect(
      tiles.fetchTile.mock.calls.filter(
        (call) => (call[0] as { width: number }).width > TIER1_WIDTH,
      ),
    ).toEqual([]);

    // And asked for once it has been still. The settle is a moment rather than
    // a flag precisely so that this is the *last* scale rather than the first.
    tiles.fetchTile.mockClear();
    scroller.frame(0, now + 200);
    await settle();
    // Named as tier 2 rather than "anything was asked for": placeholders are
    // asked for throughout the settle, so a bare call count here is satisfied by
    // a settle that never ends.
    expect(
      tiles.fetchTile.mock.calls.filter(
        (call) => (call[0] as { width: number }).width > TIER1_WIDTH,
      ).length,
    ).toBeGreaterThan(0);
  });

  it("requests a complete worker-sized placeholder for a long narrow sheet", () => {
    const size = { width_pt: 50, height_pt: 10000 };
    const scroller = new Scroller(dom.root as unknown as HTMLElement, mixed([size]));
    scroller.frame(0, performance.now());
    const preview = tiles.fetchTile.mock.calls
      .map((call) => call[0])
      .find((request) => request.scale < 1);
    expect(preview).toBeDefined();
    expect(preview.width).toBe(Math.round(size.width_pt * preview.scale));
    expect(preview.height).toBe(Math.round(size.height_pt * preview.scale));
    expect(preview.width * preview.height * 4).toBeLessThanOrEqual(16 * 1024 * 1024);
    scroller.destroy();
  });

  it("still asks for placeholders during the settle", async () => {
    // What makes the wait invisible rather than blank. A tier-1 bitmap is
    // rendered at a fixed width and stretched by CSS, so it survives every
    // scale the gesture passes through --- and it is the picture the reader
    // watches move. Holding it back too would leave the page grey for the
    // length of the gesture.
    const scroller = new Scroller(dom.root as unknown as HTMLElement, mixed([A4], 4));
    const now = performance.now();
    scroller.setZoom(1.4, 100);
    scroller.frame(0, now);
    await settle();
    expect(
      tiles.fetchTile.mock.calls.filter(
        (call) => (call[0] as { width: number }).width === TIER1_WIDTH,
      ).length,
    ).toBeGreaterThan(0);
  });

  it("wakes the loop when the settle ends, with nothing else outstanding", () => {
    // `nextRetryMs` is what the viewer arms a timeout on as it goes idle. A
    // settle that ended with nothing backed off would leave the page on its
    // placeholder until the reader touched something else --- the same
    // permanently unsharpened square the backoff wake exists to prevent, by a
    // second route.
    const scroller = new Scroller(dom.root as unknown as HTMLElement, mixed([A4], 4));
    expect(scroller.nextRetryMs(performance.now())).toBeNull();
    scroller.setZoom(1.4, 100);
    // Read after the settle was armed, not before it: the deadline is set from
    // the clock inside `setZoom`, so a reference taken earlier makes the answer
    // the settle *plus* however long the two lines took.
    const wait = scroller.nextRetryMs(performance.now());
    expect(wait).not.toBeNull();
    expect(wait ?? 0).toBeGreaterThan(0);
    expect(wait ?? 0).toBeLessThanOrEqual(100);
  });

  it("does not lay the document out when every size is one it already had", () => {
    // The early return `notePageSize` has, kept across the batch: `learnGeometry`
    // skips a page whose size is known, but the model re-supplies page 1's on
    // every open and a batch of nothing must not relay the document out.
    const scroller = new Scroller(dom.root as unknown as HTMLElement, mixed([A4], 4));
    const inner = scroller as unknown as { computeGeometry(): void };
    const real = inner.computeGeometry.bind(scroller);
    let passes = 0;
    inner.computeGeometry = (): void => {
      passes++;
      real();
    };

    expect(scroller.notePageSizes([{ page: 0, size: A4 }])).toBe(false);
    expect(passes).toBe(0);
  });
});

/**
 * A page turned by an *edit*, which is one page rather than the whole view.
 *
 * The assertions that matter are the negative ones. Every statement about the
 * page that was turned --- its box, its tiles, the turn it reports --- is also
 * true of a defect that turned the view instead, so what separates the two is a
 * neighbour that must not have moved and a `turns` option that must not have.
 */
describe("Scroller horizontal pan", () => {
  let dom: FakeDom;

  /** A4 beside an A3 landscape, in a window narrower than the A3. */
  function narrow(): ScrollerOptions {
    return {
      ...options(),
      pageCount: 2,
      pages: [A4, A3_LANDSCAPE],
      tilePx: 512,
      // Wider than the A4 and narrower than the A3, which is the whole point:
      // one page fits and one does not, so the two are placed by different
      // branches of `pageLeftCss` and a pan has to move both the same way.
      viewport: { width: 800, height: 4000 },
      maxInFlight: 64,
    };
  }

  beforeEach(() => {
    dom = installFakeDom();
    tiles.fetchTile.mockReset();
    tiles.cancelTile.mockReset();
    let rid = 0;
    tiles.nextRequestId.mockImplementation(() => ++rid);
    tiles.fetchTile.mockImplementation(() => Promise.resolve(null));
  });

  afterEach(() => {
    dom.restore();
  });

  function build(opts: ScrollerOptions): Scroller {
    return new Scroller(dom.root as unknown as HTMLElement, opts);
  }

  it("has nothing to pan while every page fits, and the widest page sets the bound", () => {
    // The control first, and it is the case a reader is in at every fit zoom:
    // a window wider than the widest page has no right-hand side to reach.
    const fits = build({ ...narrow(), viewport: { width: 1400, height: 4000 } });
    expect(fits.maxPan).toBe(0);

    // And the A3 sets the bound, not the A4 that happens to be page one. A
    // bound taken from the page in view would be zero here and would grow as
    // the reader scrolled, moving the pages sideways under a gesture that had
    // not moved.
    const overflows = build(narrow());
    expect(overflows.maxPan).toBe(A3_LANDSCAPE.width_pt - 800);
  });

  it("moves every page by the same amount, whatever its width", () => {
    const scroller = build(narrow());
    const before = [0, 1].map((page) => scroller.pageOrigin(page).left);
    // The two pages start in different places, or this test could not tell a
    // document-level offset from a per-page one.
    expect(before[0]).not.toBe(before[1]);

    expect(scroller.setPan(60)).toBe(true);
    expect(scroller.pan).toBe(60);
    expect(scroller.pageOrigin(0).left).toBe((before[0] ?? 0) - 60);
    expect(scroller.pageOrigin(1).left).toBe((before[1] ?? 0) - 60);
  });

  it("clamps a pan to the bound at each end", () => {
    const scroller = build(narrow());
    const bound = scroller.maxPan;

    scroller.setPan(bound + 500);
    expect(scroller.pan).toBe(bound);
    scroller.setPan(-500);
    expect(scroller.pan).toBe(0);

    // The control: a pan inside the bound is not clamped, so the two
    // assertions above are about the ends rather than about a `pan` that
    // answers a constant.
    scroller.setPan(bound / 2);
    expect(scroller.pan).toBe(bound / 2);
  });

  it("parks at the left edge for a pan that is not a number", () => {
    const scroller = build(narrow());
    const home = scroller.pageOrigin(1).left;

    scroller.setPan(Number.NaN);
    expect(scroller.pan).toBe(0);
    expect(scroller.pageOrigin(1).left).toBe(home);

    // The control, and it is what says the assertion above is about `NaN`
    // rather than about a `setPan` that never moves anything: a finite pan
    // does move the page, and to a number.
    scroller.setPan(40);
    expect(Number.isFinite(scroller.pageOrigin(1).left)).toBe(true);
    expect(scroller.pageOrigin(1).left).toBe(home - 40);
  });

  it("reports whether the applied pan actually moved", () => {
    const scroller = build(narrow());
    expect(scroller.setPan(30)).toBe(true);
    // Already there.
    expect(scroller.setPan(30)).toBe(false);
    // Past the bound, twice: the first moves to the bound, the second is the
    // one a drag makes on every move after it runs out of page. That second
    // `false` is what lets the viewer skip a frame it does not need.
    expect(scroller.setPan(scroller.maxPan + 1)).toBe(true);
    expect(scroller.setPan(scroller.maxPan + 999)).toBe(false);
  });

  it("keeps a pan the zoom made unreachable, and gives it back", () => {
    // The deliberate consequence of clamping where the pan is *read* rather
    // than where it is written, and it is pinned because an implementation
    // that clamped on the way in would pass every other test in this block.
    const scroller = build(narrow());
    const bound = scroller.maxPan;
    scroller.setPan(bound);
    expect(scroller.pan).toBe(bound);

    // Zoomed out until the A3 fits: there is nothing to pan, and the pages sit
    // where they would if the reader had never panned.
    scroller.setZoom(0.5);
    expect(scroller.maxPan).toBe(0);
    expect(scroller.pan).toBe(0);

    // And back. The reader returns to the part of the page they were looking
    // at rather than to its left edge.
    scroller.setZoom(1);
    expect(scroller.pan).toBe(bound);
  });
});

describe("Scroller page turns", () => {
  let dom: FakeDom;
  let scroller: Scroller;

  /** Two portrait pages, so a turn on one is visible against the other. */
  function twoPages(): ScrollerOptions {
    return {
      ...options(),
      pageCount: 2,
      pages: [
        { width_pt: 600, height_pt: 800 },
        { width_pt: 600, height_pt: 800 },
      ],
    };
  }

  beforeEach(() => {
    dom = installFakeDom();
    tiles.fetchTile.mockReset();
    tiles.cancelTile.mockReset();
    let rid = 0;
    tiles.nextRequestId.mockImplementation(() => ++rid);
    tiles.fetchTile.mockImplementation(() => new Promise(() => {}));
    scroller = new Scroller(dom.root as unknown as HTMLElement, twoPages());
  });

  afterEach(() => {
    dom.restore();
  });

  it("reports no turn on a document nobody has edited", () => {
    expect(scroller.pageExtraTurns(0)).toBe(0);
    expect(scroller.pageExtraTurns(1)).toBe(0);
  });

  it("lays the turned page out sideways and leaves its neighbour alone", () => {
    const otherBefore = scroller.pageBoxCssOf(1);
    const turnedBefore = scroller.pageBoxCssOf(0);

    scroller.setPageTurns(0, 1);

    const turned = scroller.pageBoxCssOf(0);
    expect(turned.width / turned.height).toBeCloseTo(turnedBefore.height / turnedBefore.width, 3);
    expect(scroller.pageBoxCssOf(1)).toEqual(otherBefore);
  });

  it("normalises the turn, so a negative one is three quarters clockwise", () => {
    scroller.setPageTurns(0, -1);
    expect(scroller.pageExtraTurns(0)).toBe(3);
    scroller.setPageTurns(0, 5);
    expect(scroller.pageExtraTurns(0)).toBe(1);
  });

  it("asks the renderer for the page's turn composed with the view's", () => {
    scroller.setTurns(1);
    scroller.setPageTurns(1, 1);
    tiles.fetchTile.mockClear();
    scroller.frame(0, performance.now());

    const turns = new Map<number, number>();
    for (const [request] of tiles.fetchTile.mock.calls) {
      turns.set(request.page, request.turns);
    }
    // Page 0 carries the view's turn alone; page 1 carries both, reduced. A
    // request that sent five quarter-turns would be refused by the server
    // rather than reduced there, which is why this is normalised here.
    expect(turns.get(0)).toBe(1);
    expect(turns.get(1)).toBe(2);
  });

  it("does not touch the view's own rotation", () => {
    // The control for every assertion above: a `setPageTurns` implemented by
    // rotating the view would satisfy all of them on a one-page document, and
    // this is what it could not satisfy.
    const before = twoPages().turns;
    scroller.setPageTurns(0, 2);
    tiles.fetchTile.mockClear();
    scroller.frame(0, performance.now());
    const forOther = tiles.fetchTile.mock.calls
      .map(([request]) => request)
      .filter((request: { page: number }) => request.page === 1);
    expect(forOther.length).toBeGreaterThan(0);
    for (const request of forOther) expect(request.turns).toBe(before);
  });

  it("discards a page's pixels even when its box does not move", async () => {
    // A half turn leaves the box exactly as it was, so a geometry comparison
    // sees nothing move --- and the page is upside down. Written without this,
    // an implementation that let `applySizes` decide what to invalidate would
    // leave the old pixels on screen at 180 degrees and pass every other test
    // in this block.
    //
    // The tiles have to have *landed* first, which is the whole precondition:
    // a request still in flight is not re-issued while it is outstanding, so a
    // version of this that turned the page mid-flight would see no new request
    // and read as a defect in the invalidation rather than in the fixture.
    const closes: Array<() => void> = [];
    tiles.fetchTile.mockImplementation(() => {
      const bitmap = { close: vi.fn(), width: 64, height: 64 };
      closes.push(bitmap.close);
      return Promise.resolve({
        bitmap,
        bytes: 1,
        renderUs: 1,
        decodeMs: 1,
      });
    });
    scroller.frame(0, performance.now());
    await Promise.resolve();
    await Promise.resolve();
    scroller.frame(0, performance.now());
    const landed = closes.length;
    expect(landed).toBeGreaterThan(0);

    const boxBefore = scroller.pageBoxCssOf(0);
    tiles.fetchTile.mockClear();

    scroller.setPageTurns(0, 2);
    scroller.frame(0, performance.now());

    expect(scroller.pageBoxCssOf(0)).toEqual(boxBefore);
    const asked = tiles.fetchTile.mock.calls
      .map(([request]) => request)
      .filter((request: { page: number }) => request.page === 0);
    expect(asked.length).toBeGreaterThan(0);
    for (const request of asked) expect(request.turns).toBe(2);
  });

  it("ignores a page that is not in the document", () => {
    expect(scroller.setPageTurns(-1, 1)).toBe(false);
    expect(scroller.setPageTurns(2, 1)).toBe(false);
    expect(scroller.pageExtraTurns(0)).toBe(0);
  });

  it("ignores a turn a page already has", () => {
    scroller.setPageTurns(0, 1);
    expect(scroller.setPageTurns(0, 1)).toBe(false);
  });
});

describe("Scroller when the page order changes", () => {
  let dom: FakeDom;
  let scroller: Scroller;

  /** Three pages of different heights, so a size carried to the wrong slot shows. */
  function threePages(): ScrollerOptions {
    return {
      ...options(),
      pageCount: 3,
      pages: [
        { width_pt: 600, height_pt: 800 },
        { width_pt: 600, height_pt: 400 },
        { width_pt: 600, height_pt: 1200 },
      ],
      order: [
        { id: pageId(1), source: { baseline: 0 }, turns: 0 },
        { id: pageId(2), source: { baseline: 1 }, turns: 0 },
        { id: pageId(3), source: { baseline: 2 }, turns: 0 },
      ],
    };
  }

  beforeEach(() => {
    dom = installFakeDom();
    tiles.fetchTile.mockReset();
    tiles.cancelTile.mockReset();
    let rid = 0;
    tiles.nextRequestId.mockImplementation(() => ++rid);
    tiles.fetchTile.mockImplementation(() => new Promise(() => {}));
    scroller = new Scroller(dom.root as unknown as HTMLElement, threePages());
  });

  afterEach(() => {
    dom.restore();
  });

  it("asks for the page of the file a slot draws, not for the slot", () => {
    // The whole reason the order is here. Slot 1 draws page 2 of the file once
    // page 2 is deleted, and a request naming the slot asks for a picture of the
    // wrong page --- which looks like a rendering defect, not a bookkeeping one.
    scroller.setPages([
      { id: pageId(1), source: { baseline: 0 }, turns: 0 },
      { id: pageId(3), source: { baseline: 2 }, turns: 0 },
    ]);
    tiles.fetchTile.mockClear();
    scroller.frame(0, performance.now());

    const asked = tiles.fetchTile.mock.calls
      .map(([request]) => request as { page: number })
      .map((request) => request.page);
    expect(asked.length).toBeGreaterThan(0);
    expect(asked).not.toContain(1);
    expect(new Set(asked)).toEqual(new Set([0, 2]));
  });

  it("asks the other file's handle for a page inserted from it", () => {
    // Page 5 of document 40 in slot 1, between two of the opened file's. The
    // number 5 is on no other slot, so every request naming it is this page's:
    // there are two of them --- the placeholder and the tile, which are two
    // separate request paths --- and each has to name the other file. A page
    // number shared with a baseline page would let one path ask the opened
    // document and hide behind the other's correct request.
    scroller.setPages([
      { id: pageId(1), source: { baseline: 0 }, turns: 0 },
      {
        id: pageId(4),
        source: { imported: { source: 1, page: 5 } },
        turns: 0,
        from: 40,
      },
      { id: pageId(2), source: { baseline: 1 }, turns: 0 },
    ]);
    tiles.fetchTile.mockClear();
    scroller.frame(0, performance.now());

    const asked = tiles.fetchTile.mock.calls.map(
      ([request]) => request as { doc: number; page: number },
    );
    const forImported = asked.filter((request) => request.page === 5);
    expect(forImported.length, "the placeholder and the tile").toBeGreaterThanOrEqual(2);
    expect(forImported.every((request) => request.doc === 40)).toBe(true);
    expect(
      asked.filter((request) => request.doc === 40).every((r) => r.page === 5),
      "only the imported page is asked of the other file",
    ).toBe(true);
    expect(asked).toContainEqual(expect.objectContaining({ doc: 1, page: 0 }));
  });

  it("continues rendering imported pages after the primary file is lost", async () => {
    tiles.fetchTile.mockImplementation(({ doc }) =>
      doc === 1 ? Promise.reject(new DocumentGone("primary file changed")) : new Promise(() => {}),
    );
    scroller.frame(0, performance.now());
    await settle();
    expect(scroller.tileSource(0)).toBeUndefined();

    scroller.setPages([
      { id: pageId(4), source: { imported: { source: 1, page: 5 } }, turns: 0, from: 40 },
      { id: pageId(1), source: { baseline: 0 }, turns: 0 },
    ]);
    tiles.fetchTile.mockClear();
    scroller.frame(0, performance.now());
    const sources = tiles.fetchTile.mock.calls.map(([request]) => request.doc);
    expect(sources).toEqual([40, 40]); // placeholder and full-resolution tile
    expect(scroller.tileSource(0)).toMatchObject({ doc: 40, page: 5 });
    expect(scroller.tileSource(1)).toBeUndefined();
  });

  it("asks for nothing for an imported page nobody joined to its handle", () => {
    // `withSources` not having run is a defect upstream, and the answer to it
    // is no picture rather than page 0 of the opened file in its place.
    scroller.setPages([{ id: pageId(4), source: { imported: { source: 1, page: 0 } }, turns: 0 }]);
    tiles.fetchTile.mockClear();
    scroller.frame(0, performance.now());
    expect(tiles.fetchTile).not.toHaveBeenCalled();
  });

  it("carries a learned size to wherever the page moved to", () => {
    // Sizes belong to the page, not to the position. Carried by slot instead,
    // every page below the gap is laid out at the size of the page that used to
    // be there --- invisible on a document whose pages are all the same size,
    // which is why this fixture's are not.
    const tallBefore = scroller.pageBoxCssOf(2);
    scroller.setPages([
      { id: pageId(1), source: { baseline: 0 }, turns: 0 },
      { id: pageId(3), source: { baseline: 2 }, turns: 0 },
    ]);

    const moved = scroller.pageBoxCssOf(1);
    expect(moved.height).toBeCloseTo(tallBefore.height, 5);
    expect(scroller.knowsPageSize(1)).toBe(true);
  });

  it("counts an inserted blank sheet as fully painted without a tile request", () => {
    scroller.setPages([
      { id: pageId(12), source: { blank: { width: 300, height: 500 } }, turns: 0 },
    ]);
    expect(scroller.frame(0)).toMatchObject({ any: 1, sharp: 1 });
    expect(tiles.fetchTile).not.toHaveBeenCalled();
  });

  it("bounds first-frame previews and spends the budget inside the viewport", () => {
    const short = { width_pt: 200, height_pt: 50 };
    const view = new Scroller(dom.root as unknown as HTMLElement, {
      ...options(),
      pageCount: 30,
      pages: [short, ...Array.from({ length: 29 }, () => short)],
      viewport: { width: 300, height: 400 },
      prefetchScreens: 2,
      maxInFlight: 4,
    });
    const top = view.pageTopOf(10);
    view.frame(top);
    expect(view.outstanding).toBe(4);
    for (const [req] of tiles.fetchTile.mock.calls) {
      expect(view.pageTopOf(req.page)).toBeLessThan(top + 400);
      expect(view.pageTopOf(req.page) + 50).toBeGreaterThan(top);
    }
    view.destroy();
  });

  it("fills a page tpdf made rather than leaving the surround through it", () => {
    // The fake DOM's `getContext` answers `null`, so no `paint*` method runs
    // unless a test supplies a context, as "Scroller painting" below does. The
    // decision is a function and this is what tests it. What it does not prove
    // is that the painter uses the answer.
    const made = {
      id: pageId(9),
      source: { blank: { width: 300, height: 500 } },
      turns: 0,
    };
    const ofFile = { id: pageId(1), source: { baseline: 0 }, turns: 0 };

    expect(blankFill(made, false)).toBe("#ffffff");
    expect(blankFill(made, true)).toBe("#000000");
    // The two that must answer `null`, and they are different cases: a page of
    // the file draws itself from tiles, and a slot that is not there has nothing
    // to draw at all. A fill for either would paint over a page still loading,
    // which is how a reader tells a page that is coming from one that is here.
    expect(blankFill(ofFile, false)).toBeNull();
    expect(blankFill(undefined, false)).toBeNull();
  });

  it("lays a page tpdf made out at the size the reply carried", () => {
    // The only size that ever arrives this way: every other one is learned from
    // a render, and nothing renders a made page. Without this it would sit at
    // the running estimate --- the mean of the other pages --- for ever, and the
    // estimate here is deliberately none of the three fixture heights.
    scroller.setPages([
      { id: pageId(1), source: { baseline: 0 }, turns: 0 },
      { id: pageId(9), source: { blank: { width: 300, height: 500 } }, turns: 0 },
      { id: pageId(2), source: { baseline: 1 }, turns: 0 },
    ]);

    expect(scroller.knowsPageSize(1)).toBe(true);
    expect(scroller.pageSize(1)).toEqual({ width_pt: 300, height_pt: 500 });
    // The control: the pages either side kept the sizes they were learned with,
    // so this is about the made page rather than about every size being
    // replaced.
    expect(scroller.pageSize(0)).toEqual({ width_pt: 600, height_pt: 800 });
    expect(scroller.pageSize(2)).toEqual({ width_pt: 600, height_pt: 400 });
  });

  it("carries a page's own turn with it", () => {
    scroller.setPageTurns(2, 1);
    scroller.setPages([
      { id: pageId(1), source: { baseline: 0 }, turns: 0 },
      { id: pageId(3), source: { baseline: 2 }, turns: 1 },
    ]);
    expect(scroller.pageExtraTurns(1)).toBe(1);
    expect(scroller.pageExtraTurns(0)).toBe(0);
  });

  it("drops a tile that was rendering when the order changed", async () => {
    // Including one for a page that did **not** move, which is the half a check
    // of the deleted page cannot see. A render already finished when the order
    // changed still arrives; a withdrawal cannot reach it, and the slot it was
    // requested for may now hold another page.
    const late: Array<(value: unknown) => void> = [];
    tiles.fetchTile.mockImplementation(() => new Promise((resolve) => late.push(resolve)));
    const held = new Scroller(dom.root as unknown as HTMLElement, threePages());
    held.frame(0, performance.now());

    const issued = tiles.fetchTile.mock.calls.map(
      ([request]) => request as { page: number; scale: number },
    );
    const unmoved = issued.findIndex((request) => request.page === 0 && request.scale === 1);
    expect(unmoved).toBeGreaterThanOrEqual(0);

    held.setPages([
      { id: pageId(1), source: { baseline: 0 }, turns: 0 },
      { id: pageId(3), source: { baseline: 2 }, turns: 0 },
    ]);

    const bitmap = { close: vi.fn(), width: 64, height: 64 };
    late[unmoved]?.({
      bitmap: bitmap as unknown as ImageBitmap,
      bytes: 1,
      renderUs: 1,
      decodeMs: 1,
    });
    await settle();
    held.frame(0, performance.now());
    expect(bitmap.close).toHaveBeenCalled();
    held.destroy();
  });

  it("keeps a tile that arrives while the order is unchanged", async () => {
    // The control, and it is what makes the test above able to fail: a scroller
    // that closed every arrival would pass that one perfectly while drawing
    // nothing at all.
    const late: Array<(value: unknown) => void> = [];
    tiles.fetchTile.mockImplementation(() => new Promise((resolve) => late.push(resolve)));
    const held = new Scroller(dom.root as unknown as HTMLElement, threePages());
    held.frame(0, performance.now());

    const issued = tiles.fetchTile.mock.calls.map(
      ([request]) => request as { page: number; scale: number },
    );
    const first = issued.findIndex((request) => request.page === 0 && request.scale === 1);
    expect(first).toBeGreaterThanOrEqual(0);

    const bitmap = { close: vi.fn(), width: 64, height: 64 };
    late[first]?.({
      bitmap: bitmap as unknown as ImageBitmap,
      bytes: 1,
      renderUs: 1,
      decodeMs: 1,
    });
    await settle();
    held.frame(0, performance.now());
    expect(bitmap.close).not.toHaveBeenCalled();
    held.destroy();
  });

  it("reports a document that got shorter", () => {
    const before = scroller.documentHeight;
    scroller.setPages([
      { id: pageId(1), source: { baseline: 0 }, turns: 0 },
      { id: pageId(3), source: { baseline: 2 }, turns: 0 },
    ]);
    expect(scroller.documentHeight).toBeLessThan(before);
    expect(scroller.pageBoxCssOf(2)).toEqual({ width: 0, height: 0 });
  });
});

describe("displayedSize", () => {
  const portrait = { width_pt: 612, height_pt: 792 };
  const landscape = { width_pt: 792, height_pt: 612 };

  it("leaves an upright page alone", () => {
    expect(displayedSize(portrait, 0)).toEqual(portrait);
  });

  it("swaps the axes on a quarter turn", () => {
    expect(displayedSize(portrait, 1)).toEqual(landscape);
    expect(displayedSize(portrait, 3)).toEqual(landscape);
  });

  it("leaves the axes alone on a half turn", () => {
    // The control: a defect that swapped on every non-zero rotation passes the
    // test above and fails here.
    expect(displayedSize(portrait, 2)).toEqual(portrait);
    expect(displayedSize(portrait, 4)).toEqual(portrait);
  });

  it("normalises a negative turn", () => {
    // `rotateBy(-1)` reaches here. Worth stating what this does *not* pin:
    // dropping one of the two `% 4` reductions passes every test here, because
    // JavaScript's remainder keeps the sign and a parity test is unmoved by it
    // --- the mutation is an identity, not a surviving defect. What these three
    // catch is a swap keyed on the turn's value rather than its parity, which
    // is the form the arithmetic actually invites.
    expect(displayedSize(portrait, -1)).toEqual(landscape);
    expect(displayedSize(portrait, -2)).toEqual(portrait);
    expect(displayedSize(portrait, -3)).toEqual(landscape);
  });
});

describe("Scroller painting", () => {
  it("keeps every page on whole device pixels at any scroll offset", async () => {
    const dom = installFakeDom();
    let rid = 0;
    tiles.nextRequestId.mockImplementation(() => ++rid);
    tiles.fetchTile.mockImplementation((req: { width: number; height: number }) =>
      Promise.resolve({
        bitmap: { width: req.width, height: req.height, close() {} },
        bytes: 4,
        renderUs: 1,
        decodeMs: 1,
      }),
    );
    // At this scale, and in a window this wide, neither the gap between two pages
    // nor the left edge is a whole number of pixels.
    const dpr = 1.1;
    const scroller = new Scroller(dom.root as unknown as HTMLElement, {
      ...options(),
      pageCount: 3,
      pages: [1, 2, 3].map(() => ({ width_pt: 300.3, height_pt: 200.3 })) as [PageSize],
      dpr,
      maxInFlight: 20,
      // Lower than the document, or nothing scrolls, yet with all pages in view.
      viewport: { width: 901, height: 500 },
    });
    scroller.setPages([
      { id: pageId(1), source: { baseline: 0 }, turns: 0 },
      { id: pageId(9), source: { blank: { width: 300.3, height: 200.3 } }, turns: 0 },
      { id: pageId(2), source: { baseline: 1 }, turns: 0 },
    ]);
    // The fake DOM has no 2D context, so the painter needs one to run at all.
    let drawn: { x: number; y: number }[] = [];
    const at = (x: number, y: number): void => void drawn.push({ x, y });
    Object.assign(scroller, {
      surfaceCtx: {
        fillRect: at,
        drawImage: (_image: unknown, x: number, y: number) => at(x, y),
      },
    });
    for (let round = 0; round < 5; round++) {
      scroller.frame(0);
      await settle();
    }
    const paint = (scrollTop: number): { x: number; y: number }[] => {
      drawn = [];
      scroller.frame(scrollTop);
      return drawn.slice(1); // without the surround
    };

    const still = paint(0);
    // Placeholder and tile of two pages, and the fill of the blank one.
    expect(still).toHaveLength(5);
    for (const scrollTop of [0.3, 33.333, 50.7, 101.1]) {
      const moved = paint(scrollTop);
      for (const { x, y } of moved) expect([x % 1, Math.abs(y % 1)]).toEqual([0, 0]);
      // All pages move together: a gap that changed by a pixel while scrolling
      // would make the page below it jump.
      const steps = moved.map(({ y }, i) => (still[i]?.y ?? NaN) - y);
      expect(new Set(steps)).toEqual(new Set([Math.round(scrollTop * dpr)]));
    }
    scroller.destroy();
    dom.restore();
  });
});
