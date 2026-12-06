/**
 * A functional check of file associations, from outside the application.
 *
 * A PDF reaches tpdf from three directions and they share almost no code:
 * `argv` on Windows and from a terminal, an Apple Event on macOS, and the file
 * dialog. Only the first two are checked here --- the dialog cannot be driven
 * without a person, and the viewer check already covers what happens once a
 * document is open.
 *
 * Like `sessioncheck.ts` and unlike every other harness here, **this does not
 * replace the application**. Opening a handed-over document is part of the boot,
 * and the interesting failure is a path arriving before the frontend exists, so
 * a check that called the commands directly would be testing a second
 * implementation of the thing most likely to be wrong.
 *
 * Two modes, and the second carries its own control:
 *
 * - `opened:<path>` --- a document is open once the boot settles, and it is that
 *   one. Used for every route that delivers before the frontend is listening.
 * - `arrives:<path>` --- **nothing** is open when the boot settles, and *then* a
 *   document arrives and it is that one. The first half is not decoration: it is
 *   what stops "the document arrived" being satisfied by one that was already
 *   there, which is precisely what the cold routes above produce.
 *
 * - `printed:<path>` --- the page counter shows the printed page numbers the
 *   document states, beside the positions, once its outline has arrived.
 *
 * Either of the first two may name a place as well, `<path>|<page>|<fit>`, for a launch with
 * `--page` and `--zoom`: the document must then come up at that page, counted
 * from 1, and following that fit (`launchplace.ts`).
 */

import { emit } from "@tauri-apps/api/event";
import { PROGRESS_EVENT as PRINT_PROGRESS, type Printing } from "./printing";
import { call } from "./ipc";
import { allLinksIn, commentsIn, filePage } from "./pages";
import { rowsOf } from "./comments";
import { fieldKey } from "./forms";
import { DESTINATION_MARGIN_PT } from "./outline";
import { signatureCheck } from "./signaturecheck";
import { compressCheck } from "./compresscheck";
import { fieldCheck, turnedFieldCheck } from "./fieldcheck";
import { picturesCheck } from "./picturescheck";
import { protectCheck } from "./protectcheck";
import { addTextCheck } from "./addtextcheck";
import { recogniseCheck } from "./recognisecheck";
import { signingCheck } from "./signingcheck";
import { screenshotCheck } from "./screenshotcheck";
import { screenCheck } from "./screencheck";
import { closingCheck } from "./closecheck";
import { fitCheck } from "./fitcheck";
import { diskChangeCheck } from "./diskchangecheck";

import { placedBox } from "./text";
import { pause, Report, settle } from "./checkreport";
import { listenForOutsideInput, outsideInputNote } from "./outsideinput";
import { basename } from "./paths";
import { isLinux, isMac } from "./keys";
import { SIDEBAR_CLASS } from "./sidebar";
import type { Viewer, ViewerStatus } from "./viewer";
import type { Edits, EditState } from "./edits";
import type { PendingImport } from "./pendingimport";

/** How long to wait for a document that should already be on its way. */
const SETTLE_MS = 20_000;

/**
 * How long to wait for a redaction's verdict. Longer than `SETTLE_MS` because
 * the first OCR worker on a machine compiles Vision's models before its sandbox
 * comes down (`ocr_worker::enter_boundary`), which took 23.4 s on an M5 with a
 * cold cache, and every macOS update makes the cache cold again. A checks build
 * has also started cold on the day of two releases in a row, for a reason not
 * yet separated (`docs/TRAPS.md`), so any wait for a first recognition has to
 * allow for the compile. The worker's
 * own first-reply deadline is 120 s; this outlasts it so a timeout there
 * arrives as a verdict here rather than as a harness timeout.
 */
const VERDICT_MS = 150_000;

/** How long to wait for one handed over while the app is running. */
const ARRIVAL_MS = 30_000;

/**
 * The toolbar's Done while existing text is being edited, or `null`.
 *
 * In the row that names an armed tool, since 2026-10-14; it was a box over
 * the page before, inside the editor's own overlay.
 */
function textEditDone(): HTMLButtonElement | null {
  if (!document.querySelector('[data-testid="editing"]')) return null;
  return [...document.querySelectorAll<HTMLButtonElement>(".tool-state button")]
    .find((button) => button.textContent?.trim() === "Done") ?? null;
}

/**
 * How long to watch for a document that should *not* appear.
 *
 * Long enough that a slow open would have landed. A control that gives up too
 * early passes for the same reason the thing it guards would fail.
 */
const QUIET_MS = 2500;

/**
 * How long the `race` phase lets the DOM catch up after both opens resolve.
 *
 * The sidebar is mounted behind a `requestAnimationFrame` inside the open, so
 * an assertion taken the instant the promises settle can read a count that is
 * one short --- and one short is the value a passing run has.
 */
const SETTLE_MS_AFTER_RACE = 500;

/** What the check needs from the running application. */
export interface OpenCheckHost {
  /** Path of the open document, or "". */
  path: () => string;
  /** The application's own entry point for opening one, chain and all. */
  open: (path: string) => Promise<void>;
  /** Whether a viewer is mounted, for the `race` phase's end state. */
  hasViewer: () => boolean;
  tabs: () => readonly { id: number; path: string; dirty?: boolean }[];
  /** What the header shows of the document the reader is in. */
  status: () => ViewerStatus | null;
  /** The viewer on the side the reader is not in, with two sides. */
  beside: () => Viewer | null;
  viewer: () => Viewer | null;
  edits: () => Edits | null;
  /**
   * An edit through the application's own path, which adopts the reply and
   * redraws: the page, the mark list, the review list. An edit made on
   * `edits()` directly reaches the model and nothing a reader sees, which is
   * enough for a phase that reads the model and not for one that is looked at.
   */
  apply: (run: (edits: Edits) => Promise<EditState>) => Promise<void>;
  activate: (id: number) => Promise<void>;
  close: (id: number) => Promise<void>;
  run: (id: string, argument?: string) => boolean;
  /**
   * `edit.insertPages` past its dialog: the file named rather than picked,
   * opened, and the palette asking which of its pages --- which the phase then
   * answers or dismisses through the palette's own input.
   */
  importPages: (path: string) => Promise<void>;
  /** The file waiting for its pages to be named, as the palette sees it. */
  pendingImport: () => PendingImport | null;
  /**
   * The path the signing's next save panel answers with, since no phase can
   * drive a native panel; everything around the panel stays the window's.
   */
  answerSave: (path: string) => void;
  /** The pictures the next open panel for pictures answers with. */
  answerPictures: (paths: string[]) => void;
  /** Every name a signing's save panel was asked to suggest, in order. */
  saveSuggestions: () => readonly string[];
  idle: () => Promise<void>;
  /**
   * Waits for the opens and closes already queued to finish. Not part of
   * {@link idle}, because a phase that leaves a dialog open inside one would
   * then wait for itself.
   */
  openings: () => Promise<void>;
}

const report = new Report();

/**
 * A path, and the page and fit a launch asked for when `|` follows it; a
 * fourth field, `marked`, when a forward search must have marked that page.
 */
function placed(target: string): [string, number | null, string | null, boolean] {
  const [path = "", page, fit, marked] = target.split("|");
  return [path, page === undefined ? null : Number(page), fit ?? null, marked === "marked"];
}

/**
 * The document came up at the page and following the fit the launch asked
 * for. Settled rather than read once, because the place is applied after the
 * open and a resize can arrive with the window. Each starting value is one the
 * check's launch does not ask for: page 1 and fit width are where a document
 * opens with no session.
 */
async function placeChecks(
  report: Report,
  host: OpenCheckHost,
  page: number | null,
  fit: string | null,
  marked = false,
): Promise<void> {
  if (page === null || fit === null) return;
  // The header's page and fit: what the reader is shown.
  const at = () => host.status()?.page ?? 0;
  const there = await settle(() => at() === page, SETTLE_MS);
  report.check(`it is at page ${page}, as the launch asked`, there, `page ${at()}`);
  const fitted = await settle(() => host.status()?.fit === fit, SETTLE_MS);
  report.check(`it follows fit ${fit}, as the launch asked`, fitted, `fit ${host.status()?.fit ?? "none"}`);
  // Still there once the boot is over: a remembered place or a late fit
  // landing after the launch's would move it away.
  // Real key presses and wheel turns are named in the detail: the window has
  // the focus, and one Page Down from someone at the machine reads as page 13.
  const stopListening = listenForOutsideInput(window);
  await pause(QUIET_MS);
  const outside = outsideInputNote(stopListening());
  report.check("the page is still the one asked for after the boot", at() === page, `page ${at()}${outside}`);
  if (!marked) return;
  // The forward search's boxes: in the model on that page, and painted on
  // the overlay where they are, which is what the reader sees.
  const viewer = host.viewer();
  const marks = viewer?.sourceMarks ?? null;
  report.check(
    `a forward search marked a line on page ${page}`,
    marks !== null && marks.page === page - 1 && marks.rects.length > 0,
    marks ? `page ${marks.page + 1}, ${marks.rects.length} box(es)` : "nothing marked",
  );
  const box = viewer?.sourceBoxesOnScreen()[0];
  const canvas = viewer?.overlaySurface;
  const ctx = canvas?.getContext("2d", { willReadFrequently: true });
  let share = 0;
  if (box && canvas && ctx) {
    await pause(200);
    const dpr = window.devicePixelRatio || 1;
    const x0 = Math.max(0, Math.round(box.left * dpr) + 2), y0 = Math.max(0, Math.round(box.top * dpr) + 2);
    const x1 = Math.min(canvas.width, Math.round(box.right * dpr) - 2), y1 = Math.min(canvas.height, Math.round(box.bottom * dpr) - 2);
    if (x1 > x0 && y1 > y0) {
      const { data } = ctx.getImageData(x0, y0, x1 - x0, y1 - y0);
      let hit = 0;
      for (let at = 3; at < data.length; at += 4) if ((data[at] ?? 0) > 8) hit++;
      share = hit / (data.length / 4);
    }
  }
  report.check("the marked line is painted on the page", share > 0.9, `${Math.round(share * 100)}% of the box painted`);
}

/**
 * Runs the check if `TPDF_OPENCHECK` is set, then exits the process.
 *
 * Returns `false` when it was not requested, so the caller carries on into the
 * real application. Called after the boot has had its chance to open something,
 * because what is being checked is whether it did.
 */
export async function runOpenCheckIfRequested(host: OpenCheckHost): Promise<boolean> {
  const mode = await call("opencheck_mode");
  if (!mode) return false;

  const separator = mode.indexOf(":");
  const phase = separator < 0 ? mode : mode.slice(0, separator);
  const expected = separator < 0 ? "" : mode.slice(separator + 1);

  try {
    await run(host, phase, expected);
  } catch (e) {
    report.check("the phase ran", false, String(e));
  }

  await report.finish();
  return true;
}

/** The tail of a path, for a detail column that has to stay readable. */
const name = basename;

/**
 * What the phases about the two sides of the window read: each side's row of
 * tabs and what is mounted in it, off the page, and the handles the
 * application itself uses.
 */
function sideProbe(host: OpenCheckHost) {
  const rows = (side: "left" | "right") =>
    Array.from(document.querySelectorAll<HTMLElement>(`.pane[data-side="${side}"] [role="tab"]`))
      .map((tab) => Number(tab.id.replace("document-tab-", "")));
  const frontOf = (side: "left" | "right") => Number(
    document.querySelector<HTMLElement>(`.pane[data-side="${side}"] [role="tab"][aria-selected="true"]`)
      ?.id.replace("document-tab-", "") ?? -1);
  const focusedSide = () =>
    document.querySelector<HTMLElement>(".pane.focused")?.dataset.side ?? "none";
  const split = () => document.querySelector(".pane-divider") !== null;
  const mountedAreas = () =>
    Array.from(document.querySelectorAll<HTMLElement>(".pane:not(.unused) .surface"))
      .filter((area) => area.childElementCount > 0).length;
  const shownSidebars = () =>
    Array.from(document.querySelectorAll<HTMLElement>(`.${SIDEBAR_CLASS}`))
      .filter((panel) => panel.style.display !== "none").length;
  const check = (name: string, ok: boolean) => report.check(name, ok,
    `left [${rows("left").join(",")}] front ${frontOf("left")}, right [${rows("right").join(",")}] front ${frontOf("right")}, ` +
    `in ${focusedSide()}, document ${host.edits()?.doc ?? -1}, page ${host.status()?.page ?? 0}` +
    `${host.edits()?.state.dirty ? ", edited" : ""}`);
  const settled = async (what: string, when: () => boolean, within = SETTLE_MS) => {
    if (!await settle(when, within)) throw new Error(`${what} did not happen`);
    await host.idle();
  };
  const pressIn = (side: "left" | "right") =>
    document.querySelector(`.pane[data-side="${side}"] .surface`)
      ?.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true, button: 0 }));
  return { rows, frontOf, focusedSide, split, mountedAreas, shownSidebars, check, settled, pressIn };
}

/**
 * Makes the next open fail after it has torn the outgoing document down and
 * before it has a tab: the wait for a frame that `openDocument` makes between
 * the two throws once. `fired` says whether it has.
 *
 * No file can do this. A file that does not open fails before anything is
 * torn down, which is the `tabs` phase's failed open. The wait is told from
 * every other request for a frame by what it hands over: a promise's own
 * resolver, which is a function of no source and has no name, where the
 * viewers and this harness hand over functions of theirs.
 */
function failNextFrameWait(): { fired: () => boolean } {
  // eslint-disable-next-line @typescript-eslint/unbound-method -- saved to be put back on the same object; called through .call(window)
  const real = window.requestAnimationFrame;
  let fired = false;
  window.requestAnimationFrame = (callback) => {
    if (!fired && callback.name === "" && Function.prototype.toString.call(callback).includes("[native code]")) {
      fired = true;
      window.requestAnimationFrame = real;
      throw new Error("synthetic: no frame for this open");
    }
    return real.call(window, callback);
  };
  return { fired: () => fired };
}

/**
 * Makes the next viewer fail while it is being built, which is after the open
 * has given the document its tab: the canvas a viewer draws its selection on
 * is refused once. It is the one canvas asked for with no options that takes
 * no pointer and is hidden from a screen reader.
 */
function failNextViewer(): { fired: () => boolean } {
  // eslint-disable-next-line @typescript-eslint/unbound-method -- saved to be put back on the same object; called through .apply(this)
  const real = HTMLCanvasElement.prototype.getContext;
  let fired = false;
  HTMLCanvasElement.prototype.getContext = function (this: HTMLCanvasElement, ...args: unknown[]) {
    if (!fired && args.length === 1 && this.style.pointerEvents === "none" &&
      this.getAttribute("aria-hidden") === "true") {
      fired = true;
      HTMLCanvasElement.prototype.getContext = real;
      throw new Error("synthetic: no canvas for this viewer");
    }
    return (real as (...given: unknown[]) => unknown).apply(this, args);
  } as typeof real;
  return { fired: () => fired };
}

/** How many sidebars are mounted. More than one is the defect `race` looks for. */
function sidebars(): number {
  return document.querySelectorAll(`.${SIDEBAR_CLASS}`).length;
}

/** Cut must leave a reply attached to the same saved annotation. */
async function checkReplyCut(host: OpenCheckHost): Promise<void> {
  await host.apply(e => e.mark("note", e.state.pages[0]!.id, [15, 15, 39, 39], [], "Thread parent"));
  host.run("file.save");
  await host.idle();
  const scan = () => call("document_comments", { doc: host.edits()!.doc });
  const parent = (await scan()).items.find(item => item.body === "Thread parent");
  if (!parent?.object) throw new Error("saved thread parent is missing");
  const object = parent.object;
  await host.apply(e => e.reply(e.state.pages[0]!.id, object, parent.rect, "Thread reply"));
  const mark = host.edits()!.state.marks.find(item => item.note === "Thread reply");
  if (!mark) throw new Error("new reply is missing");
  host.viewer()!.showMark(mark.id);
  const field = host.viewer()!.markNoteField;
  field.focus();
  const words = field.firstChild!;
  const range = document.createRange();
  range.setStart(words, 7);
  range.setEnd(words, 12);
  document.getSelection()!.removeAllRanges();
  document.getSelection()!.addRange(range);
  field.dispatchEvent(new KeyboardEvent("keydown", { key: "b", ctrlKey: true, bubbles: true, cancelable: true }));
  const toolbar = field.closest('[role="dialog"]')!.querySelector(".comment-formatting")!;
  toolbar.querySelector<HTMLButtonElement>('[aria-label="More formatting"]')!.click();
  toolbar.querySelector<HTMLButtonElement>('[aria-label="Strikethrough"]')!.click();
  toolbar.querySelector<HTMLButtonElement>('[aria-label="Superscript"]')!.click();
  host.run("edit.cutMark");
  await host.idle();
  const retained = host.edits()!.state.marks.some(item => item.id === mark.id && item.is_reply);
  const refusal = document.body.textContent?.includes("A reply must stay with its comment") === true;
  report.check("cutting a reply explains the refusal and keeps the original", retained && refusal,
    `retained ${retained}, refused ${refusal}`);
  host.run("file.save");
  await host.idle();
  const { items } = await scan();
  const savedParent = items.find(item => item.body === "Thread parent");
  const savedReply = items.find(item => item.body === "Thread reply");
  report.check("the reopened reply keeps bold, strikethrough and superscript on the selected word",
    JSON.stringify(savedReply?.styles) === "[[7,12,41]]", JSON.stringify(savedReply?.styles) ?? "missing");
  report.check("the saved and reopened reply still belongs to its parent comment",
    !!savedParent && savedReply?.reply_to === savedParent.id, `reply to ${savedReply?.reply_to}, parent ${savedParent?.id}`);
}

