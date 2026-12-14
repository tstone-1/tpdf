/**
 * Where a popup goes, for the two that hang off a mark on the page.
 *
 * One implementation, because the placement rule is the whole of what makes a
 * popup feel attached to what it belongs to: preferred to the right of the mark
 * and level with its top, flipped to the left when there is no room, then under
 * the mark, then over it, and clamped into the window either way. Two copies
 * would agree about the middle of a page and disagree at the edges --- which is
 * the only place the rule does anything.
 *
 * **Under and over come before the old fallback because a highlight is a line
 * of text.** A mark across most of the page's width at a zoom that fills the
 * window has room on neither side, and the fallback --- the window's left edge,
 * level with the mark --- laid the note across the start of the very words it
 * was about (reported against 26.12.4 on a highlight running margin to margin).
 * Under the mark covers the next lines instead, and the reader can drag it off
 * those: {@link PopupPosition}.
 *
 * The two callers are `commentpopup.ts`, which shows what a stranger wrote in
 * the file, and `markpopup.ts`, which edits what the reader wrote themselves.
 * Both wait for the document model to accept edits before replacing the editor.
 */

import { PointerDrag, type DragPoint } from "./drag";

/** Width of a popup, in CSS pixels. */
export const POPUP_WIDTH = 280;

/** Gap between the mark and the popup, in CSS pixels. */
const GAP = 10;

/** Margin kept between the popup and the window's edges, in CSS pixels. */
const MARGIN = 8;

/** A rectangle in the host's coordinates, which is what the viewer computes. */
export interface Anchor {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

/**
 * Moves `element` next to `at`, without rebuilding it.
 *
 * Called every frame while a popup is open, so it does no work beyond two style
 * writes --- and it reads the host's size each time rather than caching it,
 * because the window can be resized while a popup is open and a cached size
 * would put the clamp somewhere the window no longer is.
 */
function place(host: HTMLElement, element: HTMLElement, at: Anchor): void {
  const width = host.clientWidth;
  const height = host.clientHeight;
  const own = element.offsetHeight || 0;

  const { left, top } = spot(width, height, own, at);
  element.style.left = `${Math.round(left)}px`;
  element.style.top = `${Math.round(top)}px`;
}

/** `value`, moved so that `size` from it fits in `room` with {@link MARGIN} kept at both ends. */
function clamp(value: number, size: number, room: number): number {
  return Math.max(MARGIN, Math.min(value, Math.max(MARGIN, room - size - MARGIN)));
}

/** Where {@link place} puts a popup `own` pixels high beside `at`, in a `width` by `height` host. */
function spot(
  width: number,
  height: number,
  own: number,
  at: Anchor,
): { left: number; top: number } {
  // Level with the mark's top, for a popup beside it.
  const level = clamp(at.top, own, height);

  // To the right of the mark, or to its left. Compared against the *window*,
  // not against the page: a page narrower than the window has room to its
  // right even when the mark is at its edge.
  const rightOf = at.right + GAP;
  if (rightOf + POPUP_WIDTH + MARGIN <= width) return { left: rightOf, top: level };
  const leftOf = at.left - GAP - POPUP_WIDTH;
  if (leftOf >= MARGIN) return { left: leftOf, top: level };

  // Under the mark, or over it, starting where the mark starts.
  const aligned = clamp(at.left, POPUP_WIDTH, width);
  const below = at.bottom + GAP;
  if (below + own + MARGIN <= height) return { left: aligned, top: below };
  const above = at.top - GAP - own;
  if (above >= MARGIN) return { left: aligned, top: above };

  // No side has room: the window's left edge, level with the mark.
  return { left: Math.max(MARGIN, leftOf), top: level };
}

/**
 * A popup's place beside its mark, plus however far the reader dragged it.
 *
 * A popup can cover the line a reader is working from, or the text a comment is
 * about, so its heading drags it aside. Kept as an **offset** and not as a
 * position, because the viewer places the popup again on every frame while it
 * is open: a position would be overwritten by the next scroll, and an offset
 * goes with the mark. It is for one opening of one mark --- the owner calls
 * {@link PopupPosition.reset} when another mark takes the popup over.
 *
 * One class for both popups, for the reason `place` is one function: two copies
 * of the clamp would agree in the middle of the window and drift at its edges.
 */
export class PopupPosition {
  private readonly host: HTMLElement;
  private readonly element: HTMLElement;
  private moved = { x: 0, y: 0 };
  /** Where the popup was last placed, before {@link moved}. */
  private placed = { left: 0, top: 0 };

