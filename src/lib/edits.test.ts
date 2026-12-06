/**
 * The frontend's half of the edit model: what it caches, and what it asks for.
 *
 * There is deliberately very little logic here to test, which is the design ---
 * the journal, the undo replay and the arithmetic of composing a turn all live in
 * Rust, and a second implementation of any of them on this side is the thing
 * `edits.ts` exists to avoid. So what these assert is the two things this side
 * genuinely owns: that a command names a page by the *identity* the model gave
 * it, and that a reply is adopted whole rather than merged.
 *
 * The third is {@link Edits.map}, which is the translation the viewer lays the
 * document out through --- `pages.ts` has its own tests, and what is asserted
 * here is that the state a reply carried is what the map is built from.
 */

import { beforeEach, describe, expect, it, vi } from "vitest";

import { Edits, NOTHING_OPEN, markMade, queuedPage, type EditState, type MarkView } from "./edits";
import { Serial } from "./serial";
import { pageId } from "./pages";
import { INK_WIDTH } from "./markband";

const core = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => core);

/** A state of `count` pages, ids from 1, with `turns` applied where given. */
function state(
  count: number,
  turns: Record<number, number> = {},
  marks: MarkView[] = [],
): EditState {
  return {
    pages: Array.from({ length: count }, (_, at) => ({
      id: pageId(at + 1),
      source: { baseline: at },
      turns: turns[at] ?? 0,
    })),
    marks,
    redactions: [],
    notes: [],
    discards: [],
    can_undo: Object.keys(turns).length > 0,
    can_redo: false,
    dirty: Object.keys(turns).length > 0,
  };
}

/** One highlight on the page with id `page`. */
function mark(id: number, page: number): MarkView {
  return {
    id,
    kind: "highlight",
    stamp: null,
    page: pageId(page),
    quads: [72, 100, 300, 118],
    strokes: [],
    color: [1, 0.9, 0.2],
    width: INK_WIDTH,
    note: "",
    lines: [],
  };
}