/** Refused notes stay with their panes through focus changes and an explicit reload. */
async function checkSplitDrafts(host: OpenCheckHost, path: string): Promise<void> {
  await host.open(path);
  host.run("view.moveToOtherSide");
  const { mountedAreas, settled, focusedSide, rows, frontOf, check } = sideProbe(host);
  await settled("two mounted panes", () => mountedAreas() === 2 && focusedSide() === "right");
  const editNote = async (words: string) => {
    await host.apply((edits) => edits.mark("textbox", edits.state.pages[0]!.id,
      [50, 100, 220, 140], [], "Original"));
    const mark = host.edits()!.state.marks.at(-1)!;
    const viewer = host.viewer()!;
    viewer.showMark(mark.id);
    const field = viewer.markNoteField;
    field.value = words;
    field.dispatchEvent(new Event("input", { bubbles: true }));
    return field;
  };
  const otherSide = async (side: string) => {
    host.run("view.focusOtherSide");
    await settled("focus on " + side, () => focusedSide() === side);
  };
  const stop = () => document.querySelector('[data-testid="stop-printing"]');
  const printLine = () => document.querySelector('[data-testid="print-progress"]')?.textContent;
  await emit<Printing>(PRINT_PROGRESS, { sent: 0, of: 4, state: "printing" });
  await settled("active print job", () => !!stop());
  await otherSide("left");
  check("Stop and print progress follow the window across panes", !!stop() && printLine()?.includes("1 of 4") === true);
  await emit<Printing>(PRINT_PROGRESS, { sent: 4, of: 4, state: "sent" });
  await settled("completed print job", () => !stop());
  await otherSide("right");
  check("returning to the first pane cannot restore an active print job",
    !stop() && !document.querySelector(".document-name")?.textContent?.includes("Printing side"));
  const right = await editNote("Right α");
  const visible = frontOf("left");
  const hidden = rows("left").find(id => id !== visible);
  if (hidden === undefined) throw new Error("missing hidden tab beside the draft");
  await host.close(hidden);
  check("closing a clean hidden tab preserves the visible refused draft",
    !host.tabs().some(tab => tab.id === hidden) && right.isConnected && right.value === "Right α" && !right.readOnly);
  await host.close(visible);
  check("closing the opposite visible tab mounts its neighbour beside an invalid draft",
    mountedAreas() === 2 && frontOf("left") !== visible && right.isConnected && right.value === "Right α");
  if (focusedSide() !== "left") await otherSide("left");
  await otherSide("right");
  check("the refused right-hand draft is still editable on return",
    host.viewer()?.markNoteField === right && right.isConnected && right.value === "Right α" && !right.readOnly);
  const partner = host.tabs().find(tab => tab.id !== host.edits()?.doc)!;
  host.run("file.compareWith", name(partner.path).replace(/\.pdf$/i, ""));
  await host.idle(); await host.openings(); await host.idle();
  check("comparison stops when a visible pane refuses its draft",
    !host.viewer()?.differenceMarks && !host.beside()?.differenceMarks && right.value === "Right α");
  right.value = "Corrected right";
  right.dispatchEvent(new Event("input", { bubbles: true }));
  host.run("file.save");
  await host.idle();
  let saved = host.edits()!.doc;
  const comments = await call("document_comments", { doc: saved });
  check("the corrected pane draft reaches the reopened file", comments.items.some((item) => item.body === "Corrected right")
    && !host.edits()?.dirty);
  await editNote("Second right note");
  await otherSide("left");
  const left = await editNote("Keep β");
  await otherSide("right");
  const panels = host.saveSuggestions().length;
  host.answerSave(""); // Cancel at the picker after settling only the active PDF.
  host.run("file.saveCopy");
  await host.idle();
  check("Save a Copy reaches its picker with a refused draft in the other PDF",
    host.saveSuggestions().length === panels + 1 && left.value === "Keep β");
  host.run("file.save");
  await host.idle();
  const reopened = host.edits()!.doc;
  const written = await call("document_comments", { doc: reopened });
  check("saving the right PDF reopens its new bytes while the left has a refused draft",
    reopened !== saved && !host.edits()!.dirty && written.items.some((item) => item.body === "Second right note"));
  saved = reopened;
  await editNote("Discard α");
  host.run("file.reload");
  const confirm = () => document.querySelector<HTMLButtonElement>('[data-testid="offer-reload"]');
  await settled("the reload confirmation for a refused draft", () => !!confirm());
  check("asking to reload keeps the existing file and draft",
    host.edits()?.doc === saved && host.viewer()?.markNoteField.value === "Discard α");
  const surface = host.viewer()!.markNoteField.closest(".surface");
  confirm()!.click();
  await Promise.resolve();
  check("only the confirmed document is held while its replacement opens",
    host.edits()?.doc === saved && surface?.hasAttribute("inert") === true && !left.closest("[inert]"));
  let editedAfterConfirmation = false;
  await host.apply(edits => { editedAfterConfirmation = true; return edits.rotate(edits.state.pages[0]!.id, 1); });
  check("confirmed discard rejects edits submitted during acquisition", !editedAfterConfirmation);
  await settled("the confirmed reload", () => host.edits()?.doc !== saved && !!host.viewer());
  check("confirmed reload reads the file again and discards only that document's edits",
    host.edits()?.dirty === false && host.edits()?.state.marks.length === 0 && host.viewer()?.markOpen === -1);
  await otherSide("left");
  check("the unrelated pane kept its own refused draft",
    host.viewer()?.markOpen !== -1 && host.viewer()?.markNoteField === left && left.value === "Keep β" && !left.readOnly);
}

