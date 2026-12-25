/**
 * The document's page edits, as the backend reports them.
 *
 * The model lives in Rust --- `src-tauri/src/docmodel.rs` holds the journal, the
 * undo replay and the snapshots, and `src-tauri/src/edits.rs` gives it a home per
 * open document. **This file holds no rules.** It is a cache of the last answer
 * plus the calls that ask for a new one, which is deliberate: a frontend that
 * computed the next state from the current one would be a second implementation
 * of the journal, and the cases where two implementations disagree are exactly
 * the ones undo exists for.
 *
 * So every method here returns the whole state and replaces the cache with it.
 * The only way for this to be wrong is to be stale, and the only way to be stale
 * is to have skipped a reply.
 */

import { commentBody, type CommentBody } from "./commentformat";
import { areasFrom, incompleteMatch, type TextRedactionGroup } from "./selection";
import { coversPoint } from "./text";
import { call, type NewMark, physicalPageUnit, physicalPageUnits } from "./ipc";
import {
  PageMap,
  unedited,
  type FilePage,
  type MarkKind,
  type MarkView,
  type PageId,
  type Discarded,
  type NoteEdited,
  type PageView,
  type RedactionView,
  type SourceView,
  type StampName,
  withSources,
} from "./pages";
import { colorFor, type MarkColor } from "./markcolors";
import { hasStrokes, INK_WIDTH } from "./markband";
import { shapeOf, type CopiedMark } from "./markclipboard";
import { pixelsBody, pictureBody } from "./picture";
import type { Fill } from "./redactfill";
import type { PreparedImport } from "./pendingimport";
import type { CompressionSize, Pictures, Shrinkage } from "./compress";
import type { Recognised } from "./recognise";
import type { FoundOn, Replaced } from "./findreplace";
import type { SearchOptions } from "./search";

// Re-exported because this is the module a reader of the edit state comes to
// first, and the declaration lives in `pages.ts` so that the modules which only
// need the shape --- the scroller, the thumbnails --- do not have to import this
// one, which cannot be loaded outside a webview.
export type { MarkView };

/**
 * What `save_copy` and `extract_pages` report about the file they wrote.
 *
 * A copy is written even from a source that changed under the reader, because
 * refusing it closes the only door the in-place refusal points at --- see
 * `save.rs`'s `OnChange`. So the copy exists, and this is how it says which
 * document it was built from. `recovery.ts` turns it into a sentence.
 */
export interface Copied {
  /** The source changed on disk since it was opened, and this was written anyway. */
  changed: boolean;
}

/**
 * What `redact_copy` reports about the file it wrote.
 *
 * Mirrors `redact::Applied`. **`verified` false always arrives with `why`
 * non-empty**, which is `docs/PLAN.md` §6 step 4 as a shape rather than a rule
 * somebody has to follow: a redaction that cannot be proved clean is a confident
 * lie, and the reasons are what tell a reader whether the next step is another
 * tool or giving up on the file.
 */
export interface Applied {
  /** How many regions were removed from. */
  regions: number;
  /**
   * How many text-showing operations went.
   *
   * Not the same number as {@link regions} in either direction: one region can
   * cover several operations, and two regions on one line cover the same one.
   */
  shows: number;
  /** {@link Copied.changed}, and it means the same thing. */
  changed: boolean;
  /** Whether the written file could be shown clean. */
  verified: boolean;
  /** Why not, one reason each. Empty exactly when {@link verified}. */
  why: string[];
  /**
   * What a clean verdict covers less of than usual, one sentence each. Empty
   * unless {@link verified}; optional because an older reply carries none.
   */
  notes?: string[];
  /**
   * What each of {@link why} asks of the reader, one each and in order
   * (`redact::ReasonKind`); `redactreview.ts` groups the reasons by it.
   * Optional because an older reply carries none.
   */
  kinds?: import("./redactreview").ReasonKind[];
}

export interface InPlaceRedaction extends Applied {
  /** SHA-256 of the filled PDF that replaced the original. */
  digest: number[];
}

/**
 * What `merge_documents` reports about the file it wrote.
 *
 * `changed` is {@link Copied}'s field and means the same thing. The two counts
 * are what a merge has that a copy does not: the reader asked for "these files,
 * combined" rather than for a named result, so the number of pages is the only
 * evidence that each document was really read. `recovery.ts`'s `afterMerge`
 * turns them into the sentence, and is the reason they are not carried for
 * nobody.
 */
export interface Merged {
  /** The open document changed on disk since it was opened, and this was written anyway. */
  changed: boolean;
  /** How many pages the written file holds, this document's included. */
  pages: number;
  /** How many documents were merged in, not counting this one. */
  files: number;
}

/**
 * What `split_document` reports about the files it wrote.
 *
 * `changed` is {@link Copied}'s field and means the same thing. `paths` is what
 * a split has that the other two do not: the reader chose **one** name and got
 * several, under a numbering rule that lives in `save::split_paths` and that
 * they never saw. Naming the files is the only way they learn where the
 * document went, which is why this is a list rather than a count.
 */
export interface Split {
  /** The source changed on disk since it was opened, and these were written anyway. */
  changed: boolean;
  /** Every file written, in order. */
  paths: string[];
}

