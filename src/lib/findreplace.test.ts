/**
 * The find bar's half of find and replace: which matches go to the backend, how
 * the answer reads, and which match comes next, in the viewer that decides it.
 */

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { foundOn, matchFrom, placeAfter, replacedMessage, scopeAfter } from "./findreplace";
import { pageId } from "./pages";
import type { Match } from "./search";
import { installFakeDom, settle, type FakeDom } from "./testdom";
import type { PageText } from "./text";
import { Viewer } from "./viewer";

const core = vi.hoisted(() => ({ invoke: vi.fn() }));
const tiles = vi.hoisted(() => ({
  fetchTile: vi.fn(),
  cancelTile: vi.fn(),
  nextRequestId: vi.fn(),
}));

vi.mock("@tauri-apps/api/core", () => core);
vi.mock("./tiles", () => tiles);

const match = (page: number, start: number, end = start + 2, endPage?: number): Match => ({
  page,
  start,
  end,
  ...(endPage === undefined ? {} : { endPage }),
  before: "",
  hit: "",
  after: "",
});

describe("what is sent", () => {
  it("groups the matches by page id, in the search's order", () => {
    const ids = [pageId(7), pageId(3), undefined];
    const found = foundOn([match(1, 4), match(2, 0), match(0, 9, 1, 1), match(1, 8)], (slot) =>
      slot < ids.length ? ids[slot] : undefined,
    );
    expect(found).toEqual([
      {
        page: 3,
        hits: [
          { start: 4, end: 6, over: false },
          { start: 8, end: 10, over: false },
        ],
      },
      { page: 7, hits: [{ start: 9, end: 1, over: true }] },
    ]);
  });
});

describe("what the reader is told", () => {
  it("counts what was replaced, and what was not with each reason", () => {
    expect(replacedMessage({ replaced: 1, kept: [] })).toEqual({
      text: "1 match replaced.",
      whole: true,
    });
    const kept = [
      { count: 2, reason: "it runs over more than one line" },
      { count: 1, reason: "There is no room. Shorten the text." },
    ];
    expect(replacedMessage({ replaced: 3, kept })).toEqual({
      text:
        "3 matches replaced. 2 not replaced: it runs over more than one line. " +
        "1 not replaced: There is no room. Shorten the text.",
      whole: false,
    });
    expect(replacedMessage({ replaced: 0, kept: kept.slice(0, 1) }).text).toBe(
      "2 not replaced: it runs over more than one line.",
    );
  });
});

describe("which match comes next", () => {
  it("passes over the new words and what is before them, and comes round", () => {
    // A letter outside the basic plane is one character of the page's text.
    const from = placeAfter(match(1, 4), "a😀b");
    expect(from).toEqual({ page: 1, at: 7 });
    const found = [match(1, 0), match(1, 4), match(1, 7), match(2, 1)];
    expect(matchFrom(found, from, true)).toBe(2);
    expect(matchFrom(found.slice(0, 2), from, true)).toBe(-1);
    expect(matchFrom(found.slice(0, 2), from, false)).toBe(0);
    expect(matchFrom([], from, false)).toBe(-1);
    expect(matchFrom([match(0, 0)], from, true)).toBe(0);
  });

  it("keeps a selection's end on the words it ended with", () => {
    const scope = [
      { page: 0, from: 5, to: Infinity },
      { page: 1, from: 2, to: 20 },
    ];
    expect(scopeAfter(scope, [match(1, 4)], "longer")).toEqual([scope[0], { ...scope[1], to: 24 }]);
    expect(scopeAfter(scope, [match(0, 6)], "")).toEqual(scope);
    expect(scopeAfter(null, [match(0, 6)], "x")).toBeNull();
  });
});

/** A page of text as the backend extracts and searches it: `ab` is the query. */
function pageText(text: string): PageText {
  const codes = [...text].map((letter) => letter.codePointAt(0)!);
  return {
    codes,
    boxes: codes.flatMap((_, at) => [20 * at, 100, 20 * at + 20, 120]),
    width_pt: 600,
    height_pt: 800,
    quarter_turns: 0,
    extract_ms: 0,
  };
}