describe("Edits", () => {
  beforeEach(() => {
    core.invoke.mockReset();
  });

  it("starts with nothing, so a command before the first reply is refused here", async () => {
    const edits = new Edits(3);
    expect(edits.state).toEqual(NOTHING_OPEN);
    expect(edits.dirty).toBe(false);

    // No page 0 in the cache, so no id to send. The model would refuse it too;
    // refusing here says the same thing without a round trip, and the assertion
    // is that nothing was sent at all.
    await edits.rotate(0, 1);
    expect(core.invoke).not.toHaveBeenCalled();
  });

  it("sends the page's identity, not its position", async () => {
    const opened = state(3);
    const page = opened.pages[2];
    if (!page) throw new Error("fixture");
    page.id = pageId(4242);
    core.invoke.mockResolvedValueOnce(opened);
    const edits = new Edits(7);
    await edits.refresh();

    core.invoke.mockResolvedValueOnce(state(3, { 2: 1 }));
    await edits.rotate(2, 1);

    expect(core.invoke).toHaveBeenLastCalledWith("page_rotate", {
      doc: 7,
      page: 4242,
      turns: 1,
    });
  });

  it("adopts a reply whole", async () => {
    core.invoke.mockResolvedValueOnce(state(3));
    const edits = new Edits(1);
    await edits.refresh();
    expect(edits.turnsOf(1)).toBe(0);

    core.invoke.mockResolvedValueOnce(state(3, { 1: 2 }));
    await edits.rotate(1, 2);
    expect(edits.turnsOf(1)).toBe(2);
    expect(edits.dirty).toBe(true);
  });

  it("deletes by identity, not by position", async () => {
    const opened = state(3);
    const page = opened.pages[1];
    if (!page) throw new Error("fixture");
    page.id = pageId(77);
    core.invoke.mockResolvedValueOnce(opened);
    const edits = new Edits(2);
    await edits.refresh();

    core.invoke.mockResolvedValueOnce({
      ...state(2),
      pages: [opened.pages[0], opened.pages[2]],
    });
    await edits.delete(1);

    expect(core.invoke).toHaveBeenLastCalledWith("page_delete", {
      doc: 2,
      page: 77,
    });
  });

  it("does not send a delete for a slot the model has never mentioned", async () => {
    const edits = new Edits(3);
    await edits.delete(0);
    expect(core.invoke).not.toHaveBeenCalled();
  });

  it("does not decide for itself whether the last page may go", async () => {
    // The rule is the model's. A copy of it here would be a second rule, able to
    // disagree with the first about a document a command in flight has already
    // changed --- so the command goes, and the refusal comes back.
    core.invoke.mockResolvedValueOnce(state(1));
    const edits = new Edits(4);
    await edits.refresh();

    core.invoke.mockRejectedValueOnce("a document must keep at least one page");
    await expect(edits.delete(0)).rejects.toBe("a document must keep at least one page");
    expect(core.invoke).toHaveBeenLastCalledWith("page_delete", {
      doc: 4,
      page: 1,
    });
  });

  it("turns a destination slot into the neighbour the model accepts", async () => {
    const opened = state(4);
    core.invoke.mockResolvedValueOnce(opened);
    const edits = new Edits(9);
    await edits.refresh();

    // The first page to the last slot. The anchor is read out of the order
    // *without* it: the page that ends up in front of it is the old page 4, id
    // 4 --- reading the order that still holds it would name id 3 and land the
    // page one slot short of where the reader put it.
    core.invoke.mockResolvedValueOnce(opened);
    await edits.move(0, 3);
    expect(core.invoke).toHaveBeenLastCalledWith("page_move", {
      doc: 9,
      page: 1,
      after: 4,
    });
  });

  it("asks the model to reverse the order and adopts what it answers", async () => {
    core.invoke.mockResolvedValueOnce(state(3));
    const edits = new Edits(9);
    await edits.refresh();
    const reversed = state(3);
    reversed.pages.reverse();
    core.invoke.mockResolvedValueOnce(reversed);
    const after = await edits.reverse();
    expect(core.invoke).toHaveBeenLastCalledWith("page_reverse", { doc: 9 });
    expect(after.pages.map((p) => p.id)).toEqual([3, 2, 1]);
    expect(edits.state.pages.map((p) => p.id)).toEqual([3, 2, 1]);
  });

  it.each(["delete", "rotate", "insert", "move", "redact"] as const)(
    "a %s requested while reversing addresses the page and anchor visible when invoked",
    async (action) => {
      const edits = new Edits(9, 4);
      const original = edits.state.pages;
      const reversed = { ...state(4), pages: [...original].reverse() };
      let release!: (state: EditState) => void;
      core.invoke.mockReturnValueOnce(
        new Promise<EditState>((resolve) => {
          release = resolve;
        }),
      );
      const queue = new Serial();
      const reversing = queue.run(() => edits.reverse());
      const command = (() => {
        if (action === "move") return (model: Edits) => model.move(0, 3, original);
        if (action === "redact") {
          const page = original[0]!.id;
          return (model: Edits) => model.redact(page, [10, 20, 30, 40]);
        }
        return queuedPage(edits.map, 0, (model, slot) => {
          if (action === "delete") return model.delete(slot);
          if (action === "rotate") return model.rotate(slot, 1);
          return model.insertPage(slot, [400, 500]);
        });
      })();
      const changing = queue.run(() => command(edits));
      const sent = {
        delete: ["page_delete", { doc: 9, page: 1 }],
        redact: ["redact_mark", { doc: 9, page: 1, area: [10, 20, 30, 40] }],
        rotate: ["page_rotate", { doc: 9, page: 1, turns: 1 }],
        insert: ["page_insert", { doc: 9, after: 1, size: [400, 500] }],
        move: ["page_move", { doc: 9, page: 1, after: 4 }],
      };
      core.invoke.mockImplementationOnce(async (_cmd, args) => ({
        ...reversed,
        pages:
          action === "delete" ? reversed.pages.filter((p) => p.id !== args.page) : reversed.pages,
      }));
      release(reversed);
      await reversing;
      await changing;
      expect(core.invoke).toHaveBeenLastCalledWith(...sent[action]);
      if (action === "delete") expect(edits.state.pages.map((p) => p.id)).toEqual([4, 3, 2]);
    },
  );

  it("drops a queued page edit when its original page was removed", async () => {
    const edits = new Edits(9, 3);
    const removing = queuedPage(edits.map, 0, (model, slot) => model.delete(slot));
    core.invoke.mockResolvedValueOnce({ ...state(3), pages: edits.state.pages.slice(1) });
    await edits.delete(0);
    await removing(edits);
    expect(core.invoke).toHaveBeenCalledTimes(1);
  });

  it("inserts behind the page in a slot, naming it by identity", async () => {
    core.invoke.mockResolvedValueOnce(state(3));
    const edits = new Edits(9);
    await edits.refresh();
    core.invoke.mockResolvedValueOnce(state(4));

    await edits.insertPage(1, [200, 400]);

    expect(core.invoke).toHaveBeenLastCalledWith("page_insert", {
      doc: 9,
      after: 2,
      size: [200, 400],
    });
  });

  it("sends no anchor for an insert at the front", async () => {
    core.invoke.mockResolvedValueOnce(state(3));
    const edits = new Edits(9);
    await edits.refresh();
    core.invoke.mockResolvedValueOnce(state(4));

    await edits.insertPage(null, [200, 400]);

    expect(core.invoke).toHaveBeenLastCalledWith("page_insert", {
      doc: 9,
      after: null,
      size: [200, 400],
    });
  });

  it("does not send an insert for a slot the model has never mentioned", async () => {
    // The distinction the null-versus-undefined comment in `insertPage` is
    // about: a stale press must not become an insert at the front, which is what
    // a single `?? null` would make it.
    core.invoke.mockResolvedValueOnce(state(3));
    const edits = new Edits(9);
    await edits.refresh();
    core.invoke.mockClear();

    await edits.insertPage(7, [200, 400]);

    expect(core.invoke).not.toHaveBeenCalled();
  });

  it("prepares an import by path and names nothing but the document", async () => {
    core.invoke.mockResolvedValueOnce(state(2));
    const edits = new Edits(9);
    await edits.refresh();
    core.invoke.mockResolvedValueOnce({ pending: 4, pages: 8, name: "other.pdf" });

    const prepared = await edits.prepareImport("/tmp/other.pdf");

    expect(core.invoke).toHaveBeenLastCalledWith("page_import_prepare", {
      doc: 9,
      path: "/tmp/other.pdf",
    });
    expect(prepared).toEqual({ pending: 4, pages: 8, name: "other.pdf" });
    expect(edits.state.pages).toHaveLength(2);
  });

  it("imports the named pages behind the page in a slot, and joins the handle the reply names", async () => {
    core.invoke.mockResolvedValueOnce(state(2));
    const edits = new Edits(9);
    await edits.refresh();
    const reply = state(2);
    reply.pages.splice(1, 0, {
      id: pageId(3),
      source: { imported: { source: 1, page: 2 } },
      turns: 0,
    });
    reply.sources = [{ source: 1, doc: 40 }];
    core.invoke.mockResolvedValueOnce(reply);

    const after = await edits.importPages(0, 4, [2]);

    expect(core.invoke).toHaveBeenLastCalledWith("page_import", {
      doc: 9,
      pending: 4,
      after: 1,
      pages: [2],
    });
    // What the viewer is handed, and what the map is built from: both have to
    // carry the handle, or the imported page is drawn from nowhere.
    expect(after.pages[1]?.from).toBe(40);
    expect(edits.map.addressOf(1, 9)).toEqual({ doc: 40, page: 2 });
    expect(edits.state.pages[1]?.from).toBe(40);
  });

  it("releases the file rather than importing for a slot the model has never mentioned", async () => {
    // `insertPage`'s trap with a second half: sending nothing is not enough
    // here, because the backend is holding a file open for this answer and
    // nothing else will end the wait.
    core.invoke.mockResolvedValueOnce(state(3));
    const edits = new Edits(9);
    await edits.refresh();
    core.invoke.mockClear();
    core.invoke.mockResolvedValueOnce(undefined);

    const after = await edits.importPages(7, 4, [0]);

    expect(core.invoke).toHaveBeenCalledTimes(1);
    expect(core.invoke).toHaveBeenLastCalledWith("page_import_cancel", { doc: 9, pending: 4 });
    expect(after.pages).toHaveLength(3);
  });

  it("sends no anchor for a move to the front", async () => {
    core.invoke.mockResolvedValueOnce(state(3));
    const edits = new Edits(9);
    await edits.refresh();

    core.invoke.mockResolvedValueOnce(state(3));
    await edits.move(2, 0);
    expect(core.invoke).toHaveBeenLastCalledWith("page_move", {
      doc: 9,
      page: 3,
      after: null,
    });
  });

  it("names the page after the one being moved for a single step back", async () => {
    // The case the naive arithmetic breaks loudly on rather than quietly: it
    // would name the moved page as its own anchor, which the model refuses.
    core.invoke.mockResolvedValueOnce(state(3));
    const edits = new Edits(9);
    await edits.refresh();

    core.invoke.mockResolvedValueOnce(state(3));
    await edits.move(0, 1);
    expect(core.invoke).toHaveBeenLastCalledWith("page_move", {
      doc: 9,
      page: 1,
      after: 2,
    });
  });

  it("names the page before the destination for a step towards the front", async () => {
    core.invoke.mockResolvedValueOnce(state(4));
    const edits = new Edits(9);
    await edits.refresh();

    core.invoke.mockResolvedValueOnce(state(4));
    await edits.move(3, 2);
    expect(core.invoke).toHaveBeenLastCalledWith("page_move", {
      doc: 9,
      page: 4,
      after: 2,
    });
  });

  it("sends nothing for a move that changes no order", async () => {
    core.invoke.mockResolvedValueOnce(state(3));
    const edits = new Edits(9);
    await edits.refresh();
    core.invoke.mockReset();

    // Onto its own slot, and — after the clamp — onto the end it is already at.
    // A journal entry for a move that moves nothing costs the reader an undo
    // that does nothing visible.
    await edits.move(1, 1);
    await edits.move(0, -4);
    await edits.move(2, 9);
    expect(core.invoke).not.toHaveBeenCalled();

    // The control: the same clamp on a page that is *not* already at that end
    // is a real move, so the three above are silent because they change nothing
    // rather than because a destination past the end is dropped.
    core.invoke.mockResolvedValueOnce(state(3));
    await edits.move(0, 9);
    expect(core.invoke).toHaveBeenLastCalledWith("page_move", {
      doc: 9,
      page: 1,
      after: 3,
    });
  });

  it("does not send a move for a slot the model has never mentioned", async () => {
    const edits = new Edits(9);
    await edits.move(0, 1);
    expect(core.invoke).not.toHaveBeenCalled();
  });

  it("builds the map from the pages the last reply carried", async () => {
    const opened = state(3);
    core.invoke.mockResolvedValueOnce(opened);
    const edits = new Edits(6);
    await edits.refresh();
    expect(edits.map.sources()).toEqual([0, 1, 2]);

    // Page 2 deleted: the reply is the whole order, and the map is a reading of
    // it rather than an edit applied to the previous one.
    core.invoke.mockResolvedValueOnce({
      ...opened,
      pages: [opened.pages[0], opened.pages[2]],
    });
    await edits.delete(1);
    expect(edits.map.sources()).toEqual([0, 2]);
    expect(edits.map.slotOf(1)).toBeUndefined();
  });

  it("reports no turn for a slot the model does not have", () => {
    // Rather than `undefined` flowing into the layout arithmetic, which is the
    // failure `ipc.ts` describes: a page laid out at NaN rather than an error.
    expect(new Edits(1).turnsOf(9)).toBe(0);
  });

  it("carries the document handle so a caller cannot pass the wrong one", async () => {
    core.invoke.mockResolvedValue(state(1));
    const edits = new Edits(12);
    await edits.refresh();
    await edits.undo();
    await edits.redo();
    for (const call of core.invoke.mock.calls) {
      expect(call[1]).toMatchObject({ doc: 12 });
    }
  });

  it("names the open document and no destination when it saves in place", async () => {
    // The absence of a `path` is the whole of it. A save in place that carried
    // one would be `save_copy` under another name, and the backend would take
    // whatever it was given --- which on a mistyped call is a second file
    // written while the reader is told their document was saved.
    core.invoke.mockResolvedValueOnce(state(2, { 0: 1 }));
    const edits = new Edits(5);
    await edits.refresh();

    core.invoke.mockResolvedValueOnce(undefined);
    await edits.save("/in.pdf");
    expect(core.invoke).toHaveBeenLastCalledWith("save_document", {
      doc: 5,
      source: "/in.pdf",
    });
  });

  it("does not clear dirty when a copy is written", async () => {
    // The journal is still the journal. Reporting the document as clean after a
    // copy would claim the *open* file matches what is on disk, which it does
    // not --- a copy was written somewhere else.
    core.invoke.mockResolvedValueOnce(state(2, { 0: 1 }));
    const edits = new Edits(5);
    await edits.refresh();
    expect(edits.dirty).toBe(true);

    core.invoke.mockResolvedValueOnce(undefined);
    await edits.saveCopy("/in.pdf", "/out.pdf");
    expect(edits.dirty).toBe(true);
    expect(core.invoke).toHaveBeenLastCalledWith("save_copy", {
      doc: 5,
      source: "/in.pdf",
      path: "/out.pdf",
    });
  });

  it("sends the page's id rather than its slot when a mark is made", async () => {
    // The same reason `rotate` sends an id, one degree sharper: a mark carries
    // *coordinates*, so a stale slot would put a reader's highlight on a
    // different page at the place the words used to be.
    //
    // **Takes an id and sends it verbatim.** It took a slot and looked the id
    // up, which is the same answer for every caller that held a slot and the
    // wrong answer for the one that held an id --- see `Edits.mark`. `pageId(3)`
    // is the third page of an unedited document; a version that still indexed
    // would send 4 here, and a slot 3 does not have.
    core.invoke.mockResolvedValueOnce(state(3));
    const edits = new Edits(9);
    await edits.refresh();

    core.invoke.mockResolvedValueOnce(state(3, {}, [mark(1, 3)]));
    const after = await edits.mark("highlight", pageId(3), [10, 20, 30, 40], [], "a note");
    expect(core.invoke).toHaveBeenLastCalledWith("annot_mark", {
      doc: 9,
      mark: {
        kind: "highlight",
        page: 3,
        quads: [10, 20, 30, 40],
        strokes: [],
        stamp: null,
        reply_to: null,
        color: [1, 0.9, 0.2],
        width: INK_WIDTH,
        author: "",
        note: "a note",
      },
    });
    expect(after.marks).toHaveLength(1);
    expect(edits.state.marks[0]?.id).toBe(1);
  });

  it("sends the physical nib and its page unit when drawing on a scaled page", async () => {
    const edits = new Edits(9, 1);
    core.invoke.mockResolvedValueOnce([2]).mockResolvedValueOnce(state(1));
    await edits.mark("ink", pageId(1), [], [[1, 2, 4, 5]], "", null, null, null, 5);
    expect(core.invoke).toHaveBeenCalledWith("page_units", { doc: 9, pages: [0] });
    expect(core.invoke).toHaveBeenLastCalledWith(
      "annot_mark",
      expect.objectContaining({
        doc: 9,
        unit: 2,
        mark: expect.objectContaining({ kind: "ink", width: 5 }),
      }),
    );
  });

  it("sends a form field with its kind and its name, and a kind with nothing else", async () => {
    core.invoke.mockResolvedValueOnce(state(3));
    const edits = new Edits(9);
    await edits.refresh();

    core.invoke.mockResolvedValueOnce([2]).mockResolvedValueOnce(state(3));
    await edits.mark(
      "field",
      pageId(1),
      [10, 20, 110, 40],
      [],
      "Text 1",
      null,
      null,
      null,
      INK_WIDTH,
      undefined,
      { kind: "multiline", border: true },
    );
    expect(core.invoke).toHaveBeenLastCalledWith("annot_mark", {
      doc: 9,
      unit: 2,
      mark: {
        kind: "field",
        page: 1,
        quads: [10, 20, 110, 40],
        strokes: [],
        stamp: null,
        field: { kind: "multiline", border: true },
        reply_to: null,
        color: [0.15, 0.35, 0.9],
        width: INK_WIDTH,
        author: "",
        note: "Text 1",
      },
    });
    // The control is the test above: a highlight's payload has no `field` key.
  });

  it("sends a resize as the mark and its new rectangle", async () => {
    core.invoke.mockResolvedValueOnce(state(3));
    const edits = new Edits(9);
    await edits.refresh();
    core.invoke.mockResolvedValueOnce(state(3, {}, [mark(4, 1)]));
    const after = await edits.resize(4, [10, 20, 60, 50]);
    expect(core.invoke).toHaveBeenLastCalledWith("annot_resize", {
      doc: 9,
      mark: 4,
      rect: [10, 20, 60, 50],
    });
    expect(after.marks).toHaveLength(1);
  });

  it("sends an arrangement as every move and the gesture's name, in one call", async () => {
    core.invoke.mockResolvedValueOnce(state(3));
    const edits = new Edits(9);
    await edits.refresh();
    core.invoke.mockClear();
    core.invoke.mockResolvedValueOnce(state(3, {}, [mark(4, 1), mark(5, 1)]));
    const moves = [
      { mark: 4, rect: [10, 20, 60, 50] as [number, number, number, number] },
      { mark: 5, rect: [10, 80, 90, 95] as [number, number, number, number] },
    ];
    const after = await edits.arrange(moves, 7);
    expect(core.invoke).toHaveBeenCalledTimes(1);
    expect(core.invoke).toHaveBeenLastCalledWith("annot_arrange", { doc: 9, moves, sweep: 7 });
    expect(after.marks).toHaveLength(2);
  });

  it("sends each kind with its own colour", async () => {
    // The colour is the one thing this side of the boundary decides, and the
    // two lines are deliberately not the wash's yellow: a 1.3 pt yellow rule on
    // white paper is close to invisible where the same yellow over a whole line
    // of text is right. Asserted as a set of three rather than one at a time,
    // so a table that gave every kind the same colour cannot pass.
    core.invoke.mockResolvedValueOnce(state(3));
    const edits = new Edits(9);
    await edits.refresh();

    const sent: Record<string, [number, number, number]> = {};
    for (const kind of ["highlight", "underline", "strikeout"] as const) {
      core.invoke.mockResolvedValueOnce(state(3, {}, []));
      await edits.mark(kind, pageId(3), [10, 20, 30, 40]);
      const call = core.invoke.mock.lastCall as [
        string,
        { mark: { color: [number, number, number] } },
      ];
      sent[kind] = call[1].mark.color;
    }
    expect(sent.highlight).toEqual([1, 0.9, 0.2]);
    expect(sent.underline).not.toEqual(sent.highlight);
    expect(sent.strikeout).toEqual(sent.underline);
  });

  it("sends the reader's colour for every kind, once one is chosen", async () => {
    // The other half of the table above: a chosen colour replaces the kind's
    // own, for *all* of them. Three kinds rather than one, because a rule
    // applied to the highlight alone would leave a reader who picked green with
    // a red underline and nothing saying why.
    core.invoke.mockResolvedValueOnce(state(3));
    const edits = new Edits(9);
    await edits.refresh();

    const green: [number, number, number] = [0.35, 0.8, 0.35];
    for (const kind of ["highlight", "underline", "note"] as const) {
      core.invoke.mockResolvedValueOnce(state(3, {}, []));
      await edits.mark(kind, pageId(3), [10, 20, 30, 40], [], "", green);
      const call = core.invoke.mock.lastCall as [
        string,
        { mark: { color: [number, number, number] } },
      ];
      expect(call[1].mark.color).toEqual(green);
    }
  });

  it("does not send a mark for a page the model has never mentioned", async () => {
    core.invoke.mockResolvedValueOnce(state(2));
    const edits = new Edits(9);
    await edits.refresh();
    core.invoke.mockClear();

    await edits.mark("highlight", pageId(7), [10, 20, 30, 40]);
    expect(core.invoke).not.toHaveBeenCalled();
  });

  it("sends a mark on the last page, which is where the slot lookup lost it", async () => {
    // **The case that made the defect look like nothing happening at all.** A
    // shape drawn anywhere but the last page was written one page further on,
    // which a reader could at least find; on the last page the id was one past
    // the end of `pages`, the lookup answered `undefined`, and the method
    // returned the state it already held --- no command, no refusal, no message.
    // The reader saw their ellipse vanish when they let go.
    //
    // Three pages, so `pageId(3)` is the last of them and is also the id the
    // *old* code would have needed a fourth page to resolve.
    core.invoke.mockResolvedValueOnce(state(3));
    const edits = new Edits(9);
    await edits.refresh();
    core.invoke.mockClear();

    core.invoke.mockResolvedValueOnce(state(3, {}, [mark(1, 3)]));
    const after = await edits.mark("ellipse", pageId(3), [10, 20, 30, 40]);
    expect(core.invoke).toHaveBeenCalledTimes(1);
    expect(core.invoke.mock.lastCall?.[1]).toMatchObject({
      mark: { kind: "ellipse", page: 3 },
    });
    expect(after.marks).toHaveLength(1);
  });

  it.each([1, 2])("inserts a matching blank in physical points at user unit %i", async (unit) => {
    const edits = new Edits(9, 1);
    core.invoke.mockImplementation(async (command: string) => {
      if (command === "page_geometry") return { width_pt: 400 / unit, height_pt: 600 / unit };
      if (command === "page_units") return [unit];
      return state(2);
    });
    await edits.insertMatchingPage(0);
    expect(core.invoke).toHaveBeenLastCalledWith("page_insert", {
      doc: 9,
      after: 1,
      size: [400, 600],
    });
  });

  it.each([
    [1, 600, 400],
    [2, 400, 600],
    [3, 600, 400],
  ])("matches the pending turn %i on file and inserted pages", async (turns, width, height) => {
    for (const source of [{ baseline: 0 }, { blank: { width: 400, height: 600 } }]) {
      const opened = state(1, { 0: turns });
      opened.pages[0]!.source = source;
      core.invoke.mockImplementation(async (command: string) => {
        if (command === "page_geometry") return { width_pt: 200, height_pt: 300 };
        if (command === "page_units") return [2];
        return opened;
      });
      const edits = new Edits(9);
      await edits.refresh();
      await edits.insertMatchingPage(0);
      expect(core.invoke).toHaveBeenLastCalledWith("page_insert", {
        doc: 9,
        after: 1,
        size: [width, height],
      });
    }
  });

  it.each([true, false])(
    "a save waits for every search mark and sees batch success %s",
    async (success) => {
      const edits = new Edits(9, 1);
      let answer!: (result: EditState | null) => void;
      const queued = new Promise<EditState | null>((resolve) => {
        answer = resolve;
      });
      const marking = edits.trackMarkBatch(queued, "search failed");
      let saved = false;
      const saving = edits.markBatchFailure().then((reason) => {
        saved = !reason;
        return !reason;
      });
      await Promise.resolve();
      expect(saved).toBe(false);
      answer(success ? state(1) : null);
      expect(await saving).toBe(success);
      await marking;
      expect(await edits.markBatchFailure()).toBeUndefined();
    },
  );

  it("sends the region and the page's own id when one is redacted", async () => {
    core.invoke.mockResolvedValueOnce(state(3));
    const edits = new Edits(9);
    await edits.refresh();

    core.invoke.mockResolvedValueOnce({
      ...state(3),
      redactions: [{ id: 1, page: pageId(3), area: [10, 20, 30, 40] }],
    });
    const after = await edits.redact(pageId(3), [10, 20, 30, 40]);
    expect(core.invoke).toHaveBeenLastCalledWith("redact_mark", {
      doc: 9,
      page: 3,
      area: [10, 20, 30, 40],
    });
    // The reply is adopted, so the review list a panel reads is the backend's
    // answer rather than anything computed here.
    expect(after.redactions).toHaveLength(1);
    expect(edits.state.redactions.map((r) => r.area)).toEqual([[10, 20, 30, 40]]);
    // The control that a redaction is not a mark: nothing arrived in the list a
    // save writes from.
    expect(edits.state.marks).toEqual([]);
  });

  it("refuses the whole pending search batch if a matched character falls outside the surviving regions", async () => {
    const edits = new Edits(9);
    core.invoke.mockResolvedValueOnce(state(1));
    await edits.refresh();
    core.invoke.mockClear().mockResolvedValueOnce([1]);
    const batch = edits.redactText([
      {
        page: pageId(1),
        quads: [10, 10, 20, 20, 10, 40, 10.1, 40.1],
        hit: {
          index: 0,
          centres: [
            { x: 15, y: 15 },
            { x: 10.05, y: 40.05 },
          ],
        },
      },
    ]);
    const pending = edits.trackMarkBatch(
      batch.catch(() => null),
      "search failed",
    );
    const failure = edits.markBatchFailure();
    await expect(batch).rejects.toThrow("not be located in full");
    await pending;
    expect(await failure).toBe("search failed");
    expect(core.invoke.mock.calls.map((call) => call[0])).toEqual(["page_units"]);
  });

  it("uses physical side lengths for text redactions and sends native rectangles in page order", async () => {
    const baseline = state(3);
    core.invoke.mockResolvedValueOnce(baseline);
    const edits = new Edits(9);
    await edits.refresh();
    core.invoke.mockResolvedValueOnce([2, 0.5]).mockResolvedValueOnce(baseline);
    const quads = [1, 2, 1.25, 3, 4, 5, 6, 7];
    await edits.redactText([
      { page: pageId(3), quads },
      { page: pageId(1), quads },
    ]);
    expect(core.invoke).toHaveBeenCalledWith("page_units", { doc: 9, pages: [2, 0] });
    expect(core.invoke).toHaveBeenLastCalledWith("redact_marks", {
      doc: 9,
      regions: [
        [3, [1, 2, 1.25, 3]],
        [3, [4, 5, 6, 7]],
        [1, [4, 5, 6, 7]],
      ],
    });
    core.invoke.mockClear().mockResolvedValueOnce([2]);
    await expect(
      edits.redactText([
        { page: pageId(3), quads },
        { page: pageId(1), quads },
      ]),
    ).rejects.toThrow("invalid user unit");
    expect(core.invoke).toHaveBeenCalledTimes(1);
  });

  it("does not send a redaction for a page the model has never mentioned", async () => {
    // `Edits.mark`'s guard for the redaction door, and the consequence is
    // sharper: a region is placed by coordinates, so a page the model has lost
    // would put the marking somewhere the reader never looked.
    core.invoke.mockResolvedValueOnce(state(2));
    const edits = new Edits(9);
    await edits.refresh();
    core.invoke.mockClear();

    await edits.redact(pageId(7), [10, 20, 30, 40]);
    expect(core.invoke).not.toHaveBeenCalled();
  });

  it("sends the redaction's own id when one is taken back off", async () => {
    core.invoke.mockResolvedValueOnce({
      ...state(2),
      redactions: [
        { id: 4, page: pageId(1), area: [10, 20, 30, 40] },
        { id: 5, page: pageId(2), area: [50, 60, 70, 80] },
      ],
    });
    const edits = new Edits(3);
    await edits.refresh();

    core.invoke.mockResolvedValueOnce({
      ...state(2),
      redactions: [{ id: 5, page: pageId(2), area: [50, 60, 70, 80] }],
    });
    await edits.unredact(4);
    expect(core.invoke).toHaveBeenLastCalledWith("redact_remove", {
      doc: 3,
      redaction: 4,
    });
    expect(edits.state.redactions.map((r) => r.id)).toEqual([5]);
  });

  it("sends the source, the destination and the fill when an image-only redacted copy is made", async () => {
    core.invoke.mockResolvedValueOnce({
      regions: 2,
      shows: 0,
      verified: true,
      why: [],
      changed: false,
    });
    const edits = new Edits(17, 3);

    await expect(edits.redactRasterCopy("source.pdf", "masked.pdf", "red")).resolves.toMatchObject({
      regions: 2,
      verified: true,
    });
    expect(core.invoke).toHaveBeenLastCalledWith("redact_raster_copy", {
      doc: 17,
      source: "source.pdf",
      path: "masked.pdf",
      fill: "red",
    });
  });

  it("sends the chosen language with the recognition", async () => {
    core.invoke.mockResolvedValue({
      pages: [],
      alreadyText: [],
      nothingRead: [],
      refused: [],
      tooLarge: [],
      engine: "vision",
    });
    const edits = new Edits(17, 3);

    await edits.ocrCopy("scan.pdf", "scan searchable.pdf", 4, "de-DE");
    expect(core.invoke).toHaveBeenLastCalledWith("ocr_copy", {
      doc: 17,
      source: "scan.pdf",
      path: "scan searchable.pdf",
      run: 4,
      language: "de-DE",
    });
    // And the recogniser's own choice is sent as null, not left out, so the
    // arguments have one shape whatever was chosen.
    await edits.ocrCopy("scan.pdf", "scan searchable.pdf", 5, null);
    expect(core.invoke).toHaveBeenLastCalledWith(
      "ocr_copy",
      expect.objectContaining({ run: 5, language: null }),
    );
  });

  it("sends the mark's own id when one is removed", async () => {
    // A mark is addressed by identity all the way through: there is no slot
    // that names one, and its position in `marks` moves whenever an earlier
    // mark is removed.
    core.invoke.mockResolvedValueOnce(state(2, {}, [mark(4, 1), mark(5, 2)]));
    const edits = new Edits(3);
    await edits.refresh();

    core.invoke.mockResolvedValueOnce(state(2, {}, [mark(5, 2)]));
    await edits.unmark(4);
    expect(core.invoke).toHaveBeenLastCalledWith("annot_remove", {
      doc: 3,
      mark: 4,
      sweep: 0,
    });
    expect(edits.state.marks.map((m) => m.id)).toEqual([5]);
  });

  it("carries the gesture a sweep gave it, on both of its commands", async () => {
    // The two halves of one release of the eraser go out as two commands, and
    // the only thing tying them together on the wire is this number. Zero is
    // what a caller outside a gesture sends, which is every caller but the
    // eraser -- so both spellings are checked, and against the same command.
    core.invoke.mockResolvedValueOnce(state(2, {}, [mark(4, 1), mark(5, 2)]));
    const edits = new Edits(3);
    await edits.refresh();

    core.invoke.mockResolvedValue(state(2, {}, [mark(4, 1), mark(5, 2)]));
    await edits.erase(4, [1], 12);
    expect(core.invoke).toHaveBeenLastCalledWith("annot_erase", {
      doc: 3,
      mark: 4,
      remove: [1],
      sweep: 12,
    });
    await edits.unmark(5, 12);
    expect(core.invoke).toHaveBeenLastCalledWith("annot_remove", {
      doc: 3,
      mark: 5,
      sweep: 12,
    });
    await edits.erase(4, [1]);
    expect(core.invoke).toHaveBeenLastCalledWith("annot_erase", {
      doc: 3,
      mark: 4,
      remove: [1],
      sweep: 0,
    });
  });

  it("sends the mark's own id and the whole note when one is typed", async () => {
    // Addressed by identity, like the removal above -- and the *whole* note,
    // because the model takes a version rather than an edit to one. A caller
    // that sent only what changed would need the model to hold a cursor.
    core.invoke.mockResolvedValueOnce(state(2, {}, [mark(4, 1)]));
    const edits = new Edits(3);
    await edits.refresh();

    core.invoke.mockResolvedValueOnce(state(2, {}, [mark(4, 1)]));
    await edits.renote(4, "ask about this");
    expect(core.invoke).toHaveBeenLastCalledWith("annot_note", {
      doc: 3,
      mark: 4,
      note: "ask about this",
    });
  });

  it("carries the marks a reply brought, and drops the ones it did not", async () => {
    // The cache is replaced by each answer rather than merged into. A merge
    // would leave an undone mark on screen, which is the one failure undo
    // exists to prevent.
    core.invoke.mockResolvedValueOnce(state(1, {}, [mark(1, 1), mark(2, 1)]));
    const edits = new Edits(1);
    await edits.refresh();
    expect(edits.state.marks).toHaveLength(2);

    core.invoke.mockResolvedValueOnce(state(1));
    await edits.undo();
    expect(edits.state.marks).toEqual([]);
  });
});

