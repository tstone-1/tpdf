/**
 * Tests for the third state: a page whose text is present and meaningless.
 *
 * `search.test.ts` next door is pure and stays that way --- `vi.mock` is hoisted
 * to the whole file, so mocking the backend there would put a mock under tests
 * that are about option comparison and nothing else. `textcache.test.ts` split
 * for the same reason and says so.
 *
 * What is pinned here is the distinction that costs the most to get wrong.
 * `encoding.rs` reports three outcomes per page and the frontend must collapse
 * them to two:
 *
 *   guessing > 0   the document declares no character mapping   -> tell the reader
 *   truncated      nobody could tell                            -> say nothing
 *   neither        the document states what its glyphs mean     -> say nothing
 *
 * Folding `truncated` in with `guessing` is the tempting mistake --- both are
 * "not known to be fine" --- and it puts a warning on every encrypted document,
 * which `lopdf` cannot paginate at all. That is a false alarm on a file the
 * reader can search perfectly well, and it was caught here by mutation rather
 * than by reasoning: the whole-suite pass survived that change until this file
 * existed.
 */

import { beforeEach, describe, expect, it, vi } from "vitest";

const core = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => core);

const { Search } = await import("./search");
const { filePage } = await import("./pages");

/** One page's mapping verdict, as `encoding::PageMapping` serialises. */
function mapping(guessing: number, truncated = false) {
  return { composite: 1, guessing, truncated };
}

/** A reply for `search_page` that finds nothing on a page that has text. */
function noHits(page: number) {
  return { page, matches: [], chars: 40 };
}

/**
 * Runs a one-page scan that finds nothing, against the given mapping reply.
 *
 * A completed scan learns the mapping of every searched source document.
 */
async function scanFindingNothing(pages: unknown[]): Promise<number> {
  core.invoke.mockImplementation((command: string, args: { page?: number }) => {
    if (command === "search_page") return Promise.resolve(noHits(args.page ?? 0));
    if (command === "document_mapping") return Promise.resolve(pages);
    throw new Error(`unexpected command ${command}`);
  });
  const searcher = new Search(1, pages.length, () => {});
  await searcher.run("cat", 0);
  return searcher.unsearchablePages;
}

beforeEach(() => {
  core.invoke.mockReset();
});

describe("Search and a change of order", () => {
  it("drops the matches when the order changes and the page count does not", async () => {
    // A match is held under the slot it was found on, so after a move it is a
    // highlight over a passage that is not there. This dropped them only when
    // the count differed --- right for a deletion, and a move never changes the
    // count, so every highlight would have survived onto the wrong pages.
    core.invoke.mockImplementation((command: string, args: { page?: number }) =>
      command === "search_page"
        ? Promise.resolve({
            page: args.page ?? 0,
            matches: [{ page: args.page ?? 0, start: 0, end: 3, rects: [] }],
            chars: 10,
            guessing: 0,
            truncated: false,
          })
        : Promise.resolve([]),
    );
    const searcher = new Search(1, 2, () => {});
    await searcher.run("cat", 0);
    // The control: there is something to lose.
    expect(searcher.matches.length).toBeGreaterThan(0);

    searcher.setPages(2);
    expect(searcher.matches).toEqual([]);
  });
});

describe("Search across pages of another file", () => {
  it("asks the file each page is drawn from, and finds a match on the imported one", async () => {
    // Slot 1 is page 0 of the file open under handle 40. Its request has to
    // name *that* handle: page 0 of the opened document is slot 0, asked about
    // as well, so a request naming the opened handle for slot 1 would search
    // the right page number of the wrong file and still find something.
    const asked: [number, number][] = [];
    core.invoke.mockImplementation(
      (command: string, args: { doc: number; page?: number; pages?: number[] }) => {
        if (command !== "search_page") return Promise.resolve([]);
        for (const page of args.pages ?? [args.page ?? 0]) asked.push([args.doc, page]);
        const hit = args.doc === 40;
        // Numbered as `search.rs` numbers it: by the page of the file asked
        // about, which is 0 here. This mock said 1, the slot, until the window
        // check found the application filing the hit under slot 0 --- the
        // fixture carried the answer the code under test should have computed.
        return Promise.resolve({
          page: args.page ?? 0,
          matches: hit ? [{ page: args.page ?? 0, start: 0, end: 3, rects: [] }] : [],
          chars: 10,
        });
      },
    );
    const addresses = [
      { doc: 1, page: filePage(0) },
      { doc: 40, page: filePage(0) },
      { doc: 1, page: filePage(1) },
    ];
    const searcher = new Search(
      1,
      3,
      () => {},
      (slot) => addresses[slot],
    );
    await searcher.run("cat", 0);
    expect(asked).toEqual([
      [1, 0],
      [40, 0],
      [1, 1],
    ]);
    expect(searcher.matches.map((match) => match.page)).toEqual([1]);
  });
});