describe("the viewer after a replacement", () => {
  let dom: FakeDom;
  let texts: string[];

  beforeEach(() => {
    dom = installFakeDom();
    texts = ["ab ab ab", "ab"];
    core.invoke.mockImplementation(
      (
        command: string,
        args: { page: number; pages?: number[]; query: string; options: { bounds?: number[] } },
      ) => {
        if (command === "page_text") return Promise.resolve(pageText(texts[args.page]!));
        if (command === "page_geometry")
          return Promise.resolve({ width_pt: 600, height_pt: 800, left: 0, top: 0 });
        if (command !== "search_page") return Promise.resolve(null);
        const [first, ...more] = (args.pages ?? [args.page]).map((page) => ({
          page,
          chars: texts[page]!.length,
          problem: null,
          matches: [...texts[page]!.matchAll(new RegExp(args.query, "g"))]
            .map((hit) => match(page, hit.index, hit.index + args.query.length))
            .filter(
              (hit) =>
                hit.start >= (args.options.bounds?.[0] ?? 0) &&
                hit.end <= (args.options.bounds?.[1] ?? Infinity),
            ),
        }));
        return Promise.resolve({ ...first, more });
      },
    );
    tiles.fetchTile.mockRejectedValue(new Error("no tile"));
    let rid = 0;
    tiles.nextRequestId.mockImplementation(() => ++rid);
  });

  afterEach(() => {
    dom.restore();
    vi.clearAllMocks();
  });

  async function searching(): Promise<Viewer> {
    const viewer = new Viewer(dom.root as unknown as HTMLElement, {
      doc: 1,
      pageCount: 2,
      pages: [
        { width_pt: 600, height_pt: 800 },
        { width_pt: 600, height_pt: 800 },
      ],
    });
    await settle();
    viewer.setPages(
      [0, 1].map((at) => ({ id: pageId(at + 1), source: { baseline: at }, turns: 0 })),
    );
    await settle();
    viewer.search("ab");
    await viewer.searchDone();
    await settle();
    return viewer;
  }

  const current = (viewer: Viewer) => viewer.searchMatches[viewer.matchIndex];

  it("goes past the new words, page after page, and then comes round", async () => {
    const viewer = await searching();
    expect(viewer.searchMatches.length).toBe(4);
    viewer.nextMatch();
    await settle();
    expect(current(viewer)).toMatchObject({ page: 0, start: 3 });

    // The new words hold the query: neither they nor the match before are next.
    const replace = async (text: string, words: string) => {
      const at = current(viewer)!;
      texts[at.page] = text;
      viewer.searchPast(at, words);
      await viewer.searchDone();
      await settle();
    };
    await replace("ab abab ab", "abab");
    expect(viewer.searchMatches.length).toBe(5);
    expect(current(viewer)).toMatchObject({ page: 0, start: 8 });
    await replace("ab abab x", "x");
    expect(current(viewer)).toMatchObject({ page: 1, start: 0 });
    await replace("x", "x");
    expect(current(viewer)).toMatchObject({ page: 0, start: 0 });
  });

  const edit = { page: 0, revision: [1], operator: 3, original: "ab ab", replacement: "x x" };

  it.each(["x", "longer"])(
    "adjusts the scope for all replacements with %s and clears it on undo",
    async (words) => {
      const viewer = await searching();
      viewer.restoreSearch("ab", viewer.searchOptionsNow, [{ page: 0, from: 0, to: 5 }]);
      await viewer.searchDone();
      const hits = viewer.searchMatches;
      expect(hits.length).toBe(2);
      viewer.prepareReplacement(hits, words, 2);
      texts[0] = words + " " + words + " ab";
      viewer.setTextEdits([{ ...edit, replacement: words + " " + words }]);
      await viewer.searchDone();
      expect(viewer.searchScopeRanges).toEqual([{ page: 0, from: 0, to: 2 * words.length + 1 }]);
      expect(viewer.searchMatches).toEqual([]);
      viewer.setTextEdits([]);
      expect(viewer.searchScoped).toBe(false);
      expect(viewer.searchMatches).toEqual([]);
    },
  );

  it("consumes a no-op adjustment before the next edit", async () => {
    const viewer = await searching();
    viewer.restoreSearch("ab", viewer.searchOptionsNow, [{ page: 0, from: 0, to: 8 }]);
    await viewer.searchDone();
    viewer.prepareReplacement(viewer.searchMatches, "ab", 3);
    expect(viewer.setTextEdits([])).toBe(false);
    expect(viewer.searchScoped).toBe(true);
    viewer.setTextEdits([edit]);
    expect(viewer.searchScoped).toBe(false);
  });

  it("keeps a scoped search when another page changes", async () => {
    const viewer = await searching();
    viewer.restoreSearch("ab", viewer.searchOptionsNow, [{ page: 0, from: 0, to: 8 }]);
    viewer.setTextEdits([{ ...edit, page: 1 }]);
    expect(viewer.searchScoped).toBe(true);
  });

  it("drops stale ranges on another selected copy of the edited page", async () => {
    const viewer = await searching();
    viewer.setPages([1, 3].map((id) => ({ id: pageId(id), source: { baseline: 0 }, turns: 0 })));
    viewer.restoreSearch("ab", viewer.searchOptionsNow, [
      { page: 0, from: 3, to: Infinity },
      { page: 1, from: 0, to: 5 },
    ]);
    await viewer.searchDone();
    viewer.prepareReplacement([match(0, 3)], "x", 1);
    viewer.setTextEdits([edit]);
    expect(viewer.searchScoped).toBe(false);
  });

  it("drops the search on partial success instead of widening it", async () => {
    const viewer = await searching();
    viewer.restoreSearch("ab", viewer.searchOptionsNow, [{ page: 0, from: 0, to: 8 }]);
    await viewer.searchDone();
    expect(viewer.searchMatches.length).toBe(3);
    viewer.prepareReplacement(viewer.searchMatches, "x", 2);
    viewer.setTextEdits([edit]);
    await viewer.searchDone();
    expect(viewer.searchScoped).toBe(false);
    expect(viewer.searchMatches).toEqual([]);
  });

  it("continues on the second selected page before wrapping to skipped hits", async () => {
    const viewer = await searching();
    texts[1] = "ab ab";
    viewer.restoreSearch("ab", viewer.searchOptionsNow, [
      { page: 0, from: 0, to: Infinity },
      { page: 1, from: 0, to: 5 },
    ]);
    await viewer.searchDone();
    const hit = viewer.searchMatches.find((m) => m.page === 1)!;
    texts[1] = "xx ab";
    viewer.searchPast(hit, "xx");
    await viewer.searchDone();
    await settle();
    expect(current(viewer)).toMatchObject({ page: 1, start: 3 });
  });

  it("does not replace the results of a newer search", async () => {
    const viewer = await searching();
    viewer.search("ab");
    const earlier = viewer.searchDone();
    viewer.search("a");
    expect(await earlier).toBe(false);
    expect(await viewer.searchDone()).toBe(true);
  });

  it("starts an ordinary search at its first match again", async () => {
    const viewer = await searching();
    viewer.nextMatch();
    await settle();
    viewer.searchPast(current(viewer)!, "ab");
    await viewer.searchDone();
    viewer.search("ab");
    await viewer.searchDone();
    await settle();
    expect(viewer.matchIndex).toBe(0);
  });
});