it("sends the new password with a protected copy, and null to remove one", async () => {
  core.invoke.mockReset();
  core.invoke.mockResolvedValue({ changed: false });
  const edits = new Edits(7, 1, async () => {});
  await edits.protectCopy("source", "copy", "tr0ub4dor");
  expect(core.invoke).toHaveBeenLastCalledWith("protect_copy", {
    doc: 7,
    source: "source",
    path: "copy",
    password: "tr0ub4dor",
  });
  await edits.protectCopy("source", "copy", null);
  expect(core.invoke).toHaveBeenLastCalledWith("protect_copy", {
    doc: 7,
    source: "source",
    path: "copy",
    password: null,
  });
});

it("asks what a smaller copy comes to without asking for consent, and writes one with it", async () => {
  core.invoke.mockReset();
  core.invoke.mockResolvedValue({ changed: false });
  let asked = 0;
  const edits = new Edits(7, 1, async () => {
    asked += 1;
  });
  const pictures = { dpi: 150, quality: 75, jpeg: true };
  await edits.compressEstimate("source", pictures);
  expect(core.invoke).toHaveBeenLastCalledWith("compress_estimate", {
    doc: 7,
    source: "source",
    pictures,
  });
  await edits.compressEstimate("source", null);
  expect(core.invoke).toHaveBeenLastCalledWith("compress_estimate", {
    doc: 7,
    source: "source",
    pictures: null,
  });
  expect(asked).toBe(0);
  await edits.compressCopy("source", "copy", pictures);
  expect(core.invoke).toHaveBeenLastCalledWith("compress_copy", {
    doc: 7,
    source: "source",
    path: "copy",
    pictures,
  });
  await edits.compressCopy("source", "copy", null);
  expect(core.invoke).toHaveBeenLastCalledWith("compress_copy", {
    doc: 7,
    source: "source",
    path: "copy",
    pictures: null,
  });
  expect(asked).toBe(2);
});