/** Mirrors `edits::EditState`. */
export interface EditState {
  forms?: import("./forms").FormChange[];
  /** The fields of the file a reader has moved, renamed or removed. */
  fields?: import("./savedfields").FieldEdited[];
  text_edits?: import("./textedit").TextChange[];
  pages: PageView[];
  marks: MarkView[];
  /**
   * Every region marked for removal, in page order --- the review list of
   * `docs/PLAN.md` §6 step 2.
   *
   * A second list rather than more entries in `marks`, because the two go
   * opposite ways: `marks` is what a save writes into the file, and this is what
   * an apply destroys. See {@link RedactionView}.
   */
  redactions: RedactionView[];
  /**
   * Every comment out of the file the reader has rewritten, in page order.
   *
   * The only thing in this state that is about somebody else's annotation. The
   * comments panel lists what a scan of the file found, and the scan does not
   * know what has been typed since --- joining the two on {@link
   * NoteEdited.object} is what stops an edited comment reading as unedited until
   * the document is saved and opened again.
   */
  notes: NoteEdited[];
  /**
   * Every comment out of the file the reader has deleted, in page order.
   *
   * A fourth list rather than a flag on {@link notes}, because a comment can be
   * rewritten *and* deleted, so the two are not alternatives --- and an empty
   * body already means something else, namely a comment a reader cleared and
   * kept. `commentsIn` joins on it, and dropping a row is what a deletion looks
   * like to the panel and the popup.
   */
  discards: Discarded[];
  can_undo: boolean;
  can_redo: boolean;
  /** Whether anything differs from the file on disk. */
  dirty: boolean;
  /** Whether the next save puts the form's fields in reading order for the Tab key. */
  tab_order?: boolean;
  /**
   * The render handle each other file's pages are drawn from.
   *
   * Absent for a document nobody has imported into. Joined onto `pages` by
   * {@link Edits}, on arrival and nowhere else, so every page an `EditState`
   * held here carries its own handle --- see `withSources` in `pages.ts`.
   */
  sources?: SourceView[];
}

/** The state of a document nobody has edited and nobody has opened. */
export const NOTHING_OPEN: EditState = {
  pages: [],
  marks: [],
  redactions: [],
  notes: [],
  discards: [],
  can_undo: false,
  can_redo: false,
  dirty: false,
};

/**
 * The edit state of one open document, and the commands that change it.
 *
 * Constructed per document, and holds the handle so that a caller cannot pass
 * the wrong one. A handle is given once: the backend counts them up and never
 * hands a number out again, which the view ids in `views.ts` depend on, since
 * a first view is named by its handle. So a stale handle names no open
 * document; a wrong live one would name another, which is what holding it here
 * rules out.
 */
export class Edits {
  /**
   * The open document's handle.
   *
   * Readable because the two crop questions --- what is on this page, and how
   * big is it under this box --- are asked of the *file* rather than of the
   * model, so they go to the renderer with this handle rather than through any
   * method here. See `crop.ts`.
   */
  readonly doc: number;
  private lastGesture = 0;

  /** Undo groups belong to the document, including gestures made in another view. */
  nextGesture(): number {
    return ++this.lastGesture;
  }
  private current: EditState;
  private readonly markBatches = new Set<Promise<string | null>>();

  get hasPendingMarks(): boolean {
    return this.markBatches.size > 0;
  }

  /** A save must wait for every batch started on this document, including clipboard reads. */
  async trackMarkBatch(
    batch: Promise<EditState | null>,
    failure: string,
  ): Promise<EditState | null> {
    const verdict = batch.then(
      (state) => (state === null ? failure : null),
      () => failure,
    );
    this.markBatches.add(verdict);
    try {
      return await batch;
    } finally {
      this.markBatches.delete(verdict);
    }
  }

  async markBatchFailure(): Promise<string | undefined> {
    return (await Promise.all(this.markBatches)).find((reason) => reason !== null);
  }
  /** The translation the last answer implies, rebuilt with it. */
  private pageMap: PageMap;

  /**
   * `pages` seeds the cache with a document nobody has edited.
   *
   * The one thing in this file that is not the model's answer, and it is the
   * assumption `refresh` immediately confirms: a freshly opened document *is*
   * unedited, and it is the same assumption the viewer's constructor makes about
   * the order it lays out before the first reply. Without it every reader of the
   * map --- the links, the comments, the page strip --- would have to have an
   * answer for "no pages yet", and would translate a real document into nothing
   * for the length of one round trip.
   *
   * The day a session carries edits, this stops being true for one frame and
   * `refresh` corrects it. That is why it is a seed rather than a rule.
   */
  constructor(
    doc: number,
    pages = 0,
    private readonly beforeWrite: (merging?: boolean) => Promise<void> = async () => {},
  ) {
    this.doc = doc;
    this.current =
      pages > 0 ? { ...NOTHING_OPEN, pages: [...unedited(pages).pages] } : NOTHING_OPEN;
    this.pageMap = new PageMap(this.current.pages);
  }

  /** The last answer from the model. */
  get state(): EditState {
    return this.current;
  }

  /** Whether the document differs from the file on disk. */
  get dirty(): boolean {
    return this.current.dirty;
  }

  /**
   * The last answer as a translation between slots and pages of the file.
   *
   * Rebuilt when a reply lands rather than kept in step, which is the same
   * posture as the cache it is built from: there is one answer, and this is a
   * reading of it.
   *
   * **Built once per reply and not once per call**, which is not a micro-
   * optimisation: the page strip asks `sourceOf` for every row it renders while
   * a reader drags the scrollbar, and a getter that constructed a `PageMap`
   * each time would build a 775-entry index per thumbnail on the long corpus.
   */
  get map(): PageMap {
    return this.pageMap;
  }

  async pageUnit(page: PageId): Promise<number> {
    const slot = this.map.slotOfId(page);
    if (slot === undefined) throw new Error("The page is no longer available");
    const source = this.map.addressOf(slot, this.doc);
    return source ? physicalPageUnit(source.doc, source.page) : 1;
  }

  /** Quarter-turns an edit has applied to the page in slot `page`. */
  turnsOf(page: number): number {
    return this.current.pages[page]?.turns ?? 0;
  }

  async replaceText(page: number, change: import("./textedit").TextChange): Promise<EditState> {
    return this.adopt(await call("text_replace", { doc: this.doc, page, change }));
  }

  /** Replaces matches of a search, as one step, and says how many and why not the rest. */
  async replaceFound(
    query: string,
    options: SearchOptions,
    replacement: string,
    found: FoundOn[],
  ): Promise<Replaced> {
    const sweep = this.nextGesture();
    const args = { doc: this.doc, query, options, replacement, found, sweep };
    const done = await call("text_replace_found", args);
    this.adopt(done.state);
    return done;
  }

