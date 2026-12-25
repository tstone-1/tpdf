import { MULTI_CLICK_MS, MULTI_CLICK_SLOP_PX } from "./clicks";
import type { PageId } from "./pages";

export interface EditTarget {
  page: PageId;
  x: number;
  y: number;
  current(): boolean;
}

/** Both presses must be ordinary clicks on text. Remember a drag even if it returns. */
export class TextClicks {
  private first = false;
  private candidate = false;

  begin(event: PointerEvent, count: number, text: boolean): void {
    this.candidate =
      text &&
      (count === 1 || (count === 2 && this.first)) &&
      event.pointerType === "mouse" &&
      !event.ctrlKey &&
      !event.shiftKey &&
      !event.metaKey &&
      !event.altKey;
    this.first = false;
  }

  move(press: { x: number; y: number }, event: PointerEvent): void {
    if (Math.hypot(event.clientX - press.x, event.clientY - press.y) >= MULTI_CLICK_SLOP_PX)
      this.candidate = false;
  }

  end(unit: string): boolean {
    this.first = this.candidate && unit === "char";
    return this.candidate && unit === "word";
  }
}

const KEY = "tpdf.doubleClickEdit";
type Store = Pick<Storage, "getItem" | "setItem">;

export class DoubleClickEdit {
  private on = false;
  private pending?: AbortController;

  constructor(private storage: () => Store = () => window.localStorage) {
    try {
      this.on = storage().getItem(KEY) === "true";
    } catch {
      // Unavailable storage leaves word selection in place.
    }
  }

  get enabled(): boolean {
    return this.on;
  }

  set(enabled: boolean): void {
    this.pending?.abort();
    this.on = enabled;
    try {
      this.storage().setItem(KEY, String(this.on));
    } catch {
      // Keep the choice for this window.
    }
  }

  /** Keep cancellation live through the worker reply as well as the triple-click interval. */
  request(
    target: EditTarget,
    edit: (target: EditTarget) => Promise<void>,
    events: EventTarget = window,
  ): void {
    if (!this.on) return;
    this.pending?.abort();
    const controller = new AbortController();
    this.pending = controller;
    const { signal } = controller;
    const cancel = () => controller.abort();
    for (const name of ["pointerdown", "keydown", "wheel", "contextmenu"])
      events.addEventListener(name, cancel, { capture: true, signal });
    events.addEventListener("blur", cancel, { signal });
    const current = () => !signal.aborted && target.current();
    const timer = setTimeout(() => {
      if (!current()) return cancel();
      void edit({ ...target, current }).finally(cancel);
    }, MULTI_CLICK_MS);
    signal.addEventListener("abort", () => clearTimeout(timer), { once: true });
  }
}
