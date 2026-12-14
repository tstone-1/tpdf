import { afterEach, beforeEach, describe, expect, it } from "vitest";

import { CommentPopup, POPUP_WIDTH, type Anchor } from "./commentpopup";
import type { Comment } from "./comments";
import { installFakeDom, type FakeDom } from "./testdom";

/** One comment, with the fields a test is not about filled in plausibly. */
function comment(over: Partial<Comment> & { id: number }): Comment {
  return {
    page: 0,
    // Null by default: a fixture that is not about editing should not silently
    // claim its comment is editable. A test that IS about it says so.
    object: null,
    kind: "text",
    author: "Timo",
    body: "Check this figure.",
    subject: "",
    date: "2026-08-12 10:15",
    rect: [100, 100, 124, 124],
    quads: [],
    reply_to: null,
    hidden: false,
    color: null,
    ...over,
  };
}

/** A mark's rectangle on screen, in the host's coordinates. */
function anchor(over: Partial<Anchor> = {}): Anchor {
  return { left: 100, top: 200, right: 124, bottom: 224, ...over };
}

/** Every text node in the popup, which is what a reader sees. */
function words(popup: CommentPopup): string {
  const out: string[] = [];
  const walk = (node: { children: unknown[]; textContent: string }): void => {
    if (node.textContent) out.push(node.textContent);
    for (const child of node.children) {
      walk(child as { children: unknown[]; textContent: string });
    }
  };
  walk(popup.node as unknown as { children: unknown[]; textContent: string });
  return out.join(" ");
}

