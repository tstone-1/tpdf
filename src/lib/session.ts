/**
 * Reopening where the reader left off.
 *
 * The store itself is in `src-tauri/src/session.rs`; this is the half that
 * decides *when* to write and what a remembered place means against the
 * document actually on disk now.
 *
 * Two things here are less obvious than they look.
 *
 * **Writes are throttled and chained.** A position changes on every scroll, and
 * a file write per frame would be absurd --- so notes collapse into at most one
 * write per interval, leading edge and trailing edge. They are also chained
 * through a single promise rather than fired independently, because `invoke`
 * resolves out of order under load: two writes issued a second apart can land
 * in the other order, and the loser overwrites the newer place with an older
 * one. That has already cost this repository a shuffled transcript once.
 *
 * **A remembered page is clamped, not trusted.** The file may have been edited,
 * replaced or truncated since. See {@link clampPlace}.
 */

import { call } from "./ipc";
import type { FitMode } from "./zoom";

/** A page the reader marked to come back to. Field names match the Rust struct. */
export interface Favourite {
  path: string;
  /** Zero-based page. */
  page: number;
  name: string;
}

/** Where one document was left. Field names match the Rust struct. */
export interface Place {
  path: string;
  /** Zero-based page at the top of the viewport. */
  page: number;
  /** Points down that page. A rotated view reports 0 --- see `viewer.ts`. */
  top_pt: number;
  /**
   * Points the view is moved right over the pages, when zoomed past the
   * window's width. Optional because a place written before it has none.
   */
  left_pt?: number;
  zoom: number;
  /** What the zoom was following, if anything. Matches Rust's `Fit`. */
  fit: FitMode;
  /** Quarter-turns clockwise, 0 to 3. */
  turns: number;
  sidebar: boolean;
  /**
   * Pages in a row, 1 or 2, and how a row of two is made up. Optional because
   * a session written before facing pages has none, and the backend fills in
   * one column for it; the frontend writes all three.
   */
  columns?: number;
  cover_alone?: boolean;
  right_to_left?: boolean;
  /** Rows one after another, or one at a time. Absent means continuous. */
  continuous?: boolean;
  wheel_pages?: boolean;
  /** Pages the document had when this was written. */
  page_count: number;
}

/**
 * How the tabs were divided between the two sides of the window. Field names
 * match the Rust struct, which is also where a damaged record is repaired.
 */
export interface Sides {
  /** The tabs on the right, in tab order. Every other tab was on the left. */
  right: string[];
  /** The tab in front of the side the reader was not working in. */
  beside: string | null;
  /** The share of the width the left side had. */
  share: number;
}

export interface Session {
  places: Place[];
  /**
   * Whether pages are shown with their lightness inverted.
   *
   * A preference, not a place: it belongs to the reader rather than to any one
   * document. Optional because a session file written before it existed has no
   * such field, and an older file must not be discarded over a missing one.
   */
  invert_pages?: boolean;
  /**
   * The language text is recognised in, as a BCP-47 tag. Absent for the
   * recogniser's own choice. See `ocrlanguage.ts`.
   */
  ocr_language?: string | null;
  /** The documents that were open as tabs, in tab order. See `tabrestore.ts`. */
  tabs?: string[];
  /** The tab that was showing, when it is one of {@link Session.tabs}. */
  active_tab?: string | null;
  /** Whether a launch reopens every tab rather than the last document alone. */
  restore_tabs?: boolean;
  /** The two sides, when the window was showing two documents side by side. */
  sides?: Sides | null;
  /** Pages the reader marked to come back to. See `favourites.ts`. */
  favourites?: Favourite[];
  /**
   * The reader's home folder on this machine, when the platform names one.
   *
   * Not in the file: `session_load` adds it to what it read, so the list of
   * remembered documents can write a folder under it as `~` without a second
   * round trip at launch. See `startpage.ts`.
   */
  home?: string | null;
}

/**
 * Shortest gap between two writes of the same document, in milliseconds.
 *
 * A second is long enough that continuous scrolling costs one write per second
 * and short enough that the last thing a reader did is almost always recorded
 * before they quit. The residual --- quitting inside the window --- is covered
 * by {@link SessionWriter.flush}, not by making this smaller.
 */
const SAVE_INTERVAL_MS = 1000;

/**
 * Fits a remembered place to the document as it is now.
 *
 * The path is the only thing tying the two together, and a path is not an
 * identity: the file may have been rebuilt, replaced with a shorter draft, or
 * truncated since it was last read. Landing on a page that no longer exists
 * would leave the viewer scrolled past the end of its own document.
 *
 * The page is clamped rather than dropped. On a document that changed length
 * the remembered page is a guess, but it is a far better one than page 1 ---
 * and it is what every reader that does this at all does.
 */
export function clampPlace(place: Place, pageCount: number): Place {
  const last = Math.max(0, pageCount - 1);
  const page = Math.min(Math.max(0, Math.floor(place.page)), last);
  return { ...place, page, page_count: pageCount };
}

/**
 * Whether two places would produce the same record.
 *
 * Compared rather than written unconditionally so that a document nobody is
 * touching costs no writes at all: `onStatus` fires for reasons that do not
 * move the reader --- a tile arriving changes `sharp`, and coverage is not part
 * of a place.
 */