  constructor(host: HTMLElement, element: HTMLElement) {
    this.host = host;
    this.element = element;
  }

  /** Forgets the drag, so the next placement is beside the mark again. */
  reset(): void {
    this.moved = { x: 0, y: 0 };
  }

  /** Places the popup beside `at`, then moves it by the drag. */
  place(at: Anchor): void {
    place(this.host, this.element, at);
    this.placed = {
      left: Number.parseFloat(this.element.style.left) || 0,
      top: Number.parseFloat(this.element.style.top) || 0,
    };
    this.settle();
  }

  /**
   * Makes `handle` drag the popup.
   *
   * Called again for a handle that is rebuilt; each handle gets its own
   * {@link PointerDrag}, which holds no listener between drags. An Escape or a
   * pointer the browser takes away puts the popup back where the drag found it.
   */
  grip(handle: HTMLElement): void {
    handle.style.cursor = "move";
    let from = { pointer: { clientX: 0, clientY: 0 } as DragPoint, moved: this.moved };
    const drag = new PointerDrag(handle, {
      begin: (at) => {
        from = { pointer: at, moved: this.moved };
        return true;
      },
      move: (at) => {
        this.moved = {
          x: from.moved.x + at.clientX - from.pointer.clientX,
          y: from.moved.y + at.clientY - from.pointer.clientY,
        };
        this.settle();
      },
      end: (_at, committed) => {
        if (committed) return;
        this.moved = from.moved;
        this.settle();
      },
    });
    handle.addEventListener("pointerdown", (event) => {
      // Prevented so that the press selects no text and takes no focus from a
      // field being typed in.
      event.preventDefault();
      drag.start(event);
    });
  }

  /**
   * Puts the popup where it was placed plus where it was dragged, inside the host.
   *
   * Held to the host's edges by the offset itself and not only by what is
   * drawn: an offset left pointing past an edge would have to be dragged back
   * through before the popup moved again.
   */
  private settle(): void {
    const left = clamp(this.placed.left + this.moved.x, POPUP_WIDTH, this.host.clientWidth);
    const top = clamp(
      this.placed.top + this.moved.y,
      this.element.offsetHeight || 0,
      this.host.clientHeight,
    );
    this.moved = { x: left - this.placed.left, y: top - this.placed.top };
    this.element.style.left = `${Math.round(left)}px`;
    this.element.style.top = `${Math.round(top)}px`;
  }
}

/** One in-flight journal edit per popup. Only the latest navigation request
 * may replace its editor, and only once the journal accepts the edit. */
export class PopupSubmission {
  pending: Promise<void> | undefined;
  private request = 0;
  private rejected = false;

  // Scrolling can request a close on every frame. Wait for an explicit retry
  // after a refusal and never replace navigation already waiting on a write.
  get canCloseOnScroll(): boolean {
    return !this.pending && !this.rejected;
  }

  cancelNavigation(): void {
    this.request++;
    this.rejected = false;
  }

  after(save: () => void | Promise<void>, accepted: () => void, refused: () => void): void {
    const request = ++this.request;
    let pending: void | Promise<void>;
    try {
      pending = save();
    } catch {
      refused();
      return;
    }
    if (pending) {
      void pending.then(
        () => {
          if (request === this.request) accepted();
        },
        () => {
          if (request === this.request) refused();
        },
      );
    } else accepted();
  }

  write(
    field: { readOnly: boolean },
    write: () => unknown,
    refused: () => void,
  ): void | Promise<void> {
    this.rejected = false;
    const readOnly = field.readOnly;
    field.readOnly = true;
    function check(answer: unknown): void {
      if (typeof answer === "string") throw new Error(answer);
    }
    try {
      const answer = write();
      if (answer && typeof (answer as PromiseLike<unknown>).then === "function") {
        this.pending = Promise.resolve(answer)
          .then(check)
          .catch((error) => {
            this.rejected = true;
            refused();
            throw error;
          })
          .finally(() => {
            field.readOnly = readOnly;
            this.pending = undefined;
          });
        return this.pending;
      }
      check(answer);
    } catch (error) {
      this.rejected = true;
      refused();
      throw error;
    } finally {
      if (!this.pending) field.readOnly = readOnly;
    }
  }
}
