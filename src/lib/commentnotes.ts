/**
 * The comment notes open on the page: as many as the reader opened.
 *
 * Until 2026-12-14 the viewer held one `CommentPopup` and opening a second
 * comment replaced the first, so a reader comparing two comments on one
 * paragraph had to click back and forth between them. This holds one popup per
 * open comment and throws each away when it closes.
 *
 * ## One of them is in front
 *
 * The Edit, Reply and Delete commands act on one note, so one note is **in
 * front**: the one opened last, or the last one the reader pressed or tabbed
 * into. It is drawn on top where two overlap, it is what the sidebar selects,
 * and Escape on the page closes it first.
 *
 * ## Only the note in front keeps an editor
 *
 * When another note comes to the front, a note with its editor open is closed,
 * committing what was typed --- the same thing that happened to it before this
 * file, when the next comment replaced it. Two open editors would make a save,
 * a refusal and the commands each have to choose between them, and a reader
 * typing in one note does not need a second one armed.
 *
 * ## What closes them
 *
 * Each note's own close button and Escape close that note. A press on the page
 * away from every comment closes them all, which is what it did to the one note
 * before; so do a change of page layout and the document going away. A note
 * whose page scrolls out of sight closes on its own, as before.
 */

import { CommentPopup, type CommentPopupOptions } from "./commentpopup";
import type { Comment } from "./comments";
import type { Anchor } from "./popup";

/** What the notes do on the reader's behalf. The viewer supplies these. */
export interface CommentNotesOptions extends Omit<CommentPopupOptions, "onClose"> {
  /** The note in front changed: its comment's id, or `null` when none is open. */
  onFront: (id: number | null) => void;
  /** A note closed by its own button or Escape. `restoreFocus` is the note's. */
  onClosed: (restoreFocus: boolean) => void;
}

/** The open comment notes, the one in front last. */
export class CommentNotes {
  private readonly host: HTMLElement;
  private readonly opts: CommentNotesOptions;
  /** Open notes in the order they came to the front; the last is in front. */
  private notes: CommentPopup[] = [];

  constructor(host: HTMLElement, opts: CommentNotesOptions) {
    this.host = host;
    this.opts = opts;
  }

  /** The note in front, or `null`. */
  get front(): CommentPopup | null {
    return this.notes.at(-1) ?? null;
  }

  /** The comment whose note is in front, or `null`. */
  get openId(): number | null {
    return this.front?.openId ?? null;
  }

  /** Every open note, the one in front last. */
  get open(): readonly CommentPopup[] {
    return this.notes;
  }

  /** Whether any note holds typed words that have not been sent. */
  get hasDraft(): boolean {
    return this.notes.some((note) => note.hasDraft);
  }

  /**
   * Opens `comment`'s note, or brings it to the front if it is open already.
   *
   * A note opened again keeps where it was dragged; `CommentPopup.show` says so.
   */
  show(comment: Comment, replies: readonly Comment[], at: Anchor, focus: boolean): void {
    const note = this.notes.find((each) => each.openId === comment.id) ?? this.add();
    note.show(comment, replies, at, focus, () => this.toFront(note));
  }

  /**
   * Closes one note, committing what was typed in it unless told not to.
   *
   * `closed` runs once the note has gone, which is never when the document
   * model refused what was typed: the note stays open with its editor, as it
   * always did.
   */
  close(note: CommentPopup, commit = true, closed?: () => void): void {
    note.hide(commit, () => {
      // Asked of the list, not of `openId`: the note has already forgotten its
      // comment by the time it says it closed, so `openId` would read as no
      // note in front and the change would never be reported.
      const wasFront = this.front === note;
      this.notes = this.notes.filter((each) => each !== note);
      note.dispose();
      this.stack();
      if (wasFront) this.opts.onFront(this.openId);
      closed?.();
    });
  }

  /**
   * Closes every note. `closed` runs once all of them have gone, and not at all
   * if one of them refused to close --- a single note's rule, kept for all.
   */
  closeAll(commit = true, closed?: () => void): void {
    const all = [...this.notes];
    let left = all.length;
    if (left === 0) {
      closed?.();
      return;
    }
    for (const note of all)
      this.close(note, commit, () => {
        left -= 1;
        if (left === 0) closed?.();
      });
  }

  /** Commits every open editor, which closes its note. For a save or a tab change. */
  async settleDraft(restoreFocus = true): Promise<void> {
    await Promise.all(this.notes.map((note) => note.settleDraft(restoreFocus)));
  }

  /** A new note, not yet on show and not yet counted as open. */
  private add(): CommentPopup {
    const note: CommentPopup = new CommentPopup(this.host, {
      onClose: (restoreFocus = true) =>
        this.close(note, true, () => this.opts.onClosed(restoreFocus)),
      onRewrite: this.opts.onRewrite,
      onReply: this.opts.onReply,
      onDiscard: (comment) => this.opts.onDiscard?.(comment),
    });
    // A press or the keyboard inside a note brings it to the front, so the
    // commands act on the note the reader is working in.
    note.node.addEventListener("pointerdown", () => this.toFront(note));
    note.node.addEventListener("focusin", () => this.toFront(note));
    return note;
  }

  /** Makes `note` the one in front, closing any other note's open editor. */
  private toFront(note: CommentPopup): void {
    if (note.openId === null) return;
    const was = this.openId;
    const wasFront = this.front === note;
    this.notes = [...this.notes.filter((each) => each !== note), note];
    this.stack();
    if (!wasFront)
      for (const other of this.notes) if (other !== note && other.editing) this.close(other);
    if (this.openId !== was) this.opts.onFront(this.openId);
  }

  /** Draws the note in front on top of the others. */
  private stack(): void {
    const front = this.front;
    for (const note of this.notes) note.front = note === front;
  }
}
