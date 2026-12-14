import { afterEach, beforeEach, describe, expect, it } from "vitest";

import { CommentNotes } from "./commentnotes";
import type { Comment } from "./comments";
import type { Anchor } from "./popup";
import { installFakeDom, type FakeDom } from "./testdom";

/** One comment the reader can edit, with the fields a test is not about filled in. */
function comment(id: number): Comment {
  return {
    id,
    page: 0,
    object: [10 + id, 0],
    kind: "text",
    author: "Timo",
    body: `Note ${id}`,
    subject: "",
    date: null,
    rect: [100, 100, 124, 124],
    quads: [],
    reply_to: null,
    hidden: false,
    color: null,
  };
}

function anchor(top: number): Anchor {
  return { left: 100, top, right: 124, bottom: top + 24 };
}

/** A child element, as the fake DOM builds them. */
interface Node {
  tagName: string;
  textContent: string;
  children: Node[];
  value: string;
  style: Record<string, string>;
  dispatch: (type: string, event: object) => void;
}

/**
 * Types into the editor of the note in front.
 *
 * Through the popup's own field rather than a search of the DOM: the editor is
 * a rich field or a textarea depending on the comment's kind, and what this
 * file tests is which note's words are sent, not how the field is built.
 */
function typeInto(all: CommentNotes, words: string): void {
  (all.front as unknown as { editor: { value: string } }).editor.value = words;
}

describe("CommentNotes", () => {
  let dom: FakeDom;
  let fronts: (number | null)[];
  let rewrites: [number, string][];
  let closedWithFocus: boolean[];

  beforeEach(() => {
    dom = installFakeDom();
    dom.root.clientWidth = 900;
    dom.root.clientHeight = 700;
    fronts = [];
    rewrites = [];
    closedWithFocus = [];
  });

  afterEach(() => {
    dom.restore();
  });

  function notes(): CommentNotes {
    return new CommentNotes(dom.root as unknown as HTMLElement, {
      onFront: (id) => fronts.push(id),
      onClosed: (restoreFocus) => closedWithFocus.push(restoreFocus),
      onRewrite: (target, body) => {
        rewrites.push([target.id, body]);
      },
      onReply: () => {},
    });
  }

  const ids = (all: CommentNotes): (number | null)[] => all.open.map((note) => note.openId);
  const node = (all: CommentNotes, at: number): Node => all.open[at]!.node as unknown as Node;

  it("keeps the notes already open when another opens, the newest in front", () => {
    const all = notes();
    all.show(comment(1), [], anchor(100), false);
    all.show(comment(2), [], anchor(300), false);
    expect(ids(all)).toEqual([1, 2]);
    expect(all.openId).toBe(2);
    expect(fronts).toEqual([1, 2]);
    // The one in front is drawn over the other.
    expect(node(all, 1).style.zIndex).toBe("6");
    expect(node(all, 0).style.zIndex).toBe("5");
  });

  it("opens one note per comment, and brings an open one to the front", () => {
    const all = notes();
    all.show(comment(1), [], anchor(100), false);
    all.show(comment(2), [], anchor(300), false);
    all.show(comment(1), [], anchor(100), false);
    expect(ids(all)).toEqual([2, 1]);
    expect(fronts.at(-1)).toBe(1);
  });

  it("brings a note to the front when the reader presses inside it", () => {
    const all = notes();
    all.show(comment(1), [], anchor(100), false);
    all.show(comment(2), [], anchor(300), false);
    node(all, 0).dispatch("pointerdown", {});
    expect(all.openId).toBe(1);
    expect(fronts.at(-1)).toBe(1);
  });

  it("closes only the note whose own button was pressed", () => {
    const all = notes();
    all.show(comment(1), [], anchor(100), false);
    all.show(comment(2), [], anchor(300), false);
    const first = node(all, 0);
    first.children[0]!.dispatch("click", {});
    expect(ids(all)).toEqual([2]);
    expect(closedWithFocus).toEqual([true]);
    // Taken out of the page for good, with its line.
    expect(dom.root.children).not.toContain(first);
  });

  it("names the next note in front when the front one closes, and none after the last", () => {
    const all = notes();
    all.show(comment(1), [], anchor(100), false);
    all.show(comment(2), [], anchor(300), false);
    all.close(all.front!);
    expect(fronts.at(-1)).toBe(1);
    all.close(all.front!);
    expect(fronts.at(-1)).toBeNull();
    expect(all.openId).toBeNull();
  });

  it("closes every note, and says so once all have gone", () => {
    const all = notes();
    all.show(comment(1), [], anchor(100), false);
    all.show(comment(2), [], anchor(300), false);
    let done = 0;
    all.closeAll(true, () => (done += 1));
    expect(ids(all)).toEqual([]);
    expect(done).toBe(1);
    expect(fronts.at(-1)).toBeNull();
  });

  it("commits and closes a note's open editor when another note comes to the front", () => {
    const all = notes();
    all.show(comment(1), [], anchor(100), false);
    all.front!.edit();
    expect(all.front!.editing).toBe(true);
    typeInto(all, "Changed");

    all.show(comment(2), [], anchor(300), false);
    expect(rewrites).toEqual([[1, "Changed"]]);
    expect(ids(all)).toEqual([2]);
  });

  it("leaves a note without an editor open when another comes to the front", () => {
    const all = notes();
    all.show(comment(1), [], anchor(100), false);
    all.show(comment(2), [], anchor(300), false);
    node(all, 0).dispatch("pointerdown", {});
    expect(ids(all)).toEqual([2, 1]);
    expect(rewrites).toEqual([]);
  });

  it("reports a draft in any note", () => {
    const all = notes();
    all.show(comment(1), [], anchor(100), false);
    expect(all.hasDraft).toBe(false);
    all.front!.edit();
    typeInto(all, "Typed");
    expect(all.hasDraft).toBe(true);
  });
});