describe("Search.unsearchablePages", () => {
  it("uses the selected placements and their own documents for mapping and recovery", async () => {
    const original = { doc: 1, page: filePage(1) };
    const readable = { doc: 1, page: filePage(0) };
    const imported = { doc: 2, page: filePage(0) };
    let placements = [readable, original];
    const recovered = new Set<string>();
    core.invoke.mockImplementation((command: string, args: { doc: number; page: number }) =>
      Promise.resolve(
        command === "document_mapping"
          ? args.doc === 1
            ? [mapping(0), mapping(1)]
            : [mapping(1)]
          : noHits(args.page),
      ),
    );
    const search = new Search(
      1,
      2,
      () => {},
      (slot) => placements[slot],
      undefined,
      (doc, page) => recovered.has(`${doc}/${page}`),
    );
    await search.run("cat", 0);
    expect(search.unsearchablePages).toBe(1);
    placements = [readable];
    search.setPages(1);
    expect(search.unsearchablePages).toBe(0);
    placements = [readable, imported];
    search.setPages(2);
    await search.run("cat", 0);
    expect(search.unsearchablePages).toBe(1);
    expect(search.unreadablePage(imported)).toBe(true);
    expect(search.unreadablePage(readable)).toBe(false);
    await search.run("cat", 0, undefined, [{ page: 0, from: 0, to: Infinity }]);
    expect(search.unsearchablePages).toBe(0);
    recovered.add("2/0");
    expect(search.unreadablePage(imported)).toBe(false);
    expect(core.invoke.mock.calls.filter(([cmd]) => cmd === "document_mapping")).toHaveLength(2);
  });

  it("resolves joins in document order and presents results starting at the current page", async () => {
    const search = new Search(
      1,
      3,
      () => {},
      undefined,
      async (args) => {
        expect(args.pages).toEqual([0, 1, 2]);
        const hit = (page: number) => ({
          page,
          start: 0,
          end: 2,
          before: "",
          hit: "go go",
          after: "",
        });
        return {
          page: 0,
          chars: 2,
          matches: [],
          more: [
            { page: 1, chars: 5, matches: [{ ...hit(0), endPage: 1 }] },
            { page: 2, chars: 5, matches: [hit(2)] },
          ],
        };
      },
    );
    core.invoke.mockResolvedValue([]);
    await search.run("go go", 1);
    expect(search.matches.map((m) => [m.page, m.endPage])).toEqual([
      [2, undefined],
      [0, 1],
    ]);
  });

  it("sends each selected interval to the matcher across request and file boundaries", async () => {
    const requests: unknown[] = [];
    const placements = [0, 1, 2, 3].map((page) => ({ doc: 1, page: filePage(page) }));
    placements[3] = { doc: 2, page: filePage(0) };
    const search = new Search(
      1,
      4,
      () => {},
      (slot) => placements[slot],
      async (args) => {
        requests.push(args);
        const answer = (page: number) => ({
          page,
          matches: [],
          chars: 10,
          tail: { page, from: 0, codes: [65] },
        });
        return { ...answer(args.page), more: args.pages?.slice(1).map(answer) ?? [] };
      },
    );
    core.invoke.mockResolvedValue([]);
    await search.run("a a", 0, undefined, [
      { page: 0, from: 1, to: Infinity },
      { page: 1, from: 0, to: Infinity },
      { page: 2, from: 0, to: Infinity },
      { page: 3, from: 0, to: 2 },
    ]);
    expect(requests).toHaveLength(3);
    expect(requests[0]).toMatchObject({ doc: 1, page: 0, options: { bounds: [1, 0xffffffff] } });
    expect(requests[1]).toMatchObject({ doc: 1, pages: [1, 2], carry: { page: 0 } });
    expect(requests[2]).toMatchObject({
      doc: 2,
      page: 0,
      options: { bounds: [0, 2] },
      carry: { page: 2 },
    });
  });

  it("counts an unmapped page again only after its OCR text is cleared", async () => {
    let recovered = false;
    core.invoke.mockResolvedValue([mapping(1)]);
    const search = new Search(
      1,
      1,
      () => {},
      undefined,
      undefined,
      () => recovered,
    );
    await search.ensureMapping();
    expect(search.unsearchablePages).toBe(1);
    recovered = true;
    expect(search.unsearchablePages).toBe(0);
    recovered = false;
    expect(search.unsearchablePages).toBe(1);
  });
  it("counts a page the document declares no mapping for", () => {
    // The case the whole feature exists for.
    return expect(scanFindingNothing([mapping(1)])).resolves.toBe(1);
  });

  it("does not count a page nobody could judge", async () => {
    // Unknown is not unreadable. `lopdf` reports zero pages for an encrypted
    // document that PDFium paginates normally, so every page of it comes back
    // truncated -- and warning there would be a false alarm on a file the reader
    // can search perfectly well.
    await expect(scanFindingNothing([mapping(0, true), mapping(0, true)])).resolves.toBe(0);
  });

  it("counts only the pages that are actually unreadable", async () => {
    // The mixed document, which is the realistic one: a scanned insert in an
    // otherwise ordinary file. Reporting the whole document would overstate it.
    await expect(
      scanFindingNothing([mapping(0), mapping(1), mapping(0, true), mapping(2)]),
    ).resolves.toBe(2);
  });

  it("says nothing about an ordinary document", async () => {
    // The control, and the one that matters most: across 36 fixtures and ~1,700
    // pages exactly one page should ever trip this, so a rule that fired on a
    // normal document would be worse than the defect it fixes.
    await expect(scanFindingNothing([mapping(0), mapping(0)])).resolves.toBe(0);
  });

  it("asks the backend once, however many times it is prompted", async () => {
    core.invoke.mockImplementation((command: string, args: { page?: number }) => {
      if (command === "search_page") return Promise.resolve(noHits(args.page ?? 0));
      if (command === "document_mapping") return Promise.resolve([mapping(1)]);
      throw new Error(`unexpected command ${command}`);
    });
    const searcher = new Search(1, 1, () => {});
    await searcher.run("cat", 0);
    void searcher.ensureMapping();
    void searcher.ensureMapping();
    await searcher.run("dog", 0);
    // Flush the fetch the second scan may have started.
    await Promise.resolve();

    const asks = core.invoke.mock.calls.filter((call: unknown[]) => call[0] === "document_mapping");
    expect(asks).toHaveLength(1);
  });

  it("says whether the question has been answered, not only what the answer was", async () => {
    // `unsearchablePages` reports 0 for "no page is unreadable" and for "nobody
    // has asked yet", and no consumer that draws a line for a reader needs to
    // tell those apart. The check harness does: almost every document has
    // nothing to report, so the assertion there is that the sentence is absent,
    // and an absent sentence is what a frontend that never asked also produces.
    core.invoke.mockImplementation((command: string, args: { page?: number }) => {
      if (command === "search_page") return Promise.resolve(noHits(args.page ?? 0));
      if (command === "document_mapping") return Promise.resolve([mapping(0)]);
      throw new Error(`unexpected command ${command}`);
    });
    const searcher = new Search(1, 1, () => {});
    expect(searcher.mappingKnown).toBe(false);
    await searcher.run("cat", 0);
    expect(searcher.mappingKnown).toBe(true);
    // And the answer itself is the same either side of it, which is the whole
    // reason a second observable was needed.
    expect(searcher.unsearchablePages).toBe(0);
  });

  it("is answered even when the backend refused", async () => {
    // Asked-and-answered, not answered-successfully. A failed fetch settles the
    // question --- the answer is "nobody knows" --- and a wait that never ended
    // on it would hang every check on a document `lopdf` cannot parse.
    core.invoke.mockImplementation((command: string, args: { page?: number }) => {
      if (command === "search_page") return Promise.resolve(noHits(args.page ?? 0));
      return Promise.reject(new Error("worker died"));
    });
    const searcher = new Search(1, 1, () => {});
    await searcher.run("cat", 0);
    expect(searcher.mappingKnown).toBe(true);
  });

  it("reports nothing rather than something false when the backend fails", async () => {
    // A refusal is not evidence of a problem. The reader is told nothing, which
    // is the status quo, rather than told a document is broken because a parse
    // did not finish.
    core.invoke.mockImplementation((command: string, args: { page?: number }) => {
      if (command === "search_page") return Promise.resolve(noHits(args.page ?? 0));
      return Promise.reject(new Error("worker died"));
    });
    const searcher = new Search(1, 1, () => {});
    await searcher.run("cat", 0);
    expect(searcher.unsearchablePages).toBe(0);
  });
});