  /** Fill one shared form field through the validated backend command. */
  async fill(object: [number, number], value: import("./forms").FormValue): Promise<EditState> {
    return this.adopt(await call("form_fill", { doc: this.doc, object, value }));
  }

  /**
   * Reads the model's state without changing it.
   *
   * Called once after an open rather than assumed: a freshly opened document is
   * unedited today, and will not be once a session can carry edits.
   */
  async refresh(): Promise<EditState> {
    return this.adopt(await call("edit_state", { doc: this.doc }));
  }

  /**
   * Turns the page in slot `page` by `turns` quarter-turns clockwise.
   *
   * Takes a slot because that is what a reader points at, and sends the *id*,
   * because that is what the model accepts --- the translation is one lookup in
   * the state this object already holds. A slot whose page is not in the last
   * answer is not sent at all: the model would refuse it, and refusing here says
   * the same thing without a round trip.
   */
  async rotate(page: number, turns: number): Promise<EditState> {
    const id = this.current.pages[page]?.id;
    if (id === undefined) return this.current;
    return this.adopt(await call("page_rotate", { doc: this.doc, page: id, turns }));
  }

  /**
   * Sets or clears the visible box of the page in slot `page`.
   *
   * Takes a slot and sends the id, as {@link rotate} does and for the same
   * reason. `to` is `[llx, lly, urx, ury]` in the page's own space, y upwards,
   * or `null` to put the file's own box back.
   *
   * **Absolute, never relative.** A second crop replaces the first rather than
   * composing with it, so undoing one is `null` and not an inverse to compute.
   */
  async crop(
    page: number,
    to: readonly [number, number, number, number] | null,
  ): Promise<EditState> {
    const id = this.current.pages[page]?.id;
    if (id === undefined) return this.current;
    return this.adopt(await call("page_crop", { doc: this.doc, page: id, to }));
  }

  /** A matching blank has the source page's physical size, including its current crop. */
  async insertMatchingPage(slot: number): Promise<EditState> {
    const page = this.pageMap.at(slot);
    if (!page) return this.current;
    let size: [number, number];
    if ("blank" in page.source) {
      size = [page.source.blank.width, page.source.blank.height];
    } else {
      const source = this.pageMap.addressOf(slot, this.doc);
      if (!source) throw new Error("The page is no longer available");
      const [geometry, unit] = await Promise.all([
        call("page_geometry", { ...source, crop: page.crop ?? null }),
        physicalPageUnit(source.doc, source.page),
      ]);
      size = [geometry.width_pt * unit, geometry.height_pt * unit];
    }
    if (page.turns % 2 !== 0) size = [size[1], size[0]];
    const at = this.pageMap.slotOfId(page.id);
    return at === undefined ? this.current : this.insertPage(at, size);
  }

  /** Insert a blank of the specified physical size after the selected slot. */
  async insertPage(after: number | null, size: readonly [number, number]): Promise<EditState> {
    const anchor = after === null ? null : (this.current.pages[after]?.id ?? undefined);
    // `undefined` means the slot is not in the document, which is a stale press;
    // `null` means the front, which is a real request. Collapsing the two would
    // put a page at the front whenever a press arrived late.
    if (anchor === undefined) return this.current;
    return this.adopt(
      await call("page_insert", {
        doc: this.doc,
        after: anchor,
        size: [...size],
      }),
    );
  }

  /**
   * Opens the file at `path` so some of its pages can be inserted, and answers
   * how many it has.
   *
   * Nothing is placed: the backend opens the file in a worker pool of its own,
   * checks it and holds it for this document, and {@link importPages} places
   * the pages the reader then names. `pendingimport.ts` has why it is two
   * calls.
   */
  async prepareImport(path: string): Promise<PreparedImport> {
    return call("page_import_prepare", { doc: this.doc, path });
  }

  /**
   * Puts the pages `pages` of the file {@link prepareImport} opened after the
   * page in slot `after`, or at the front when `after` is `null`, as one
   * undoable step.
   *
   * {@link insertPage}'s shape, and the same distinction between `null` and a
   * stale slot --- with one difference that matters: **a stale slot releases
   * the file** rather than sending nothing. Nothing else would, since the
   * question has been answered and `pendingimport.ts` has forgotten it. The
   * reply names the file's handle in `sources`, and {@link adopt} writes it
   * onto the new pages.
   */
  async importPages(after: number | null, pending: number, pages: number[]): Promise<EditState> {
    const anchor = after === null ? null : (this.current.pages[after]?.id ?? undefined);
    if (anchor === undefined) {
      await call("page_import_cancel", { doc: this.doc, pending });
      return this.current;
    }
    return this.adopt(await call("page_import", { doc: this.doc, pending, after: anchor, pages }));
  }

  /**
   * Removes the page in slot `page` from the working document.
   *
   * Takes a slot and sends the id, as {@link rotate} does and for the same
   * reason. What it does *not* do is decide whether the page may go: a document
   * must keep at least one page, and that rule is the model's --- checking it
   * here as well would be a second copy of it, able to disagree with the first
   * about a document whose pages a command in flight has already changed.
   */
  async delete(page: number): Promise<EditState> {
    const id = this.current.pages[page]?.id;
    if (id === undefined) return this.current;
    return this.adopt(await call("page_delete", { doc: this.doc, page: id }));
  }