it("sends the colour of the boxes with both redactions", async () => {
  // The backend fills black when it is told nothing, so a colour dropped here
  // is a reader who chose red and got black with nothing saying so.
  const edits = new Edits(7, 1, async () => {});
  core.invoke.mockResolvedValue({});
  await edits.redactCopy("source", "copy", "red");
  expect(core.invoke).toHaveBeenLastCalledWith("redact_copy", {
    doc: 7,
    source: "source",
    path: "copy",
    fill: "red",
  });
  await edits.redactDocument("source", "white");
  expect(core.invoke).toHaveBeenLastCalledWith("redact_document", {
    doc: 7,
    source: "source",
    fill: "white",
  });
});

it("awaits save consent before every writing command and sends nothing when declined", async () => {
  const writes = [
    (e: Edits) => e.save("source"),
    (e: Edits) => e.saveCopy("source", "copy"),
    (e: Edits) => e.redactCopy("source", "copy", "black"),
    (e: Edits) => e.redactRasterCopy("source", "copy", "black"),
    (e: Edits) => e.ocrCopy("source", "copy", 1, null),
    (e: Edits) => e.protectCopy("source", "copy", "tr0ub4dor"),
    (e: Edits) => e.protectCopy("source", "copy", null),
    (e: Edits) => e.compressCopy("source", "copy", null),
    (e: Edits) => e.redactDocument("source", "black"),
    (e: Edits) => e.extractPages("source", "copy", [0]),
    (e: Edits) => e.splitDocument("source", "copy", [[0]]),
    (e: Edits) => e.mergeDocuments("source", "copy", ["other"]),
  ];
  for (const write of writes) {
    core.invoke.mockReset();
    const refusal = new Error("declined");
    await expect(
      write(
        new Edits(7, 1, async () => {
          throw refusal;
        }),
      ),
    ).rejects.toBe(refusal);
    expect(core.invoke).not.toHaveBeenCalled();
    let consent!: () => void;
    const pending = write(
      new Edits(
        7,
        1,
        () =>
          new Promise<void>((resolve) => {
            consent = resolve;
          }),
      ),
    );
    expect(core.invoke).not.toHaveBeenCalled();
    consent();
    await pending;
    expect(core.invoke).toHaveBeenCalledOnce();
  }
});

