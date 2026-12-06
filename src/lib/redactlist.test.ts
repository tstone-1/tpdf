import { afterEach, beforeEach, describe, expect, it } from "vitest";

import objects from "../../src-tauri/src/objects.rs?raw";
import backend from "../../src-tauri/src/redact.rs?raw";
import {
  RedactList,
  RegionWords,
  UNHANDLED_KINDS,
  UNMEASURED_TEXT,
  unhandledKinds,
  UNMEASURED_TEXT_WARNING,
  fillRedactionRegions,
  nextUnreadRegion,
  noticeFor,
  rowLineFor,
  takesFor,
  warningFor,
} from "./redactlist";
import {
  PageMap,
  pageId,
  pairPlans,
  redactionRows,
  unedited,
  type FilePage,
  type RedactionView,
  type RegionPlan,
} from "./pages";
import { installFakeDom, type FakeDom } from "./testdom";

/** One pending region, with the fields a test is not about filled in. */
function region(over: Partial<RedactionView> & { id: number }): RedactionView {
  return {
    page: pageId(1),
    area: [100, 100, 300, 140],
    ...over,
  };
}

describe("nextUnreadRegion", () => {
  it("picks a region nobody has answered", () => {
    const regions = [region({ id: 10 }), region({ id: 11, page: pageId(2) })];
    const words = new Map<number, string | null>();
    expect(nextUnreadRegion(regions, words)?.id).toBe(10);
  });

  it("picks the second region on a page whose text has already been read", () => {
    // The defect this rule was changed for. One extraction answers every region
    // on a page, so the walk answered them all at once and recorded the *page*;
    // a region drawn on that page afterwards was then never selected, its entry
    // stayed absent, and its row said "reading" for the rest of the session.
    const regions = [region({ id: 10, page: pageId(7) }), region({ id: 11, page: pageId(7) })];
    const words = new Map<number, string | null>([[10, "already read"]]);
    expect(nextUnreadRegion(regions, words)?.id).toBe(11);
  });

  it("does not pick a region whose page could not be read", () => {
    // `null` is an answer, and the one that stops the walk asking for ever about
    // a page the worker cannot extract --- the job the page set used to do.
    const regions = [region({ id: 10 }), region({ id: 11, page: pageId(2) })];
    const words = new Map<number, string | null>([
      [10, null],
      [11, null],
    ]);
    expect(nextUnreadRegion(regions, words)).toBeUndefined();
  });

  it("answers nothing when every region has words", () => {
    const regions = [region({ id: 10 })];
    const words = new Map<number, string | null>([[10, "here"]]);
    expect(nextUnreadRegion(regions, words)).toBeUndefined();
  });
});

describe("redactionRows", () => {
  it("lists regions down the document, not in the order they were dragged", () => {
    // Page id 3 has been moved to the front, so its region is reviewed first.
    // A reader checks a redaction by scrolling the document, and the list has to
    // be the order they will meet them in.
    const moved = new PageMap([
      { id: pageId(3), source: { baseline: 2 }, turns: 0 },
      { id: pageId(1), source: { baseline: 0 }, turns: 0 },
    ]);
    const rows = redactionRows(
      [region({ id: 10, page: pageId(1) }), region({ id: 11, page: pageId(3) })],
      moved,
    );
    expect(rows.map((row) => row.redaction.id)).toEqual([11, 10]);
    expect(rows.map((row) => row.page)).toEqual([0, 1]);
  });

  it("orders two regions on one page by their top edges", () => {
    const rows = redactionRows(
      [region({ id: 10, area: [10, 500, 90, 540] }), region({ id: 11, area: [10, 100, 90, 140] })],
      unedited(2),
    );
    expect(rows.map((row) => row.redaction.id)).toEqual([11, 10]);
  });

  it("breaks a shared top edge by id rather than by the sort's stability", () => {
    // Two regions dragged along one line share a top edge exactly, which is not
    // exotic --- it is what redacting two columns of the same row looks like.
    // Without the tiebreak, which comes first would depend on how the engine
    // happens to sort, and the panel's order would differ between runs.
    const same: [number, number, number, number] = [10, 200, 90, 240];
    const rows = redactionRows(
      [
        region({ id: 12, area: same }),
        region({ id: 9, area: same }),
        region({ id: 11, area: same }),
      ],
      unedited(2),
    );
    expect(rows.map((row) => row.redaction.id)).toEqual([9, 11, 12]);
  });

  it("keeps a region nothing could place, with no page against it", () => {
    // Built by hand, because the model refuses to make one: `all_redactions`
    // walks the live page order, so a region on a deleted page is not in the
    // list at all. What this guards against is a review panel that silently
    // drops a row --- which tells a reader a pending redaction is gone.
    const rows = redactionRows(
      [region({ id: 10 }), region({ id: 11, page: pageId(99) })],
      unedited(2),
    );
    expect(rows.map((row) => row.redaction.id)).toEqual([10, 11]);
    expect(rows.map((row) => row.page)).toEqual([0, null]);
  });
});