  /**
   * Moves the page in slot `from` so that it ends up in slot `to`.
   *
   * **The one piece of arithmetic in this file, and it is an inversion rather
   * than a rule.** The model takes a *neighbour*: put this page behind that one.
   * A reader points at a destination, so something has to turn one into the
   * other, and it has to be this side --- the model refuses an index for the
   * reason `edits.rs` gives, and inverting it in Rust would need the order the
   * frontend already holds.
   *
   * The inversion is over the order *without the moved page in it*, because that
   * is the order the model inserts into: it removes the page first and then
   * reads the anchor's position. Reading the anchor out of the order that still
   * contains it is correct for every move towards the front, and for a move
   * towards the back it lands one slot short --- except by exactly one slot,
   * where it names the moved page itself and the model refuses it outright. Two
   * different symptoms for one arithmetic error, which is why both are checked.
   *
   * A move to slot 0 has no anchor, which is what `null` means on the wire.
   */
  async move(from: number, to: number, order = this.current.pages): Promise<EditState> {
    // A queued drop names both pages in the order the reader saw.
    const page = order[from]?.id;
    if (page === undefined) return this.current;
    const rest = order.filter((_, slot) => slot !== from);
    const landing = Math.max(0, Math.min(to, rest.length));
    if (landing === from) return this.current;
    const after = landing === 0 ? null : (rest[landing - 1]?.id ?? null);
    return this.adopt(await call("page_move", { doc: this.doc, page, after }));
  }

  /**
   * Reverses the order of every page, as one step that one undo takes back.
   *
   * Sends no page, unlike {@link move}: the model reverses the order it holds,
   * so there is nothing here for an edit in flight to have made stale.
   */
  async reverse(): Promise<EditState> {
    return this.adopt(await call("page_reverse", { doc: this.doc }));
  }

  /**
   * Marks `quads` on the page `page` names, with a mark of `kind`.
   *
   * The quads are display-space rectangles --- see {@link MarkView} --- and they
   * must come from the page's *own* text rather than from the view's, which is
   * what `TextCache.peekUnturned` is for. Sending view-space quads would store a
   * mark that moves when the reader rotates the window.
   *
   * **Takes an id, where {@link rotate} takes a slot, and the difference is the
   * one this method got wrong.** Every other command here is issued the moment a
   * reader asks for it, so translating a slot at the boundary is safe; a mark is
   * geometry lifted off the page at the *end of a gesture*, and the id is what
   * pins it to the page that gesture happened on. `Viewer.onDrawn` said so and
   * handed one over --- into a parameter that indexed `pages` by it, so a shape
   * drawn on slot 0 of an unedited document was written to slot 1, and one drawn
   * on the last page was silently dropped because there is no slot past the end.
   * Nothing went red: an id and a slot are both `number`, and the two callers
   * that did hold slots were right. {@link PageId} is a distinct type for that
   * reason --- the mistake is now `error TS2345` rather than a mark on the wrong
   * page.
   *
   * What it does not do is decide whether the mark is acceptable: a mark
   * covering nothing is refused by the model, and predicting that here would be
   * a second copy of the rule.
   *
   * **One method for all three kinds**, matching the one command behind it. The
   * three differ in a subtype, a colour and how the appearance is drawn, all of
   * which the writer decides; nothing on this side of the boundary changes with
   * the kind except which constant is read.
   *
   * `chosen` is the reader's colour, or `null` for the kind's own --- see
   * `markcolors.ts`. Passed in rather than held here because {@link Edits} is
   * built per document and the choice outlives one: a reader who picks green,
   * closes the file and opens another has not gone back to yellow.
   */
  async mark(
    kind: MarkKind,
    page: PageId,
    quads: number[],
    strokes: number[][] = [],
    note: CommentBody = "",
    chosen: MarkColor | null = null,
    stamp: StampName | null = null,
    replyTo: readonly [number, number] | null = null,
    width: number = INK_WIDTH,
    image?: import("./signature").SignatureImage,
    field?: NewMark["field"],
    /** The gesture this mark is part of: marks made under one are one undo. Nought for one of its own. */
    sweep = 0,
  ): Promise<EditState> {
    // A page the model has never mentioned, or one that has gone since the
    // gesture started. Nothing is sent, which is what the slot lookup used to
    // give for free and has to be said now that no lookup happens.
    if (!this.current.pages.some((view) => view.id === page)) return this.current;
    return this.adopt(
      await call("annot_mark", {
        doc: this.doc,
        ...((field || kind === "textbox" || hasStrokes(kind)) && {
          unit: await this.pageUnit(page),
        }),
        ...(sweep ? { sweep } : {}),
        mark: {
          kind,
          page,
          quads,
          strokes,
          // The biconditional the model enforces, and it is defaulted rather
          // than required for the reason `NewMark::stamp` gives: every caller
          // that predates stamps keeps working, and the model refuses a name on
          // the wrong kind rather than drawing one.
          stamp,
          // Which kind of form field, for a `field` and for nothing else: the
          // model refuses the two ways it can disagree with `kind`.
          ...(field ? { field } : {}),
          ...(image ? { image } : {}),
          // The comment this one answers, for a reply. Defaulted and sent as
          // `null` otherwise, for `stamp`'s reason above; the model refuses a
          // parent on a kind that cannot carry one, and the writer refuses one
          // naming an object that is not an annotation.
          reply_to: replyTo,
          color: colorFor(kind, chosen),
          // **Sent for every kind, and drawn for one.** `save.rs` writes a `w`
          // for each of them and only the path arm reads this, which is a
          // decision stated there rather than a field ink owns: a box's border
          // is fixed because a frame competing with its contents is a worse
          // frame, not because nobody got round to it.
          //
          // Last in the parameter list and defaulted, so every existing caller
          // --- which is every mark that is not a drawing --- is untouched.
          width,
          author: "",
          note,
        },
      }),
    );
  }