describe("CommentPopup", () => {
  let dom: FakeDom;
  let closed: number;

  beforeEach(() => {
    dom = installFakeDom();
    closed = 0;
  });

  afterEach(() => {
    dom.restore();
  });

  /** Every rewrite the popup sent, so a test can say it sent none. */
  let rewrites: { object: [number, number]; body: string }[] = [];
  /**
   * Every reply the popup sent, in its own list.
   *
   * Separate from `rewrites` rather than one list with a tag, because the whole
   * risk in this feature is one operation arriving as the other: a single list
   * would let a test that meant "it replied" pass on a rewrite that happened to
   * carry the same words.
   */
  let replies: { object: [number, number]; body: string }[] = [];
  let discards: [number, number][] = [];

  it.each(["", "First words"])("shows a clipped reply's preview in its thread", (body) => {
    const note = popup();
    const child = comment({ id: 2, body, body_clipped: true, reply_to: 1 });
    note.show(comment({ id: 1 }), [child], anchor(), false);
    expect(words(note)).toContain("Only a preview");
    if (body) expect(words(note)).toContain(body);
  });

  function popup(refuse?: (body: string) => unknown): CommentPopup {
    // A host with a size, since the placement clamps against it.
    dom.root.clientWidth = 900;
    dom.root.clientHeight = 700;
    rewrites = [];
    replies = [];
    discards = [];
    return new CommentPopup(dom.root as unknown as HTMLElement, {
      onClose: () => {
        closed += 1;
      },
      onRewrite: (comment, body) => {
        // Recorded rather than asserted here: a recorder that threw would fail
        // the test that *provoked* the call rather than the one reading it.
        if (comment.object) rewrites.push({ object: comment.object, body });
        return refuse?.(body);
      },
      onReply: (comment, body) => {
        if (comment.object) replies.push({ object: comment.object, body });
        return refuse?.(body);
      },
      onDiscard: (comment) => {
        if (comment.object) discards.push(comment.object);
      },
    });
  }

  it("shows nothing until it is asked to", () => {
    const note = popup();
    expect(note.openId).toBeNull();
    // Read out of `cssText` rather than `style.display`: the initial state is
    // set as one declaration string, and the fake DOM stores assignments
    // verbatim rather than parsing them into properties. `hide()` writes the
    // property, which is why the test below can read it.
    expect(note.node.style.cssText).toContain("display:none");
  });

  it("says who wrote it, when, and what they said", () => {
    const note = popup();
    note.show(comment({ id: 4 }), [], anchor(), false);
    expect(note.openId).toBe(4);
    const said = words(note);
    expect(said).toContain("Timo");
    expect(said).toContain("2026-08-12 10:15");
    expect(said).toContain("Check this figure.");
    expect(said).toContain("Note");
  });

  it("carries the replies with their own authors", () => {
    const note = popup();
    note.show(
      comment({ id: 0 }),
      [comment({ id: 1, author: "Reviewer", body: "It does not.", reply_to: 0 })],
      anchor(),
      false,
    );
    const said = words(note);
    expect(said).toContain("Reviewer");
    expect(said).toContain("It does not.");
  });

  it("says what kind of mark it is when nobody wrote anything", () => {
    // A highlight with no words is still a mark somebody made, and a blank box
    // reads as a defect.
    const note = popup();
    note.show(comment({ id: 0, kind: "highlight", body: "   " }), [], anchor(), false);
    expect(words(note)).toContain("Highlight, no comment");
  });

  it("shows the subject when there is one, and nothing when there is not", () => {
    const note = popup();
    note.show(comment({ id: 0, subject: "Figure 3" }), [], anchor(), false);
    const withSubject = note.node.children.length;
    expect(words(note)).toContain("Figure 3");
    note.show(comment({ id: 0, subject: "" }), [], anchor(), false);
    expect(note.node.children.length).toBe(withSubject - 1);
  });

  it("forgets the comment when it hides", () => {
    const note = popup();
    note.show(comment({ id: 7 }), [], anchor(), false);
    note.hide();
    expect(note.openId).toBeNull();
    expect(note.node.style.display).toBe("none");
    // Emptied rather than merely hidden: a check reading the note's text after
    // a close would otherwise be told what the last comment said.
    expect(words(note)).toBe("");
  });

  it("opens to the right of the mark when there is room", () => {
    const note = popup();
    note.show(comment({ id: 0 }), [], anchor({ right: 124 }), false);
    expect(note.node.style.left).toBe("134px");
  });

  it("flips to the left of the mark when there is not", () => {
    // A mark near the right edge of a 900-wide window: 800 + 10 + 280 is past
    // it, so the note goes to the mark's left.
    const note = popup();
    note.show(comment({ id: 0 }), [], anchor({ left: 780, right: 800 }), false);
    expect(note.node.style.left).toBe(`${780 - 10 - POPUP_WIDTH}px`);
  });

  it("never opens off the top of the window", () => {
    const note = popup();
    note.show(comment({ id: 0 }), [], anchor({ top: -400, bottom: -380 }), false);
    expect(Number(note.node.style.top?.replace("px", ""))).toBeGreaterThanOrEqual(0);
  });

  it("moves without being rebuilt", () => {
    const note = popup();
    note.show(comment({ id: 0 }), [], anchor(), false);
    const before = note.node.children.length;
    note.place(anchor({ left: 300, top: 400, right: 324, bottom: 424 }));
    expect(note.node.style.left).toBe("334px");
    expect(note.node.style.top).toBe("400px");
    expect(note.node.children.length).toBe(before);
  });

  it("ignores a move while it is closed", () => {
    // Called every frame by the viewer, including frames where nothing is open.
    const note = popup();
    note.place(anchor({ left: 500 }));
    expect(note.node.style.left).toBeUndefined();
  });

  /** Gives the note a drawn height, which the fake DOM does not compute. */
  function tall(note: CommentPopup, height: number): void {
    (note.node as unknown as { offsetHeight: number }).offsetHeight = height;
  }

  /** Where the note is drawn. */
  function drawn(note: CommentPopup): [number, number] {
    const style = note.node.style as unknown as Record<string, string>;
    return [Number.parseFloat(style.left ?? ""), Number.parseFloat(style.top ?? "")];
  }

  // A highlight running nearly margin to margin in the 900-wide window: neither
  // 280 to its right nor to its left fits. The 26.12.4 rule put the note at the
  // window's left edge, level with the mark --- across the marked words.
  const wide = { left: 140, right: 860 };

  it("opens under a mark with no room either side, clear of the marked words", () => {
    const note = popup();
    note.show(comment({ id: 0 }), [], anchor({ ...wide, top: 200, bottom: 260 }), false);
    tall(note, 150);
    note.place(anchor({ ...wide, top: 200, bottom: 260 }));
    expect(drawn(note)).toEqual([140, 270]);
  });

  it("opens over such a mark when there is no room under it", () => {
    const note = popup();
    note.show(comment({ id: 0 }), [], anchor({ ...wide, top: 500, bottom: 600 }), false);
    tall(note, 150);
    note.place(anchor({ ...wide, top: 500, bottom: 600 }));
    expect(drawn(note)).toEqual([140, 340]);
  });

  it("falls back to the left edge, level with the mark, when no side has room", () => {
    const note = popup();
    note.show(comment({ id: 0 }), [], anchor({ ...wide, top: 100, bottom: 600 }), false);
    tall(note, 150);
    note.place(anchor({ ...wide, top: 100, bottom: 600 }));
    expect(drawn(note)).toEqual([8, 100]);
  });

  /** The header block, which is the handle the note is dragged by. */
  function header(note: CommentPopup): { dispatch: (t: string, e: object) => void } {
    // Child 0 is the close button; the header follows it.
    return note.node.children[1] as unknown as { dispatch: (t: string, e: object) => void };
  }

  function drag(note: CommentPopup, to: [number, number], end = "pointerup"): void {
    const handle = header(note);
    handle.dispatch("pointerdown", { pointerId: 1, clientX: 0, clientY: 0 });
    handle.dispatch("pointermove", { pointerId: 1, clientX: to[0], clientY: to[1] });
    handle.dispatch(end, { pointerId: 1, clientX: to[0], clientY: to[1] });
  }

  it("is dragged aside by its header, and goes on following its mark from there", () => {
    const note = popup();
    note.show(comment({ id: 0 }), [], anchor(), false);
    expect(drawn(note)).toEqual([134, 200]);

    drag(note, [200, -60]);
    expect(drawn(note)).toEqual([334, 140]);

    // The page scrolls 60 px: the note is placed again and keeps its distance.
    note.place(anchor({ top: 260, bottom: 284 }));
    expect(drawn(note)).toEqual([334, 200]);
    expect(closed).toBe(0);
  });

  it("stays inside the window however far it is dragged", () => {
    const note = popup();
    note.show(comment({ id: 0 }), [], anchor(), false);
    drag(note, [5000, 5000]);
    expect(drawn(note)).toEqual([900 - POPUP_WIDTH - 8, 692]);
    drag(note, [-5000, -5000]);
    expect(drawn(note)).toEqual([8, 8]);
  });

  it("goes back where the drag found it when the pointer is taken away", () => {
    const note = popup();
    note.show(comment({ id: 0 }), [], anchor(), false);
    drag(note, [100, 100], "pointercancel");
    expect(drawn(note)).toEqual([134, 200]);
  });

  it("keeps the drag through a refresh, and drops it for another comment or a reopen", () => {
    const note = popup();
    note.show(comment({ id: 0 }), [], anchor(), false);
    drag(note, [40, 40]);
    // Shown again with its replies, as a refresh does: the header is rebuilt
    // and the note stays where it was put, and the new header still drags it.
    note.show(comment({ id: 0 }), [], anchor(), false);
    expect(drawn(note)).toEqual([174, 240]);
    drag(note, [10, 10]);
    expect(drawn(note)).toEqual([184, 250]);

    note.show(comment({ id: 1 }), [], anchor(), false);
    expect(drawn(note)).toEqual([134, 200]);

    drag(note, [40, 40]);
    note.hide();
    note.show(comment({ id: 1 }), [], anchor(), false);
    expect(drawn(note)).toEqual([134, 200]);
  });

  /** The line from the note to its mark, with the style the fake DOM stores. */
  function lead(note: CommentPopup): Record<string, string> {
    return note.leadNode!.style as unknown as Record<string, string>;
  }

  it("draws a line from the mark to the note's nearest edge", () => {
    const note = popup();
    note.show(comment({ id: 0 }), [], anchor(), false);
    // The mark ends at 124, the note opens 10 to its right at 134, level with
    // the mark's top: a level line 10 long from the mark's edge.
    expect(lead(note).display).toBe("block");
    expect([lead(note).left, lead(note).top, lead(note).width]).toEqual(["124px", "200px", "10px"]);
    expect(lead(note).transform).toBe("rotate(0rad)");
  });

  it("follows the note when it is dragged", () => {
    const note = popup();
    note.show(comment({ id: 0 }), [], anchor(), false);
    drag(note, [0, 300]);
    // The note's top left is now at (134, 500); the line runs from the mark's
    // foot to it, going down and to the right.
    expect(lead(note).display).toBe("block");
    expect([lead(note).left, lead(note).top]).toEqual(["124px", "224px"]);
    expect(lead(note).transform).not.toBe("rotate(0rad)");
  });

  it("draws no line where the note sits on its mark, and none once it closes", () => {
    const note = popup();
    note.show(comment({ id: 0 }), [], anchor({ left: 100, right: 700 }), false);
    // Opened under the wide mark at (100, 234); dragged up 30 its top is at
    // 204, inside the mark's 200 to 224, and nothing is left to connect.
    expect(drawn(note)).toEqual([100, 234]);
    expect(lead(note).display).toBe("block");
    drag(note, [0, -30]);
    expect(lead(note).display).toBe("none");

    note.show(comment({ id: 1 }), [], anchor(), false);
    expect(lead(note).display).toBe("block");
    note.hide();
    expect(lead(note).display).toBe("none");
  });

  it("closes on its own button", () => {
    const note = popup();
    note.show(comment({ id: 0 }), [], anchor(), false);
    const button = note.node.children[0] as unknown as {
      getAttribute: (name: string) => string | null;
      dispatch: (type: string, event: object) => void;
    };
    expect(button.getAttribute("aria-label")).toBe("Close comment");
    button.dispatch("click", {});
    expect(closed).toBe(1);
  });

  it("closes on Escape", () => {
    const note = popup();
    note.show(comment({ id: 0 }), [], anchor(), false);
    (note.node as unknown as { dispatch: (t: string, e: object) => void }).dispatch("keydown", {
      key: "Escape",
    });
    expect(closed).toBe(1);
    // The control: another key is not a close, or the handler is a close button
    // wearing a keyboard's clothes.
    (note.node as unknown as { dispatch: (t: string, e: object) => void }).dispatch("keydown", {
      key: "a",
    });
    expect(closed).toBe(1);
  });

  /** The popup's editor, or `null` while the body is text. */
  function editorOf(note: CommentPopup) {
    const found = (note.node as unknown as { children: HTMLElement[] }).children.find(
      (child) => child.tagName === "textarea" || child.getAttribute("role") === "textbox",
    );
    return (found ?? null) as unknown as { value: string; focused: boolean } | null;
  }

  it("offers no editor for a comment the file wrote without an object", () => {
    // The structural limit, and it is what `editable` answers. An Edit button
    // here would be a promise the file cannot keep.
    const note = popup();
    note.show(comment({ id: 1 }), [], anchor(), false);
    expect(note.editable).toBe(false);
    expect(words(note)).not.toContain("Edit");
    // And arming it anyway does nothing rather than throwing: the command's
    // `enabled` is a guard, not the only one.
    note.edit();
    expect(editorOf(note)).toBeNull();
  });

  it("keeps replies available without offering to overwrite a clipped body", () => {
    const note = popup();
    note.show(comment({ id: 1, object: [12, 0], body_clipped: true }), [], anchor(), false);
    expect(note.replyable).toBe(true);
    expect(words(note)).not.toContain("Edit");
    note.edit();
    expect(editorOf(note)).toBeNull();
    expect(rewrites).toEqual([]);
  });

  it("arms an editor over the body and sends the new text when it closes", () => {
    const note = popup();
    note.show(comment({ id: 1, object: [12, 0] }), [], anchor(), false);
    expect(note.editable).toBe(true);
    expect(note.editing).toBe(false);

    note.edit();
    const box = editorOf(note);
    expect(box?.value).toBe("Check this figure.");
    // The keyboard goes into the box, or the reader has to click it as well as
    // press Edit.
    expect(box?.focused).toBe(true);
    expect(note.editing).toBe(true);
    // Nothing is sent while it is open: a journal entry between every two
    // letters is what makes undo useless.
    expect(rewrites).toEqual([]);

    if (box) box.value = "what I think";
    note.hide();
    expect(rewrites).toEqual([{ object: [12, 0], body: "what I think" }]);
  });

  it("sends nothing when the editor closes with the text it opened with", () => {
    // The control for the test above, and it is the case a reader reaches by
    // pressing Edit and changing their mind. An undo step for nothing is worse
    // than no undo step.
    const note = popup();
    note.show(comment({ id: 1, object: [12, 0] }), [], anchor(), false);
    note.edit();
    note.hide();
    expect(rewrites).toEqual([]);
  });

  it("sends nothing when the popup is hidden without committing", () => {
    // What a document being closed does, and what a comment disappearing out
    // from under the popup does. The text is lost, which is the smaller harm --
    // the alternative writes it to an object nobody is looking at.
    const note = popup();
    note.show(comment({ id: 1, object: [12, 0] }), [], anchor(), false);
    note.edit();
    const box = editorOf(note);
    if (box) box.value = "typed and thrown away";
    note.hide(false);
    expect(rewrites).toEqual([]);
  });

  it("commits the first comment when a second one takes the box over", () => {
    // A reader who opens another note has finished with this one, and the
    // words are already typed. `markpopup.ts` makes the same call.
    const note = popup();
    note.show(comment({ id: 1, object: [12, 0] }), [], anchor(), false);
    note.edit();
    const box = editorOf(note);
    if (box) box.value = "about the first";
    note.show(comment({ id: 2, object: [34, 0] }), [], anchor(), false);
    expect(rewrites).toEqual([{ object: [12, 0], body: "about the first" }]);
    // And the second opens read-only rather than inheriting the editor.
    expect(note.editing).toBe(false);
  });

  it("does not throw away what is typed when Edit is pressed twice", () => {
    // A second arming must not rebuild the box around the text. The failure is
    // silent: the reader keeps typing into a box whose value was just reset.
    const note = popup();
    note.show(comment({ id: 1, object: [12, 0] }), [], anchor(), false);
    note.edit();
    const box = editorOf(note);
    if (box) box.value = "half a sentence";
    note.edit();
    expect(editorOf(note)?.value).toBe("half a sentence");
  });

  it("applies deletion and content locks to the corresponding actions", () => {
    const note = popup();
    note.show(comment({ id: 1, object: [12, 0], locked: true }), [], anchor(), false);
    expect(note.editable).toBe(true);
    note.remove();
    expect(discards).toEqual([]);
    note.show(comment({ id: 2, object: [13, 0], contents_locked: true }), [], anchor(), false);
    expect(note.deletable).toBe(true);
    note.edit();
    expect(note.editing).toBe(false);
  });

  it("sends the comment on show to be deleted, and closes", () => {
    // Two assertions and the second is the one with a mechanism behind it. The
    // popup hides *before* the callback: the state reply that follows rebuilds
    // the panel from a list this comment is no longer in, so a popup still
    // showing it would be displaying a comment nothing else knows about until
    // the reply arrives.
    const note = popup();
    note.show(comment({ id: 1, object: [12, 0] }), [], anchor(), false);
    expect(note.deletable).toBe(true);

    note.remove();
    expect(discards).toEqual([[12, 0]]);
    expect(note.openId).toBeNull();
  });

  it("deletes nothing for a comment the file wrote without an object", () => {
    // The structural limit the Edit and Reply tests each state, a third time
    // and with its own test for their reason: the three agree today and that is
    // a fact about today rather than a shared rule. A deletion names an object,
    // so a comment written as a direct dictionary has nothing to name.
    const note = popup();
    note.show(comment({ id: 1 }), [], anchor(), false);
    expect(note.deletable).toBe(false);

    note.remove();
    expect(discards).toEqual([]);
    // And it did not close either, which is the half a `remove` that returned
    // after hiding would still pass.
    expect(note.openId).toBe(1);
  });

  it("offers no reply for a comment the file wrote without an object", () => {
    // The same structural limit the Edit test states, and its own test rather
    // than a second assertion there: `/IRT` names an object, so a comment that
    // has none cannot be answered either -- but that the two agree is a fact
    // about today, not a shared rule.
    const note = popup();
    note.show(comment({ id: 1 }), [], anchor(), false);
    expect(note.replyable).toBe(false);
    expect(words(note)).not.toContain("Reply");
    note.reply();
    expect(editorOf(note)).toBeNull();
  });

  it("arms an empty editor for a reply and sends it under the comment it answers", () => {
    const note = popup();
    note.show(comment({ id: 1, object: [12, 0] }), [], anchor(), false);
    expect(note.replyable).toBe(true);

    note.reply();
    const box = editorOf(note);
    // **Empty, where a rewrite opens at what the comment says.** A reply box
    // pre-filled with somebody else's words is the shape of mistake that gets
    // sent: the reader edits around them and answers in the wrong voice.
    expect(box?.value).toBe("");
    expect(box?.focused).toBe(true);

    if (box) box.value = "It is figure 3.";
    note.hide();
    expect(replies).toEqual([{ object: [12, 0], body: "It is figure 3." }]);
    // The assertion that keeps the two apart, and it is the whole risk in this
    // feature: a reply must never arrive as an edit to the comment it answers.
    expect(rewrites).toEqual([]);
  });

  it.each(["edit", "reply"] as const)("retains a refused %s on close and switch", async (mode) => {
    let refuse!: (reason: string) => void;
    let answer: unknown = new Promise<string>((resolve) => {
      refuse = resolve;
    });
    const note = popup(() => answer);
    const other = comment({ id: 2, object: [13, 0] });
    note.show(comment({ id: 1, object: [12, 0] }), [], anchor(), false);
    note[mode]();
    const field = editorOf(note)!;
    field.value = "draft";
    note.hide();
    note.show(other, [], anchor(), false);
    expect(note.openId).toBe(1);
    const saved = note.settleDraft();
    refuse("refused");
    await expect(saved).rejects.toThrow("refused");
    expect(editorOf(note)).toBe(field);
    expect(field.value).toBe("draft");
    answer = undefined;
    note.show(other, [], anchor(), false);
    expect(note.openId).toBe(2);
  });

  it.each(["edit", "reply"] as const)(
    "keeps the refused %s available to correct and retry",
    async (mode) => {
      const note = popup((body) => (body === "refused" ? "cannot store these words" : undefined));
      note.show(comment({ id: 1, object: [12, 0] }), [], anchor(), false);
      note[mode]();
      const field = editorOf(note)!;
      field.value = "refused";
      await expect(note.settleDraft()).rejects.toThrow("cannot store these words");
      expect(editorOf(note)?.value).toBe("refused");
      expect(closed).toBe(0);
      await expect(note.settleDraft()).rejects.toThrow("cannot store these words");
      field.value = "corrected";
      await note.settleDraft();
      expect(closed).toBe(1);
      expect((mode === "edit" ? rewrites : replies).map(({ body }) => body)).toEqual([
        "refused",
        "refused",
        "corrected",
      ]);
      expect(mode === "edit" ? replies : rewrites).toEqual([]);
    },
  );

  it("sends no reply when the box is closed with nothing in it", () => {
    // A reader who presses Reply and changes their mind. `was` is the empty
    // string for a reply, so this is the untouched case.
    const note = popup();
    note.show(comment({ id: 1, object: [12, 0] }), [], anchor(), false);
    note.reply();
    note.hide();
    expect(replies).toEqual([]);
    expect(rewrites).toEqual([]);
  });

  it("sends no reply when the box is typed into and then emptied", () => {
    // **The case the untouched test above cannot reach**, and the one the blank
    // check exists for: the text differs from what the box opened with, so
    // every guard upstream of the destination lets it through. An empty comment
    // added to somebody's thread is the one outcome the reader did not ask for.
    const note = popup();
    note.show(comment({ id: 1, object: [12, 0] }), [], anchor(), false);
    note.reply();
    const box = editorOf(note);
    if (box) box.value = "   ";
    note.hide();
    expect(replies).toEqual([]);
  });

  it("clears a body of the same shape, because an empty rewrite is a real edit", () => {
    // The control for the test above, and it is what makes the blank check a
    // rule about replies rather than about editors. A reader who selects a
    // comment's text and deletes it has asked for an empty comment, and that is
    // a legitimate edit to send.
    const note = popup();
    note.show(comment({ id: 1, object: [12, 0] }), [], anchor(), false);
    note.edit();
    const box = editorOf(note);
    if (box) box.value = "";
    note.hide();
    expect(rewrites).toEqual([{ object: [12, 0], body: "" }]);
  });

  it("does not let a reply be armed over an open edit", () => {
    // The words are already typed and they were meant for the body. Switching
    // the destination under them would send them to a new comment instead,
    // which is the silent failure this feature can produce.
    const note = popup();
    note.show(comment({ id: 1, object: [12, 0] }), [], anchor(), false);
    note.edit();
    const box = editorOf(note);
    if (box) box.value = "meant for the body";
    note.reply();
    note.hide();
    expect(rewrites).toEqual([{ object: [12, 0], body: "meant for the body" }]);
    expect(replies).toEqual([]);
  });

  it("does not let an edit be armed over an open reply", () => {
    // The mirror, and it needs its own case: the guard is one condition read by
    // two callers, and a version that checked only the edit path would pass the
    // test above and fail here.
    const note = popup();
    note.show(comment({ id: 1, object: [12, 0] }), [], anchor(), false);
    note.reply();
    const box = editorOf(note);
    if (box) box.value = "meant as an answer";
    note.edit();
    note.hide();
    expect(replies).toEqual([{ object: [12, 0], body: "meant as an answer" }]);
    expect(rewrites).toEqual([]);
  });

  it("takes the keyboard only when asked", () => {
    // Opened from the sidebar the reader is already on the keyboard; opened by
    // pressing the mark, taking focus would stop the arrow keys scrolling.
    const note = popup();
    note.show(comment({ id: 0 }), [], anchor(), false);
    expect((note.node as unknown as { focused: boolean }).focused).toBe(false);
    note.show(comment({ id: 0 }), [], anchor(), true);
    expect((note.node as unknown as { focused: boolean }).focused).toBe(true);
  });
});