export function samePlace(a: Place, b: Place): boolean {
  return (
    a.path === b.path &&
    a.page === b.page &&
    a.top_pt === b.top_pt &&
    (a.left_pt ?? 0) === (b.left_pt ?? 0) &&
    a.zoom === b.zoom &&
    a.fit === b.fit &&
    a.turns === b.turns &&
    a.sidebar === b.sidebar &&
    a.columns === b.columns &&
    a.cover_alone === b.cover_alone &&
    a.right_to_left === b.right_to_left &&
    a.continuous === b.continuous &&
    !!a.wheel_pages === !!b.wheel_pages
  );
}

/** Reads the remembered places, most recently read first. */
export async function loadSession(): Promise<Session> {
  try {
    return await call("session_load");
  } catch {
    // The backend already treats every failure as an empty session, so this
    // catches only the IPC itself failing --- in which case there is nothing to
    // restore and nothing worth telling the reader.
    return { places: [] };
  }
}

/**
 * Collapses a stream of positions into at most one write per interval.
 *
 * The place waiting for the trailing write is kept per document, by path. Two
 * documents are noted in one interval whenever the reader reads side by side
 * or switches tabs, and with one slot the second note replaced the first, so
 * the first document's last position in that interval was never written.
 */
export class SessionWriter {
  /** By path, in the order last noted, so the most recent is written last. */
  private pending = new Map<string, Place>();
  private written: Place | null = null;
  private timer = 0;
  private queue: Promise<unknown> = Promise.resolve();
  private stopped = false;

  /**
   * @param send    Writes one place. Injected so the throttle can be tested
   *                without a backend.
   * @param interval Milliseconds between writes.
   */
  constructor(
    private readonly send: (place: Place) => Promise<unknown> = (place) =>
      call("session_remember", { place }),
    private readonly interval: number = SAVE_INTERVAL_MS,
  ) {}

  /**
   * Records where the reader is now.
   *
   * The first note of a quiet period is written immediately, so a document
   * opened and closed at once is still remembered. Notes arriving during the
   * interval that follows are collapsed into one trailing write.
   */
  note(place: Place): void {
    if (this.stopped) return;
    if (this.written && samePlace(this.written, place)) {
      // Returning to the last written position supersedes this path's pending
      // note. If another path is waiting, record this visit after it for recency.
      this.pending.delete(place.path);
      if (this.pending.size === 0) return;
    }

    if (this.timer !== 0) {
      // Deleted first so that the order is the order of the last notes.
      this.pending.delete(place.path);
      this.pending.set(place.path, place);
      return;
    }

    this.write(place);
    this.schedule();
  }

  /** Starts the interval, at whose end the waiting places are written. */
  private schedule(): void {
    this.timer = setTimeout(() => {
      this.timer = 0;
      const trailing = [...this.pending.values()];
      this.pending.clear();
      let wrote = false;
      for (const place of trailing) {
        if (this.written && samePlace(this.written, place)) continue;
        this.write(place);
        wrote = true;
      }
      if (wrote) this.schedule();
    }, this.interval);
  }

  /**
   * Writes whatever is outstanding now, without waiting for the interval.
   *
   * For the paths where there may be no next interval --- the window closing,
   * the page being hidden. Best effort by construction: the write is an async
   * IPC call and the process may not outlive it.
   */
  flush(): void {
    const outstanding = [...this.pending.values()];
    this.pending.clear();
    for (const place of outstanding) {
      if (!(this.written && samePlace(this.written, place))) this.write(place);
    }
  }

  /**
   * Resolves once every write issued so far has been answered.
   *
   * {@link flush} issues the write and returns at once, which is right for the
   * `pagehide`, which cannot wait. Ordinary quit and update relaunch can both
   * await this queue before the webview is destroyed:
   * the process ends the moment the restart is requested, so a place written
   * one `invoke` earlier is in a race with it, and losing that race puts the
   * reader back on the page they were on two positions ago.
   *
   * Never rejects. The chain in {@link write} already swallows a failed write
   * so that one error cannot stop later positions being recorded, and a caller
   * about to end the process has nothing useful to do with the news anyway.
   */
  settled(): Promise<void> {
    return this.queue.then(
      () => undefined,
      () => undefined,
    );
  }

  /**
   * Told that the store no longer holds what was last written.
   *
   * Clearing the remembered documents removes the one on screen with the rest,
   * and it is still being read. Without this the next note would compare equal
   * to a place the store has dropped and be suppressed, so a reader who cleared
   * the list and quit without scrolling would not get their document back.
   */
  forgotten(path?: string): void {
    if (path === undefined || this.written?.path === path) this.written = null;
  }

  /** Stops accepting notes, and drops any scheduled write. */
  stop(): void {
    this.stopped = true;
    this.pending.clear();
    if (this.timer !== 0) {
      clearTimeout(this.timer);
      this.timer = 0;
    }
  }

  /** Writes issued so far, so a check can assert the throttle collapsed them. */
  get writes(): number {
    return this.count;
  }

  private count = 0;

  /**
   * Issues one write, behind every write already issued.
   *
   * `written` is updated when the call is *made*, not when it resolves, so that
   * a note identical to one already in flight is still suppressed.
   */
  private write(place: Place): void {
    this.written = place;
    this.count += 1;
    this.queue = this.queue.then(
      () => this.send(place),
      () => this.send(place),
    );
    // A failed write must not poison the chain, or the first error stops every
    // later position from being recorded.
    const issued = this.count;
    this.queue = this.queue.catch(() => {
      if (this.count === issued) this.written = null;
    });
  }
}