  async pasteMarks(
    page: PageId,
    unit: number,
    sweep: number,
    placed: readonly CopiedMark[],
  ): Promise<EditState> {
    const buffers: Uint8Array[] = [];
    const marks = placed.map((item) => {
      const mark: NewMark = {
        page,
        kind: item.kind,
        ...shapeOf(item),
        stamp: item.stamp,
        reply_to: null,
        color: item.color,
        width: item.width,
        author: "",
        note: commentBody(item.note, item.styles),
        ...(item.image && { image: item.image }),
      };
      if (!item.picture) return { mark };
      const { width, height, rgba } = item.picture;
      buffers.push(rgba);
      return { mark, pixels: [width, height] };
    });
    return this.adopt(
      await call("annot_paste", pixelsBody({ doc: this.doc, sweep, unit, marks }, buffers)),
    );
  }

  async cutMarks(marks: number[], sweep: number): Promise<EditState> {
    return this.adopt(await call("annot_cut", { doc: this.doc, marks, sweep }));
  }

  async resizeSignature(mark: number, width: number): Promise<EditState> {
    return this.adopt(await call("annot_resize_signature", { doc: this.doc, mark, width }));
  }

  /**
   * Puts a picture on a page, over `quads`: {@link mark} for a mark whose
   * pixels go as bytes (`picture.ts`). The note is empty for a picture a
   * reader places and is the copied one's for a paste.
   */
  async placePicture(
    page: PageId,
    quads: number[],
    pixels: import("./picture").PicturePixels,
    note: CommentBody = "",
    sweep = 0,
  ): Promise<EditState> {
    if (!this.current.pages.some((view) => view.id === page)) return this.current;
    const header = {
      doc: this.doc,
      sweep,
      width: pixels.width,
      height: pixels.height,
      mark: {
        kind: "picture",
        page,
        quads,
        strokes: [],
        stamp: null,
        reply_to: null,
        color: colorFor("picture", null),
        width: INK_WIDTH,
        author: "",
        note,
      } satisfies Omit<import("./ipc").NewMark, "image">,
    };
    return this.adopt(await call("annot_picture", pictureBody(header, pixels)));
  }

  /** A picture's pixels, which its view leaves out; the size is the view's. */
  async picturePixels(mark: number): Promise<Uint8Array<ArrayBuffer>> {
    return new Uint8Array(await call("annot_picture_pixels", { doc: this.doc, mark }));
  }

  /** Gives a box, an ellipse, a text box or a form field a new rectangle. */
  async resize(mark: number, rect: [number, number, number, number]): Promise<EditState> {
    return this.adopt(await call("annot_resize", { doc: this.doc, mark, rect }));
  }

  /**
   * Changes form fields the file already has: moves, resizes, renames, removes
   * or restores them. Several at once need a gesture's name in `sweep`.
   */
  async refield(targets: import("./savedfields").FieldTarget[], sweep = 0): Promise<EditState> {
    return this.adopt(await call("form_field_edit", { doc: this.doc, targets, sweep }));
  }

  /** Asks for the form's fields to be tabbed through in reading order, written by the next save. */
  async orderTabs(): Promise<EditState> {
    return this.adopt(await call("form_tab_order", { doc: this.doc }));
  }

  /** Changes the properties of a form field placed in this session. */
  async refit(mark: number, props: import("./savedfields").FieldProps): Promise<EditState> {
    const field = this.current.marks.find((one) => one.id === mark);
    const slot = field && this.pageMap.slotOfId(field.page);
    const source = slot === undefined ? null : this.pageMap.addressOf(slot, this.doc);
    const hasDefault = props.default_value ?? field?.field?.default_value;
    const unit = hasDefault && source ? await physicalPageUnit(source.doc, source.page) : 1;
    return this.adopt(await call("annot_field_props", { doc: this.doc, mark, props, unit }));
  }

  /**
   * Gives several placed rectangles new rectangles as one edit, which one
   * undo puts back. `sweep` names the gesture and is never zero.
   */
  async arrange(
    moves: { mark: number; rect: [number, number, number, number] }[],
    sweep: number,
  ): Promise<EditState> {
    return this.adopt(await call("annot_arrange", { doc: this.doc, moves, sweep }));
  }

  /**
   * Adds a comment answering one the file already carries.
   *
   * **A name over {@link Edits.mark} rather than a command of its own**, because
   * a reply *is* a comment: the same subtype, the same body, the same colour,
   * the same removal and the same undo. What the file gains is one key, `/IRT`,
   * which is why nothing new crosses the boundary --- see `Mark::reply_to`,
   * whose own note argues the case for reusing the machinery rather than
   * duplicating it to express one extra field.
   *
   * `at` is the parent's own rectangle, so the reply's icon lands on the comment
   * it answers. A reader dragging nothing has chosen no position, and putting it
   * anywhere else would make the thread's two halves sit apart on the page.
   *
   * `parent` is the annotation's object, never a scan position, for the reason
   * {@link Comment.object} gives.
   */
  async reply(
    page: PageId,
    parent: readonly [number, number],
    at: readonly [number, number, number, number],
    body: CommentBody,
  ): Promise<EditState> {
    return this.mark("note", page, [...at], [], body, null, null, parent);
  }

  /**
   * Replaces what one mark says, by the id a state reply gave it.
   *
   * The whole note, not an edit to it: the reader types in a box and what is
   * sent is what the box now holds. Whether that is a change is not decided
   * here --- the model journals whatever it is told, so the caller is the one
   * that must not send an unchanged note, and `markpopup.ts` is where that
   * comparison lives, next to the box it compares.
   */
  async renote(mark: number, note: CommentBody): Promise<EditState> {
    return this.adopt(await call("annot_note", { doc: this.doc, mark, note }));
  }

  /**
   * Replaces what a comment **out of the file** says, by the object it is.
   *
   * {@link renote}'s counterpart for an annotation the reader did not make, and
   * the caveat there carries over word for word: the model journals whatever it
   * is told, so a caller must not send a body the comment already has.
   *
   * **Addressed by the file's object rather than by `Comment.id`**, because that
   * id is a position in one scan and a plan crosses a process boundary --- see
   * `annots::Comment::object`. A comment with no object of its own is not
   * editable, and this is not the place that says so: a caller with `null` in
   * hand has nothing to pass.
   *
   * `page` is the model's identity for the page, which the caller resolves from
   * the comment's file page through {@link Edits.map}. Sending a page the model
   * has deleted is refused there rather than predicted here.
   */
  async rewrite(
    object: readonly [number, number],
    page: PageId,
    body: CommentBody,
  ): Promise<EditState> {
    return this.adopt(
      await call("annot_rewrite", {
        doc: this.doc,
        object,
        page,
        body,
      }),
    );
  }