async function run(host: OpenCheckHost, phase: string, expected: string): Promise<void> {
  switch (phase) {
    case "thumbnail-menu": {
      const [first] = expected.split("|");
      if (!first) throw new Error("a disposable fixture path is required");
      await host.open(first);
      await host.idle();
      const words = async () => {
        const model = host.edits()!;
        return Promise.all(model.state.pages.map(async (_, index) =>
          (await call("page_text", { doc: model.doc, page: filePage(index), crop: null })).codes.join(",")));
      };
      const before = await words();
      if (before.length !== 4 || new Set(before).size !== 4) throw new Error("four distinct pages required");
      host.viewer()!.setSpread({ columns: 2, coverAlone: false, rightToLeft: false, continuous: true });
      host.run("view.showThumbnails");
      const row = document.querySelector<HTMLElement>('[data-sidebar-panel="pages"] [data-page="1"]');
      if (!row) throw new Error("second thumbnail missing");
      row.focus();
      row.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: 40, clientY: 80 }));
      const popup = document.querySelector<HTMLElement>('.context-menu[role="menu"]');
      report.check("the open menu receives the thumbnail's keyboard focus", document.activeElement === popup, document.activeElement?.getAttribute("role") ?? "no focus");
      for (const key of ["ArrowDown", "Enter"]) {
        document.activeElement?.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true }));
      }
      const turned = await settle(() => host.edits()?.state.pages[1]?.turns === 1, SETTLE_MS);
      report.check("keyboard rotation changes only the thumbnail that opened the menu",
        turned && host.edits()!.state.pages.every((p, i) => p.turns === (i === 1 ? 1 : 0)),
        JSON.stringify(host.edits()?.state.pages.map((page) => page.turns)));
      host.run("edit.undo");
      if (!await settle(() => host.edits()?.dirty === false, SETTLE_MS)) throw new Error("undo keyboard rotation did not land");
      row.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: 40, clientY: 80 }));
      const menu = document.querySelectorAll<HTMLElement>('.context-menu [role="menuitem"]');
      const remove = Array.from(menu).find((item) => item.textContent?.trim() === "Delete page");
      if (!remove) throw new Error("delete command missing");
      report.check("the clicked page shares a row with the first", host.viewer()!.position.page === 0, String(host.viewer()!.position.page));
      remove.click();
      if (!await settle(() => host.edits()?.state.pages.length === 3, SETTLE_MS)) throw new Error("delete did not land");
      const original = host.edits()!.doc;
      host.run("file.save");
      await host.idle();
      const after = await words();
      report.check("saved facing-page deletion keeps pages one, three and four",
        host.edits()!.doc !== original && JSON.stringify(after) === JSON.stringify([before[0], before[2], before[3]]),
        `saved page order: ${after.map((label) => before.indexOf(label) + 1).join(", ")}`);
      const viewer = host.viewer()!;
      viewer.setSpread({ columns: 1, coverAlone: false, rightToLeft: false, continuous: true });
      viewer.setZoomFixed(1);
      viewer.goToDestination(0, viewer.pageSize(0).height_pt - 60);
      if (!await settle(() => viewer.position.page === 0 && viewer.pageInView()?.number === 2, SETTLE_MS)) {
        throw new Error("the viewport must show page two with the end of page one above it");
      }
      host.run("edit.deletePage");
      if (!await settle(() => host.edits()?.state.pages.length === 2, SETTLE_MS)) throw new Error("delete did not land");
      host.run("file.save");
      await host.idle();
      const remaining = await words();
      report.check("Delete in continuous view removes the page shown in the header",
        JSON.stringify(remaining) === JSON.stringify([before[0], before[3]]),
        `saved pages: ${remaining.map(label => before.indexOf(label) + 1).join(", ")}`);

      const page = host.viewer()!.frontPageId!;
      const notes = ["Paste check A", "Paste check B"];
      for (const note of notes) await host.apply(e => e.mark("square", page, [30, 50, 80, 90], [], note));
      host.viewer()!.pick(host.edits()!.state.marks.filter(mark => notes.includes(mark.note)).map(mark => mark.id));
      const saving = host.edits()!.doc;
      host.run("edit.copyMark");
      host.run("edit.pasteMark");
      host.run("file.save");
      await host.idle();
      const comments = await call("document_comments", { doc: host.edits()!.doc });
      const copies = notes.map(note => comments.items.filter(item => item.body === note).length);
      report.check("an immediate Save reopens both originals and both pasted marks",
        saving !== host.edits()!.doc && copies.every(count => count === 2), JSON.stringify(copies));

      const clean = host.edits()!;
      host.run("edit.pasteMark");
      window.dispatchEvent(new KeyboardEvent("keydown", {
        key: "s", metaKey: isMac(), ctrlKey: !isMac(), bubbles: true, cancelable: true,
      }));
      await host.idle();
      const saved = await call("document_comments", { doc: host.edits()!.doc });
      report.check("the Save shortcut includes the first paste into a clean journal",
        clean !== host.edits() && notes.every(note => saved.items.filter(item => item.body === note).length === 3),
        String(saved.items.length));

      const model = host.edits()!, target = host.viewer()!.frontPageId!;
      const pictureNote = "Cut picture check";
      await host.apply(e => e.placePicture(target, [30, 50, 80, 90],
        { width: 1, height: 1, rgba: new Uint8Array([100, 120, 140, 255]) }, pictureNote));
      const picture = model.state.marks.find(mark => mark.note === pictureNote)!;
      const openPicture = async () => {
        host.viewer()!.showMark(picture.id);
        if (!await settle(() => host.viewer()?.markOpen === picture.id, SETTLE_MS)) throw new Error("picture popup did not open");
      };
      await openPicture();
      if (!host.run("edit.copyMark") || !host.run("edit.pasteMark") || !host.run("edit.undo")) {
        throw new Error("Copy, Paste and Undo must all be available");
      }
      await settle(() => !model.hasPendingMarks && model.state.can_redo, SETTLE_MS);
      report.check("Undo after Paste keeps the original picture", model.state.marks.length === 1
        && model.state.marks[0]?.id === picture.id && model.state.can_redo, String(model.state.marks.length));
      host.run("edit.redo");
      const restored = await settle(() => model.state.marks.length === 2, SETTLE_MS);
      report.check("Redo restores the pasted picture alongside the original", restored
        && model.state.marks.every(mark => mark.kind === "picture" && mark.note === pictureNote),
        model.state.marks.map(mark => mark.kind).join());
      host.run("edit.undo");
      if (!await settle(() => model.state.marks.length === 1, SETTLE_MS)) throw new Error("Undo did not remove the pasted picture");
      await openPicture();
      if (!host.run("edit.cutMark") || !host.run("edit.pasteMark") || !host.run("file.save")) {
        throw new Error("Cut, Paste and Save must all be available");
      }
      await host.idle();
      const cut = await call("document_comments", { doc: host.edits()!.doc });
      const pictures = cut.items.filter(item => item.body === pictureNote);
      report.check("Cut then Paste then Save reopens the moved picture and all six shapes",
        host.edits() !== model && pictures.length === 1 && pictures[0]!.rect[0] > picture.quads[0]!
          && cut.items.length === 7 && notes.every(note => cut.items.filter(item => item.body === note).length === 3),
        JSON.stringify({ pictureRects: pictures.map(item => item.rect), marks: cut.items.length }));

      const reading = host.viewer()!;
      reading.setSpread({ columns: 2, coverAlone: false, rightToLeft: false, continuous: true });
      reading.setZoomFixed(0.4);
      reading.goToStart();
      await settle(() => reading.idle, SETTLE_MS);
      const surface = reading.markNoteField.closest<HTMLElement>(".surface")!;
      const bounds = surface.getBoundingClientRect();
      const points = await Promise.all([0, 1].map(async slot => {
        const text = await reading.unturnedText(slot);
        const box = text && placedBox(text.boxes, slot === 0 ? 0 : text.codes.length - 1);
        if (!box) throw new Error("the page must contain selectable text");
        const point = reading.screenPoint(slot, slot === 0 ? box.left : box.right, (box.top + box.bottom) / 2);
        return { clientX: bounds.left + point.x, clientY: bounds.top + point.y };
      }));
      for (const [event, point] of [["pointerdown", points[0]], ["pointermove", points[1]], ["pointerup", points[1]]] as const) {
        surface.dispatchEvent(new PointerEvent(event, { ...point, pointerId: 1, button: 0,
          buttons: event === "pointerup" ? 0 : 1, isPrimary: true, bubbles: true, cancelable: true }));
      }
      if (!await settle(() => (host.status()?.selected ?? 0) > 0, SETTLE_MS)
        || (await reading.selectionQuadsByPage())?.length !== 2) throw new Error("a two-page text selection is required");
      host.run("edit.highlightSelection");
      host.run("file.save");
      await host.idle();
      const highlighted = await call("document_comments", { doc: host.edits()!.doc });
      const pages = highlighted.items.filter(item => item.kind === "highlight").map(item => item.page).sort();
      report.check("Save after a multi-page highlight writes both pages", pages.join() === "0,1", pages.join());
      break;
    }
    case "tabs-rotation": {
      const [first] = expected.split("|");
      if (!first) throw new Error("a disposable fixture path is required");
      await host.open(first); await host.idle();
      const viewer = host.viewer()!;
      const page = host.edits()!.state.pages.length - 1;
      if (page < 2) throw new Error("rotation check needs at least three pages");
      const quiet = async () => {
        if (!await settle(() => viewer.idle, SETTLE_MS)) throw new Error("rotation did not settle");
        await pause(100);
      };
      // Learn the unequal preceding sheets before changing their layout.
      for (let index = 0; index <= page; index++) {
        viewer.goToPage(index); await quiet();
      }
      for (const fit of ["page", "width"] as const) {
        viewer.goToPage(page); viewer.setFit(fit); viewer.goToPage(page); await quiet();
        for (let turn = 1; turn <= 4; turn++) {
          host.run("view.rotateClockwise"); await host.idle(); await quiet();
          const rotated = viewer.currentZoom;
          // A reader can explicitly return to the target and refit it. The
          // rotation itself must choose that same scale without this correction.
          viewer.goToPage(page); viewer.setFit(fit); viewer.goToPage(page); await quiet();
          report.check(`rotation keeps ${fit} on the last sheet, turn ${turn}`,
            Math.abs(rotated - viewer.currentZoom) < 0.001,
            JSON.stringify({ rotated, refitted: viewer.currentZoom }));
        }
      }
      viewer.goToPage(page); viewer.setFit("page"); viewer.goToPage(page); await quiet();
      const fitted = viewer.currentZoom;
      const retained = host.edits()!.state.pages[page]!.id;
      for (let slot = page - 1; slot >= 0; slot--) {
        host.run("edit.movePageUp"); await host.idle(); await quiet();
        report.check(`moving the reading sheet to slot ${slot} keeps its fit`,
          host.edits()!.state.pages[slot]?.id === retained &&
          viewer.pageOrder[slot]?.id === retained && Math.abs(viewer.currentZoom - fitted) < 0.001,
          JSON.stringify({ fitted, moved: viewer.currentZoom }));
      }
      break;
    }
    case "import": {
      // `edit.insertPages`, end to end but the dialog: `first` is the opened
      // document and `other` a different file of at least three pages, whose
      // pages differ in their text from each other and from the first's, or
      // the checks on *which* page answered cannot fail. It must also carry an
      // http or https link on one of its pages, for the web-link check at the
      // end --- `testdata/links.pdf` is the one in the tree that does.
      // `tabs_check.py --phase import --other <pdf>` supplies it.
      //
      // Three passes over the same file: the question dismissed, a range, and
      // a blank answer --- every page --- which the rest of the phase reads.
      const [first, other, tagged] = expected.split("|");
      if (!first || !other || !tagged) throw new Error("the opened fixture and another file are required");
      await host.open(first); await host.idle();
      const quiet = async () => {
        if (!await settle(() => host.viewer()?.idle === true, SETTLE_MS)) throw new Error("the viewer did not settle");
        await pause(100);
      };
      const model = host.edits()!;
      const before = model.state.pages.length;
      const theirs = async (doc: number, page: number) =>
        String.fromCodePoint(...(await call("page_text", { doc, page: filePage(page), crop: null })).codes);
      // The palette's real input, through its real listeners: the dismissal is
      // what releases the file, and a check that called the release itself
      // would be testing a second route to it.
      const field = () => document.querySelector<HTMLInputElement>(".tpdf-palette input");
      const key = (k: string) =>
        field()?.dispatchEvent(new KeyboardEvent("keydown", { key: k, bubbles: true, cancelable: true }));
      const answer = (text: string) => {
        const input = field();
        if (!input) throw new Error("the palette has no input");
        input.value = text;
        input.dispatchEvent(new InputEvent("input", { bubbles: true }));
        key("Enter");
      };
      host.viewer()!.goToPage(0); await quiet();

      await host.importPages(tagged);
      report.check("tagged pages are refused before the range prompt or any document edit",
        host.pendingImport() === null && !model.dirty && model.state.pages.length === before
        && document.body.textContent?.includes("pages from a tagged PDF cannot be imported") === true,
        JSON.stringify({ pending: host.pendingImport(), pages: model.state.pages.length }));
      await host.importPages(other);
      const asked = host.pendingImport();
      const prompt = field()?.placeholder ?? "";
      report.check("the palette asks which pages of the file, naming it and its count",
        asked !== null && prompt === `Pages of ${asked.name} (1-${asked.pages}); blank for all`, prompt);
      if (!asked) break;
      if (asked.pages < 3) throw new Error(`the other file needs three pages and has ${asked.pages}`);
      report.check("asking places nothing", host.edits()!.state.pages.length === before,
        String(host.edits()!.state.pages.length));
      key("Escape"); key("Escape"); await host.idle();
      report.check("dismissing the question inserts nothing and forgets the file",
        host.edits()!.state.pages.length === before && host.pendingImport() === null,
        JSON.stringify({ pages: host.edits()!.state.pages.length, waiting: host.pendingImport() }));
      // The dismissal's own release is posted, not awaited, so it is given a
      // moment to land. A second release then finds nothing to end; one that
      // finds the file still held means the dismissal never reached the backend.
      await pause(300);
      const stillHeld = await call("page_import_cancel", { doc: model.doc, pending: asked.pending });
      report.check("and the backend is no longer holding it", !stillHeld, String(stillHeld));

      await Promise.all([host.importPages(other), host.importPages(other)]);
      const count = host.pendingImport()?.pages ?? 0;
      answer(`2-${count}`); await host.idle(); await quiet();
      const ranged = host.edits()!.state;
      const placed = ranged.pages.slice(1, count).map((page) => ("imported" in page.source ? page.source.imported.page : -1));
      const wanted = Array.from({ length: count - 1 }, (_, index) => index + 1);
      report.check("a range inserts exactly those pages of the file, in its order, after the page being read",
        ranged.pages.length === before + count - 1 && placed.join() === wanted.join() &&
        !("imported" in (ranged.pages[0]?.source ?? {})),
        JSON.stringify({ pages: ranged.pages.length, placed }));
      const rangedFrom = ranged.sources?.[0]?.doc;
      if (rangedFrom !== undefined) {
        const second = await theirs(rangedFrom, 1);
        report.check("the file's first and second pages differ, so the next check can fail",
          second !== await theirs(rangedFrom, 0), "import");
        host.viewer()!.goToPage(1); await quiet();
        if (!await settle(() => host.viewer()?.textOn(1) != null, SETTLE_MS)) throw new Error("the ranged page's text did not arrive");
        const shownRanged = String.fromCodePoint(...host.viewer()!.textOn(1)!.codes);
        report.check("the first page inserted is the file's second", shownRanged === second,
          JSON.stringify({ shown: shownRanged.slice(0, 40), expected: second.slice(0, 40) }));
      }
      host.run("edit.undo"); await host.idle(); await quiet();
      report.check("one undo takes the range back out", host.edits()!.state.pages.length === before,
        String(host.edits()!.state.pages.length));
      host.viewer()!.goToPage(0); await quiet();

      await host.importPages(other);
      answer(""); await host.idle(); await quiet();
      const after = host.edits()!.state;
      const source = after.sources?.[0];
      report.check("a blank answer inserts every page of the file after the page being read",
        after.pages.length === before + count && "imported" in (after.pages[1]?.source ?? {}),
        JSON.stringify({ before, after: after.pages.length }));
      report.check("they are drawn from a handle that is not the opened document's",
        source !== undefined && source.doc !== model.doc && after.pages[1]?.from === source.doc,
        JSON.stringify(after.sources));
      if (!source) break;
      const expectedText = await theirs(source.doc, 0);
      // Page 0 of the *opened* document: the same number as the page being
      // inserted, and the page an edit routed to the wrong document would
      // land on. Read before anything is edited, so it is a control.
      const collides = await theirs(model.doc, 0);
      report.check("the fixtures differ, so the next check can fail",
        expectedText !== collides, "import");
      // Text is extracted for visible pages only (`prefetchText`), and the
      // reading page can fill the window, so the inserted page is brought on
      // screen first; waiting while parked on page 1 waits for nothing.
      host.viewer()!.goToPage(1); await quiet();
      if (!await settle(() => host.viewer()?.textOn(1) != null, SETTLE_MS)) throw new Error("the imported page's text did not arrive");
      const shown = String.fromCodePoint(...host.viewer()!.textOn(1)!.codes);
      report.check("the imported page's text is the other file's", shown === expectedText,
        JSON.stringify({ shown: shown.slice(0, 40), expected: expectedText.slice(0, 40) }));
      const word = expectedText.split(/\s+/).find((w) => w.length > 3);
      report.check("the other file's first page has a word to search for", word !== undefined, expectedText.slice(0, 40));
      if (word) {
        host.viewer()!.search(word);
        if (!await settle(() => !host.viewer()!.searching, SETTLE_MS)) throw new Error("the search did not finish");
        const imported = new Set(after.pages.flatMap((page, slot) => ("imported" in page.source ? [slot] : [])));
        report.check("a search finds a word on an imported page",
          host.viewer()!.searchMatches.some((match) => imported.has(match.page)), word);
      }
      // A web link on an inserted page, which was drawn and refused until
      // 26.9.16. Read off the viewer's own list, so what is checked is the
      // translation the reader's click goes through rather than the scan. The
      // handle is the whole of it: the other file's links were scanned through
      // its handle and its tokens index its list, so a target naming the opened
      // document would open whichever address sits at the same index there --
      // a wrong open rather than a failure. Nothing is opened here; the
      // confirmation is `weblinkdialog.test.ts`'s and the browser is nobody's.
      const importedSlots = new Set(after.pages.flatMap((page, slot) => ("imported" in page.source ? [slot] : [])));
      const onImported = host.viewer()!.linkRows.filter((row) => importedSlots.has(row.page));
      const web = onImported.find((row) => row.target.kind === "web");
      report.check("the other file has a web link on an inserted page, so the next check can fail",
        web !== undefined, `${onImported.length} link(s) on inserted pages`);
      if (web?.target.kind === "web") {
        report.check("a web link on an inserted page is followed through that file's own handle",
          web.target.doc === source.doc,
          JSON.stringify({ names: web.target.doc, drawn_from: source.doc, host: web.target.host }));
      }
      // Editing the text of an inserted page, which was refused until
      // 26.9.16. The reading page is slot 1, which is the inserted one.
      //
      // **The page number is the whole check.** The run's number is a page
      // number of the *other* file, and the opened document has a page of the
      // same number with different words on it --- so the journal entry has
      // to name the file, and the words have to land on the inserted page and
      // nowhere else. Undone at the end so the save below is still the save
      // the rest of this phase checks.
      const runTarget = () => document.querySelector<HTMLButtonElement>(".text-edit-run");
      const textField = () => document.querySelector<HTMLTextAreaElement>(".text-edit-popup textarea");
      host.run("edit.editText");
      if (!await settle(() => !!runTarget() && !runTarget()!.disabled, SETTLE_MS))
        throw new Error("no editable text appeared on the inserted page");
      runTarget()!.click();
      if (!await settle(() => !!textField() && document.activeElement === textField(), 3000))
        throw new Error("the text input on the inserted page did not receive focus");
      const sourceText = textField()!.value;
      // Narrower than what it replaces, so no layout is needed, and a word
      // that appears in **neither** fixture --- `links.pdf`'s body lines carry
      // every ordinary word this repository's generators use, so a plausible
      // one would already be on the page and the check that the replacement
      // arrived could not fail.
      const typed = "acme7";
      report.check("the inserted page's editable run is the other file's text",
        expectedText.includes(sourceText.trim()) && sourceText.trim() !== typed,
        JSON.stringify(sourceText.slice(0, 40)));
      textField()!.value = typed;
      textField()!.dispatchEvent(new Event("input", { bubbles: true }));
      const originalField = textField();
      host.run("edit.editText");
      await host.idle(); await quiet();
      report.check("reopening Edit existing text keeps the same pending draft",
        textField() === originalField && document.activeElement === originalField
        && textField()?.value === typed && !(host.edits()!.state.text_edits?.length),
        `same input: ${textField() === originalField}, journal entries: ${host.edits()!.state.text_edits?.length ?? 0}`);
      document.querySelector<HTMLButtonElement>(".text-edit-apply")!.click();
      await host.idle(); await quiet();
      const journalled = host.edits()!.state.text_edits?.[0];
      report.check("the replacement is journalled against the file the page came from",
        journalled?.source === source.source && journalled?.replacement === typed,
        JSON.stringify(journalled && { source: journalled.source, page: journalled.page }));
      textEditDone()!.click();
      if (!await settle(() => !document.querySelector(".text-editor"), SETTLE_MS))
        throw new Error("Done did not close text editing on the inserted page");
      if (!await settle(() => (host.viewer()!.textOn(1) ?? null) !== null &&
        String.fromCodePoint(...host.viewer()!.textOn(1)!.codes).includes(typed), SETTLE_MS))
        throw new Error("the inserted page's text did not pick up the replacement");
      report.check("the opened document's page of the same number is untouched",
        (await theirs(model.doc, 0)) === collides && !collides.includes(typed),
        JSON.stringify(collides.slice(0, 40)));
      host.run("edit.undo"); await host.idle(); await quiet();
      report.check("one undo takes the replacement back out",
        (host.edits()!.state.text_edits?.length ?? 0) === 0 &&
        host.edits()!.state.pages.length === after.pages.length,
        String(host.edits()!.state.text_edits?.length ?? 0));

      // Redaction beside an inserted page, which was refused for the whole
      // document until 26.9.16. Through `Edits.redact`, which is the real
      // command over the real IPC --- there is no gesture to drive, because
      // the drag that produces these coordinates is the overlay's and no phase
      // here has ever driven it.
      //
      // **Two calls, and the accept is the one that is new.** A refusal on the
      // inserted page alone would pass against the old document-wide rule just
      // as well, so the pair is what says the narrowing happened.
      {
        const state = host.edits()!.state;
        const ownPage = state.pages[0]!.id;
        const insertedPage = state.pages[1]!.id;
        const area: [number, number, number, number] = [72, 90, 300, 108];
        const mine = await host.edits()!.redact(ownPage, area);
        report.check("a region on the reader's own page is accepted beside an inserted one",
          mine.redactions.length === 1 && mine.redactions[0]!.page === ownPage,
          JSON.stringify(mine.redactions.map((row) => row.page)));
        let refused = "";
        try {
          await host.edits()!.redact(insertedPage, area);
        } catch (why) {
          refused = String(why);
        }
        report.check("and a region on the inserted page is refused, naming the page",
          refused.includes("that page came from another document"), refused.slice(0, 80));
        report.check("so the refused one put nothing in the review list",
          host.edits()!.state.redactions.length === 1,
          String(host.edits()!.state.redactions.length));
        host.run("edit.undo"); await host.idle(); await quiet();
        report.check("and one undo takes the accepted region back off",
          host.edits()!.state.redactions.length === 0,
          String(host.edits()!.state.redactions.length));
      }

      host.run("edit.undo"); await host.idle(); await quiet();
      report.check("one undo takes every imported page back out",
        host.edits()!.state.pages.length === before && host.edits()!.state.sources?.[0]?.doc === source.doc,
        JSON.stringify(host.edits()!.state.sources));
      host.run("edit.redo"); await host.idle(); await quiet();
      report.check("redo draws them through the same handle",
        host.edits()!.state.pages.length === after.pages.length && host.edits()!.state.pages[1]?.from === source.doc,
        String(host.edits()!.state.pages.length));
      host.run("file.save"); await host.idle(); await quiet();
      const saved = host.edits()!.state;
      report.check("the saved file holds the pages as its own",
        saved.pages.length === after.pages.length && !saved.dirty && !saved.sources?.length &&
        saved.pages.every((page) => "baseline" in page.source),
        JSON.stringify({ pages: saved.pages.length, dirty: saved.dirty }));
      report.check("and page 2 of it reads as the other file's first page",
        (await theirs(host.edits()!.doc, 1)) === expectedText, "import");
      break;
    }
    // What a reader is told after a redaction, read off the screen they read it
    // from. `verify.rs` and `redact.rs` assert the *report* in Rust, and
    // `scripts/redact_import_check.py` asserts it across the sandboxed worker;
    // between that report and the words on screen sit `recovery.ts`'s
    // `afterRedaction` and `App.svelte`'s message area, which no gate reaches
    // and which `docs/TRAPS.md` records a whole shipped-inert feature living in.
    //
    // **Through the in-place command, because it is the only redaction with no
    // file dialog in it.** `file.redactCopy` asks for a name and a phase cannot
    // answer a native panel; `file.redactDocument` writes over the file that is
    // open, which here is a disposable copy `tabs_check.py` made and deletes.
    // Both report through `afterRedaction`, so the sentence is the same object.
    //
    // **The observable is the DOM, not the reply.** Asking `edits.redactDocument`
    // for its `Applied` and formatting it here would be a second copy of the
    // rules under test; `[data-testid="problem"]` is what the reader looks at.
    //
    // Four copies and one pass each: a redaction spends its regions and its
    // journal, and every pass needs a document with all four words still in it.
    // `testdata/make_redact_pages_pdf.py` lays out which word produces which
    // answer and why.
    case "redact-pages": {
      const copies = expected.split("|").filter((path) => path !== "");
      if (copies.length < 4) throw new Error("four disposable copies of the fixture are required");
      const quiet = async () => {
        if (!await settle(() => host.viewer()?.idle === true, SETTLE_MS)) throw new Error("the viewer did not settle");
        await pause(100);
      };
      /** What the message area is showing --- the reader's own sentence. */
      const shown = () => document.querySelector('[data-testid="problem"]')?.textContent ?? "";
      const offer = () => document.querySelector<HTMLButtonElement>('[data-testid="offer-redact"]');
      // Display space, `left, top, right, bottom`, which is what `Edits.redact`
      // takes. PDFium reports the fixture's lines at page y 319.87--328.75,
      // 239.86--248.63, 199.87--208.63 and 159.87--168.75 on a 360 pt page, so
      // each 20 pt band below holds exactly one of them and reaches no other
      // object --- the nearest neighbour to any band edge is 25 pt away. The
      // left edge sits outside the ink on purpose: overlap is the test, not
      // containment, and a rectangle a reader drags starts in the margin.
      const band: Record<"repeated" | "elsewhere" | "shared" | "control",
        [number, number, number, number]> = {
        repeated: [30, 26, 300, 46],
        elsewhere: [30, 106, 300, 126],
        shared: [30, 146, 300, 166],
        control: [30, 186, 300, 206],
      };
      /**
       * Marks the bands on page 1 of a fresh copy, redacts it, and returns what
       * the reader is left looking at.
       *
       * The four checks it makes itself are the ones every pass needs and none
       * of them is decoration. The first is the leftover-state control: a pass
       * that inherited the previous one's message would find a *Redact this
       * file* button already on screen and click it, and every assertion after
       * that would be about the wrong document. The second says the marks
       * reached the model, so a pass cannot pass by redacting nothing. The
       * third says the command reached its warning rather than doing anything,
       * which is the only thing standing between a reader and a file with no
       * original. The fourth says a verdict arrived at all, and carries the
       * message when one did not --- a refusal is said in the same place, so
       * without it the pass's real assertions would fail with no sign of why.
       */
      const redactInPlace = async (
        label: string,
        copy: string,
        bands: [number, number, number, number][],
      ): Promise<string> => {
        await host.open(copy); await host.idle(); await quiet();
        report.check(`${label} starts with a clear message area`,
          shown() === "" && offer() === null, shown().slice(0, 80));
        const model = host.edits()!;
        const page = model.state.pages[0]!.id;
        // Through `Edits.redact`, the real command over the real IPC, for the
        // reason the import phase gives: the drag that produces these
        // coordinates is the overlay's and no phase here has ever driven one.
        for (const area of bands) await model.redact(page, area);
        report.check(`${label} puts every region in the review list`,
          host.edits()!.state.redactions.length === bands.length,
          String(host.edits()!.state.redactions.length));
        host.run("file.redactDocument");
        if (!await settle(() => offer() !== null, 5000))
          throw new Error(`${label}: redacting in place offered nothing to confirm --- ${shown().slice(0, 120)}`);
        report.check(`${label} warns before writing over the file, naming it`,
          shown().includes(name(copy)) && shown().includes("There is no undo"),
          shown().slice(0, 120));
        offer()!.click();
        await host.idle();
        const arrived = await settle(() => shown().includes("Redacted "), VERDICT_MS);
        await quiet();
        report.check(`${label} reaches a verdict`, arrived, shown().slice(0, 220));
        return shown();
      };

      // Pass 1. The second copy of `KILO-2200` sits on the page the regions
      // were marked on, so the removal visibly did not take it there --- the
      // failure a reader must not miss. Red if the scan reports the word
      // without a page (attribution gone), with another page (attribution
      // wrong), or not at all (the second copy went too, so the fixture no
      // longer makes the case).
      const marked = await redactInPlace("pass 1 (marked page)", copies[0]!,
        [band.repeated, band.control]);
      report.check("a copy left on the marked page leaves the file unverified",
        marked.includes("Redaction not verified."), marked.slice(0, 140));
      report.check("the reader is shown the regions marked and the operations removed",
        marked.includes("Redacted 2 regions, 2 removals"), marked.slice(0, 140));
      report.check("the surviving word is named with the page it is still on",
        marked.includes("KILO-2200 is still in the file, on page 1"), marked.slice(0, 300));
      report.check("and that page is named as one regions were marked on",
        marked.includes("where regions were marked for removal"),
        marked.slice(0, 400));
      // The control for every assertion above, and the reason they are evidence
      // about this fixture rather than about redaction never removing anything.
      // `NOVEMBER-5500` is covered by a region in all three passes and occurs
      // nowhere else in the document, so a verdict naming it means either the
      // removal did not take or the scan reports whatever it is handed. The
      // only other place a message quotes document text is the OCR gate, which
      // quotes what it could still *read* in a filled region --- also a failure.
      report.check("a word the removal did take is named nowhere in the verdict",
        !marked.includes("NOVEMBER-5500"), marked.slice(0, 300));

      // Pass 2. `LIMA-3300` survives only on page 2, which carries no region.
      // This is the sentence that must not read as clean: the file still holds
      // the word, so the verdict stays *not verified*, and the note says which
      // pages were proved rather than saying the file is.
      const unmarked = await redactInPlace("pass 2 (unmarked page)", copies[1]!,
        [band.elsewhere, band.control]);
      report.check("a copy left on an unmarked page leaves the file unverified too",
        unmarked.includes("Redaction not verified."), unmarked.slice(0, 140));
      report.check("the word is placed on the page nobody marked",
        unmarked.includes("LIMA-3300 is still in the file, on page 2"), unmarked.slice(0, 300));
      report.check("the note says every finding is off the marked pages",
        unmarked.includes("every word reported above is on a page no region was marked on"),
        unmarked.slice(0, 400));
      report.check("and names the page that did carry the regions",
        unmarked.includes("page 1 carried the regions"), unmarked.slice(0, 400));
      // The control that says the note is computed rather than constant: pass 1
      // earned the other branch from the same code on the same fixture, so a
      // note that always said this would have been red there.
      report.check("it does not claim the removal failed where regions were marked",
        !unmarked.includes("where regions were marked for removal"), unmarked.slice(0, 400));
      report.check("and the word the removal took is named nowhere here either",
        !unmarked.includes("NOVEMBER-5500"), unmarked.slice(0, 300));

      // Pass 3. `MIKE-4400` survives in the form object both pages draw, so no
      // page owns it. Two things follow and neither is guessable from the other
      // two passes: the sentence says the page could not be established rather
      // than naming the first page that reached the object, and the note about
      // the marked pages is withheld entirely --- `Report::placed` is `all`,
      // because one unplaced finding could be sitting on a marked page.
      const carried = await redactInPlace("pass 3 (shared carrier)", copies[2]!,
        [band.shared, band.control]);
      report.check("a word in something two pages draw leaves the file unverified",
        carried.includes("Redaction not verified."), carried.slice(0, 140));
      report.check("the verdict says no page owns it",
        carried.includes("MIKE-4400 is still in the file, carried by something more than one page draws") &&
        carried.includes("pages 1 and 2"), carried.slice(0, 300));
      report.check("and says which page it is on could not be established",
        carried.includes("so which page it is on could not be established"), carried.slice(0, 300));
      report.check("no note compares an unplaced finding against the marked pages",
        !carried.includes("every word reported above is on a page no region was marked on") &&
        !carried.includes("where regions were marked for removal"), carried.slice(0, 400));
      report.check("and the word the removal took is named nowhere in this one",
        !carried.includes("NOVEMBER-5500"), carried.slice(0, 300));

      // Pass 4, the only one that must come back *verified*, and without it the
      // three above pass on a machine where no redaction can ever be verified:
      // each of them expects "not verified", which is also what every region
      // says when the OCR gate cannot read. On macOS 27 that was every region
      // (`docs/TRAPS.md`, *On macOS 27 the OCR worker's Vision refuses every
      // image*), and this phase stayed green. `NOVEMBER-5500` occurs once and is
      // carried by nothing else, so marking it alone leaves a file the scan and
      // the OCR gate can both prove clean.
      const clean = await redactInPlace("pass 4 (nothing left)", copies[3]!, [band.control]);
      report.check("a removal nothing survives is reported verified",
        clean.includes("tpdf read the file back and none of the removed words are in it.") &&
        !clean.includes("Redaction not verified."), clean.slice(0, 300));
      report.check("with its one region and one removal counted",
        clean.includes("Redacted 1 region, 1 removal"), clean.slice(0, 140));
      break;
    }
    case "tabs-position": {
      const [first, second] = expected.split("|");
      if (!first || !second) throw new Error("two disposable fixture paths required");
      await host.open(first); await host.idle();
      const firstTab = host.tabs().find((tab) => tab.path === first)!;
      const lastPage = host.edits()!.state.pages.length - 1;
      if (lastPage < 2) throw new Error("position check needs at least three pages");
      const quiet = async () => {
        if (!await settle(() => host.viewer()?.idle === true, SETTLE_MS)) throw new Error("position did not settle");
        await pause(100);
      };
      for (const page of [1, lastPage]) {
        for (const fit of ["page", "width", "none"] as const) {
          const before = host.viewer()!;
          before.goToPage(page); await quiet();
          if (fit === "none") before.setZoomFixed(1.25);
          else before.setFit(fit);
          if (page === 1) before.goToDestination(page, 240 + DESTINATION_MARGIN_PT);
          else before.goToPage(page);
          await quiet();
          const saved = { ...before.position, zoom: before.currentZoom, fit: before.fitMode };
          const point = before.screenPoint(page, 50, 50);
          for (let round = 0; round < 2; round++) {
            await host.open(second); await host.idle();
            await host.activate(firstTab.id); await host.idle(); await quiet();
            const after = host.viewer()!;
            const actual = { ...after.position, zoom: after.currentZoom, fit: after.fitMode };
            const returned = after.screenPoint(page, 50, 50);
            report.check(`tab position page ${page + 1}, ${fit}, round ${round + 1}`,
              actual.page === saved.page && Math.abs(actual.top - saved.top) < 1 &&
              Math.abs(actual.zoom - saved.zoom) < 0.001 && actual.fit === saved.fit &&
              Math.abs(point.x - returned.x) < 1 && Math.abs(point.y - returned.y) < 1,
              JSON.stringify({ saved, actual, point, returned }));
          }
        }
      }
      break;
    }
    case "signed-save-cancel":
    case "signed-save-accept": {
      await host.open(expected); await host.idle();
      const original = host.edits()!.doc;
      const properties = await call("document_properties", {doc:original});
      report.check("the fixture has a digital signature", properties.signatures.some((s)=>s.signed), "signed save");
      // The integrity verdict as the packaged app computes it: in a sandboxed
      // worker, through the same reply the dialog renders. The unit tests and
      // `signature-probe --mode integrity` compute it in-process.
      report.check("the worker reports the signature intact",
        properties.signatures.some((s)=>s.integrity?.verdict === "intact"),
        JSON.stringify(properties.signatures.map((s)=>s.integrity)));
      // And the trust check, from the same place: `trust.rs` asks the OS store
      // from inside the sandboxed worker, and an unreachable trust service
      // reads as `unchecked` / `unavailable`. What this asserts is that the
      // packaged worker got an answer at all, not which one --- the fixture's
      // signer is a test certificate no store trusts.
      report.check("the worker's trust check reached the OS",
        properties.signatures.some((s)=>s.trust !== null && s.trust.standing !== "unchecked"),
        JSON.stringify(properties.signatures.map((s)=>s.trust)));
      host.run("edit.rotatePageClockwise"); await host.idle();
      report.check("the signed document has pending edits", host.edits()!.dirty, "signed save");
      host.run("file.save");
      const dialog = () => document.querySelector<HTMLDialogElement>(".signed-save-dialog[open]");
      if (!await settle(() => !!dialog(), 5000)) throw new Error("the signature warning did not appear");
      report.check("the warning states possible signature invalidation", dialog()!.textContent.includes("Saving can invalidate them"), "signed save");
      const buttons = [...dialog()!.querySelectorAll("button")];
      report.check("Cancel has initial focus", document.activeElement === buttons.find((b)=>b.textContent === "Cancel"), "signed save");
      const accepted = phase.endsWith("accept");
      buttons.find((b)=>b.textContent === (accepted ? "Save anyway" : "Cancel"))!.click();
      await host.idle();
      report.check("the reader's save choice is respected", accepted
        ? !host.edits()!.dirty && host.edits()!.doc !== original
        : host.edits()!.doc === original && host.edits()!.dirty, "signed save");
      break;
    }
    case "textedit":
    case "textedit-w3c":
    case "textedit-dash":
    case "textedit-cff-unicode":
    case "textedit-cff-ligatures":
    case "textedit-passport":
    case "textedit-agenda":
    case "textedit-agenda-page2":
    case "textedit-factsheet":
    case "textedit-factsheet-body":
    case "textedit-multipage":
    case "textedit-list-child":
    case "textedit-grow":
    case "textedit-push":
    case "textedit-wide-spacing":
    case "textedit-wrapped":
    case "textedit-overhang":
    case "textedit-cid-latin1":
    case "textedit-w9":
    case "textedit-centred":
    case "textedit-latin1": {
      const listChild = phase === "textedit-list-child";
      const passport = phase === "textedit-passport";
      const agendaPage2 = phase === "textedit-agenda-page2";
      const agenda = phase === "textedit-agenda" || agendaPage2;
      // The unchanged EC consumer factsheet (BUILD.md, *PowerPoint factsheet*):
      // on page 2 a table cell's words (TD > Textbox > P > Span) and the body
      // header's, both Spans whose ActualText is rewritten with them.
      const factsheetBody = phase === "textedit-factsheet-body";
      const factsheet = phase === "textedit-factsheet" || factsheetBody;
      const dash = phase === "textedit-dash";
      const cffLigatures = phase === "textedit-cff-ligatures";
      const cffUnicode = phase === "textedit-cff-unicode";
      const overhang = phase === "textedit-overhang";
      const w3c = phase === "textedit-w3c";
      const cidLatin1 = phase === "textedit-cid-latin1" || overhang;
      const wrapped = phase === "textedit-wrapped";
      const wideSpacing = phase === "textedit-wide-spacing";
      const grow = phase === "textedit-grow";
      const pushes = phase === "textedit-push";
      // The unchanged IRS W-9, page 1 (BUILD.md, *Content on an empty
      // parent-tree slot*): a left-aligned run in a font that does not permit
      // editing, so the replacement is set in Noto Sans.
      const w9 = phase === "textedit-w9";
      // The unchanged Healdsburg slides, page 3 (BUILD.md, *Centred lines are
      // edited about their centre*): one line of a centred title.
      const centred = phase === "textedit-centred";
      const page = centred ? 2 : passport ? 15 : phase === "textedit-multipage" || wrapped || agendaPage2 || factsheet ? 1 : 0;
      const original = w9 ? "Before you begin." : centred ? "Items" : factsheetBody ? "Detailed results" : factsheet ? "Action taken" : listChild ? "SYNTHETIC SECOND" : passport ? "ILB 53 (09.22)" : cffLigatures ? "SYNTHETIC ffi ffi fi fl ff" : cffUnicode ? "SYNTHETIC \u2212\u00a0\u2018\u2019\u2013£" : agendaPage2 ? "Community Hub" : agenda ? "REGULAR" : dash ? "SYNTHETIC\u2013FIRST" : w3c ? "Dummy PDF file" : cidLatin1 ? "SYNTHETIC ÄÖÜ äöü ß" : phase === "textedit-latin1" ? "SYNTHETIC ÄÖÜ ß" : "SYNTHETIC FIRST";
      const replacement = w9 ? "Before you start." : centred ? "Item" : factsheetBody ? "Detailed data" : factsheet ? "Action done" : listChild ? "EDITED SECOND" : passport ? "ILB 53" : cffLigatures ? "EDITED ffi fi fl ff" : cffUnicode ? "EDITED £\u2013\u2019\u2018\u00a0\u2212" : agendaPage2 ? "Community" : agenda ? "ANNUAL" : dash ? "EDITED\u2013FIRST" : w3c ? "Dummy PDF fill" : overhang ? "ÖÄÜ äöü ß" : cidLatin1 ? "ÄÖÜ äöü ß" : phase === "textedit-latin1" ? "GEPRÜFT ß" : "EDITED FIRST";
      const check = (name: string, ok: boolean) => report.check(name, ok, "text editing workflow");
      const [first, second] = expected.split("|");
      if (!first || !second) throw new Error("two disposable text fixture paths required");
      await host.open(first); await host.idle();
      if (passport) host.run("view.fitPage");
      host.viewer()!.goToPage(page); await host.idle();
      // idle() drains edits, not viewer frames. The edit command uses the page
      // reported by the viewer, so wait for the same page the reader sees.
      if (!await settle(() => host.viewer()?.idle === true &&
        document.querySelector('.navigation button[title="Go to page"]')?.textContent?.trim().startsWith(`${page + 1} /`) === true, SETTLE_MS)) {
        throw new Error("the requested text-edit page did not settle");
      }
      const originalTab = host.tabs().find((tab) => tab.path === first)!;
      const field = () => document.querySelector<HTMLTextAreaElement>(".text-edit-popup textarea");
      const status = () => document.querySelector<HTMLElement>(".text-edit-popup p[role=alert]")?.textContent ?? "";
      // A draft built to fill the line, in a character the fixture's font can
      // show. The count is not decoration: since 26.9.15 a box the reader has
      // not sized follows the text into the room after the run, so a draft only
      // has to be wider than the *room*, where 80 characters used only to have
      // to be wider than the run's own advance. Measured at `760e013` plus this
      // change, on the fixtures these phases are run with: 80 'I' now fit the
      // passport guide's vertical label, which holds 150, and 80 'l' fit the
      // W3C dummy's line -- both drafts had stopped being refused at all, and
      // only one of the two was found by running a phase. At 1,000 every one of
      // the five is refused, and refused for the room rather than for a
      // character bound (4,096) or a missing glyph.
      const overflow = (centred ? "I" : passport ? "I" : agendaPage2 ? "C" : agenda ? "R" : w3c ? "l" : factsheet ? "a" : "S").repeat(1000);
      // The run's own characters, which is what a longer draft is built from
      // wherever one has to be accepted: a glyph the font lacks, or one wider
      // than the line has room for, would refuse it for a reason of its own.
      const own = [...original].filter((ch) => ch.trim()).slice(0, 4).join("");
      const target = () => {
        const targets = [...document.querySelectorAll<HTMLButtonElement>(".text-edit-run")];
        // A list label may precede the item body; select the authored text.
        return targets.find((button) => [original + (wrapped ? " " : ""), replacement].some((text) => button.getAttribute("aria-label") === `Edit: ${text}`));
      };
      const start = async () => {
        const previous = target();
        host.run("edit.editText");
        // Discovery replaces the editor asynchronously. An old target can still
        // be visible while the command waits for the worker's fresh reply.
        if (!await settle(() => {
          const current = target();
          return !!current && current !== previous && !current.disabled;
        }, SETTLE_MS)) throw new Error("fresh editable text targets did not appear");
        target()!.click();
        if (!await settle(() => !!field() && document.activeElement === field(), 3000)) throw new Error("text input did not receive focus");
      };
      const read = async (index = page) => String.fromCodePoint(...(await call("page_text", { doc: host.edits()!.doc, page: filePage(index), crop: null })).codes);
      const untouched = page === 1 ? await read(0) : "";
      if (page === 1) check("both source pages have their original text", untouched.includes(agenda ? "REGULAR" : factsheet ? "Consumer" : original) && (await read(1)).includes(original));
      await start();
      check("source text is offered for replacement", field()!.value === original + (wrapped ? " " : ""));
      if (pushes) {
        // The line of `textedit-push.pdf` holds SYNTHETIC FIRST at 40 with 160
        // pt of room and SECOND COLUMN at 200. The draft below is 215.352 pt, so
        // the second run has to move 55.352 to 255.352, which the fixture's own
        // generator records and `text-edit-probe --roundtrip` measured. Nothing
        // here is visible anywhere but in the running application: the preview
        // the reader watches, and the status line that names what filled a line
        // when it cannot move any further.
        const preview = () => document.querySelector<HTMLImageElement>('.text-edit-popup img[alt="PDF preview of the replacement"]');
        const type = async (text: string) => {
          field()!.value = text;
          field()!.dispatchEvent(new Event("input", { bubbles: true }));
          // 250 ms of debounce, then a worker round trip for the preview.
          await settle(() => status() !== "Preparing preview..." && status() !== "", SETTLE_MS);
        };
        const longer = `${original} ${original}`;
        await type(longer);
        check("a draft past the room on its line previews rather than refusing",
          status().startsWith("Preview:") && preview()?.hidden === false);
        // Far past what the line can make room for even with the rest of it
        // moved: the page ends at 400 and SECOND COLUMN has 93 pt behind it.
        // Since 26.9.18 an untagged page wraps, and this line with SYNTHETIC
        // SECOND under it reads as one paragraph, so the refusal is the wrap's:
        // the lines it would add run off the page. It said "edge of the page"
        // while untagged text could not wrap at all.
        await type("S".repeat(1000));
        check("a draft past what the line and its paragraph can make room for says it cannot wrap",
          status().includes("no room for more text on this line")
            && status().includes("cannot wrap: its lines would move onto what is below it")
            && preview()?.hidden !== false);
        await type(longer);
        document.querySelector<HTMLButtonElement>(".text-edit-apply")!.click();
        await host.idle();
        const moved = await read();
        check("the pushed line keeps the replacement and the run it moved",
          moved.includes(longer) && moved.includes("COLUMN"));
        check("the line below the pushed one is untouched", moved.includes("SYNTHETIC SECOND"));
        host.run("edit.undo"); await host.idle();
        check("undo puts the whole line back", (await read()).includes(`${original}SECOND`) === false
          && (await read()).includes(original) && (host.edits()?.state.text_edits?.length ?? 0) === 0);
        break;
      }
      if (grow) {
        // The box the editor opens is the run's own advance, and it now follows
        // the text a reader types as far as the room after the line allows.
        // Nothing below can be seen anywhere but in the running application: the
        // preview and its dashed outline are what the reader reads, and the
        // status line is where a refusal names what filled the line.
        const preview = () => document.querySelector<HTMLImageElement>('.text-edit-popup img[alt="PDF preview of the replacement"]');
        const width = () => document.querySelector<HTMLInputElement>('.text-edit-popup input[aria-label="Width (pt)"]')!;
        const type = async (text: string) => {
          field()!.value = text;
          field()!.dispatchEvent(new Event("input", { bubbles: true }));
          // 250 ms of debounce, then a worker round trip for the preview.
          await settle(() => status() !== "Preparing preview..." && status() !== "", SETTLE_MS);
        };
        // Four of the run's own characters appended. `${original} AND MORE` was
        // tried first and is a worse draft: on `textedit-embedded.pdf` those
        // nine characters are wider than the 260 pt the line has, while sixteen
        // of the run's own fit, so the check failed on a fixture where growth
        // was working.
        await type(original + own);
        check("a longer draft previews in a line with room after it",
          status().startsWith("Preview:") && preview()?.hidden === false);
        await type(overflow);
        check("a draft past the room says the line is full, not that the box is narrow",
          status().includes("no room for more text on this line") && !status().includes("the box"));
        // A width the reader types is theirs from then on, and the refusal goes
        // back to naming the box they set.
        // Re-typing the number already there is still a reader typing a width.
        width().dispatchEvent(new Event("input", { bubbles: true }));
        await settle(() => status() !== "Preparing preview..." && status() !== "", SETTLE_MS);
        check("a width the reader types hands the box back to them",
          status().includes("exceeds the box width") || status().includes("ink exceeds the box"));
        await type(original + (wrapped ? " " : ""));
      }
      field()!.value = "DISCARDED DRAFT";
      document.querySelector<HTMLElement>(".text-edit-popup")!.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }));
      check("Escape returns focus to the selected text target", document.activeElement === target());
      target()!.click();
      check("cancelled text is discarded when the target is reopened", field()!.value === original + (wrapped ? " " : ""));
      field()!.value = replacement;
      const cancel = document.querySelector<HTMLButtonElement>('.text-edit-popup button[aria-label="Cancel"]')!;
      cancel.focus({ preventScroll: true });
      const cancelEnter = new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true });
      cancel.dispatchEvent(cancelEnter);
      await host.idle();
      check("Enter on Cancel does not apply the draft", !host.edits()!.dirty && (await read()).includes(original));
      check("Enter on Cancel leaves button activation available", !cancelEnter.defaultPrevented);
      // Synthetic key events have no browser default click; exercise the
      // handler separately only after proving keydown did not take that action.
      cancel.click();
      target()!.click();
      check("Cancel button discards the keyboard draft", field()!.value === original + (wrapped ? " " : "") && !host.edits()!.dirty);
      const done = textEditDone();
      check("the toolbar says text is being edited and offers Done", done !== null &&
        document.querySelector('[data-testid="editing"]')?.textContent?.startsWith("Edit existing text") === true &&
        !document.querySelector(".text-editor")!.textContent?.includes("Edit existing text"));
      done!.focus({ preventScroll: true }); done!.click();
      if (!await settle(() => !document.querySelector(".text-editor"), SETTLE_MS)) throw new Error("Done did not close text editing");
      check("Done returns keyboard control to the PDF", document.activeElement === document.querySelector(".surface"));
      check("the toolbar no longer says text is being edited", await settle(() => textEditDone() === null, 1000));
      // A tool's bare letter, pressed on the page: the window's handler takes
      // it from there (see `BINDINGS`). The unit tests call that handler
      // directly; this is the page reaching it.
      document.querySelector(".surface")!.dispatchEvent(new KeyboardEvent("keydown", { key: "c", bubbles: true, cancelable: true }));
      const armed = () => document.querySelector('[data-testid="armed"]')?.textContent ?? "";
      check("c on the page arms the comment tool", await settle(() => armed().startsWith("Comment"), 1000));
      [...document.querySelectorAll<HTMLButtonElement>(".tool-state button")].find((button) => button.textContent?.trim() === "Cancel")?.click();
      if (!await settle(() => !document.querySelector('[data-testid="armed"]'), 1000)) throw new Error("Cancel did not put the comment tool away");
      if (passport) {
        const before = JSON.stringify(host.viewer()!.position);
        document.activeElement!.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowUp", bubbles: true, cancelable: true }));
        check("arrow keys scroll the PDF after Done", await settle(() => JSON.stringify(host.viewer()!.position) !== before, 1000));
        host.viewer()!.goToPage(page);
        if (!await settle(() => host.viewer()?.idle === true, SETTLE_MS)) throw new Error("returning after keyboard navigation did not settle");
      }
      await start();
      if (!await settle(() => host.viewer()?.idle === true, SETTLE_MS)) throw new Error("text target layout did not settle");
      await pause(100);
      const hit = target()!.getBoundingClientRect();
      check("the text target is visible and has area", hit.width > (w3c || agenda || passport || factsheet ? 5 : 50) && hit.height > 5 && hit.top >= 0);
      if (passport) {
        // Independent source matrix: 0 8 -8 0 382.6772 31.0394, on a
        // 555.591pt sheet. The source ink occupies this narrow vertical band.
        const viewer = host.viewer()!;
        const a = viewer.screenPoint(page, 374.6772, 473.8556), b = viewer.screenPoint(page, 384.6772, 524.5516);
        const editorRoot = document.querySelector<HTMLElement>(".text-editor")!;
        const editorBox = editorRoot.getBoundingClientRect();
        check("focusing the low label does not scroll the editor overlay", editorRoot.scrollTop === 0);
        check("the vertical target follows the authored text matrix", hit.height > hit.width * 2 &&
          hit.left >= editorBox.left + a.x - 5 && hit.right <= editorBox.left + b.x + 5 &&
          hit.top >= editorBox.top + a.y - 10 && hit.bottom <= editorBox.top + b.y + 5);
      }
      if (passport) {
        field()!.value = "DISCARDED OFFSCREEN DRAFT";
        host.viewer()!.goToStart();
        if (!await settle(() => host.viewer()?.idle === true && host.viewer()!.position.page === 0, SETTLE_MS))
          throw new Error("scrolling did not reach the first page");
        check("offscreen text targets leave keyboard navigation", target()!.hidden === true);
        const position = host.viewer()!.position;
        document.querySelector<HTMLElement>(".text-edit-popup")!.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }));
        check("cancelling offscreen text focuses the PDF", document.activeElement === document.querySelector(".surface"));
        check("offscreen cancellation keeps the reading position", JSON.stringify(host.viewer()!.position) === JSON.stringify(position));
        host.viewer()!.goToPage(page);
        if (!await settle(() => host.viewer()?.idle === true && target()?.hidden === false, SETTLE_MS))
          throw new Error("returning to the page did not restore its text target");
        target()!.click();
        check("offscreen cancellation discards the draft", field()!.value === original);
      }
      field()!.value = replacement; field()!.dispatchEvent(new Event("input", { bubbles: true }));
      // No Apply: switching tabs must drain the draft into its original document.
      await host.open(second); await host.idle();
      const otherTab = host.tabs().find((tab) => tab.id !== originalTab.id)!;
      check("the other tab remains unedited", !host.edits()!.state.dirty && (host.edits()!.state.text_edits?.length ?? 0) === 0);
      await host.activate(originalTab.id); await host.idle();
      check("tab switching commits the typed replacement", host.edits()!.state.text_edits?.[0]?.replacement === replacement);
      const pixels = async () => {
        if (!await settle(() => host.viewer()?.idle === true, SETTLE_MS)) throw new Error("text tiles did not settle");
        await pause(100);
        const viewer = host.viewer()!, canvas = viewer.compositedSurface;
        const context = canvas?.getContext("2d", { willReadFrequently: true });
        if (!canvas || !context) throw new Error("text check needs a readable composited surface");
        const a = viewer.screenPoint(page, w9 ? 30 : centred ? 95 : factsheetBody ? 435 : factsheet ? 55 : passport ? 372 : agendaPage2 ? 110 : agenda ? 370 : w3c ? 55 : 35, w9 ? 80 : centred ? 155 : factsheetBody ? 20 : factsheet ? 278 : passport ? 473 : agendaPage2 ? 40 : agenda ? 78 : w3c ? 68 : 40), b = viewer.screenPoint(page, w9 ? 110 : centred ? 180 : factsheetBody ? 530 : factsheet ? 140 : passport ? 388 : agendaPage2 ? 200 : agenda ? 440 : w3c ? 190 : 250, w9 ? 98 : centred ? 205 : factsheetBody ? 37 : factsheet ? 296 : passport ? 525 : agendaPage2 ? 67 : agenda ? 100 : w3c ? 90 : 70), dpr = devicePixelRatio;
        const left = Math.round(a.x*dpr), top = Math.round(a.y*dpr);
        const width = Math.round((b.x-a.x)*dpr), height = Math.round((b.y-a.y)*dpr);
        if (left < 0 || top < 0 || width < 1 || height < 1 || left+width > canvas.width || top+height > canvas.height) throw new Error(`text pixel sample is off screen: ${JSON.stringify({left,top,width,height,canvasWidth:canvas.width,canvasHeight:canvas.height})}`);
        const data = context.getImageData(left, top, width, height).data;
        if (!data.some((value, index) => index % 4 === 0 && value < 100)) throw new Error("text pixel sample contains no ink");
        return data;
      };
      if (wrapped) check("the journal retains the exact source space", host.edits()!.state.text_edits?.[0]?.original === original + " ");
      if (page === 1) {
        check("the edit belongs to the second page", host.edits()!.state.text_edits?.[0]?.page === 1);
        check("editing page two preserves page one before saving", (await read(0)) === untouched);
      }
      // The wide gap separates two geometric columns in this untagged fixture.
      // Check the same reading order before/after undo, with fresh edited text.
      const selectedContains = (text: string) => wideSpacing
        ? host.viewer()!.selectedText.trim() === `${text.split(" ")[0]} SYNTHETIC SECONDFIRST`
        : host.viewer()!.selectedText.includes(text);
      const editedPixels = await pixels();
      host.viewer()!.selectPage();
      if (!await settle(() => selectedContains(replacement), SETTLE_MS)) throw new Error(`selection does not contain the replacement: ${JSON.stringify(host.viewer()!.selectedText)}`);
      check("selection reads the unsaved replacement", !host.viewer()!.selectedText.includes(original));
      if (passport) {
        const selected = host.viewer()!.selectedText;
        for (let turn = 0; turn < 4; turn++) {
          const expectedRotation = (host.viewer()!.rotation + 1) % 4;
          host.run("view.rotateClockwise"); await host.idle();
          if (host.viewer()!.rotation !== expectedRotation) throw new Error("the requested view rotation did not apply");
          host.viewer()!.selectPage();
          if (!await settle(() => host.viewer()!.selectedText === selected, SETTLE_MS)) throw new Error("rotating the view changed mixed-direction selection order");
        }
        check("mixed-direction selection survives every view turn", true);
      }
      const edited = await read();
      check("unsaved extraction sees replacement and preserves adjacent text", edited.includes(replacement) && !edited.includes(original) && edited.includes(w9 ? "For guidance" : centred ? "Public Comment" : factsheet ? "Consumer" : listChild ? "SYNTHETIC FIRST" : passport ? "Your passport" : agendaPage2 ? "Parish Council" : agenda ? "PARISH COUNCIL" : w3c ? "Dummy PDF fi" : "SYNTHETIC SECOND"));
      const matches = await call("search_page", { doc: host.edits()!.doc, page: filePage(page), query: replacement, options: { matchCase: true, wholeWord: false, regex: false } });
      check("unsaved search finds the replacement", matches.matches.length === 1);
      host.run("edit.undo"); await host.idle();
      check("undo restores source text", (await read()).includes(original) && !host.edits()!.state.dirty);
      const originalPixels = await pixels();
      check("undo repaints the original text on screen", originalPixels.length === editedPixels.length && originalPixels.some((value, index) => value !== editedPixels[index]));
      check("undo clears the stale selection", !host.viewer()!.selectedText);
      host.viewer()!.selectPage();
      if (!await settle(() => selectedContains(original), SETTLE_MS)) throw new Error("selection did not return to source text after undo");
      host.run("edit.redo"); await host.idle();
      check("redo restores edited text", (await read()).includes(replacement));
      const redoPixels = await pixels();
      check("redo restores exactly the edited pixels", redoPixels.length === editedPixels.length && redoPixels.every((value, index) => value === editedPixels[index]));
      await start();
      if (w9 || centred) {
        // Where the editor puts the replacement's target, against where the
        // source's was (`hit`, measured above at the same scroll and zoom). A
        // left-aligned run keeps its left edge and a centred one its middle.
        const now = target()!.getBoundingClientRect();
        const middle = (box: DOMRect) => (box.left + box.right) / 2;
        if (w9) check("the left-aligned replacement keeps its left edge", Math.abs(now.left - hit.left) < 1.5);
        // The box is the one the editor opened, as wide as the source run,
        // so with a shorter text it stays where it was: text in the middle.
        else check("the centred replacement's box keeps the line's middle",
          Math.abs(middle(now) - middle(hit)) < 1.5 && now.width > hit.width - 2);
      }
      field()!.value = overflow;
      document.querySelector<HTMLButtonElement>(".text-edit-apply")!.click();
      let refused = false; try { await host.idle(); } catch { refused = true; }
      check("an overflowing draft is refused without changing the journal", refused && host.edits()!.state.text_edits?.[0]?.replacement === replacement);
      // And refused for the room, not by some other guard. Without this the
      // check above is satisfied by a missing glyph or a character bound, which
      // is how two of these drafts could stop overflowing without anything
      // going red: they were still refused, just not by the box.
      check("the overflowing draft is refused for the room on the line",
        status().includes("no room for more text on this line"));
      document.querySelector<HTMLElement>(".text-edit-popup")!.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }));
      await host.idle();
      check("cancelling a refused draft returns focus to its text target", document.activeElement === target());
      if (overhang) {
        await start(); field()!.value = "ÄÖÜ äöü ß"; field()!.dispatchEvent(new Event("input", { bubbles: true }));
        document.querySelector<HTMLButtonElement>(".text-edit-apply")!.click();
        let refusedInk = ""; try { await host.idle(); } catch (error) { refusedInk = String(error); }
        // The leading A overhangs its origin. Every edit has carried the editor's
        // layout since 26.9.9, and the layout insets such a line by its overhang
        // (0.0176 pt here) so its ink starts at the box's edge. The refusal this
        // once expected, "replacement ink would exceed the original text bounds",
        // is the byte-patch writer's, which the application no longer sends.
        check("a shorter draft whose ink overhangs the left edge is inset into its box", refusedInk === "" && host.edits()!.state.text_edits?.[0]?.replacement === "ÄÖÜ äöü ß");
        document.querySelector<HTMLElement>(".text-edit-popup")!.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }));
        await host.idle();
        host.run("edit.undo"); await host.idle();
        check("undo returns the line to the previous replacement", host.edits()!.state.text_edits?.[0]?.replacement === replacement && (await read()).includes(replacement));
      }
      host.run("file.save"); await host.idle();
      if (!await settle(() => !host.edits()?.state.dirty, SETTLE_MS)) throw new Error("text save did not finish");
      check("saved and reopened text matches the unsaved revision", (await read()).includes(replacement));
      if (page === 1) check("saving page two preserves page one", (await read(0)) === untouched);
      await host.activate(otherTab.id); await host.idle();
      check("saving did not change the other document", (await read()).includes(original) && !host.edits()!.state.dirty);
      break;
    }
    case "signatures": await signatureCheck(host, expected, report); break;
    case "sign": await signingCheck(host, expected, report); break;
    case "recognise": await recogniseCheck(host, expected, report); break;
    case "protect": await protectCheck(host, expected, report); break;
    case "add-text": await addTextCheck(host, expected, report); break;
    case "pictures": await picturesCheck(host, expected, report); break;
    case "compress": await compressCheck(host, expected, report); break;
    case "fields": await fieldCheck(host, expected, report); break;
    case "fields-turned": await turnedFieldCheck(host, expected, report); break;
    case "screenshots": await screenshotCheck(host, expected, report); break;
    case "screen": await screenCheck(host, expected, report); break;
    case "closing": await closingCheck(host, expected, report); break;
    case "fit": await fitCheck(host, expected, report); break;
    case "disk-change": await diskChangeCheck(host, expected, report); break;
    case "forms-mixed":
    case "forms": {
      const check = (name: string, ok: boolean) => report.check(name, ok, "form workflow");
      const [first, second] = expected.split("|");
      if (!first || !second) throw new Error("two disposable form paths required");
      await host.open(first);
      const a = host.tabs()[0];
      if (!a) throw new Error("first document did not open");
      const field = () => document.querySelector<HTMLInputElement>('.form-fields input[type="text"]');
      if (!await settle(() => !!field(), SETTLE_MS)) throw new Error("form controls did not mount");
      host.run("edit.fillForm");
      check("the palette focuses a form field", document.activeElement === field());
      field()!.value = "Grüße";
      // Switching while typing must flush to A before B becomes active.
      await host.open(second);
      const b = host.tabs().find((tab) => tab.id !== a.id)!;
      check("the second document has no form edits", (host.edits()?.state.forms?.length ?? 0) === 0);
      await host.activate(a.id);
      if (!await settle(() => field()?.value === "Grüße", SETTLE_MS)) throw new Error("the typed answer was lost on tab switch");
      check("the answer belongs to the original tab", host.edits()?.state.forms?.[0]?.value === "Grüße");
      host.run("edit.undo"); await host.idle();
      check("undo restores the file's answer", field()?.value === "OLD");
      host.run("edit.redo"); await host.idle();
      check("redo restores the typed answer", field()?.value === "Grüße");
      const checkbox = document.querySelector<HTMLInputElement>('.form-fields input[type="checkbox"]')!;
      checkbox.click(); await host.idle();
      check("a checkbox records a boolean answer", host.edits()?.state.forms?.some((f) => f.value === true) === true);
      field()!.focus();
      field()!.dispatchEvent(new KeyboardEvent("keydown", { key: "Tab", bubbles: true, cancelable: true }));
      check("Tab reaches the next field", document.activeElement === checkbox);
      const combo = () => document.querySelector<HTMLSelectElement>('.form-fields select:not([multiple])');
      const list = () => document.querySelector<HTMLSelectElement>('.form-fields select[multiple]');
      const radios = () => [...document.querySelectorAll<HTMLInputElement>('.form-fields input[type="radio"]')];
      const single = () => document.querySelector<HTMLSelectElement>('.form-fields select[size]:not([multiple])');
      const custom = () => document.querySelector<HTMLInputElement>('.form-fields input[data-editable-choice]');
      const sourceForm = await call("document_form", { doc: a.id });
      const mixed = phase === "forms-mixed" || sourceForm.widgets.some((widget) => widget.control.kind === "choice");
      if (mixed) {
        const hasControls = radios().length === 2 && !!combo() && !!list() && !!single() && !!custom();
        check("mixed controls were discovered", hasControls);
        if (!hasControls) break;
        radios()[1]!.click(); await host.idle();
        check("choosing a radio clears its sibling", radios()[1]!.checked && !radios()[0]!.checked);
        host.run("edit.undo"); await host.idle();
        check("undo restores the radio group", radios()[0]!.checked && !radios()[1]!.checked);
        host.run("edit.redo"); await host.idle();
        check("redo restores the radio choice", radios()[1]!.checked && !radios()[0]!.checked);
        combo()!.value = "1"; combo()!.dispatchEvent(new Event("change")); await host.idle();
        check("dropdown uses the display label", combo()!.selectedOptions[0]?.textContent === "Second label");
        for (const option of list()!.options) option.selected = option.value === "0" || option.value === "2";
        list()!.dispatchEvent(new Event("change")); await host.idle();
        check("a list journals multiple selected indices", host.edits()?.state.forms?.some((f) => Array.isArray(f.value) && f.value.join(",") === "0,2") === true);
        single()!.value = "2"; single()!.dispatchEvent(new Event("change")); await host.idle();
        check("a single-selection list selects one item", single()!.selectedOptions.length === 1 && single()!.value === "2");
        custom()!.value = "Custom answer"; custom()!.dispatchEvent(new Event("change")); await host.idle();
        check("an editable dropdown accepts custom text", host.edits()?.state.forms?.some((f) => f.value === "Custom answer") === true);
        host.run("edit.undo"); await host.idle();
        check("undo restores an editable dropdown option", custom()?.value === "Alpha");
        host.run("edit.redo"); await host.idle();
        check("redo restores custom dropdown text", custom()?.value === "Custom answer");
        await host.activate(b.id); await host.activate(a.id);
        if (!await settle(() => !!combo() && !!list() && radios().length === 2, SETTLE_MS)) throw new Error("mixed controls did not remount");
        check("choice answers survive tab switching", combo()?.value === "1" && list()?.selectedOptions.length === 2 && radios()[1]?.checked === true);
      }
      host.run("file.save");
      check("saving freezes form edits", field()?.readOnly === true && document.querySelector<HTMLInputElement>('.form-fields input[type="checkbox"]')?.disabled === true);
      await host.idle();
      if (!await settle(() => field()?.value === "Grüße", SETTLE_MS)) throw new Error(`the saved field did not reopen: ${document.querySelector(".error")?.textContent ?? "no error shown"}`);
      check("save resets the journal", host.edits()?.state.dirty === false);
      check("saved controls are editable again", field()?.readOnly === false);
      const form = await call("document_form", { doc: host.edits()!.doc });
      check("both shared widgets reopen with the saved answer", form.widgets.filter((w) => w.value === "Grüße").length === 2);
      check("the checkbox reopens checked", form.widgets.some((w) => w.value === true));
      if (mixed) {
        check("saved dropdown preserves the second duplicate export", combo()?.value === "1");
        check("saved list preserves both selections", [...list()!.selectedOptions].map((o) => o.value).join(",") === "0,2");
        check("saved radio group has exactly one selected button", radios()[1]?.checked === true && radios()[0]?.checked === false);
        check("saved choices remain choice fields", form.widgets.filter((w) => w.control.kind === "choice").length === 4);
        check("single-list and custom dropdown answers reopen", single()?.value === "2" && custom()?.value === "Custom answer");
      }
      const current = host.edits()!;
      await host.activate(b.id);
      check("saving did not change the other tab", (host.edits()?.state.forms?.length ?? 0) === 0 && host.edits()?.state.dirty === false);
      const untouched = await call("document_form", { doc: b.id });
      check("the other file retains its original answer", untouched.widgets.some((w) => w.value === "OLD"));
      await host.activate(current.doc);
      if (!await settle(() => !!field(), SETTLE_MS)) throw new Error("form controls did not remount");
      field()!.value = ""; field()!.dispatchEvent(new Event("blur")); await host.idle();
      check("clearing is an edit, not an absent value", host.edits()?.state.forms?.some((f) => f.value === "") === true);
      host.run("edit.undo"); await host.idle();
      check("undo restores a cleared field", field()?.value === "Grüße");
      field()!.value = "x".repeat(21);
      await host.activate(b.id);
      check("an invalid draft blocks tab switching", host.edits()?.doc === current.doc && field()?.value === "x".repeat(21));
      field()!.value = "Grüße";
      await host.activate(b.id);
      check("correcting a draft permits switching again", host.edits()?.doc === b.id);
      if (!await settle(() => !!field(), SETTLE_MS)) throw new Error("the clean form did not mount");
      const saveKey = () => field()!.dispatchEvent(new KeyboardEvent("keydown", {
        key: "s", metaKey: isMac(), ctrlKey: !isMac(), bubbles: true, cancelable: true,
      }));
      field()!.focus();
      const saveButton = () => document.querySelector<HTMLButtonElement>('header button[aria-label="Save"]');
      check("the untouched form has Save disabled", saveButton()?.disabled === true);
      saveKey();
      await host.idle();
      check("Save on an untouched form keeps its handle", host.edits()?.doc === b.id);
      field()!.value = "First answer";
      field()!.dispatchEvent(new Event("input", { bubbles: true }));
      check("typing the first answer enables the Save toolbar button",
        await settle(() => saveButton()?.disabled === false, SETTLE_MS));
      check("the first answer is still focused and has not reached the journal",
        document.activeElement === field() && host.edits()?.dirty === false);
      saveKey();
      await host.idle();
      const reopened = host.edits()!;
      const written = await call("document_form", { doc: reopened.doc });
      check("Save from the first field writes its answer and reopens a clean file",
        reopened.doc !== b.id && !reopened.dirty && written.widgets.some((w) => w.value === "First answer"));
      break;
    }
    case "tabs": {
      const check = (name: string, ok: boolean) => report.check(name, ok,
        `${host.tabs().length} tabs, active ${basename(host.path())}`);
      const [first, second, alias, extra, fourth] = expected.split("|");
      if (!first || !second || !alias || !extra || !fourth || first === second) throw new Error("two distinct fixtures and an alias required");
      report.emit("[tabs] opening the first fixture");
      await host.open(first);
      const a = host.tabs()[0];
      if (!a || !host.viewer()) throw new Error("first document did not open");
      report.emit("[tabs] editing the first tab");
      host.viewer()!.setZoomFixed(1.25);
      host.run("edit.rotatePageClockwise");
      if (!await settle(() => host.edits()?.state.dirty === true, SETTLE_MS))
        throw new Error("rotation did not reach the document");
      host.run("edit.addComment");
      document.querySelector(".surface")?.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
      if (!await settle(() => (host.viewer()?.markOpen ?? -1) >= 0, SETTLE_MS))
        throw new Error("note did not open");
      const note = host.viewer()!.markNoteField;
      note.value = "Synthetic tab note";
      note.dispatchEvent(new Event("input", { bubbles: true }));
      report.emit("[tabs] opening the second fixture");
      await host.open(second);
      const b = host.tabs().find((tab) => tab.id !== a.id);
      check("both documents retain a tab", host.tabs().length === 2 && !!b);
      check("the second tab has no inherited edits", host.edits()?.state.dirty === false && host.edits()?.state.marks.length === 0);
      if (!b) return;
      const background = document.getElementById(`document-tab-${a.id}`);
      background?.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: 30, clientY: 80 }));
      const tabActions = Array.from(document.querySelectorAll<HTMLElement>('.context-menu [role="menuitem"]'));
      // Four since 26.9.18 added *Close all tabs* after the separator; this
      // phase was not run again until the 26.9.21 release, which found it red.
      // Five since 26.10.2 added *Copy file name* below the path. Eight since
      // the three moves joined it with the two sides, declared with them. Ten
      // since 7.4 (2026-10-15) added the close entries that close something:
      // the clicked tab is the first of two, so *Close other tabs* and *to the
      // right* are there and *to the left* is not. Found red on the first
      // Windows run after 7.4, 2026-10-16; this phase had not run since.
      // The reveal entry is named per platform, spelled here rather than read
      // from `revealTitle`; Linux's "Show in Folder" was missing from this
      // check until its first Linux run, 2026-10-18.
      const wanted = ["Copy file path", "Copy file name", "Move to start", "Move to end", "Move to right side",
        "Close", "Close other tabs", "Close tabs to the right", "Close all tabs"];
      report.check("tab menu offers reveal, copy path, copy name, the three moves, and the closes that close something",
        tabActions.length === 1 + wanted.length &&
        tabActions[0]?.textContent === (isMac() ? "Show in Finder" : isLinux() ? "Show in Folder" : "Show in Explorer") &&
        wanted.every((text, at) => tabActions[at + 1]?.textContent === text),
        tabActions.map((item) => item.textContent).join(" | "));
      check("right-clicking a background tab keeps the active document", host.edits()?.doc === b.id);
      check("the header does not repeat the document filename", !document.querySelector("header .title"));
      let copiedPath = "";
      // eslint-disable-next-line @typescript-eslint/unbound-method -- saved to be put back on the same object
      const clipboardWrite = navigator.clipboard.writeText;
      try {
        navigator.clipboard.writeText = async (value) => { copiedPath = value; };
        tabActions[1]?.click();
        await pause(50);
        check("copy path uses the clicked background tab", copiedPath === first && host.edits()?.doc === b.id);
        // The menu closed on that click, so the name entry needs it opened again.
        background?.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: 30, clientY: 80 }));
        document.querySelectorAll<HTMLElement>('.context-menu [role="menuitem"]')[2]?.click();
        await pause(50);
        check("copy name copies the clicked tab's file name alone",
          copiedPath === name(first) && copiedPath !== first && host.edits()?.doc === b.id);
      } finally { navigator.clipboard.writeText = clipboardWrite; }
      const commands = [...document.querySelectorAll("button")].find(b => b.textContent === "Commands");
      const paletteInput = document.querySelector<HTMLInputElement>(".tpdf-palette input");
      if (!commands || !paletteInput) throw new Error("palette controls missing");
      const enter = () => paletteInput.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
      const askExtract = () => {
        commands.click();
        paletteInput.value = "Extract pages...";
        paletteInput.dispatchEvent(new Event("input", { bubbles: true }));
        enter();
        if (!paletteInput.getAttribute("aria-label")?.startsWith("Extract pages:")) throw new Error("no extract question");
        paletteInput.value = "1";
        paletteInput.dispatchEvent(new Event("input", { bubbles: true }));
      };
      askExtract();
      const button = document.getElementById(`document-tab-${a.id}`);
      button?.click();
      if (!await settle(() => host.path() === first && !!host.viewer(), SETTLE_MS))
        throw new Error("clicking the first tab did not activate it");
      await pause(200);
      const priorPanels = host.saveSuggestions().length;
      host.answerSave("");
      paletteInput.focus();
      enter();
      await host.idle();
      check("a range entered on the previous tab never reaches the extract writer",
        host.saveSuggestions().length === priorPanels);
      askExtract();
      host.answerSave("");
      enter();
      await host.idle();
      check("answering Extract on its original tab reaches the save dialog",
        host.saveSuggestions().length === priorPanels + 1);
      check("switching keeps the original backend handle", host.edits()?.doc === a.id);
      check("switching keeps page edits", host.edits()?.state.pages[0]?.turns === 1);
      check("switching commits the open note to its own tab", host.edits()?.state.marks[0]?.note === "Synthetic tab note");
      check("switching restores fixed zoom", Math.abs((host.viewer()?.currentZoom ?? 0) - 1.25) < 0.001 && host.viewer()?.fitMode === "none");
      await host.open(first);
      check("opening an existing path reuses its tab", host.tabs().length === 2 && host.edits()?.doc === a.id);
      await host.open(alias);
      check("opening a filesystem alias keeps the edited tab and its handle",
        host.tabs().length === 2 && host.edits()?.doc === a.id && host.edits()?.state.pages[0]?.turns === 1);
      await host.open(`${first}.missing`);
      check("a failed open leaves both tabs and the active document intact", host.tabs().length === 2 && host.edits()?.doc === a.id && host.hasViewer());
      await host.apply((edits) => edits.mark("textbox", edits.state.pages[0]!.id, [50, 100, 220, 140], [], "Original text"));
      const mark = host.edits()?.state.marks.find((item) => item.kind === "textbox");
      if (!mark) throw new Error("the text box is missing");
      const shown = host.viewer()!;
      shown.showMark(mark.id);
      const field = shown.markNoteField;
      const unsupported = "Coefficient α";
      field.value = unsupported;
      field.dispatchEvent(new Event("input", { bubbles: true }));
      host.run("file.save");
      await host.idle();
      const refused = document.querySelector('[data-testid="problem"]')?.textContent ?? "";
      check("Save reports the character the text box cannot draw", refused.includes("Helvetica"));
      check("a refused note stops Save with its words still editable",
        host.edits()?.doc === a.id && shown.markOpen === mark.id && field.value === unsupported && !field.readOnly);
      check("the refused save left the source bytes alone",
        await call("document_differs", { doc: a.id, path: first }) === false);
      const corrected = "Corrected tab note";
      field.value = corrected;
      field.dispatchEvent(new Event("input", { bubbles: true }));
      host.run("view.showMarks");
      const row = document.querySelector<HTMLElement>(`[role="listbox"][aria-label="Marks"] [data-id="${mark.id}"]`);
      if (!row) throw new Error("the textbox row is missing");
      row.dispatchEvent(new PointerEvent("pointerdown", { button: 0, bubbles: true, cancelable: true }));
      check("reselecting the same mark keeps its correction", field.value === corrected);
      host.run("file.save");
      await host.idle();
      check("saving replaces only the active handle", host.tabs().length === 2 && host.tabs()[0]?.path === first && host.tabs()[1]?.id === b.id && host.edits()?.doc !== a.id);
      check("saving resets the active journal", host.edits()?.state.dirty === false);
      const comments = await call("document_comments", { doc: host.edits()!.doc });
      check("correcting the refused note saves its new words", comments.items.some((entry) => entry.body === corrected));
      await host.activate(b.id);
      check("saving leaves the other tab usable", host.path() === second && host.edits()?.doc === b.id && host.hasViewer());
      const saved = host.tabs().find((tab) => tab.path === first);
      if (!saved) throw new Error("saved tab disappeared");
      document.getElementById(`document-tab-${saved.id}`)?.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: 30, clientY: 80 }));
      Array.from(document.querySelectorAll<HTMLElement>('.context-menu [role="menuitem"]')).find((item) => item.textContent === "Close")?.click();
      if (!await settle(() => host.tabs().length === 1, SETTLE_MS)) throw new Error("tab menu did not close the background tab");
      await host.idle();
      check("closing a background tab keeps the active document", host.tabs().length === 1 && host.edits()?.doc === b.id);
      let released = false;
      try { await call("edit_state", { doc: saved.id }); } catch { released = true; }
      check("closing releases the backend edit model", released);
      await host.close(b.id);
      check("closing the last tab leaves an empty window", host.tabs().length === 0 && !host.hasViewer() && host.path() === "");
      await host.open(second);
      check("opening after the last close still works", host.tabs().length === 1 && host.hasViewer());
      check("only one sidebar is mounted", sidebars() === 1);
      await checkReplyCut(host);
      await host.open(extra);
      await host.open(fourth);
      await host.open(second);
      await checkSplitDrafts(host, first);
      break;
    }
    case "compare": {
      // *Compare with*, driven through the palette's command with the partner
      // named as a reader types it, and read off both viewers and both
      // sidebars: what is under test is the join in `App.svelte` between the
      // comparison, the two documents and the panes. The two fixtures differ
      // in their words; which words is `compare.rs`'s, tested there and
      // through `tpdf compare`.
      const [older, newer, scan] = expected.split("|");
      if (!older || !newer || !scan) throw new Error("two fixture paths and a scan required");
      const { split, check, settled } = sideProbe(host);
      const rowsIn = () => Array.from(document.querySelectorAll<HTMLElement>(
        '[data-sidebar-panel="changes"] button[data-index]'));
      const said = () => Array.from(document.querySelectorAll<HTMLElement>(
        '[data-sidebar-panel="changes"] [role="status"]')).map((status) => status.textContent ?? "").join(" | ");

      report.emit("[compare] opening two documents");
      await host.open(older); await host.open(newer);
      const [a, b] = host.tabs();
      if (!a || !b) throw new Error("the two documents did not open");
      await host.activate(a.id); await host.idle();
      check("the older document is the one the reader is in", host.edits()?.doc === a.id);

      report.emit("[compare] comparing with the other by name");
      host.run("file.compareWith", name(newer).replace(/\.pdf$/, ""));
      await settled("the comparison", () => split() && host.viewer()?.differenceMarks != null &&
        host.beside()?.differenceMarks != null);
      const left = host.viewer()!.differenceMarks!, right = host.beside()!.differenceMarks!;
      check("the two documents are side by side, the older still in front", split() && host.edits()?.doc === a.id);
      check("the older side is painted as removed and the newer as added",
        left.side === "removed" && right.side === "added");
      check("both sides have words painted", left.spans.length > 0 && right.spans.length > 0);
      check("both sides are on the first change", left.current === 0 && right.current === 0);
      const panels = Array.from(document.querySelectorAll('[data-sidebar-panel="changes"]'));
      const identities = panels.map((panel) => Array.from(panel.querySelectorAll<HTMLElement>("button[data-index]"),
        (row) => [row.dataset.index, row.textContent]));
      const rows = rowsIn().length;
      check("both sidebars list the changes, the same rows on each", identities.length === 2 &&
        (identities[0]?.length ?? 0) > 0 && JSON.stringify(identities[0]) === JSON.stringify(identities[1]));
      report.check("the list says only the words were compared",
        said().includes("Only the words were compared."), said().slice(0, 300));

      report.emit("[compare] stepping to the next change");
      host.run("nav.nextChange");
      await settled("the step", () => host.viewer()?.differenceMarks?.current === 1);
      check("next change moves both sides", host.beside()?.differenceMarks?.current === 1);
      host.run("nav.previousChange");
      await settled("the step back", () => host.viewer()?.differenceMarks?.current === 0);

      // Exercise native page recognition on the macOS fixture. The comparison
      // reads temporary words from this viewer and loses them when it unmounts.
      if (isMac()) {
        const compareAgain = async () => {
          host.run("file.compareWith", name(newer).replace(/\.pdf$/, ""));
          await settled("the refreshed comparison", () => host.viewer()?.differenceMarks != null &&
            host.beside()?.differenceMarks != null);
        };
        host.run("file.recognisePage");
        // The first recognition a new build asks for compiles Vision's models,
        // and `compare` is the first window check that asks.
        await settled("page recognition", () => host.viewer()?.hasRecognisedText === true, VERDICT_MS);
        check("recognising a page invalidates both sides", host.viewer()?.differenceMarks === null &&
          host.beside()?.differenceMarks === null && said().includes("has changed since it was compared"));
        document.querySelector<HTMLButtonElement>('[data-testid="problem-dismiss"]')?.click();
        await compareAgain();
        await host.open(scan); await host.open(older); await host.idle();
        check("losing the recognised text invalidates the refreshed comparison",
          host.viewer()?.hasRecognisedText === false && host.viewer()?.differenceMarks === null &&
          host.beside()?.differenceMarks === null && said().includes("has changed since it was compared"));
        await compareAgain();
      }

      report.emit("[compare] editing the older document");
      host.run("edit.rotatePageClockwise");
      await settled("the rotation", () => host.edits()?.state.dirty === true);
      check("an edit takes the paint off both sides",
        host.viewer()?.differenceMarks === null && host.beside()?.differenceMarks === null);
      report.check("and the list says it is out of date",
        said().includes("has changed since it was compared"), said().slice(0, 300));
      check("the rows stay", rowsIn().length === rows);

      report.emit("[compare] closing the newer document");
      await host.close(b.id); await host.idle();
      check("closing one ends the comparison in the other", rowsIn().length === 0 &&
        host.viewer()?.differenceMarks === null);

      // A picture of a page and no text: `refusal` in `comparison.ts` turns it
      // away, and what is under test is that `App.svelte` asks it and says its
      // answer before any comparison is drawn.
      report.emit("[compare] comparing with a scan");
      const shown = () => document.querySelector('[data-testid="problem"]')?.textContent ?? "";
      await host.open(scan); await host.idle();
      await host.activate(a.id); await host.idle();
      report.check("the message area is clear before comparing with the scan", shown() === "", shown().slice(0, 120));
      host.run("file.compareWith", name(scan).replace(/\.pdf$/, ""));
      const refused = await settle(() => shown().includes("none of its pages has text"), SETTLE_MS);
      report.check("a document with no text on any page is refused, named, with the reason",
        refused && shown().includes(name(scan)), shown().slice(0, 200));
      check("and nothing is compared: no rows, no paint on either side", rowsIn().length === 0 &&
        host.viewer()?.differenceMarks == null && host.beside()?.differenceMarks == null);
      break;
    }
    case "sides": {
      // Two documents side by side, driven through the commands, a tab's own
      // menu and a press in a page area. Every check reads the window or the
      // handles the application itself uses: what is under test is the join in
      // `App.svelte` between the pane model, the stage and the two viewers.
      const [first, second, third] = expected.split("|");
      if (!first || !second || !third) throw new Error("three fixture paths required");
      const { rows, frontOf, focusedSide, split, mountedAreas, shownSidebars, check, settled, pressIn } =
        sideProbe(host);

      report.emit("[sides] opening three documents");
      await host.open(first); await host.open(second); await host.open(third);
      const [a, b, c] = host.tabs();
      if (!a || !b || !c || !host.viewer()) throw new Error("the three documents did not open");
      check("one side before anything is moved", !split() && mountedAreas() === 1 && sidebars() === 1);

      report.emit("[sides] moving the tab in front to the right");
      host.run("view.moveToOtherSide");
      await settled("the split", () => split() && mountedAreas() === 2 && host.edits()?.doc === c.id);
      check("moving a tab to the right shows two documents", mountedAreas() === 2 && sidebars() === 2);
      check("each side lists its own tabs",
        rows("left").join() === [a.id, b.id].join() && rows("right").join() === [c.id].join());
      check("the side it left shows its neighbour", frontOf("left") === b.id && frontOf("right") === c.id);
      check("the reader is in the moved document", focusedSide() === "right" && host.edits()?.doc === c.id);
      check("one sidebar is shown, the focused document's", shownSidebars() <= 1);
      const rightViewer = host.viewer();

      // Focus and Paste in the same event turn, while Copy is waiting for
      // the source document's page scale.
      const page = host.edits()!.state.pages[0]!.id;
      const note = "cross-tab copy check";
      await host.apply(edits => edits.mark("square", page, [20, 30, 60, 70], [], note));
      const original = host.edits()!.state.marks.find(mark => mark.note === note)!;
      rightViewer!.pick([original.id]);
      host.run("edit.copyMark");
      host.run("view.focusOtherSide");
      host.run("edit.pasteMark");
      await settled("the cross-tab paste", () => host.edits()?.state.marks.some(mark => mark.note === note) === true);
      check("a mark copied before switching tabs is pasted into the destination document",
        host.edits()?.doc === b.id && host.edits()?.state.marks.some(mark => mark.note === note) === true);
      host.run("edit.undo");
      await settled("the pasted mark is undone", () => host.edits()?.state.dirty === false);
      host.run("view.focusOtherSide");
      host.run("edit.undo");
      await settled("the original mark is undone", () => host.edits()?.state.dirty === false);

      report.emit("[sides] inverting the page colours");
      // The colours are the window's, and each viewer holds its own copy of
      // them: set on the focused one alone, the other side stayed as it was.
      const plain = host.viewer()!.inverted;
      host.run("view.invertPages");
      await host.idle();
      check("inverting the page colours inverts both sides",
        host.viewer()?.inverted === !plain && host.beside()?.inverted === !plain);
      host.run("view.invertPages");
      await host.idle();
      check("and both sides go back together",
        host.viewer()?.inverted === plain && host.beside()?.inverted === plain);

      report.emit("[sides] editing on the right, then pressing in the left");
      host.run("edit.rotatePageClockwise");
      await settled("the rotation", () => host.edits()?.state.dirty === true);
      host.viewer()!.goToPage(2);
      await settled("the jump", () => host.status()?.page === 3);
      pressIn("left");
      // The variables change in the press itself; the row of tabs that says
      // which side the reader is in is drawn after it.
      const atOnce = host.edits()?.doc;
      await host.idle();
      check("the press itself changes the document, before anything is drawn", atOnce === b.id);
      check("a press in a side makes it the one the commands act on",
        focusedSide() === "left" && host.edits()?.doc === b.id && host.viewer() !== rightViewer);
      check("the other document's edit is not this one's", host.edits()?.state.dirty === false);
      // The right document keeps drawing while the reader is on the left. Its
      // frames must land in its own status and not in the header's.
      await pause(400);
      check("the header reads the focused document's page", host.status()?.page === 1);
      host.run("edit.rotatePageCounterClockwise");
      await settled("the second rotation", () => host.edits()?.state.dirty === true);

      host.run("view.focusOtherSide");
      await host.idle();
      check("Go to other side returns to the right document",
        focusedSide() === "right" && host.edits()?.doc === c.id && host.viewer() === rightViewer);
      check("each document kept its own place and its own edit",
        host.status()?.page === 3 && host.edits()?.state.dirty === true);

      report.emit("[sides] scrolling the two sides together");
      // The right document is at page 3 and the left at page 1: two pages apart.
      const line = (viewer: Viewer | null) => {
        const at = viewer?.reading;
        return at ? at.page + at.fraction : NaN;
      };
      const apart = () => line(host.viewer()) - line(host.beside());
      const near = (got: number, want: number) => Math.abs(got - want) < 0.02;
      const lockButton = () => document.querySelector<HTMLElement>('[data-testid="sync-scroll"]');
      host.run("view.syncScrolling");
      await host.idle();
      check("the lock is shown on the divider", lockButton()?.getAttribute("aria-pressed") === "true");
      const held = apart();
      host.viewer()!.goToPage(5);
      await settled("the led jump", () => host.status()?.page === 6);
      check("the other side follows, as far behind as it was",
        near(held, 2) && near(apart(), held) && near(line(host.beside()), 3));
      pressIn("left");
      await host.idle();
      host.viewer()!.goToPage(1);
      await settled("the jump on the left", () => host.status()?.page === 2);
      check("either side leads", near(line(host.beside()), 3) && near(apart(), -held));

      // Led from the side the reader is not in, as a wheel turned over it
      // does. The focused document follows inside the other one's frame and
      // reports its new page from in there, while the variables are lent to
      // the document that led. The header has to take that report: dropped,
      // it is not sent again, and the header keeps the page the reader left.
      host.beside()!.goToPage(5);
      await settled("the jump led from the other side", () => near(line(host.viewer()), 3));
      await pause(150);
      check("the reader stays in their side when the other one leads", focusedSide() === "left");
      check("the header reads the focused document's page after the other side led",
        host.status()?.page === 4);
      host.beside()!.goToPage(3);
      await settled("the way back led from the other side", () => near(line(host.viewer()), 1));
      await pause(150);
      check("and reads it again on the way back", host.status()?.page === 2);

      // A wheel turned with Alt held moves its own side and nothing else.
      const stayed = line(host.beside());
      document.querySelector(`.pane[data-side="left"] .surface`)?.dispatchEvent(
        new WheelEvent("wheel", { deltaY: 400, altKey: true, bubbles: true, cancelable: true }));
      // The wheel moves this side at once and the frame that would move the
      // other one comes after, so that frame is waited for: read before it,
      // the other side has not moved under any rule.
      await settled("the scroll alone", () => line(host.viewer()) > 1.05);
      await pause(150);
      check("Alt scrolls one side alone", near(line(host.beside()), stayed));
      const reset = apart();
      await pause(400);
      host.viewer()!.goToPage(3);
      await settled("the jump after it", () => host.status()?.page === 4);
      check("and the new distance is the one kept",
        !near(reset, -held) && near(line(host.beside()), 3 - reset));

      const zoomBefore = { here: host.viewer()!.currentZoom, there: host.beside()!.currentZoom };
      host.viewer()!.setZoomFixed(zoomBefore.here * 1.25);
      await settled("the zoom across", () => near(host.beside()!.currentZoom / zoomBefore.there, 1.25));
      check("a zoom step on one side is made on the other, and they stay in step",
        near(host.beside()!.currentZoom / zoomBefore.there, 1.25) && near(apart(), reset));

      host.viewer()!.goToEnd();
      // The other side is moved in this side's next frame, which is not yet.
      await settled("the end", () => line(host.beside()) > 700);
      const atEnd = line(host.beside());
      host.viewer()!.goToPage(3);
      await settled("the way back", () => host.status()?.page === 4);
      check("a document held at its end is back in step when the other returns",
        atEnd > 700 && near(line(host.beside()), 3 - reset));

      host.run("view.syncScrolling");
      await host.idle();
      const left = line(host.beside());
      host.viewer()!.goToPage(9);
      await settled("the jump with the lock off", () => host.status()?.page === 10);
      check("with the lock off each side scrolls alone",
        lockButton()?.getAttribute("aria-pressed") === "false" && near(line(host.beside()), left));
      // The right document goes back to where the checks below expect it.
      host.viewer()!.goToPage(0);
      host.run("view.focusOtherSide");
      await host.idle();

      report.emit("[sides] switching sides");
      host.run("view.switchSides");
      await host.idle();
      check("switching sides moves the tabs across",
        rows("left").join() === [c.id].join() && rows("right").join() === [a.id, b.id].join());
      check("and rebuilds neither viewer, with the reader in the same document",
        host.viewer() === rightViewer && host.edits()?.doc === c.id && focusedSide() === "left" && mountedAreas() === 2);

      report.emit("[sides] bringing a background tab forward on the other side");
      await host.activate(a.id);
      check("a tab shown from the other side's row puts the reader there",
        focusedSide() === "right" && host.edits()?.doc === a.id && frontOf("right") === a.id && frontOf("left") === c.id);
      check("the tab it replaced kept its edit", host.tabs().find((tab) => tab.id === b.id)?.dirty === true);

      report.emit("[sides] closing a side's last tab");
      // Its edit is undone first: closing a document with unsaved work asks in
      // a native dialog, which nothing here can answer.
      host.run("view.focusOtherSide");
      host.run("edit.undo");
      await settled("the undo", () => host.edits()?.doc === c.id && host.edits()?.state.dirty === false);
      host.run("view.focusOtherSide");
      await host.close(c.id);
      await settled("the end of the split", () => !split());
      check("closing a side's last tab ends the split",
        mountedAreas() === 1 && sidebars() === 1 && host.tabs().length === 2);
      check("the reader is in the document that was beside it", host.edits()?.doc === a.id && host.hasViewer());

      report.emit("[sides] asking for a partner by name");
      host.run("view.sideBySide", "second");
      await settled("the second split", () => split() && mountedAreas() === 2 && host.edits()?.doc === b.id);
      check("Show side by side with... puts the named document beside this one",
        frontOf("left") === a.id && frontOf("right") === b.id && focusedSide() === "right");
      check("the named document came back with its edit", host.edits()?.state.dirty === true);

      report.emit("[sides] moving the tab back from its own menu");
      document.getElementById(`document-tab-${b.id}`)?.dispatchEvent(
        new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: 30, clientY: 80 }));
      const items = Array.from(document.querySelectorAll<HTMLElement>('.context-menu [role="menuitem"]'));
      check("a tab's menu names the side it would move to",
        items.some((item) => item.textContent?.trim() === "Move to left side") &&
        items.some((item) => item.textContent?.trim() === "Move to start") &&
        items.some((item) => item.textContent?.trim() === "Move to end"));
      items.find((item) => item.textContent?.trim() === "Move to left side")?.click();
      await settled("the move back", () => !split() && host.edits()?.doc === b.id);
      check("moving the right side's only tab back ends the split",
        mountedAreas() === 1 && sidebars() === 1 && host.tabs().length === 2);

      report.emit("[sides] closing every tab from a split");
      host.run("edit.undo");
      await settled("the second undo", () => host.edits()?.state.dirty === false);

      report.emit("[sides] dragging a tab onto a side");
      // Pointer events at the tab and then at the window, which is where the
      // application follows a drag. `nearly` is a move too short to be one.
      const dropMark = () =>
        document.querySelector<HTMLElement>('[data-testid="drop-side"]')?.dataset.side ?? "none";
      const pagesBox = () => document.querySelector<HTMLElement>(".panes")!.getBoundingClientRect();
      const over = (share: number) => {
        const box = pagesBox();
        return { clientX: box.left + box.width * share, clientY: box.top + box.height / 2 };
      };
      const carry = async (id: number, to: { clientX: number; clientY: number }, end: "drop" | "escape") => {
        const tab = document.getElementById(`document-tab-${id}`);
        if (!tab) throw new Error(`no tab ${id} to drag`);
        const box = tab.getBoundingClientRect();
        const from = { clientX: box.left + box.width / 2, clientY: box.top + box.height / 2 };
        // Deliver the focus transfer a real mouse press causes after pointerdown.
        document.querySelector<HTMLButtonElement>(`button[role="tab"]:not([id="${tab.id}"])`)?.focus();
        tab.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true, button: 0, ...from }));
        tab.focus();
        window.dispatchEvent(new PointerEvent("pointermove", { ...from, clientX: from.clientX + 3 }));
        await pause(50);
        const nearly = dropMark();
        window.dispatchEvent(new PointerEvent("pointermove", to));
        await pause(50);
        const shown = dropMark();
        if (end === "escape") {
          window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }));
        }
        window.dispatchEvent(new PointerEvent("pointerup", to));
        await pause(50);
        await host.idle();
        return { nearly, shown, after: dropMark() };
      };
      const sides = () => `${rows("left").join(",")}|${rows("right").join(",")}|${focusedSide()}|${host.edits()?.doc ?? -1}`;

      let carried = await carry(a.id, over(0.75), "drop");
      await settled("the dragged split", () => split() && mountedAreas() === 2 && host.edits()?.doc === a.id);
      check("a tab pressed is not dragged before it has travelled", carried.nearly === "none");
      check("a tab carried over the right half is shown where it would land",
        carried.shown === "right" && carried.after === "none");
      check("a tab dropped on the right half is shown beside the others",
        sides() === `${b.id}|${a.id}|right|${a.id}`);

      carried = await carry(a.id, over(0.75), "drop");
      check("a tab let go over its own side stays there",
        carried.shown === "none" && sides() === `${b.id}|${a.id}|right|${a.id}`);
      carried = await carry(a.id, over(0.25), "escape");
      check("Esc ends a drag and nothing is dropped",
        carried.shown === "left" && carried.after === "none" && sides() === `${b.id}|${a.id}|right|${a.id}`);
      const above = { clientX: over(0.25).clientX, clientY: pagesBox().top - 300 };
      carried = await carry(a.id, above, "drop");
      check("a tab let go outside the pages is not dropped",
        carried.shown === "none" && sides() === `${b.id}|${a.id}|right|${a.id}`);

      carried = await carry(a.id, over(0.25), "drop");
      await settled("the split ended by a drag", () => !split() && host.edits()?.doc === a.id);
      check("the right side's only tab dragged to the left ends the split",
        carried.shown === "left" && mountedAreas() === 1 && sidebars() === 1);

      carried = await carry(b.id, over(0.25), "drop");
      await settled("the split from the left half", () => split() && mountedAreas() === 2 && host.edits()?.doc === b.id);
      check("a tab dropped on the left half takes the left and the others the right",
        carried.shown === "left" && sides() === `${b.id}|${a.id}|left|${b.id}`);
      host.run("view.moveToOtherSide");
      await settled("the end of the dragged split", () => !split() && host.edits()?.doc === b.id);
      host.run("view.moveToOtherSide");
      await settled("the third split", () => split() && mountedAreas() === 2);
      host.run("file.closeAll");
      await settled("the empty window", () => host.tabs().length === 0);
      check("closing every tab from a split leaves an empty window",
        host.tabs().length === 0 && !host.hasViewer() && sidebars() === 0 && !split() && host.path() === "");
      break;
    }
    case "views": {
      // One document on both sides: two tabs, two viewers, one handle and one
      // edit model. What is under test is that an edit made in either view is
      // drawn in the other, that closing a view closes no document, and that a
      // save leaves both views on the file as it is afterwards.
      const [first, second] = expected.split("|");
      if (!first || !second) throw new Error("two fixture paths required");
      const { rows, frontOf, focusedSide, split, mountedAreas, check, settled, pressIn } = sideProbe(host);
      const drawnBeside = () => host.beside()?.pageOrder.length ?? -1;
      const drawnHere = () => host.viewer()?.pageOrder.length ?? -1;
      const labelOf = (id: number) =>
        document.querySelector(`#document-tab-${id} .tab-name`)?.textContent?.trim() ?? "";
      // Whether the backend has let go of a handle, asked until it has: the
      // release is issued after the tab has left the row.
      const released = async (doc: number) => {
        const deadline = performance.now() + SETTLE_MS;
        for (;;) {
          try { await call("edit_state", { doc }); } catch { return true; }
          if (performance.now() > deadline) return false;
          await pause(50);
        }
      };

      report.emit("[views] opening two documents");
      await host.open(second); await host.open(first);
      const [b, a] = host.tabs();
      if (!a || !b || !host.viewer()) throw new Error("the two documents did not open");
      const pages = host.edits()?.state.pages.length ?? 0;
      if (pages < 4) throw new Error("the fixture needs four pages or more");
      host.viewer()!.goToPage(2);
      await settled("the jump", () => host.status()?.page === 3);

      report.emit("[views] showing the document on both sides");
      host.run("view.bothSides");
      await settled("the second view", () => split() && mountedAreas() === 2 && host.tabs().length === 3);
      const twin = host.tabs().find((tab) => tab.path === first && tab.id !== a.id);
      if (!twin) throw new Error("the document has no second tab");
      check("a document shown on both sides has a tab on each",
        rows("left").join() === [b.id, a.id].join() && rows("right").join() === [twin.id].join() &&
        host.tabs().map((tab) => tab.id).join() === [b.id, a.id, twin.id].join());
      check("the reader is in the new view", focusedSide() === "right" && frontOf("right") === twin.id);
      check("both views are of one document, on one handle",
        host.edits()?.doc === a.id && host.beside() !== null && host.beside() !== host.viewer());
      // Its first frame is what says where it is, and that comes after the mount.
      await settle(() => host.status()?.page === 3, SETTLE_MS);
      check("the new view starts on the page the first was on",
        host.status()?.page === 3 && (host.beside()?.position.page ?? -1) === 2);
      check("both tabs carry the file's name and not its path",
        labelOf(a.id) !== "" && labelOf(a.id) === labelOf(twin.id) && !/[\\/]/.test(labelOf(a.id)));
      check("the other document's tab is as it was", labelOf(b.id) !== labelOf(a.id) && host.tabs()[0]?.id === b.id);

      report.emit("[views] editing in one view");
      const firstPage = host.edits()?.state.pages[0]?.id ?? -1;
      // Park the view reading page C, then remove A through its twin.
      await host.activate(b.id);
      await host.activate(twin.id);
      await host.apply((edits) => edits.delete(firstPage));
      await host.activate(a.id);
      await settled("the hidden view remounts on C", () => host.status()?.page === 2);
      check("the remounted view follows its original page", host.viewer()?.position.page === 1);
      host.run("edit.undo");
      await settled("the original pages return", () => drawnHere() === pages && drawnBeside() === pages);
      await host.activate(twin.id);
      await host.apply((edits) => edits.delete(firstPage));
      await settled("the deletion", () => drawnHere() === pages - 1);
      check("an edit made in one view is drawn in the other", drawnBeside() === pages - 1);
      check("both tabs say the document has unsaved work",
        host.tabs().filter((tab) => tab.path === first).every((tab) => tab.dirty === true) &&
        host.tabs().find((tab) => tab.id === b.id)?.dirty === false);
      pressIn("left");
      await host.idle();
      check("the first view is on the same edit model", focusedSide() === "left" && host.edits()?.state.dirty === true);
      host.run("edit.undo");
      await settled("the undo", () => drawnHere() === pages);
      check("an undo in the first view is drawn in the second", drawnBeside() === pages);

      report.emit("[views] closing one view of an edited document");
      await host.apply((edits) => edits.delete(firstPage));
      await settled("the second deletion", () => drawnHere() === pages - 1 && drawnBeside() === pages - 1);
      // No dialog: a native one would stop the phase here, since nothing can
      // answer it, and the document's unsaved work is not being discarded.
      await host.close(twin.id);
      await settled("the end of the split", () => !split() && host.tabs().length === 2);
      check("closing one view leaves the document open with its unsaved work",
        host.edits()?.doc === a.id && host.edits()?.state.dirty === true && host.hasViewer() &&
        drawnHere() === pages - 1 && mountedAreas() === 1);
      let held = true;
      try { await call("edit_state", { doc: a.id }); } catch { held = false; }
      check("and the backend still holds it", held);

      report.emit("[views] saving with two views open");
      host.run("view.bothSides");
      await settled("the second view again", () => split() && mountedAreas() === 2 && host.tabs().length === 3);
      const again = host.tabs().find((tab) => tab.path === first && tab.id !== a.id);
      if (!again) throw new Error("the document has no second tab");
      check("a second view asked for again is a new tab on the same document",
        again.id !== twin.id && host.edits()?.doc === a.id && drawnHere() === pages - 1);
      const measuredPage = host.edits()!.state.pages[0]!.id;
      const measures = host.beside()!.measurements;
      const line = measures.add(measuredPage, { x: 0, y: 0 }, { x: 10, y: 0 });
      check("the other view has a calibrated line before saving",
        measures.setScale(line, { value: 2, unit: "mm", decimals: 1 }) && measures.scaled(measuredPage));
      host.run("view.focusOtherSide");
      await settled("left view before typing", () => focusedSide() === "left");
      await host.apply((edits) => edits.mark("textbox", measuredPage, [50, 100, 220, 140], [], "Original"));
      const mark = host.edits()!.state.marks.at(-1)!;
      host.viewer()!.showMark(mark.id);
      const draft = host.viewer()!.markNoteField;
      draft.value = "Twin α";
      draft.dispatchEvent(new Event("input", { bubbles: true }));
      host.run("view.focusOtherSide");
      await settled("right view before saving", () => focusedSide() === "right");
      host.run("file.save");
      await host.idle();
      check("Save considers a refused draft in the other view of the same PDF",
        host.edits()?.doc === a.id && host.edits()?.dirty === true && draft.isConnected && draft.value === "Twin α"
        && document.querySelector('[data-testid="problem"]')?.textContent?.includes("Helvetica") === true);
      host.run("view.focusOtherSide");
      await settled("left view for correction", () => focusedSide() === "left");
      draft.value = "Corrected twin";
      draft.dispatchEvent(new Event("input", { bubbles: true }));
      host.run("view.focusOtherSide");
      await settled("right view for save", () => focusedSide() === "right");
      host.run("file.save");
      await host.idle();
      await settled("the save", () => host.edits()?.state.dirty === false && mountedAreas() === 2 &&
        host.edits()?.doc !== a.id && drawnBeside() === pages - 1);
      const saved = host.edits()?.doc ?? -1;
      check("a save leaves both views mounted, on the file as it is now",
        split() && host.tabs().length === 3 && drawnHere() === pages - 1 && drawnBeside() === pages - 1 &&
        host.tabs().filter((tab) => tab.path === first).every((tab) => tab.dirty === false));
      check("both viewers start the new model without lines or calibration",
        [host.viewer(), host.beside()].every((v) => v && v.measurements.count === 0 && !v.measurements.scaled(measuredPage)));
      check("the reader is still in the view they saved from", focusedSide() === "right");
      check("the handle from before the save is released", await released(a.id));
      host.run("view.focusOtherSide");
      await host.idle();
      check("the other view is on the new handle too", host.edits()?.doc === saved && focusedSide() === "left");
      await host.apply((edits) => edits.rotate(host.edits()?.state.pages[0]?.id ?? -1, 1));
      await settled("the edit after the save", () => host.edits()?.state.dirty === true);
      check("an edit after the save reaches both tabs",
        host.tabs().filter((tab) => tab.path === first).every((tab) => tab.dirty === true));
      // The save before was made from the second view. This one is made
      // from the first, whose tab is the one named by the old handle.
      host.run("file.save");
      await host.idle();
      await settled("the save from the first view", () => host.edits()?.state.dirty === false &&
        mountedAreas() === 2 && host.edits()?.doc !== saved && drawnBeside() === pages - 1);
      const resaved = host.edits()?.doc ?? -1;
      check("a save from the first view leaves both views mounted too",
        split() && host.tabs().length === 3 && focusedSide() === "left" && drawnHere() === pages - 1 &&
        host.tabs().filter((tab) => tab.path === first).every((tab) => tab.dirty === false));
      check("and releases the handle it replaced", await released(saved));
      pressIn("right");
      await host.idle();
      check("the second view is on the handle of the second save",
        host.edits()?.doc === resaved && focusedSide() === "right");

      report.emit("[views] a reload that fails after its document was torn down");
      // The reader is in the second view. The reload gets a new handle, tears
      // both views down and fails before the handle has a tab: the first view
      // went down for a handle that never arrived and is dropped, and the tab
      // the reader was in is mounted again on the handle it had.
      const keptView = frontOf("right");
      const frameless = failNextFrameWait();
      host.run("file.reload");
      await settled("the failed reload", () => frameless.fired() && split() && mountedAreas() === 2 &&
        host.hasViewer() && host.tabs().length === 2);
      check("a reload that fails after the teardown leaves the document on the handle it had",
        host.edits()?.doc === resaved && focusedSide() === "right" && frontOf("right") === keptView);
      check("and the row holds the tabs that are left and no other",
        host.tabs().map((tab) => tab.id).join() === [b.id, keptView].join() &&
        rows("left").join() === [b.id].join() && rows("right").join() === [keptView].join());
      // Mounting the tab again puts back the message that tab kept, which was
      // none, over the reason the reload left in the variables it failed in.
      const shownProblem = () =>
        document.querySelector('[data-testid="problem"]')?.textContent ?? "";
      check("and the reader is told why, in the document that is shown",
        shownProblem().includes("no frame for this open"));

      report.emit("[views] the copy chord with a message selected and the keyboard on the page");
      // The one moment this phase has a message and a document on screen at
      // once. The web view's selection is the document's wherever the keyboard
      // is, so the chord on the page has to say which of the two it is for.
      const message = document.querySelector<HTMLElement>('[data-testid="problem"] .error');
      const page = document.querySelector<HTMLElement>(".pane.focused .surface");
      if (!message || !page) throw new Error("no message and page to copy from");
      const selectMessage = () => {
        document.getSelection()?.selectAllChildren(message);
        if (document.getSelection()?.type !== "Range") throw new Error("the message could not be selected");
      };
      const copyChord = () => page.dispatchEvent(new KeyboardEvent("keydown", {
        key: "c", code: "KeyC", metaKey: isMac(), ctrlKey: !isMac(), bubbles: true, cancelable: true,
      }));
      const copied: string[] = [];
      // eslint-disable-next-line @typescript-eslint/unbound-method -- saved to be put back on the same object
      const clipboardWrite = navigator.clipboard.writeText;
      try {
        navigator.clipboard.writeText = async (value) => { copied.push(value); };
        host.viewer()!.clearSelection();
        page.focus();
        selectMessage();
        copyChord();
        await settle(() => copied.length === 1, SETTLE_MS);
        report.check("a selected message is copied with the keyboard on a page that has nothing selected",
          copied.length === 1 && (copied[0] ?? "").includes("no frame for this open"), JSON.stringify(copied));

        host.viewer()!.selectPage();
        if (!await settle(() => host.viewer()!.selectedText.trim() !== "", SETTLE_MS))
          throw new Error("the page was not selected");
        const words = host.viewer()!.selectedText;
        // Still selected: nothing about selecting the page touches the web
        // view's selection, which is the state under test.
        const stale = document.getSelection()?.type === "Range";
        copyChord();
        await settle(() => copied.length === 2, SETTLE_MS);
        report.check("a page's selection is copied over a message left selected",
          stale && copied.length === 2 && copied[1] === words && !(copied[1] ?? "").includes("no frame for this open"),
          `message still selected ${stale}, ${copied.length} copies, the last ${JSON.stringify((copied[1] ?? "").slice(0, 60))}`);
      } finally { navigator.clipboard.writeText = clipboardWrite; }
      selectMessage();
      pressIn("right");
      await host.idle();
      report.check("a press on the page ends a selection of interface text",
        document.getSelection()?.type !== "Range", `the selection is a ${document.getSelection()?.type ?? "nothing"}`);

      host.viewer()!.goToPage(1);
      await settled("the jump after the failed reload", () => host.status()?.page === 2);
      check("and the window still moves the document it kept", host.status()?.page === 2);

      report.emit("[views] closing every tab with a document shown twice");
      host.run("file.closeAll");
      await settled("the empty window", () => host.tabs().length === 0);
      check("closing every tab leaves an empty window",
        !host.hasViewer() && sidebars() === 0 && !split() && host.path() === "");
      check("and the document shown twice is released once and for good", await released(resaved));

      report.emit("[views] a reload that fails once its new handle has the tab");
      // The document alone in the window, on both sides. This time the open
      // fails while its viewer is built: the new handle has taken the tab over
      // and the old one is released, so no view has a document left and the
      // row has to be drawn after the last of them has gone. Drawn before the
      // second view went, it kept that tab over an empty window.
      await host.open(first);
      host.run("view.bothSides");
      await settled("the document alone on both sides", () => split() && mountedAreas() === 2 &&
        host.tabs().length === 2);
      const before = host.edits()?.doc ?? -1;
      const unbuilt = failNextViewer();
      host.run("file.reload");
      if (!await settle(() => unbuilt.fired() && !host.hasViewer() && host.path() === "", SETTLE_MS))
        throw new Error("the reload did not fail while its viewer was built");
      await host.idle();
      check("a reload that fails with its document on both sides leaves no tab of it in the row",
        host.tabs().length === 0 && rows("left").length === 0 && rows("right").length === 0 && !split());
      check("the reader is told why",
        (document.querySelector('[data-testid="problem"]')?.textContent ?? "").includes("no canvas for this viewer"));
      check("and the handle the document had is released", await released(before));
      await host.open(first);
      check("the window opens a document again after it",
        host.tabs().length === 1 && host.hasViewer() && host.path() === first && sidebars() === 1);
      break;
    }
    case "answers": {
      // What a document is asked once its first screen is up, read off the
      // window: the outline in the sidebar, the comments in their panel and
      // the links the viewer holds. `first` is a document with an outline and
      // `other` one with comments and a link; `testdata/outline-simple.pdf`
      // and `testdata/comments.pdf` are the pair in the tree, and
      // `tabs_check.py --phase answers --other <pdf>` supplies them.
      //
      // Each count is held against what the backend answers for the same
      // handle, through the translation the window puts it through, and has
      // to be more than none: a panel with nothing in it agrees with a reply
      // that never arrived.
      const [first, other] = expected.split("|");
      if (!first || !other) throw new Error("a document with an outline and one with comments are required");
      const outlineRows = () => Array.from(document.querySelectorAll<HTMLElement>(
        `.${SIDEBAR_CLASS} [role="tree"] [role="treeitem"][aria-level="1"]`));
      const commentRows = () => document.querySelectorAll('[data-sidebar-panel="comments"] [role="option"]').length;

      report.emit("[answers] opening the document with an outline");
      await host.open(first); await host.idle();
      const a = host.tabs()[0];
      if (!a || !host.viewer()) throw new Error("the first document did not open");
      const outline = await call("document_outline", { doc: host.edits()!.doc });
      const top = outline.items[0]?.title ?? "";
      const entries = await settle(() => outlineRows().length > 0, SETTLE_MS);
      report.check("a document opened with an outline has its entries in the sidebar",
        entries && outline.items.length > 0 && outlineRows().length === outline.items.length,
        JSON.stringify({ shown: outlineRows().length, answered: outline.items.length }));
      report.check("and the first of them carries its title",
        top !== "" && (outlineRows()[0]?.textContent ?? "").includes(top),
        JSON.stringify({ shown: (outlineRows()[0]?.textContent ?? "").slice(0, 40), answered: top.slice(0, 40) }));

      report.emit("[answers] opening the document with comments and a link");
      await host.open(other); await host.idle();
      const model = host.edits();
      if (!model || host.tabs().length !== 2) throw new Error("the second document did not open");
      const comments = await call("document_comments", { doc: model.doc });
      const links = await call("document_links", { doc: model.doc });
      const listed = rowsOf(commentsIn(comments.items, model.map)).length;
      const followed = allLinksIn(links.items, new Map(), model.map).length;
      const noted = await settle(() => commentRows() > 0, SETTLE_MS);
      report.check("a document opened with comments has them in the sidebar",
        noted && listed > 0 && commentRows() === listed,
        JSON.stringify({ shown: commentRows(), answered: listed }));
      const linked = await settle(() => (host.viewer()?.linkCount ?? 0) > 0, SETTLE_MS);
      report.check("and the viewer holds its links",
        linked && followed > 0 && host.viewer()?.linkCount === followed,
        JSON.stringify({ held: host.viewer()?.linkCount ?? -1, answered: followed }));

      const comment = comments.items.find(item => item.object && !item.hidden && !item.body_clipped
        && item.body && item.reply_to === null && !comments.items.some(reply => reply.reply_to === item.id));
      if (!comment?.object) throw new Error("the comment fixture needs a standalone editable note");
      const object = comment.object;
      const page = model.map.idOf(comment.page)!;
      const viewer = host.viewer()!;
      const row = () => document.querySelector<HTMLElement>(
        `[data-sidebar-panel="comments"] [data-id="${comment.id}"] [data-part="body"]`);
      const checkBody = (label: string, expectedBody: string) => {
        viewer.showComment(comment.id, false);
        report.check(label, viewer.commentText.includes(expectedBody) && row()?.textContent === expectedBody.replace(/\s+/g, " ").trim(),
          JSON.stringify({ popup: viewer.commentText, row: row()?.textContent }));
      };
      const replacement = "Revised saved comment";
      await host.apply(edit => edit.rewrite(object, page, replacement));
      checkBody("an edited file note reaches the popup and the sidebar", replacement);
      await host.apply(edit => edit.discard(object, page));
      viewer.showComment(comment.id, false);
      report.check("deleting the file note removes both targets", !row() && viewer.commentOpen === -1,
        JSON.stringify({ row: row()?.textContent, open: viewer.commentOpen }));
      await host.apply(edit => edit.undo());
      checkBody("undoing deletion restores the edited note on both surfaces", replacement);
      await host.apply(edit => edit.undo());
      checkBody("undoing the edit restores the original note on both surfaces", comment.body);
      await host.apply(edit => edit.redo());
      checkBody("redoing the edit refreshes both surfaces", replacement);

      report.emit("[answers] returning to the first tab");
      // The answers are not kept with the tab. They are asked again by the
      // viewer a tab comes back in, because the panel they fill went with the
      // last one.
      await host.activate(a.id); await host.idle();
      const again = await settle(() => outlineRows().length > 0, SETTLE_MS);
      report.check("a tab returned to has its outline again",
        again && outlineRows().length === outline.items.length && host.path() === first,
        String(outlineRows().length));
      const own = allLinksIn((await call("document_links", { doc: a.id })).items, new Map(), host.edits()!.map).length;
      // The two documents have to differ in how many links they have, or the
      // other one's list left in the viewer would pass for this one's.
      report.check("and its own links, which are not the other document's",
        own !== followed && await settle(() => host.viewer()?.linkCount === own, SETTLE_MS),
        JSON.stringify({ held: host.viewer()?.linkCount ?? -1, own, other: followed }));
      break;
    }
    case "form-beside": {
      // A form on the side the reader is not in. Its controls are placed, and
      // what one of them says is shown, as the form's own document: both are
      // reached from that document's frames and from a control's own
      // handlers, and the variables are the other document's then.
      //
      // Two copies of a form with at least two controls let Tab move focus
      // and scroll a field into view in the other document.
      const [first, second] = expected.split("|");
      if (!first || !second) throw new Error("two disposable form paths required");
      const { focusedSide, split, mountedAreas, settled, pressIn } = sideProbe(host);
      const check = (name: string, ok: boolean, detail: unknown = "form beside") =>
        report.check(name, ok, typeof detail === "string" ? detail : JSON.stringify(detail));
      type Control = HTMLInputElement | HTMLSelectElement | HTMLTextAreaElement;
      const controlsIn = (side: "left" | "right") => Array.from(document.querySelectorAll<Control>(
        `.pane[data-side="${side}"] .form-fields input, .pane[data-side="${side}"] .form-fields select, ` +
        `.pane[data-side="${side}"] .form-fields textarea`));
      const shownIn = (side: "left" | "right") =>
        controlsIn(side).filter((control) => control.style.display !== "none").length;
      const problem = () => document.querySelector('[data-testid="problem"]')?.textContent?.trim() ?? "";

      report.emit("[form-beside] two forms side by side, the reader on the right");
      await host.open(first); await host.open(second);
      const [a, b] = host.tabs();
      if (!a || !b || !host.viewer()) throw new Error("the two forms did not open");
      host.run("view.moveToOtherSide");
      await settled("the split", () => split() && mountedAreas() === 2 && focusedSide() === "right");
      if (!await settle(() => shownIn("left") > 0 && shownIn("right") > 0, SETTLE_MS))
        throw new Error("the form controls did not mount on both sides");
      const form = await call("document_form", { doc: a.id });
      const field = controlsIn("left").find((control) =>
        control instanceof HTMLInputElement && control.type === "text") as HTMLInputElement | undefined;
      const widget = form.widgets.find((entry) => fieldKey(entry.object) === field?.dataset.field);
      const leftViewer = host.beside();
      if (!field || !widget || !leftViewer) throw new Error("the form on the left has no text field to follow");
      // Where the layer put the control, and where its viewer says the field
      // is now. The second is asked at the moment of the check, so the two
      // agree only when the layer was laid out after the last move.
      const placedAt = () => parseFloat(field.style.top);
      const fieldAt = () => leftViewer.formAnchor(widget)?.top ?? NaN;
      const inPlace = () => field.style.display !== "none" && Math.abs(placedAt() - fieldAt()) < 1;

      report.emit("[form-beside] the reader's own fields being changed, the other side scrolled");
      const leftVisibility = controlsIn("left").map((control) => control.style.display);
      host.run("edit.formEditOn");
      await settled("the reader's fields in change", () => shownIn("right") === 0);
      check("changing the reader's own fields leaves the other form's controls where they were",
        controlsIn("left").length === leftVisibility.length &&
          controlsIn("left").every((control, i) => control.style.display === leftVisibility[i]) && inPlace(),
        { shown: shownIn("left"), of: controlsIn("left").length });
      // Room to scroll in whatever the window's size is, with the field near
      // the top of the view, and then a wheel over the side the reader is not
      // in, which moves it and takes them nowhere. Up when there is anything
      // above, which keeps the field on screen.
      leftViewer.setZoomFixed(leftViewer.currentZoom * 2);
      leftViewer.showForm(widget);
      if (!await settle(() => leftViewer.idle && inPlace(), SETTLE_MS)) throw new Error("the zoomed form did not settle");
      const startedAt = placedAt();
      const turn = leftViewer.offset > 80 ? -60 : 60;
      document.querySelector(`.pane[data-side="left"] .surface`)?.dispatchEvent(
        new WheelEvent("wheel", { deltaY: turn, bubbles: true, cancelable: true }));
      const moved = await settle(() => Math.abs(placedAt() - startedAt) > 20 && inPlace(), SETTLE_MS);
      check("a control on the side the reader is not in follows its page when that side is scrolled",
        moved, { started: startedAt, placed: placedAt(), field: fieldAt() });
      check("and the reader stays where they were", focusedSide() === "right" && host.edits()?.doc === b.id);

      if (controlsIn("left").length < 2) throw new Error("Tab needs two form controls");
      // Tab in a control lays the layer out from the control's own handler,
      // before the keyboard arrives in the next one. Read at once: placed by
      // the focused document, whose fields are being changed, every control
      // here was hidden, and the next one could not take the keyboard.
      field.dispatchEvent(new KeyboardEvent("keydown", { key: "Tab", bubbles: true, cancelable: true }));
      const next = controlsIn("left").find((control) => control === document.activeElement);
      const box = next?.getBoundingClientRect();
      const layer = next?.closest(".form-fields")?.getBoundingClientRect();
      check("Tab in the other side's form leaves its controls in place",
        next !== field && !!box && !!layer && box.height > 0 && box.bottom > layer.top &&
          box.top < layer.bottom && host.edits()?.doc === a.id,
        { shown: shownIn("left"), of: controlsIn("left").length, focused: next?.dataset.field });
      // Tab can scroll the original field offscreen and moves focus before
      // Svelte paints the focused pane. Return to the right document before
      // asking it to leave field-editing mode.
      pressIn("right");
      await settled("focus back on the right", () => focusedSide() === "right" && host.edits()?.doc === b.id);
      host.run("edit.formEditOff");
      await settled("the reader's fields back", () => shownIn("right") > 0);

      report.emit("[form-beside] a control on the left refusing its answer");
      // Not typed and not pressed, either of which would take the reader to
      // the left: the control is given an answer it refuses and told it lost
      // the keyboard, which is when it says so.
      const quiet = problem();
      const was = field.value;
      field.value = `${was} \u20ac`;
      field.dispatchEvent(new Event("blur"));
      await pause(100);
      check("what a form says is not shown over the other document",
        focusedSide() === "right" && problem() === quiet, problem().slice(0, 80));
      pressIn("left");
      if (!await settle(() => focusedSide() === "left", SETTLE_MS)) throw new Error("the press did not reach the left side");
      const said = await settle(() => problem() !== "" && problem() !== quiet, SETTLE_MS);
      check("and is shown in its own document", said && host.edits()?.doc === a.id, problem().slice(0, 80));
      // The answer it had, so that nothing is left waiting to be corrected.
      field.value = was;
      field.dispatchEvent(new Event("blur"));
      await host.idle();
      check("the form is left as it was opened", host.edits()?.state.dirty === false && field.value === was,
        field.value.slice(0, 40));
      break;
    }
    case "opened": {
      const [want, page, fit, marked] = placed(expected);
      const opened = await settle(() => host.path() !== "", SETTLE_MS);
      report.check(
        "a document opened without anyone asking for one",
        opened,
        opened ? name(host.path()) : "nothing opened",
      );
      if (!opened) return;
      report.check(
        "it is the document that was handed over",
        host.path() === want,
        `${name(host.path())} vs ${name(want)}`,
      );
      await placeChecks(report, host, page, fit, marked);
      break;
    }

    case "printed": {
      // `outline-labels.pdf` prints i, ii, 1-4, App-A, App-B on its eight
      // pages. The page counter shows the printed number after the position
      // where they differ (`pagelabels.ts`), and the labels arrive with the
      // outline after first paint, so this waits for them rather than reading
      // the counter once.
      const opened = await settle(() => host.path() === expected, SETTLE_MS);
      report.check("the labelled document opened", opened, opened ? name(host.path()) : "nothing opened");
      if (!opened) return;
      const counter = () =>
        document.querySelector('.navigation button[title="Go to page"]')?.textContent?.replace(/\s+/g, " ").trim() ?? "";
      const first = await settle(() => counter() === "1 / 8 (i)", SETTLE_MS);
      report.check("the counter shows the first page's printed number", first, counter());
      host.viewer()?.goToPage(2);
      const third = await settle(() => counter() === "3 / 8 (1)", SETTLE_MS);
      report.check("and the third page's, which is printed 1", third, counter());
      host.viewer()?.goToPage(6);
      const appendix = await settle(() => counter() === "7 / 8 (App-A)", SETTLE_MS);
      report.check("and the appendix's, with its prefix", appendix, counter());
      break;
    }

    case "arrives": {
      const [want, page, fit, marked] = placed(expected);
      // The control, and it is the whole reason this mode is separate from
      // `opened`. Without it, "a document arrived" is satisfied by one that was
      // handed over at launch --- which is what every other phase produces, so
      // the mistake is not hypothetical.
      await pause(QUIET_MS);
      const quiet = host.path() === "";
      report.check(
        "nothing is open before one is handed over",
        quiet,
        quiet ? "empty, as a fresh launch should be" : `already showing ${name(host.path())}`,
      );
      if (!quiet) return;

      const arrived = await settle(() => host.path() !== "", ARRIVAL_MS);
      report.check(
        "a document handed to the running app opens",
        arrived,
        arrived ? name(host.path()) : "nothing ever arrived",
      );
      if (!arrived) return;
      report.check(
        "it is the document that was handed over",
        host.path() === want,
        `${name(host.path())} vs ${name(want)}`,
      );
      await placeChecks(report, host, page, fit, marked);
      break;
    }

    // Two opens issued without waiting for the first, which is what a reader
    // produces by double-clicking a second file --- or by pressing Cmd-O twice.
    //
    // What it asserts is that `openPath`'s queue held, and the failure it is
    // named for was real: the two bodies interleaved, each read the *other's*
    // freshly-set document id as the outgoing one and released the file the
    // other was about to mount, and the second `new Viewer` overwrote the first
    // without destroying it --- two viewers with live listeners on one element,
    // and two sidebars, because `Sidebar` appends. Counting sidebars is what
    // makes one arm of that observable; the viewer leak has no DOM footprint,
    // an overwritten `Viewer` being a live object with no element of its own.
    //
    // **This is a smoke check, not a gate, and the difference was measured.**
    // With `openPath` mutated to call the body directly, this reports the
    // defect in roughly two runs out of three: which of the two opens lands
    // last is a race between two `invoke` round trips, and the run where the
    // right one happens to win looks exactly like a correct build. Three things
    // that ought to have fixed that did not. Repeating the round five times
    // inside one launch made it *worse* (one run in four), because only the
    // first round is cold --- the rest run against warmed workers and an
    // already-open document, and land in the same order every time. Pairing a
    // slow document with a fast one did not help, nor did a 336 MB one: the
    // ordering is decided by IPC scheduling and not by what either open costs.
    // The deterministic half of this property lives in `serial.test.ts`, which
    // is where a change to the queue itself will go red; what only this can
    // say is that `App.svelte` still routes opens through it.
    //
    // The second sidebar was never observed under that mutation --- the leak
    // needs both teardowns to fall between the two mounts, a narrower window
    // still. Kept because it names the failure that actually shipped, and
    // recorded here as unproven rather than left looking load-bearing.
    case "race": {
      const bar = expected.indexOf("|");
      const first = bar < 0 ? expected : expected.slice(0, bar);
      const second = bar < 0 ? "" : expected.slice(bar + 1);

      // Without this the round assertion cannot fail: "the second document won"
      // is satisfied by the first one when they are the same file.
      report.check(
        "the two documents are distinguishable",
        first !== "" && second !== "" && first !== second,
        `${name(first)} then ${name(second)}`,
      );
      if (first === second || second === "") return;

      // The state the assertions below must not already be in. A phase that
      // found a document open and one sidebar mounted would pass every check
      // that follows without either open having done anything.
      await pause(QUIET_MS);
      const before = sidebars();
      const empty = host.path() === "" && before === 0;
      report.check(
        "nothing is open before the two opens are issued",
        empty,
        empty ? "empty, as a fresh launch should be" : `${name(host.path())}, ${before} sidebars`,
      );
      if (!empty) return;

      // One round, and only one: this is the only cold one, and rounds after it
      // measured strictly worse than nothing (see above). The repetition that
      // does buy something is separate launches, which is the driver's job.
      //
      // Deliberately not awaited in turn: issuing both before either resolves is
      // the whole condition being tested.
      const a = host.open(first);
      const b = host.open(second);
      await Promise.allSettled([a, b]);
      // A sidebar is mounted behind a `requestAnimationFrame`, so settling the
      // promises is not the same as the DOM having caught up --- and one short
      // is exactly the count a passing run has.
      await pause(SETTLE_MS_AFTER_RACE);

      report.check(
        "the document that opened last is the one showing",
        host.path() === second,
        `${name(host.path())} vs ${name(second)}`,
      );
      const mounted = sidebars();
      report.check(
        "no second sidebar was left behind",
        mounted === 1,
        `${mounted} in the document`,
      );
      report.check(
        "the reader is left with a viewer",
        host.hasViewer(),
        host.hasViewer() ? "mounted" : "no viewer",
      );
      break;
    }

    default:
      report.check("the phase is one this check knows", false, `unknown phase ${phase.slice(0, 20)}`);
  }
}