describe("the mark an edit made", () => {
  /** A model holding `marks`, as much of one as `markMade` reads. */
  const holding = (marks: MarkView[]) =>
    ({ state: { ...NOTHING_OPEN, marks } }) as unknown as Edits;
  const with_ = (marks: MarkView[]): EditState => ({ ...NOTHING_OPEN, marks });

  it("is the one in the answer that the model did not hold when the edit ran", async () => {
    const model = holding([mark(1, 1), mark(2, 1)]);
    const made = await markMade(
      (run) => run(model),
      async () => with_([mark(1, 1), mark(3, 1), mark(2, 1)]),
    );
    expect(made?.id).toBe(3);
  });

  it("is judged against the model as the queue reached it, not as it was when asked", async () => {
    // Another mark landed between the asking and the running: the queue ran an
    // earlier edit first. It is in the answer and it is not the one made here.
    const model = holding([mark(1, 1)]);
    const queued = async (run: (edits: Edits) => Promise<EditState>) => {
      (model as unknown as { state: EditState }).state = with_([mark(1, 1), mark(2, 1)]);
      return run(model);
    };
    const made = await markMade(queued, async () => with_([mark(1, 1), mark(2, 1), mark(3, 1)]));
    expect(made?.id).toBe(3);
  });

  it("is nothing when the model answered with the marks it had", async () => {
    const model = holding([mark(1, 1)]);
    expect(
      await markMade(
        (run) => run(model),
        async () => with_([mark(1, 1)]),
      ),
    ).toBeUndefined();
  });

  it("is nothing when the view adopted no state, whatever the model answered", async () => {
    const model = holding([mark(1, 1)]);
    const gone = async (run: (edits: Edits) => Promise<EditState>) => {
      await run(model);
      return null;
    };
    expect(await markMade(gone, async () => with_([mark(1, 1), mark(2, 1)]))).toBeUndefined();
  });

  it("is nothing when the edit was refused before it ran", async () => {
    let ran = false;
    const made = await markMade(
      async () => null,
      async () => {
        ran = true;
        return with_([mark(9, 1)]);
      },
    );
    expect(made).toBeUndefined();
    expect(ran).toBe(false);
  });
});