  /**
   * Takes a comment out of the file off the page it is on.
   *
   * {@link Edits.rewrite}'s counterpart, and its two arguments mean exactly what
   * they mean there: `object` is the name the file gave the annotation, and
   * `page` is the model's identity, resolved by the caller through
   * {@link Edits.map}.
   *
   * ⚠ **The one edit that forces a full rewrite on save.** An incremental save
   * only adds objects, so a deletion has nothing it can write --- see
   * `Plan::is_appendable`. On a large document the save a reader waits for is
   * therefore the slow one, and that is a property of the deletion rather than
   * of this method.
   *
   * A comment one of the reader's own replies answers is refused by the model,
   * with a message telling them to remove the reply first. Refused there rather
   * than predicted here, which is what `rewrite` says about a deleted page.
   */
  async discard(object: readonly [number, number], page: PageId): Promise<EditState> {
    return this.adopt(await call("annot_discard", { doc: this.doc, object, page }));
  }

  /**
   * Moves one mark by an offset, by the id a state reply gave it.
   *
   * An offset rather than a new rectangle, which is what makes it a *move*: one
   * number pair applied to everything the mark owns cannot resize a box or
   * reshape a drawing, where a geometry computed on this side and sent whole
   * could do both through a defect in one line. See `Doc::displace`.
   *
   * In the page's **display** space, which the viewer converts to --- not the
   * view's, and not client pixels. And clamped there, because keeping a mark on
   * its page needs the page's size in points and the model does not hold one.
   *
   * The model journals whatever it is told, so a caller must not send a zero
   * offset: that is a press without a drag, which is how a reader opens a note,
   * and it would put an undo step in front of them for nothing. `viewer.ts`
   * drops it, next to the gesture that produced it, exactly as `markpopup.ts`
   * drops an unchanged note.
   *
   * **`displace` rather than `move`**, which is the reader's word and is already
   * taken here by {@link Edits.move} --- that one moves a *page* in the order.
   * The name is `Doc::displace`'s, so the two sides of the boundary say the same
   * thing, and the window still calls it *Move* where a reader can see it.
   */
  async displace(mark: number, dx: number, dy: number): Promise<EditState> {
    return this.adopt(await call("annot_move", { doc: this.doc, mark, dx, dy }));
  }

  /**
   * Replaces what one mark is drawn in, by the id a state reply gave it.
   *
   * {@link renote}'s shape, and its caveat too: the model journals whatever it
   * is told, so a caller must not send the colour a mark already is --- that
   * would be an undo step for nothing. The comparison is `markpopup.ts`'s, next
   * to the swatch the reader pressed.
   */
  async recolor(mark: number, color: MarkColor): Promise<EditState> {
    return this.adopt(await call("annot_recolor", { doc: this.doc, mark, color }));
  }

  /**
   * Rubs strokes out of one drawing, by the id a state reply gave it.
   *
   * `remove` is positions into the strokes the last state reply carried, which
   * is why this takes no points: the backend owns what a drawing is made of and
   * a command named "erase" must not be able to rewrite it. One call per
   * *drawing* the sweep crossed, and `sweep` is what makes them one undo ---
   * zero for a call that stands alone.
   *
   * A sweep that takes every stroke removes the drawing --- decided in
   * `edits.rs`, not here, and the reply simply comes back without the mark.
   */
  async erase(mark: number, remove: number[], sweep = 0): Promise<EditState> {
    return this.adopt(
      await call("annot_erase", {
        doc: this.doc,
        mark,
        remove,
        sweep,
      }),
    );
  }

  /**
   * Takes one mark off the page it is on, by the id a state reply gave it.
   *
   * `sweep` names the gesture, as {@link erase}'s does, or is zero for a removal
   * that stands alone --- which is every caller but the eraser.
   */
  async unmark(mark: number, sweep = 0): Promise<EditState> {
    return this.adopt(await call("annot_remove", { doc: this.doc, mark, sweep }));
  }

  /**
   * Marks a region of a page for removal.
   *
   * **This destroys nothing.** It is step 1 of `docs/PLAN.md` §6: the region
   * joins {@link EditState.redactions}, the overlay outlines it, and the
   * document is untouched until a reader applies it. Undo takes it back off.
   *
   * `area` is `left, top, right, bottom` in the same display space
   * {@link Edits.mark} takes its quads in.
   *
   * The stale-page guard is {@link Edits.mark}'s and is here for a sharper
   * reason: a region is placed by coordinates, so sending one for a page the
   * model no longer has would mark a different page at the spot the words used
   * to be --- and a reader reviewing that list would certify a removal they
   * never looked at.
   */
  async redact(page: PageId, area: [number, number, number, number]): Promise<EditState> {
    if (!this.current.pages.some((view) => view.id === page)) return this.current;
    return this.adopt(await call("redact_mark", { doc: this.doc, page, area }));
  }

