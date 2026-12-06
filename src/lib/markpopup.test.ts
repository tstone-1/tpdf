import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { MarkPopup, TOGETHER } from "./markpopup";
import { SAVED_BASE } from "./savedfields";
import { DEFAULT_SWATCH, PALETTE } from "./markcolors";
import { pageId, type MarkView } from "./pages";
import type { Anchor } from "./popup";
import { installFakeDom, type FakeDom, type FakeElement } from "./testdom";
import { INK_WIDTH } from "./markband";

/** One of the reader's own marks, with the fields a test is not about filled in. */
function mark(over: Partial<MarkView> & { id: number }): MarkView {
  return {
    kind: "highlight",
    stamp: null,
    page: pageId(1),
    quads: [72, 100, 300, 118],
    strokes: [],
    color: [1, 0.9, 0.2],
    width: INK_WIDTH,
    note: "",
    lines: [],
    ...over,
  };
}

/** A mark's rectangle on screen, in the host's coordinates. */
function anchor(over: Partial<Anchor> = {}): Anchor {
  return { left: 100, top: 200, right: 300, bottom: 218, ...over };
}

describe("MarkPopup", () => {
  let dom: FakeDom;
  let sent: string[];
  /** Every id the box reported opening on, and every close as `null`. */
  let opened: (number | null)[];
  /** Every text the box reported holding, with the mark it was open on. */
  let drafts: string[];
  let closed: number;

  beforeEach(() => {
    dom = installFakeDom();
    sent = [];
    opened = [];
    drafts = [];
    closed = 0;
  });

  afterEach(() => {
    dom.restore();
  });

  function popup(
    onNote: (id: number, note: string) => unknown = (id, note) => sent.push(`note:${id}:${note}`),
  ): MarkPopup {
    dom.root.clientWidth = 900;
    dom.root.clientHeight = 700;
    return new MarkPopup(dom.root as unknown as HTMLElement, {
      onNote,
      onRecolor: (id, color) => sent.push(`color:${id}:${color.join(",")}`),
      onRemove: (id) => sent.push(`remove:${id}`),
      onClose: () => {
        closed += 1;
      },
      // A list of its own, and not `sent`: this fires on every open and close,
      // so folding it in would put a line in front of every assertion below
      // about what the box sends on the reader's behalf.
      onOpen: (id) => opened.push(id),
      onDraft: (id, note) => drafts.push(`${id}:${note}`),
    });
  }

  it("commits a formatting-only edit and accepts it as the new baseline", async () => {
    const written = vi.fn();
    const note = popup(written);
    note.show(mark({ id: 3, note: "Read this" }), anchor(), true);
    const bold = document.createElement("b");
    bold.append("this");
    note.field.replaceChildren("Read ", bold);
    (note.field as unknown as FakeElement).dispatch("input", {});
    expect(note.hasDraft).toBe(true);
    await note.saveDraft();
    expect(written).toHaveBeenCalledWith(3, "Read this", [[5, 9, 1]]);
    expect(note.hasDraft).toBe(false);
  });

  it("keeps a pending draft and its formatting when dismissal or switching is refused", async () => {
    let refuse!: (reason: string) => void;
    let answer: unknown = new Promise<string>((resolve) => {
      refuse = resolve;
    });
    const note = popup(() => answer);
    note.show(mark({ id: 7, note: "old" }), anchor(), false);
    const bold = document.createElement("b");
    bold.append("new");
    note.field.replaceChildren(bold);
    (note.field as unknown as FakeElement).dispatch("input", {});
    note.hide();
    note.show(mark({ id: 8 }), anchor(), false);
    expect(note.openId).toBe(7);
    const saved = note.saveDraft();
    refuse("refused");
    await expect(saved).rejects.toThrow("refused");
    expect(note.body).toEqual({ note: "new", styles: [[0, 3, 1]] });
    expect(note.hasDraft).toBe(true);
    answer = undefined;
    note.show(mark({ id: 8 }), anchor(), false);
    expect(note.openId).toBe(8);
  });

  it("keeps a refused clipboard draft open for retry", async () => {
    let answer: string | undefined = "note refused";
    const note = popup(() => answer);
    note.show(mark({ id: 7, kind: "textbox" }), anchor(), false);
    note.field.value = "still typing";
    await expect(note.saveDraft()).rejects.toThrow("note refused");
    expect([note.openId, note.text, note.hasDraft]).toEqual([7, "still typing", true]);
    answer = undefined;
    await note.saveDraft();
    expect([note.openId, note.text, note.hasDraft]).toEqual([7, "still typing", false]);
  });

  /**
   * The box a reader types in.
   *
   * Found rather than indexed. It was `children[1]` and the swatch row took that
   * slot, which is the trap about a check named by its position in a list ---
   * every test here that types would have failed together, all of them pointing
   * at the note rather than at the row that moved it.
   */
  function box(note: MarkPopup): { value: string } {
    const field = (note.node as unknown as { children: { value?: string }[] }).children.find(
      (child) => typeof child.value === "string",
    );
    if (!field) throw new Error("the popup has no box to type in");
    return field as { value: string };
  }

  /** Dispatches one event to the button with this label. */
  function buttonEvent(note: MarkPopup, text: string, event: string, button = 0): void {
    const rows = note.node as unknown as {
      children: {
        children: { textContent: string; dispatch: (t: string, e: object) => void }[];
      }[];
    };
    for (const row of rows.children) {
      for (const child of row.children ?? []) {
        if (child.textContent === text) {
          child.dispatch(event, { button });
          return;
        }
      }
    }
    throw new Error(`no button says ${text}`);
  }

  /** Every string the box shows, flattened out of its rows. */
  function labels(note: MarkPopup): string[] {
    const rows = note.node as unknown as {
      children: { textContent?: string; children?: { textContent: string }[] }[];
    };
    const found: string[] = [];
    for (const row of rows.children) {
      for (const child of row.children ?? []) found.push(child.textContent);
    }
    return found;
  }

  /** The swatch labelled `name`, as the fake DOM lets a test poke it. */
  function swatch(
    note: MarkPopup,
    name: string,
  ): {
    getAttribute: (n: string) => string | null;
    dispatch: (t: string, e: object) => void;
  } {
    const found = (
      note.colorButtons as unknown as {
        getAttribute: (n: string) => string | null;
        dispatch: (t: string, e: object) => void;
      }[]
    ).find((button) => button.getAttribute("aria-label") === name);
    if (!found) throw new Error(`no swatch called ${name}`);
    return found;
  }

  it("offers color on a new field and hides every swatch on a saved field", () => {
    const note = popup();
    note.show(mark({ kind: "field", id: 5 }), anchor(), false);
    expect(note.colorButtons.every((button) => !button.hidden)).toBe(true);
    note.show(mark({ kind: "field", id: SAVED_BASE }), anchor(), false);
    expect(note.colorButtons.every((button) => button.hidden)).toBe(true);
  });

  it("updates the color while preserving a draft across a model update", () => {
    const note = popup();
    const original = mark({ id: 4, note: "saved" });
    note.show(original, anchor(), false);
    note.field.value = "typing";
    note.syncMark({ ...original, note: "reverted", color: [0.35, 0.8, 0.35] });
    expect(note.text).toBe("typing");
    expect(swatch(note, "yellow").getAttribute("aria-pressed")).toBe("false");
  });

  it("offers every colour a mark can be, and not the default", () => {
    // The row is six of `PALETTE`'s seven. The seventh means "each kind's own
    // colour", which is a fact about marks nobody has made yet and is not a
    // colour a swatch could be drawn in --- see the module note. Asserted from
    // `PALETTE` rather than from a list written twice, so a colour added there
    // appears here without this test being the thing that forgets.
    const note = popup();
    const shown = note.colorButtons.map((button) =>
      (button as unknown as { getAttribute: (n: string) => string | null }).getAttribute(
        "aria-label",
      ),
    );
    expect(shown).toEqual(PALETTE.filter((entry) => entry.rgb !== null).map((entry) => entry.name));
    expect(shown).not.toContain(DEFAULT_SWATCH.name);
    expect(shown.length).toBeGreaterThan(1);
  });

  it("shows which colour the mark it is open on is drawn in", () => {
    const note = popup();
    note.show(mark({ id: 7, color: [0.35, 0.8, 0.35] }), anchor(), false);
    expect(swatch(note, "green").getAttribute("aria-pressed")).toBe("true");
    expect(swatch(note, "yellow").getAttribute("aria-pressed")).toBe("false");

    // And follows the mark, for the reason the kind's labels do: a box built
    // once would keep the first mark's colour ringed over the second's.
    note.show(mark({ id: 8, color: [1, 0.9, 0.2] }), anchor(), false);
    expect(swatch(note, "yellow").getAttribute("aria-pressed")).toBe("true");
    expect(swatch(note, "green").getAttribute("aria-pressed")).toBe("false");
  });

  it("sends a colour the mark is not, and nothing for the one it is", () => {
    const note = popup();
    note.show(mark({ id: 7, color: [1, 0.9, 0.2] }), anchor(), false);

    swatch(note, "green").dispatch("pointerdown", { button: 2 });
    expect(sent).toEqual([]);
    swatch(note, "green").dispatch("pointerdown", { button: 2 });
    expect(sent).toEqual([]);
    swatch(note, "green").dispatch("click", {});
    expect(sent).toEqual(["color:7:0.35,0.8,0.35"]);

    // The comparison `edits.ts` says lives here. Without it a reader pressing
    // the swatch that is already ringed spends an undo step on nothing --- and
    // the row is exactly where that press happens, because the ring is what
    // invites it.
    swatch(note, "green").dispatch("click", {});
    expect(sent).toEqual(["color:7:0.35,0.8,0.35"]);
  });

  it("rings the colour that was pressed before the model has answered", () => {
    // The row is what the reader is looking at while they press it, so it moves
    // its own ring rather than waiting to be shown again. Without this a press
    // looks ignored until the state reply comes back and the popup is redrawn.
    const note = popup();
    note.show(mark({ id: 7, color: [1, 0.9, 0.2] }), anchor(), false);
    swatch(note, "blue").dispatch("click", {});
    expect(swatch(note, "blue").getAttribute("aria-pressed")).toBe("true");
    expect(swatch(note, "yellow").getAttribute("aria-pressed")).toBe("false");
  });

  it("names the kind of mark it is open on", () => {
    // Both the header and the button, because both said "highlight" when a
    // highlight was the only mark there was. A box that says Highlight over an
    // underline is wrong in the one place the application knows which mark the
    // reader means -- the Edit menu's item cannot, being chosen with the
    // pointer somewhere else, which is why it says "Remove mark".
    const note = popup();
    for (const [kind, word] of [
      ["highlight", "Highlight"],
      ["underline", "Underline"],
      ["strikeout", "Strikeout"],
    ] as const) {
      note.show(mark({ id: 7, kind }), anchor(), false);
      expect(labels(note)).toContain(word);
      expect(labels(note)).toContain(`Remove ${word.toLowerCase()}`);
    }
  });

  it("asks for a name, on one line, when the mark is a form field", () => {
    const note = popup();
    note.show(mark({ id: 7, kind: "field", note: "Text 1" }), anchor(), false);
    const input = box(note) as unknown as { placeholder: string; rows: number; value: string };
    expect(labels(note)).toContain("Form field");
    expect(labels(note)).toContain("Remove form field");
    expect([input.placeholder, input.rows, input.value]).toEqual(["Field name", 1, "Text 1"]);
    // And goes back to a note when another kind takes the box.
    note.show(mark({ id: 8, kind: "highlight" }), anchor(), false);
    expect(note.field.getAttribute("role")).toBe("textbox");
    expect(note.field.getAttribute("aria-label")).toBe("Note");
  });

  it("relabels itself when a mark of another kind takes the box", () => {
    // The control for the check above, and the one that fails if the labels are
    // written once when the box is built: showing a highlight first and an
    // underline second is exactly what a reader does, and a box built once
    // would then say Highlight over the underline.
    const note = popup();
    note.show(mark({ id: 7, kind: "highlight" }), anchor(), false);
    note.show(mark({ id: 8, kind: "strikeout" }), anchor(), false);
    expect(labels(note)).toContain("Strikeout");
    expect(labels(note)).not.toContain("Highlight");
  });

  it("shows what the mark says", () => {
    const note = popup();
    note.show(mark({ id: 7, note: "ask about this" }), anchor(), false);

    expect(note.openId).toBe(7);
    expect(note.text).toBe("ask about this");
  });

  it("sends the whole note when it closes, and only once", () => {
    const note = popup();
    note.show(mark({ id: 7 }), anchor(), false);
    box(note).value = "typed";
    note.hide();

    expect(sent).toEqual(["note:7:typed"]);
    // Closed already, so a second close is a no-op rather than a second command
    // for a note nobody has touched since.
    note.hide();
    expect(sent).toEqual(["note:7:typed"]);
  });

  it("sends nothing for a note that was opened and not typed in", () => {
    // The control for the check above, and the reason the popup compares at all:
    // committing on every close would put a journal entry in for a reader who
    // opened a note to read it, which nothing in the document would show.
    const note = popup();
    note.show(mark({ id: 7, note: "already said" }), anchor(), false);
    note.hide();

    expect(sent).toEqual([]);
  });

  it("sends nothing when the mark is going", () => {
    const note = popup();
    note.show(mark({ id: 7 }), anchor(), false);
    box(note).value = "typed";
    note.hide(false);

    expect(sent).toEqual([]);
  });

  it("commits the first mark's note when a second one takes the box", () => {
    // A reader clicking straight from one highlight to another. Without this the
    // first note is lost, and the loss is silent -- the box simply shows the new
    // mark's text.
    const note = popup();
    note.show(mark({ id: 7 }), anchor(), false);
    box(note).value = "about the first";
    note.show(mark({ id: 8, note: "the second" }), anchor(), false);

    expect(sent).toEqual(["note:7:about the first"]);
    expect(note.openId).toBe(8);
    expect(note.text).toBe("the second");
  });

  it("reports which mark the box is on, including that it is on none", () => {
    // The marks panel's selection follows this, and it is fired here rather than
    // at the viewer's four `hide` calls --- which carry five reasons between
    // them: Escape and the close button share one, and the others are removing
    // the mark, an undo taking it out from under the box, the mark scrolling off
    // the page, and the viewer being torn down.
    const note = popup();
    note.show(mark({ id: 7 }), anchor(), false);
    expect(opened).toEqual([7]);
    note.hide();
    expect(opened).toEqual([7, null]);
  });

  it("says nothing for a close that closed nothing, or an open on the same mark", () => {
    // The control for the check above. Without the first clause a panel would
    // clear its selection every time anything called `hide`; without the second
    // it would be told about a reopen that changed nothing, and a selection that
    // scrolls itself into view would jump for it.
    const note = popup();
    note.hide();
    expect(opened).toEqual([]);
    note.show(mark({ id: 7 }), anchor(), false);
    note.show(mark({ id: 7 }), anchor(), false);
    expect(opened).toEqual([7]);
  });

  it("reports a switch between marks as one open, not a close and an open", () => {
    // A reader clicking straight from one highlight to another. `show` commits
    // the first note without hiding the box, so a panel told `null` in between
    // would blink its selection off and on.
    const note = popup();
    note.show(mark({ id: 7 }), anchor(), false);
    note.show(mark({ id: 8 }), anchor(), false);
    expect(opened).toEqual([7, 8]);
  });

  it("removes without sending what was typed", () => {
    // Types first, deliberately: a popup that committed unconditionally on the
    // way out would pass this if the box were left empty.
    const note = popup();
    note.show(mark({ id: 7 }), anchor(), false);
    box(note).value = "typed and then thrown away";
    for (const button of [0, 1, 2]) {
      buttonEvent(note, "Remove highlight", "pointerdown", button);
      expect(sent).toEqual([]);
      expect(box(note).value).toBe("typed and then thrown away");
    }
    buttonEvent(note, "Remove highlight", "click");

    expect(sent).toEqual(["remove:7"]);
  });

  it("puts the keyboard in the note, and does nothing when none is open", () => {
    // For the keyboard walk, which opens the box without taking focus so that
    // the next press of the walk key steps again rather than typing a letter.
    // The guard is not decoration and is not reachable from the viewer either:
    // the Enter arm there already tests `markOpen`, so a mutation of one of them
    // is invisible through the other. This is where it can be seen.
    const note = popup();
    const field = note.field as unknown as { focused: boolean };

    note.focusField();
    expect(field.focused).toBe(false);

    note.show(mark({ id: 7 }), anchor(), false);
    expect(field.focused).toBe(false);
    note.focusField();
    expect(field.focused).toBe(true);
  });

  /** The heading, which is the handle the box is dragged by. */
  function heading(note: MarkPopup): { dispatch: (t: string, e: object) => void } {
    const rows = note.node as unknown as {
      children: {
        children: { tagName: string; dispatch: (t: string, e: object) => void }[];
      }[];
    };
    for (const row of rows.children) {
      const found = (row.children ?? []).find((child) => child.tagName === "strong");
      if (found) return found;
    }
    throw new Error("the box has no heading");
  }

  /** Where the box is drawn. */
  function drawn(note: MarkPopup): [number, number] {
    const style = (note.node as unknown as { style: Record<string, string> }).style;
    return [Number.parseFloat(style.left ?? ""), Number.parseFloat(style.top ?? "")];
  }

  /** Presses the heading at one point and moves to another; `up` lets go there. */
  function drag(note: MarkPopup, from: [number, number], to: [number, number], end = "pointerup") {
    const handle = heading(note);
    handle.dispatch("pointerdown", { pointerId: 1, clientX: from[0], clientY: from[1] });
    handle.dispatch("pointermove", { pointerId: 1, clientX: to[0], clientY: to[1] });
    if (end) handle.dispatch(end, { pointerId: 1, clientX: to[0], clientY: to[1] });
  }

  it("is dragged aside by its heading, and goes on following its mark from there", () => {
    const note = popup();
    note.show(mark({ id: 7, kind: "field" }), anchor(), false);
    // Beside the mark: right of it by the gap, at its top.
    expect(drawn(note)).toEqual([310, 200]);

    drag(note, [400, 210], [520, 150]);
    expect(drawn(note)).toEqual([430, 140]);

    // The page scrolls 60 px: the box is placed again and keeps its distance.
    note.place(anchor({ top: 260, bottom: 278 }));
    expect(drawn(note)).toEqual([430, 200]);

    // A second drag starts from where the first left it.
    drag(note, [0, 0], [-30, 10]);
    expect(drawn(note)).toEqual([400, 210]);
    // Dragging sends nothing and closes nothing.
    expect(sent).toEqual([]);
    expect(closed).toBe(0);
  });

  it("stays inside the window however far it is dragged, and comes straight back", () => {
    const note = popup();
    note.show(mark({ id: 7 }), anchor(), false);

    drag(note, [0, 0], [5000, 5000]);
    // 900 wide less the box's 280 and the margin; 700 high less the margin.
    expect(drawn(note)).toEqual([612, 692]);
    // One pixel back moves it one pixel: the overshoot was not kept.
    drag(note, [0, 0], [-1, -1]);
    expect(drawn(note)).toEqual([611, 691]);

    drag(note, [0, 0], [-5000, -5000]);
    expect(drawn(note)).toEqual([8, 8]);
    drag(note, [0, 0], [1, 1]);
    expect(drawn(note)).toEqual([9, 9]);
  });

  it("goes back where the drag found it when the pointer is taken away", () => {
    const note = popup();
    note.show(mark({ id: 7 }), anchor(), false);
    drag(note, [0, 0], [40, 40]);
    expect(drawn(note)).toEqual([350, 240]);

    drag(note, [0, 0], [100, 100], "pointercancel");
    expect(drawn(note)).toEqual([350, 240]);
  });

  it("opens beside the next mark, and beside the same one after it was closed", () => {
    const note = popup();
    note.show(mark({ id: 7 }), anchor(), false);
    drag(note, [0, 0], [40, 40]);

    // The same mark shown again, as a redraw does, stays where it was put.
    note.show(mark({ id: 7 }), anchor(), false);
    expect(drawn(note)).toEqual([350, 240]);

    note.show(mark({ id: 8 }), anchor(), false);
    expect(drawn(note)).toEqual([310, 200]);

    drag(note, [0, 0], [40, 40]);
    note.hide();
    note.show(mark({ id: 8 }), anchor(), false);
    expect(drawn(note)).toEqual([310, 200]);
  });

  it("says Shift picks another only when it is told so, and for that opening only", () => {
    const note = popup();
    const line = note.togetherLine as unknown as {
      hidden: boolean;
      textContent: string;
      parent: unknown;
    };
    expect(line.textContent).toBe(TOGETHER);
    expect(TOGETHER).toBe("Shift-click another to arrange them together");
    expect(line.parent).toBe(note.node);
    expect(line.hidden).toBe(true);

    note.show(mark({ id: 7, kind: "field" }), anchor(), false, true);
    expect(line.hidden).toBe(false);
    // The same mark shown again without it, as when it is no longer true.
    note.show(mark({ id: 7, kind: "field" }), anchor(), false, false);
    expect(line.hidden).toBe(true);
    // And the next mark does not inherit the last one's line.
    note.show(mark({ id: 7, kind: "field" }), anchor(), false, true);
    note.show(mark({ id: 8, kind: "highlight" }), anchor(), false);
    expect(line.hidden).toBe(true);
  });

  it("shows and hides the line about Shift under an open box", () => {
    const note = popup();
    const line = note.togetherLine as unknown as { hidden: boolean };
    note.show(mark({ id: 7, kind: "field" }), anchor(), false);
    note.offerTogether(true);
    expect(line.hidden).toBe(false);
    note.offerTogether(false);
    expect(line.hidden).toBe(true);
    // It is a line of words and sends nothing.
    expect(sent).toEqual([]);
  });

  /** Types `text` as a keystroke does: the value changes, then the event fires. */
  function type(note: MarkPopup, text: string): void {
    const field = note.field as unknown as {
      value: string;
      dispatch: (t: string, e: object) => void;
    };
    field.value = text;
    field.dispatch("input", {});
  }

  it("reports what the box holds on every keystroke, and commits nothing by it", () => {
    const note = popup();
    note.show(mark({ id: 7, kind: "textbox", note: "was" }), anchor(), true);
    // Opening is not typing.
    expect(drafts).toEqual([]);
    type(note, "h");
    type(note, "he");
    type(note, "");
    expect(drafts).toEqual(["7:h", "7:he", "7:"]);
    // The model hears once, on close, as it did before there were drafts.
    expect(sent).toEqual([]);
    type(note, "hello");
    note.hide();
    expect(sent).toEqual(["note:7:hello"]);
  });

  it("reports nothing from a box that is not open on a mark", () => {
    const note = popup();
    type(note, "stray");
    note.show(mark({ id: 7 }), anchor(), true);
    note.hide();
    type(note, "after");
    expect(drafts).toEqual([]);
  });

  it("reports the note again when the box is filled again on the mark it is on", () => {
    const note = popup();
    note.show(mark({ id: 7, note: "Name" }), anchor(), true);
    const renamed = mark({ id: 7, note: "Renamed" });
    note.show(renamed, anchor(), true);
    expect(note.text).toBe("Renamed");
    expect(drafts).toEqual(["7:Renamed"]);
    note.show(renamed, anchor(), true);
    note.show(mark({ id: 8, note: "Other" }), anchor(), true);
    expect(drafts).toEqual(["7:Renamed"]);
  });

  it("keeps typed words when the same mark is selected again", () => {
    const note = popup();
    const subject = mark({ id: 7, kind: "field", note: "Name" });
    note.show(subject, anchor(), true);
    type(note, "Surname");
    note.show(subject, anchor(), true);
    expect(note.text).toBe("Surname");
    expect(drafts).toEqual(["7:Surname"]);
    note.show(mark({ id: 8, note: "other" }), anchor(), true);
    expect(note.text).toBe("other");
    expect(sent).toContain("note:7:Surname");
    expect(drafts).toEqual(["7:Surname"]);
  });

  it("asks to be closed rather than closing itself", () => {
    // Escape and the close button both report; what actually closes the popup is
    // the viewer, which also has to put the keyboard back on the page. A popup
    // that hid itself here would leave `markOpen` saying it was still open.
    const note = popup();
    note.show(mark({ id: 7 }), anchor(), false);
    (note.node as unknown as { dispatch: (t: string, e: object) => void }).dispatch("keydown", {
      key: "Escape",
    });

    expect(closed).toBe(1);
    expect(note.openId).toBe(7);

    buttonEvent(note, "×", "click");
    expect(closed).toBe(2);
  });
});