describe("the four things a row can say about its words", () => {
  it("says the page is still being read when nothing has answered yet", () => {
    expect(rowLineFor(undefined)).toEqual({
      text: "Reading the page…",
      own: false,
    });
  });

  it("says the page could not be read, which is not the same as empty", () => {
    // The distinction the whole panel turns on. Collapsing these two would have
    // a region on an unreadable page report that it covers no text, which is a
    // claim about the document made from a failure to look at it.
    expect(rowLineFor(null)).toEqual({
      text: "Could not read the page",
      own: false,
    });
    expect(rowLineFor("")).toEqual({
      text: "No text in this region",
      own: false,
    });
  });

  it("reports the words, and marks them as the document's own", () => {
    expect(rowLineFor("clause 4")).toEqual({ text: "clause 4", own: true });
  });

  it("flattens words that ran over several lines of the page", () => {
    // A region is dragged over a block, so its words routinely arrive with the
    // page's own line breaks in them. A row is one line high.
    expect(rowLineFor("first\nsecond\n\n third").text).toBe("first second third");
  });

  it("treats whitespace under the region as no words at all", () => {
    expect(rowLineFor("  \n ").text).toBe("No text in this region");
  });
});

describe("what a row says a removal will take", () => {
  /** A plan taking some text and `many` pictures. */
  function taking(many: number): RegionPlan {
    return {
      shows: [0],
      taking: "clause 4",
      unhandled: [],
      images: Array.from({ length: many }, (_, at) => at),
    };
  }

  it("says nothing at all when the plan has not arrived", () => {
    expect(takesFor(undefined)).toBe("");
  });

  it("says nothing when the region takes no picture", () => {
    // The control. A sentence that appeared on every region would be one a
    // reader stops seeing, and this is the only state in which it must not.
    expect(takesFor(taking(0))).toBe("");
  });

  it("says a picture goes whole, because that cannot be undone afterwards", () => {
    expect(takesFor(taking(1))).toBe("Also removes a picture it covers, whole");
  });

  it("counts a picture inside a reusable block with the page's own", () => {
    expect(takesFor({ ...taking(0), form_images: [[2, 0]] })).toBe(
      "Also removes a picture it covers, whole",
    );
    expect(
      takesFor({
        ...taking(1),
        form_images: [
          [2, 0],
          [5, 1],
        ],
      }),
    ).toBe("Also removes 3 pictures it covers, whole");
  });

  it("counts a drawing inside a reusable block with the page's own, removed or cut", () => {
    expect(takesFor({ ...taking(0), form_paths: { whole: [[2, 0]] } })).toBe(
      "Also removes a drawing inside it",
    );
    expect(
      takesFor({
        ...taking(0),
        paths: [3],
        form_paths: {
          whole: [
            [2, 0],
            [2, 4],
          ],
        },
      }),
    ).toBe("Also removes 3 drawings inside it");
    expect(takesFor({ ...taking(0), form_paths: { cuts: [[2, 1]] } })).toBe(
      "Cuts a line at its edge",
    );
    expect(takesFor({ ...taking(0), cuts: [5], form_paths: { cuts: [[2, 1]] } })).toBe(
      "Cuts 2 lines at its edge",
    );
    // The control: a block's counts alone say nothing is taken.
    expect(takesFor({ ...taking(0), form_paths: { objects: [[2, 6]] } })).toBe("");
  });

  it("says when a picture it takes is drawn elsewhere too, and stays there", () => {
    const kept = (drawn: number) => ({ at: 0, kind: "image", drawn });
    expect(takesFor({ ...taking(1), shared: [kept(12)] })).toBe(
      "Also removes a picture it covers, whole. " +
        "The picture is also drawn elsewhere in this document and stays there",
    );
    expect(takesFor({ ...taking(3), shared: [kept(2)] })).toBe(
      "Also removes 3 pictures it covers, whole. " +
        "1 of the pictures is also drawn elsewhere in this document and stays there",
    );
    expect(takesFor({ ...taking(3), shared: [kept(2), kept(5)] })).toBe(
      "Also removes 3 pictures it covers, whole. " +
        "2 of the pictures are also drawn elsewhere in this document and stay there",
    );
    // After a cut, which ends the first sentence.
    expect(takesFor({ ...taking(1), cuts: [4], shared: [kept(2)] })).toBe(
      "Also removes a picture it covers, whole, and cuts a line at its edge. " +
        "The picture is also drawn elsewhere in this document and stays there",
    );
    // The control: nothing shared, nothing said about it.
    expect(takesFor({ ...taking(1), shared: [] })).toBe("Also removes a picture it covers, whole");
  });

  it("counts them when there is more than one", () => {
    expect(takesFor(taking(3))).toBe("Also removes 3 pictures it covers, whole");
  });

  it("says a drawing inside the region goes, and counts them", () => {
    const drawn = (paths: number[], images: number[] = []) => ({ ...taking(0), paths, images });
    expect(takesFor(drawn([4]))).toBe("Also removes a drawing inside it");
    expect(takesFor(drawn([1, 4]))).toBe("Also removes 2 drawings inside it");
    expect(takesFor(drawn([1, 4], [0]))).toBe(
      "Also removes a picture it covers, whole and 2 drawings inside it",
    );
    // The control: no drawing listed, no sentence about one.
    expect(takesFor(drawn([]))).toBe("");
  });

  it("says a line that crosses the region is cut at its edge, and counts them", () => {
    const cut = (cuts: number[], paths: number[] = []) => ({ ...taking(0), cuts, paths });
    expect(takesFor(cut([3]))).toBe("Cuts a line at its edge");
    expect(takesFor(cut([0, 3]))).toBe("Cuts 2 lines at its edge");
    expect(takesFor(cut([0, 3], [1]))).toBe(
      "Also removes a drawing inside it, and cuts 2 lines at its edge",
    );
    // The controls: none listed, and a plan from a build that had no such field.
    expect(takesFor(cut([], [1]))).toBe("Also removes a drawing inside it");
    expect(takesFor({ ...taking(0) })).toBe("");
  });

  it("survives a plan written before pictures were removable", () => {
    // The field is optional because a reply from an older build carries none,
    // and reading `.length` off `undefined` would break the panel rather than
    // the sentence.
    expect(takesFor({ shows: [0], taking: "clause 4", unhandled: [] })).toBe("");
  });

  it("is a different sentence from the warning, not the same one", () => {
    // They are opposite facts about one region -- what goes and what survives --
    // and a reader seeing them merged would have to work out which half was
    // which. Only one of the two is a reason to distrust the result.
    const both: RegionPlan = {
      shows: [0],
      taking: "clause 4",
      unhandled: [{ at: 0, kind: "path" }],
      images: [0],
    };
    expect(takesFor(both)).toBe("Also removes a picture it covers, whole");
    expect(warningFor(both)).toBe("Also covers a drawing, which a removal cannot take");
  });
});