  /** Filter text runs in physical points, then journal them in their source page's coordinates. */
  async redactText(groups: readonly TextRedactionGroup[]): Promise<EditState> {
    const byDoc = new Map<number, { id: PageId; file: FilePage }[]>();
    for (const page of new Set(groups.map((group) => group.page))) {
      const slot = this.pageMap.slotOfId(page);
      const source = slot === undefined ? undefined : this.pageMap.addressOf(slot, this.doc);
      if (!source) throw new Error("The page is no longer available");
      const batch = byDoc.get(source.doc);
      const entry = { id: page, file: source.page };
      if (batch) batch.push(entry);
      else byDoc.set(source.doc, [entry]);
    }
    const units = new Map<PageId, number>();
    for (const [doc, batch] of byDoc) {
      const values = await physicalPageUnits(
        doc,
        batch.map((entry) => entry.file),
      );
      batch.forEach((entry, index) => units.set(entry.id, values[index]!));
    }
    const marked = new Map<number, boolean>();
    const regions = groups.flatMap(({ page, quads, hit }) => {
      const areas = areasFrom(quads, units.get(page));
      if (hit) {
        if (hit.centres.some(({ x, y }) => !areas.some((area) => coversPoint(area, 0, x, y)))) {
          throw incompleteMatch();
        }
        marked.set(hit.index, areas.length > 0 || marked.get(hit.index) === true);
      }
      return areas.map((area) => [page, area] as const);
    });
    if ([...marked.values()].includes(false)) throw incompleteMatch();
    return this.adopt(await call("redact_marks", { doc: this.doc, regions }));
  }

  /**
   * Takes one pending redaction back off its page, by the id a state reply gave
   * it.
   */
  async unredact(redaction: number): Promise<EditState> {
    return this.adopt(await call("redact_remove", { doc: this.doc, redaction }));
  }

  /** Steps the journal back one command. */
  async undo(): Promise<EditState> {
    return this.adopt(await call("edit_undo", { doc: this.doc }));
  }

  /** Steps the journal forward one command. */
  async redo(): Promise<EditState> {
    return this.adopt(await call("edit_redo", { doc: this.doc }));
  }

  /**
   * Writes the working document over the file it was opened from.
   *
   * **This object is spent when it returns.** The backend closes the document
   * as part of the save --- every object identity in the file has changed, so
   * the baseline the journal replays against is gone --- and the caller opens
   * the path again. Nothing is adopted because there is no state to adopt: the
   * next state comes from the reopened document, not from this one.
   *
   * A rejection carries `{ message, reopen }` rather than a string, and the
   * second field is the one to act on: `reopen: false` means nothing was
   * touched and the reader still has their document, `reopen: true` means it is
   * closed whatever became of the file. See `lib.rs`'s `SaveFailure`.
   */
  async save(source: string): Promise<void> {
    await this.beforeWrite();
    await call("save_document", { doc: this.doc, source });
  }

  /**
   * Writes the working document to `path`.
   *
   * Does not clear {@link dirty}. The journal is still the journal --- a copy
   * having been written says nothing about the document being edited, and
   * reporting it as clean would be a claim that the *open* file matches what is
   * on disk, which it does not.
   */
  async saveCopy(source: string, path: string): Promise<Copied> {
    await this.beforeWrite();
    return await call("save_copy", { doc: this.doc, source, path });
  }

  /**
   * Writes the working document to `path` with `password` as its password, or
   * with none when `password` is `null`.
   *
   * {@link saveCopy} with the encryption changed, so the open document and
   * {@link dirty} are untouched and a signed document is asked about first.
   */
  async protectCopy(source: string, path: string, password: string | null): Promise<Copied> {
    await this.beforeWrite();
    return await call("protect_copy", { doc: this.doc, source, path, password });
  }

  /**
   * Writes a copy with lines of text on its pages: page numbers, a header, a
   * watermark. {@link saveCopy} with the text added, so the open document and
   * {@link dirty} are untouched and a signed document is asked about first.
   */
  async addTextCopy(
    source: string,
    path: string,
    added: import("./addtext").AddedText[],
  ): Promise<Copied> {
    await this.beforeWrite();
    return await call("add_text_copy", { doc: this.doc, source, path, added });
  }

  /**
   * Measures a smaller copy including the current edits, in private temporary files.
   */
  async compressEstimate(source: string, pictures: Pictures | null): Promise<Shrinkage> {
    return await call("compress_estimate", { doc: this.doc, source, pictures });
  }

  /**
   * Writes a smaller copy: pictures as they are when `pictures` is `null`,
   * shrunk to those numbers otherwise.
   *
   * {@link saveCopy} with the copy made smaller, so the open document and
   * {@link dirty} are untouched and a signed document is asked about first.
   */
  async compressCopy(
    source: string,
    path: string,
    pictures: Pictures | null,
  ): Promise<CompressionSize> {
    await this.beforeWrite();
    return await call("compress_copy", { doc: this.doc, source, path, pictures });
  }

  /**
   * Writes a copy with every marked region removed, and reports whether it
   * could be proved clean.
   *
   * {@link saveCopy} for the destructive step, and it changes this document by
   * nothing: the regions stay pending and the journal is untouched, so a reader
   * who does not like the result still has their marks. The removal happens in
   * the file that was written.
   *
   * The answer is never a bare success --- see `redact::Applied`, whose
   * `verified` cannot be false without a reason beside it.
   */
  async redactCopy(source: string, path: string, fill: Fill): Promise<Applied> {
    await this.beforeWrite();
    return await call("redact_copy", { doc: this.doc, source, path, fill });
  }

  /**
   * Writes a fresh image-only PDF with every marked region masked.
   *
   * The source document and this model stay untouched. Unlike
   * {@link redactCopy}, the result deliberately carries no selectable text or
   * interactive document objects: each output page is made only from pixels.
   * The marked pixels become `fill`.
   */
  async redactRasterCopy(source: string, path: string, fill: Fill): Promise<Applied> {
    await this.beforeWrite();
    return await call("redact_raster_copy", { doc: this.doc, source, path, fill });
  }

  /**
   * Writes a copy in which the pages that are pictures of text can be searched.
   *
   * The source document and this model stay untouched, as with
   * {@link redactRasterCopy}. The copy is a rewrite of the file, so it passes
   * the same guard every other write does: a signed document is asked about
   * before its signatures are invalidated.
   *
   * `run` numbers this recognition, never 0; `ocr_cancel` with the same number
   * stops it, also when that call arrives before this one is sent. `language`
   * is the reader's choice, or null for the recogniser's own.
   */
  async ocrCopy(
    source: string,
    path: string,
    run: number,
    language: string | null,
  ): Promise<Recognised> {
    await this.beforeWrite();
    return await call("ocr_copy", { doc: this.doc, source, path, run, language });
  }