describe("what a row says a removal cannot take", () => {
  /** A plan that takes some text and cannot take the objects named. */
  function plan(kinds: string[]): RegionPlan {
    return {
      shows: [0],
      taking: "clause 4",
      unhandled: kinds.map((kind, at) => ({ at, kind })),
    };
  }

  it("says nothing at all when the plan has not arrived", () => {
    // The silence that matters: a warning that has not been computed and a
    // region with nothing to warn about must not look alike, and the way they
    // are told apart is that only one of them ever draws a line.
    expect(warningFor(undefined)).toBe("");
  });

  it("says nothing when a removal would take everything in the region", () => {
    expect(warningFor(plan([]))).toBe("");
  });

  it("names the one object a removal cannot take", () => {
    expect(warningFor(plan(["image"]))).toBe("Also covers a picture, which a removal cannot take");
  });

  it("counts objects of a kind rather than repeating the sentence", () => {
    // A page with three pictures on it reports three findings, and a reader
    // reading three identical sentences cannot tell that from one printed
    // thrice.
    expect(warningFor(plan(["image", "image", "image"]))).toBe(
      "Also covers 3 pictures, which a removal cannot take",
    );
  });

  it("says in plain words why text it cannot measure stays, and not the backend's name for it", () => {
    // Mutation: `warningFor` without its own arm for the kind. The rule for
    // the others printed "an unmeasured-text", which is no word a reader has.
    const said = warningFor(plan([UNMEASURED_TEXT]));
    expect(said).toBe(UNMEASURED_TEXT_WARNING);
    expect(said).not.toContain("unmeasured");
    // What it has to carry: that the text stays, and the reason.
    expect(said).toContain("leaves in place");
    expect(said).toContain("cannot measure");
    expect(said).toContain("would move the text after it");
    // Once, however many objects the content stream reports it as.
    expect(warningFor(plan([UNMEASURED_TEXT, UNMEASURED_TEXT]))).toBe(UNMEASURED_TEXT_WARNING);
  });

  it("says it after the kinds a reader can name, each in its own sentence", () => {
    expect(warningFor(plan([UNMEASURED_TEXT, "image", "path"]))).toBe(
      `Also covers a picture and a drawing, which a removal cannot take. ${UNMEASURED_TEXT_WARNING}`,
    );
  });

  it("knows the kind by the backend's spelling of it", () => {
    // The kind crosses the boundary as a string. Spelled differently there,
    // the plain sentence is never said and the row says "something else".
    expect(backend).toContain(`pub const UNMEASURED_TEXT: &str = "${UNMEASURED_TEXT}";`);
  });

  it("has words for every kind the backend can report, and for no other", () => {
    // Both Rust files read as text. `kind_of` in `objects.rs` is every word
    // PDFium's object types are given; the constants in `redact.rs` whose
    // value is one lower-case word, hyphens allowed, are the kinds the planner
    // adds. A kind written in neither place is not seen by this.
    const body = /fn kind_of\([^]*?\n}\n/.exec(objects)?.[0] ?? "";
    const pdfium = [...body.matchAll(/=> "([a-z-]+)"/g)].map((match) => match[1]);
    const planner = [...backend.matchAll(/pub const [A-Z_]+: &str = "([a-z-]+)";/g)].map(
      (match) => match[1],
    );
    // The controls: each half found something, so two empty lists cannot agree.
    expect(pdfium).toContain("path");
    expect(planner).toContain("clip-path");
    // Text a region covers is taken or cut, never listed as left under that
    // name, so it is the one word of PDFium's with no row.
    expect(pdfium).toContain("text");
    const reported = [...pdfium, ...planner].filter((kind) => kind !== "text").sort();
    const worded = [...UNHANDLED_KINDS.map(([kind]) => kind), UNMEASURED_TEXT].sort();
    expect(worded).toEqual(reported);
  });

  it("uses the words the backend's sentence uses for a kind", () => {
    // `said` in `redact.rs`, read as text: each arm that writes a kind out.
    const body = /fn said\([^]*?\n}\n/.exec(backend)?.[0] ?? "";
    const arms = [...body.matchAll(/"([a-z-]+)" => said!\("([^"]+)"\)/g)].map((m) => [m[1], m[2]]);
    expect(arms.map(([kind]) => kind)).toContain("form");
    // The backend writes British English, so the table is compared in it.
    const table = new Map(unhandledKinds("en-GB").map(([kind, one]) => [kind, one]));
    for (const [kind, words] of arms) expect([kind, table.get(kind ?? "")]).toEqual([kind, words]);
    // And what it says of a kind it does not name is the table's last row.
    expect(body).toContain(`_ => said!("${table.get("unsupported")}")`);
  });

  it("says each kind in words a reader has, one and several", () => {
    const one = (kind: string) => warningFor(plan([kind]));
    const two = (kind: string) => warningFor(plan([kind, kind]));
    expect(one("clip-path")).toBe(
      "Also covers a drawing that also limits where the things after it are drawn, which a removal cannot take",
    );
    expect(two("clip-path")).toBe(
      "Also covers 2 drawings that also limit where the things after them are drawn, which a removal cannot take",
    );
    expect(one("unplaced-path")).toBe(
      "Also covers a drawing tpdf could not find in the page's content, which a removal cannot take",
    );
    expect(two("unplaced-path")).toBe(
      "Also covers 2 drawings tpdf could not find in the page's content, which a removal cannot take",
    );
    expect(one("shading")).toBe("Also covers a color gradient, which a removal cannot take");
    expect(two("shading")).toBe("Also covers 2 color gradients, which a removal cannot take");
    expect(one("form")).toBe(
      "Also covers a reusable block of content, which a removal cannot take",
    );
    expect(two("form")).toBe(
      "Also covers 2 reusable blocks of content, which a removal cannot take",
    );
    expect(one("unsupported")).toBe(
      "Also covers something of a kind tpdf cannot read, which a removal cannot take",
    );
    expect(two("unsupported")).toBe(
      "Also covers 2 things of a kind tpdf cannot read, which a removal cannot take",
    );
  });

  it("never prints a kind as the backend spells it", () => {
    // Every row of the table, alone, and the words must not hold the
    // identifier. `image` is the exception: the backend's word is the reader's.
    const jargon = UNHANDLED_KINDS.map(([kind]) => kind).filter((kind) => kind !== "image");
    // The control: the loop below runs over something.
    expect(jargon).toContain("clip-path");
    for (const kind of jargon) {
      const said = warningFor(plan([kind]));
      expect(said).toMatch(/^Also covers .+, which a removal cannot take$/);
      expect(said).not.toMatch(new RegExp(`\\b${kind}\\b`));
    }
  });

  it("says something is there when the kind is one it has never heard of", () => {
    const said = warningFor(plan(["soft-mask"]));
    expect(said).toBe("Also covers something else, which a removal cannot take");
    // Two the table does not hold are one row: neither name is shown, so a
    // reader could not tell two rows apart.
    expect(warningFor(plan(["soft-mask", "glyph-run"]))).toBe(
      "Also covers 2 other things, which a removal cannot take",
    );
    // After the kinds it can name.
    expect(warningFor(plan(["soft-mask", "image"]))).toBe(
      "Also covers a picture and something else, which a removal cannot take",
    );
  });

  it("says a reusable block stays because the document repeats it", () => {
    expect(warningFor({ ...plan([]), unhandled: [{ at: 2, kind: "form", drawn: 3 }] })).toBe(
      "Also covers a reusable block of content drawn 3 times, which a removal cannot take",
    );
    // Beside one that stays for another reason, and after it whichever the
    // page lists first.
    expect(
      warningFor({
        ...plan([]),
        unhandled: [
          { at: 2, kind: "form", drawn: 3 },
          { at: 5, kind: "form" },
        ],
      }),
    ).toBe(
      "Also covers a reusable block of content and a reusable block of content drawn 3 times, " +
        "which a removal cannot take",
    );
  });

  it("names every kind, in an order that does not depend on the file", () => {
    // In the table's order rather than the object order PDFium enumerated, so
    // two regions covering the same two kinds read the same way.
    expect(warningFor(plan(["path", "image", "path"]))).toBe(
      "Also covers a picture and 2 drawings, which a removal cannot take",
    );
  });

  it("says a picture stays because the document repeats it", () => {
    // The reason a reader can act on. A letterhead drawn on every page is left
    // where a shading is left, and only one of the two is about this document
    // rather than about tpdf.
    expect(
      warningFor({
        ...plan(["image"]),
        unhandled: [{ at: 3, kind: "image", drawn: 22 }],
      }),
    ).toBe("Also covers a picture drawn 22 times, which a removal cannot take");
  });

  it("keeps a repeated object apart from one of the same kind that is not", () => {
    // The control for the grouping key. Folding these into `2 pictures` would
    // print one row that is wrong about both.
    expect(
      warningFor({
        ...plan([]),
        unhandled: [
          { at: 1, kind: "image" },
          { at: 3, kind: "image", drawn: 22 },
        ],
      }),
    ).toBe("Also covers a picture and a picture drawn 22 times, which a removal cannot take");
  });

  it("pluralises the kind rather than the count in the phrase", () => {
    expect(
      warningFor({
        ...plan([]),
        unhandled: [
          { at: 1, kind: "image", drawn: 22 },
          { at: 3, kind: "image", drawn: 22 },
        ],
      }),
    ).toBe("Also covers 2 pictures drawn 22 times, which a removal cannot take");
  });

  it("reads a null count as no count, which is what an older reply sends", () => {
    expect(
      warningFor({
        ...plan([]),
        unhandled: [{ at: 1, kind: "image", drawn: null }],
      }),
    ).toBe("Also covers a picture, which a removal cannot take");
  });
});

describe("pairing plans with the regions they were asked about", () => {
  const region = (id: number): RedactionView => ({
    id,
    page: pageId(1),
    area: [0, 0, 10, 10],
  });
  const plan = (taking: string): RegionPlan => ({
    shows: [0],
    taking,
    unhandled: [],
  });

  it("attaches each plan to the region it was asked about", () => {
    const paired = pairPlans([region(4), region(9)], [plan("first"), plan("second")]);
    expect(paired.get(4)?.taking).toBe("first");
    expect(paired.get(9)?.taking).toBe("second");
  });

  it("attaches nothing at all when the counts disagree", () => {
    // The reply is a list in the order the request put the regions, so one plan
    // too few attaches every later plan to the wrong region --- and a plan is a
    // claim about what a removal takes, so a reader would be shown the wrong
    // words beside the wrong rectangle. Empty is what the rows said before the
    // reply arrived, which is the honest thing for them to go on saying.
    expect(pairPlans([region(4), region(9)], [plan("first")]).size).toBe(0);
    expect(pairPlans([region(4)], [plan("first"), plan("second")]).size).toBe(0);
  });

  it("attaches nothing for no regions, which is not a mismatch", () => {
    expect(pairPlans([], []).size).toBe(0);
  });
});

describe("what the panel says above the rows", () => {
  it("says nothing at all when there is nothing marked", () => {
    expect(noticeFor([])).toBe("");
  });

  it("counts the regions and says nothing has been removed", () => {
    // The standing fact about every row here, written down rather than left to
    // be inferred from the tab being called Redactions. §6's thesis is that a
    // redaction which looks done and is not is worse than none.
    const rows = redactionRows([region({ id: 1 })], unedited(2));
    expect(noticeFor(rows)).toBe("1 region marked. Nothing has been removed yet.");
  });

  it("counts more than one", () => {
    const rows = redactionRows(
      [region({ id: 1 }), region({ id: 2, area: [10, 400, 90, 440] })],
      unedited(2),
    );
    expect(noticeFor(rows)).toBe("2 regions marked. Nothing has been removed yet.");
  });

  it("names regions that are on no page, without dropping the standing line", () => {
    const rows = redactionRows(
      [region({ id: 1 }), region({ id: 2, page: pageId(99) })],
      unedited(2),
    );
    expect(noticeFor(rows)).toBe(
      "2 regions marked. Nothing has been removed yet. 1 is not on any page.",
    );
  });
});

describe("RedactList", () => {
  let dom: FakeDom;
  let picked: number[];
  let removed: number[];
  /** What the panel is told each region covers, by id. */
  const words = new Map<number, string | null>();
  /** What the panel is told a removal would take, by id. */
  const plans = new Map<number, RegionPlan>();

  beforeEach(() => {
    dom = installFakeDom();
    picked = [];
    removed = [];
    words.clear();
    plans.clear();
  });

  afterEach(() => {
    dom.restore();
  });

  function panel(): RedactList {
    return new RedactList(dom.root as unknown as HTMLElement, {
      onPick: (id) => picked.push(id),
      onRemove: (id) => removed.push(id),
      // `has` before `get`, so a region with no entry answers `undefined` and a
      // region recorded as unreadable answers `null`. `get` alone collapses the
      // two, which is the defect this panel exists not to have.
      wordsFor: (id) => (words.has(id) ? words.get(id) : undefined),
      planFor: (id) => plans.get(id),
    });
  }

  function show(list: RedactList, items: RedactionView[], pages = unedited(3)): void {
    list.setRedactions(redactionRows(items, pages));
  }

  it("says nothing is marked for removal, before anything is pushed at it", () => {
    const list = panel();
    expect(list.rowCount).toBe(0);
    const text = dom.root.children[1]?.children[0]?.textContent ?? "";
    expect(text).toContain("not marked anything for removal");
  });

  it("shows the page and the words under the region", () => {
    const list = panel();
    words.set(7, "the sum of £4,200");
    show(list, [region({ id: 7, page: pageId(3) })]);
    expect(list.rowText(7)).toEqual({
      words: "the sum of £4,200",
      warning: null,
      page: "3",
      own: true,
    });
  });

  it("draws a region whose page has not been read yet as still reading", () => {
    const list = panel();
    show(list, [region({ id: 7 })]);
    expect(list.rowText(7)).toEqual({
      words: "Reading the page…",
      warning: null,
      page: "1",
      own: false,
    });
  });

  it("shows a word that arrives after the row was drawn", () => {
    // The two setters exist because the list and the words change for different
    // reasons: the row is drawn the moment the region is dragged, and the page
    // it is on is extracted afterwards.
    const list = panel();
    show(list, [region({ id: 7 })]);
    words.set(7, "clause 4");
    list.setWords();
    expect(list.rowText(7).words).toBe("clause 4");
    expect(list.rowCount).toBe(1);
  });

  it("draws the warning under the words, and nothing when there is none", () => {
    const list = panel();
    words.set(7, "clause 4");
    plans.set(7, {
      shows: [0],
      taking: "clause 4",
      unhandled: [{ at: 2, kind: "image" }],
    });
    show(list, [region({ id: 7 }), region({ id: 8, area: [10, 400, 90, 440] })]);
    expect(list.rowText(7).warning).toBe("Also covers a picture, which a removal cannot take");
    // The control, on a row of the same panel: a region with no plan draws no
    // second line **at all**, so the warning is a fact about the region rather
    // than something every row carries. `null` rather than `""` on purpose --- a
    // mutation that drew an empty warning element on every row survived a check
    // that read the text, because an empty line and no line are the same string.
    expect(list.rowText(8).warning).toBeNull();
    // The line is cut where the row ends, so the whole of it is what hovering
    // shows. Read off the element the panel built.
    const [, , text] = [...(list.elementFor(7)?.children ?? [])] as HTMLElement[];
    const line = ([...(text?.children ?? [])] as HTMLElement[]).find(
      (part) => part.dataset?.part === "warning",
    );
    expect(line?.title).toBe("Also covers a picture, which a removal cannot take");
  });

  it("says the count and the standing line above the rows", () => {
    const list = panel();
    show(list, [region({ id: 7 })]);
    expect(list.status).toBe("1 region marked. Nothing has been removed yet.");
  });

  it("is one tab stop for the whole list of regions", () => {
    const list = panel();
    show(list, [
      region({ id: 0, area: [10, 100, 90, 140] }),
      region({ id: 1, area: [10, 200, 90, 240] }),
      region({ id: 2, area: [10, 300, 90, 340] }),
    ]);
    const tabbable = [0, 1, 2].filter((id) => list.elementFor(id)?.tabIndex === 0);
    expect(tabbable).toEqual([0]);
    for (const id of [0, 1, 2]) {
      const remove = Array.from(list.elementFor(id)!.children).find(
        (child) => (child as HTMLElement).dataset.part === "remove",
      );
      expect(remove).toHaveProperty("tabIndex", -1);
    }
  });

  it("moves the roving tabindex through the regions with the arrow keys", () => {
    const list = panel();
    show(list, [
      region({ id: 0, area: [10, 100, 90, 140] }),
      region({ id: 1, area: [10, 200, 90, 240] }),
    ]);
    dom.root.children[1]?.dispatch("keydown", { key: "ArrowDown" });
    expect(list.focusedId).toBe(1);
    expect(list.elementFor(1)?.tabIndex).toBe(0);
    expect(list.elementFor(0)?.tabIndex).toBe(-1);
  });

  it("scrolls to the region the key landed on, not the one it remembered", () => {
    // The stale-focus-mirror trap: a window without system focus moves
    // `activeElement` without delivering `focusin`.
    const list = panel();
    show(list, [
      region({ id: 0, area: [10, 100, 90, 140] }),
      region({ id: 1, area: [10, 200, 90, 240] }),
    ]);
    dom.root.children[1]?.dispatch("keydown", {
      key: "Enter",
      target: list.elementFor(1),
    });
    expect(picked).toEqual([1]);
  });

  it("reports a press on a region's row", () => {
    const list = panel();
    show(list, [region({ id: 3 })]);
    (
      list.elementFor(3) as unknown as {
        dispatch: (t: string, e: object) => void;
      }
    )?.dispatch("pointerdown", {});
    expect(picked).toEqual([3]);
  });

  it("focuses the picked row and restores it when words arrive", () => {
    const list = panel();
    show(list, [region({ id: 1 }), region({ id: 2 })]);
    const first = list.elementFor(1)!;
    first.focus();
    const second = list.elementFor(2) as unknown as import("./testdom").FakeElement;
    second.dispatch("pointerdown", {});
    expect(second.focused).toBe(true);
    Object.defineProperty(document, "activeElement", { configurable: true, value: second });
    list.setWords();
    const replacement = list.elementFor(2) as unknown as import("./testdom").FakeElement;
    expect(replacement).not.toBe(second);
    expect(replacement.focused).toBe(true);
    dom.root.children[1]?.dispatch("keydown", { key: "Delete", target: replacement });
    expect(removed).toEqual([2]);
  });

  /** A row's remove control, found by its part rather than by position. */
  function removeControl(
    list: RedactList,
    id: number,
  ): {
    dispatch: (t: string, e: object) => void;
    getAttribute: (n: string) => unknown;
  } {
    const row = list.elementFor(id) as unknown as {
      children: { dataset?: { part?: string } }[];
    };
    const found = row.children.find((child) => child.dataset?.part === "remove");
    expect(found).toBeDefined();
    return found as never;
  }

  it("takes a region off from its row, without also scrolling to it", () => {
    const list = panel();
    show(list, [
      region({ id: 3, area: [10, 100, 90, 140] }),
      region({ id: 4, area: [10, 200, 90, 240] }),
    ]);
    removeControl(list, 4).dispatch("click", {});
    expect(removed).toEqual([4]);
    // What this does NOT prove: the fake DOM does not bubble, so the
    // `stopPropagation` that stops a real browser firing the row's own
    // `pointerdown` first is not under test here.
    expect(picked).toEqual([]);
  });

  it("names the control for what it takes off", () => {
    const list = panel();
    show(list, [region({ id: 1 })]);
    expect(removeControl(list, 1).getAttribute("aria-label")).toBe("Remove region");
  });

  it("offers the control on a region that is on no page", () => {
    // Undo is chronological and this row cannot be scrolled to, so the control
    // is the only way a reader ever gets it off the list.
    const list = panel();
    show(list, [region({ id: 7, page: pageId(99) })]);
    expect(list.rowText(7).page).toBe("—");
    removeControl(list, 7).dispatch("click", {});
    expect(removed).toEqual([7]);
  });

  it("refuses to scroll to a region that is on no page", () => {
    const list = panel();
    show(list, [region({ id: 7, page: pageId(99) })]);
    (
      list.elementFor(7) as unknown as {
        dispatch: (t: string, e: object) => void;
      }
    )?.dispatch("pointerdown", {});
    dom.root.children[1]?.dispatch("keydown", {
      key: "Enter",
      target: list.elementFor(7),
    });
    expect(picked).toEqual([]);
  });

  it("removes with Delete and with Backspace, including a region on no page", () => {
    const list = panel();
    show(list, [region({ id: 0, area: [10, 100, 90, 140] }), region({ id: 1, page: pageId(99) })]);
    dom.root.children[1]?.dispatch("keydown", {
      key: "Delete",
      target: list.elementFor(0),
    });
    dom.root.children[1]?.dispatch("keydown", {
      key: "Backspace",
      target: list.elementFor(1),
    });
    expect(removed).toEqual([0, 1]);
    expect(picked).toEqual([]);
  });

  it("leaves a key pressed on the region's remove control to the control", () => {
    // Enter on the button reaches the list's own handler too, and `idOf` finds
    // no id on a button --- so without the guard the fallback hands it the
    // focused row and the panel scrolls instead of the region coming off.
    const list = panel();
    show(list, [region({ id: 5 })]);
    dom.root.children[1]?.dispatch("keydown", {
      key: "Enter",
      target: removeControl(list, 5),
    });
    expect(picked).toEqual([]);
  });
});

describe("the redaction walk, when the page order changes while it waits", () => {
  it("describes a visible footer marked as an artifact and distinguishes an empty region", async () => {
    const pages = unedited(1);
    const regions = [
      region({ id: 7, page: pageId(1), area: [10, 70, 18, 80] }),
      region({ id: 8, page: pageId(1), area: [40, 30, 50, 40] }),
    ];
    const words = new Map<number, string | null>();
    await fillRedactionRegions({
      current: () => true,
      regions: () => regions,
      slotOf: (page) => pages.slotOfId(page),
      sourceOf: (slot) => pages.sourceOf(slot),
      text: async () => ({
        width_pt: 100,
        height_pt: 100,
        extract_ms: 0,
        quarter_turns: 0,
        codes: [65, 90],
        boxes: [10, 10, 18, 20, 10, 70, 18, 80],
        runs: [{ tag: "P", path: ["P"], start: 0, end: 1 }],
        artifacts: [[1, 2]],
      }),
      plans: async () => [],
      words,
      planned: new Map(),
      answered: () => {},
      failed: (error) => {
        throw error;
      },
    });
    expect(rowLineFor(words.get(7)).text).toBe("Z");
    expect(rowLineFor(words.get(8)).text).toBe("No text in this region");
  });

  /** A plan whose only field that matters is which file page it was asked for. */
  function planFor(page: FilePage): RegionPlan {
    return { taking: `file page ${page}` } as unknown as RegionPlan;
  }

  /**
   * Three pages, a region on the third, and a reader who deletes the first
   * while the walk is waiting on `wait`. Returns what the walk stored and which
   * file pages it asked about.
   */
  async function walkWithDeletion(wait: "text" | "plans") {
    let map = unedited(3);
    const regions = [region({ id: 7, page: pageId(3) })];
    const asked: number[] = [];
    const words = new Map<number, string | null>();
    const planned = new Map<number, RegionPlan>();
    const deleteFirst = () => {
      map = new PageMap([
        { id: pageId(2), source: { baseline: 1 }, turns: 0 },
        { id: pageId(3), source: { baseline: 2 }, turns: 0 },
      ]);
    };
    await fillRedactionRegions({
      current: () => true,
      regions: () => regions,
      slotOf: (page) => map.slotOfId(page),
      sourceOf: (slot) => map.sourceOf(slot),
      text: async () => {
        if (wait === "text" && asked.length === 0) deleteFirst();
        return null;
      },
      plans: async (page, areas) => {
        asked.push(page);
        if (wait === "plans" && asked.length === 1) deleteFirst();
        return areas.map(() => planFor(page));
      },
      words,
      planned,
      answered: () => {},
      failed: (e) => {
        throw e;
      },
    });
    return { asked, words, planned };
  }

  it("a plan asked before a deletion above is not stored for the shifted page", async () => {
    // The region is on the third page of the file, file page 2. Deleting the
    // first page while its text is read puts page id 3 in slot 1, and the slot
    // read before the wait would ask for file page 2's neighbour.
    const { asked, words, planned } = await walkWithDeletion("text");
    expect(asked).toEqual([2]);
    expect(planned.get(7)).toEqual(planFor(2 as FilePage));
    expect(words.get(7)).toBeNull();
  });

  it("keeps a plan when a page above is deleted while the plan is computed", async () => {
    // A file page does not move when another page is deleted, so the plan
    // that came back is still this region's, and asking again would be waste.
    const { asked, planned } = await walkWithDeletion("plans");
    expect(asked).toEqual([2]);
    expect(planned.get(7)).toEqual(planFor(2 as FilePage));
  });

  it("asks again when the region's own page was replaced while its plan was computed", async () => {
    let map = unedited(2);
    const regions = [region({ id: 7, page: pageId(2) })];
    const asked: number[] = [];
    const planned = new Map<number, RegionPlan>();
    await fillRedactionRegions({
      current: () => true,
      regions: () => regions,
      slotOf: (page) => map.slotOfId(page),
      sourceOf: (slot) => map.sourceOf(slot),
      text: async () => null,
      plans: async (page, areas) => {
        asked.push(page);
        // The same page id now standing for a different page of the file ---
        // not something the model does, and the one case this check is for.
        if (asked.length === 1)
          map = new PageMap([
            { id: pageId(1), source: { baseline: 0 }, turns: 0 },
            { id: pageId(2), source: { baseline: 0 }, turns: 0 },
          ]);
        return areas.map(() => planFor(page));
      },
      words: new Map(),
      planned,
      answered: () => {},
      failed: (e) => {
        throw e;
      },
    });
    expect(asked).toEqual([1, 0]);
    expect(planned.get(7)).toEqual(planFor(0 as FilePage));
  });
});

describe("what one document's region walk keeps", () => {
  /** A walk over one unedited page whose regions are `regions()`, counting reads. */
  function over(regions: () => RedactionView[], read: number[]) {
    const map = unedited(1);
    return {
      current: () => true,
      regions,
      slotOf: (page: RedactionView["page"]) => map.slotOfId(page),
      sourceOf: (slot: number) => map.sourceOf(slot),
      text: async (slot: number) => {
        read.push(slot);
        return null;
      },
      plans: async (page: FilePage, areas: RedactionView["area"][]) =>
        areas.map(() => ({ taking: `file page ${page}` }) as unknown as RegionPlan),
      answered: () => {},
      failed: (e: unknown) => {
        throw e;
      },
    };
  }

  it("keeps each region's words and plan in its own maps", async () => {
    const state = new RegionWords();
    await state.fill(over(() => [region({ id: 4 })], []));
    expect(state.words.get(4)).toBeNull();
    expect(state.plans.get(4)).toEqual({ taking: "file page 0" });
  });

  it("asks across calls about a region drawn on a page already read", async () => {
    // Answered by region id, not by page: a set of pages kept between walks
    // never selected the second region, and its row said *reading* for good.
    const state = new RegionWords();
    const read: number[] = [];
    await state.fill(over(() => [region({ id: 4 })], read));
    await state.fill(
      over(() => [region({ id: 4 }), region({ id: 5, area: [100, 200, 300, 240] })], read),
    );
    expect(read).toEqual([0, 0]);
    expect(state.plans.has(5)).toBe(true);
  });

  it("stands down while a region walk is running, and lowers the flag when it ends", async () => {
    const state = new RegionWords();
    let answer: () => void = () => {};
    const read: number[] = [];
    const first = state.fill({
      ...over(() => [region({ id: 4 })], read),
      text: (slot: number) => {
        read.push(slot);
        return new Promise((resolve) => {
          answer = () => resolve(null);
        });
      },
    });
    expect(state.filling).toBe(true);
    await state.fill(over(() => [region({ id: 5 })], read));
    expect(read).toEqual([0]);
    answer();
    await first;
    expect(state.filling).toBe(false);
  });

  it("lowers the region walk's flag when it fails, so the next call walks", async () => {
    const state = new RegionWords();
    await expect(
      state.fill({
        ...over(() => [region({ id: 4 })], []),
        text: () => Promise.reject(new Error("no page")),
      }),
    ).rejects.toThrow("no page");
    expect(state.filling).toBe(false);
  });
});