  /**
   * Removes every marked region from `source` itself, and reports what could be
   * proved about the result.
   *
   * {@link redactCopy} pointed at the file the reader opened, with everything
   * {@link save} does to the document: it is closed as part of the write and the
   * caller has to open the path again. The journal goes with it, which is
   * `docs/PLAN.md` §6's truncation and is stronger than one --- there is no undo
   * that reaches back across an applied redaction, because there is no journal
   * left to step through.
   *
   * **A failure that says `reopen` is one the document did not survive**, the
   * same field and the same meaning {@link save} carries. Anything else left the
   * reader exactly as they were.
   *
   * The answer is never a bare success, for {@link redactCopy}'s reason.
   */
  async redactDocument(source: string, fill: Fill): Promise<InPlaceRedaction> {
    await this.beforeWrite();
    return await call("redact_document", { doc: this.doc, source, fill });
  }

  /**
   * Writes the pages at `slots` to `path`, as a second file.
   *
   * Changes nothing about this document --- not the order, not the journal, not
   * {@link dirty} --- which is why it returns no state to adopt. Extract is a
   * read of the working document, and the thing it produces is somewhere else.
   *
   * The slots are positions in the current order, and the backend refuses a
   * selection that is empty, out of range, repeated or descending rather than
   * normalising it. Normalising here and there would be two readers of one
   * rule; refusing means the one place that sorts is `parsePageRange`.
   */
  async extractPages(source: string, path: string, slots: number[]): Promise<Copied> {
    await this.beforeWrite();
    return await call("extract_pages", {
      doc: this.doc,
      source,
      path,
      slots,
    });
  }

  /**
   * Writes this document's pages to several files, one per group.
   *
   * {@link extractPages} repeated, and it changes nothing about this document
   * for that method's reason: nothing is journalled and {@link dirty} is
   * untouched, so there is no state to adopt.
   *
   * `path` is the name the reader chose, and it is a **stem** rather than a
   * destination --- `save::split_paths` derives `name-1.pdf`, `name-2.pdf` from
   * it and the chosen name itself is never written. The refusal that follows
   * from that is the one only a split has: no derived name may already exist,
   * because the reader was never asked about those.
   *
   * The groups are positions in the current order, each ascending and
   * deduplicated, and the backend refuses anything else per group rather than
   * normalising it --- `parseSplitPoints` is the one place that orders them.
   */
  async splitDocument(source: string, path: string, groups: number[][]): Promise<Split> {
    await this.beforeWrite();
    return await call("split_document", {
      doc: this.doc,
      source,
      path,
      groups,
    });
  }

  /**
   * Writes this document followed by every page of `others`, to `path`.
   *
   * Changes nothing about this document, exactly as {@link extractPages} does
   * not --- no command is journalled and {@link dirty} is untouched, so there is
   * no state to adopt. A merge reads; what it produces is somewhere else.
   *
   * This document goes in **as it stands**, with its edits and marks applied.
   * The others go in as they are on disk: they are not open, so there is no
   * working document for them to have. `save::write_merged` holds that
   * asymmetry.
   */
  async mergeDocuments(source: string, path: string, others: string[]): Promise<Merged> {
    await this.beforeWrite(true);
    return await call("merge_documents", {
      doc: this.doc,
      source,
      path,
      others,
    });
  }

  /** Records an answer, and the translation it implies, and returns it. */
  private adopt(state: EditState): EditState {
    // The join is made here and nowhere else: every page this object hands out
    // --- to the viewer, the strip, the panels --- then says which handle it is
    // drawn from. Returned rather than the argument, because the caller's next
    // step is to hand `pages` to the viewer.
    const joined: EditState = {
      ...state,
      pages: withSources(state.pages, state.sources),
    };
    this.current = joined;
    this.pageMap = new PageMap(joined.pages);
    return joined;
  }
}

/** Bind the page at invocation, then resolve its slot after earlier edits have landed. */
export function queuedPage(
  map: PageMap,
  slot: number,
  edit: (model: Edits, currentSlot: number) => Promise<EditState>,
): (model: Edits) => Promise<EditState> {
  const id = map.idOf(slot);
  return (model) => {
    const currentSlot = id === undefined ? undefined : model.map.slotOfId(id);
    return currentSlot === undefined ? Promise.resolve(model.state) : edit(model, currentSlot);
  };
}

/**
 * Runs an edit that makes one mark and answers the mark it made, or nothing
 * when none was made: the model refused, or the edit did not run.
 *
 * `apply` is the window's `applyEdit` for the view the mark is asked in. It
 * answers the state the view adopted, or null when it adopted none.
 *
 * The mark is found by difference against the ids the model held **when the
 * edit ran**, and against the state that edit answered with. Both come from
 * the edit itself and neither from the window's variables: the window queues
 * edits, so the ids read when the mark was asked for can be one edit old, and
 * by the time the answer is back its variables may hold the other document.
 * "The last mark" and "the highest id" are both guesses about how the model
 * numbers and orders things; a difference needs no promise from it.
 */
export async function markMade(
  apply: (run: (edits: Edits) => Promise<EditState>) => Promise<EditState | null>,
  make: (edits: Edits) => Promise<EditState>,
): Promise<MarkView | undefined> {
  const seen: { before: ReadonlySet<number> | null } = { before: null };
  const after = await apply((edits) => {
    seen.before = new Set(edits.state.marks.map((mark) => mark.id));
    return make(edits);
  });
  const before = seen.before;
  if (!after || !before) return undefined;
  return after.marks.find((mark) => !before.has(mark.id));
}
