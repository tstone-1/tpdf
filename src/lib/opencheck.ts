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
 * The launch modes are listed here. The other phases exercise the open window.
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

import { call } from "./ipc";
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
import { name, report, SETTLE_MS, sidebars } from "./opencheck/common";
import {
  tabsCheck,
  tabsPositionCheck,
  tabsRotationCheck,
  thumbnailMenuCheck,
} from "./opencheck/tabs";
import {
  importCheck,
  redactPagesCheck,
  signedSaveCheck,
  textEditCheck,
  findReplaceCheck,
} from "./opencheck/editing";
import { formBesideCheck, formsCheck } from "./opencheck/forms";
import { compareCheck, sidesCheck, viewsCheck } from "./opencheck/sides";
import { answersCheck } from "./opencheck/answers";

import { pause, type Report, settle } from "./checkreport";
import { listenForOutsideInput, outsideInputNote } from "./outsideinput";
import type { Viewer, ViewerStatus } from "./viewer";
import type { Edits, EditState } from "./edits";
import type { PendingImport } from "./pendingimport";

/** How long to wait for one handed over while the app is running. */
const ARRIVAL_MS = 30_000;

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
  report.check(
    `it follows fit ${fit}, as the launch asked`,
    fitted,
    `fit ${host.status()?.fit ?? "none"}`,
  );
  // Still there once the boot is over: a remembered place or a late fit
  // landing after the launch's would move it away.
  // Real key presses and wheel turns are named in the detail: the window has
  // the focus, and one Page Down from someone at the machine reads as page 13.
  const stopListening = listenForOutsideInput(window);
  await pause(QUIET_MS);
  const outside = outsideInputNote(stopListening());
  report.check(
    "the page is still the one asked for after the boot",
    at() === page,
    `page ${at()}${outside}`,
  );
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
    const x0 = Math.max(0, Math.round(box.left * dpr) + 2),
      y0 = Math.max(0, Math.round(box.top * dpr) + 2);
    const x1 = Math.min(canvas.width, Math.round(box.right * dpr) - 2),
      y1 = Math.min(canvas.height, Math.round(box.bottom * dpr) - 2);
    if (x1 > x0 && y1 > y0) {
      const { data } = ctx.getImageData(x0, y0, x1 - x0, y1 - y0);
      let hit = 0;
      for (let at = 3; at < data.length; at += 4) if ((data[at] ?? 0) > 8) hit++;
      share = hit / (data.length / 4);
    }
  }
  report.check(
    "the marked line is painted on the page",
    share > 0.9,
    `${Math.round(share * 100)}% of the box painted`,
  );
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

async function run(host: OpenCheckHost, phase: string, expected: string): Promise<void> {
  switch (phase) {
    case "thumbnail-menu":
      await thumbnailMenuCheck(host, expected);
      break;
    case "tabs-rotation":
      await tabsRotationCheck(host, expected);
      break;
    case "import":
      await importCheck(host, expected);
      break;
    case "redact-pages":
      await redactPagesCheck(host, expected);
      break;
    case "tabs-position":
      await tabsPositionCheck(host, expected);
      break;
    case "signed-save-cancel":
    case "signed-save-accept":
      await signedSaveCheck(host, phase, expected);
      break;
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
    case "textedit-latin1":
      await textEditCheck(host, phase, expected);
      break;
    case "find-replace":
      await findReplaceCheck(host, expected);
      break;
    case "signatures":
      await signatureCheck(host, expected, report);
      break;
    case "sign":
      await signingCheck(host, expected, report);
      break;
    case "recognise":
      await recogniseCheck(host, expected, report);
      break;
    case "protect":
      await protectCheck(host, expected, report);
      break;
    case "add-text":
      await addTextCheck(host, expected, report);
      break;
    case "pictures":
      await picturesCheck(host, expected, report);
      break;
    case "compress":
      await compressCheck(host, expected, report);
      break;
    case "fields":
      await fieldCheck(host, expected, report);
      break;
    case "fields-turned":
      await turnedFieldCheck(host, expected, report);
      break;
    case "screenshots":
      await screenshotCheck(host, expected, report);
      break;
    case "screen":
      await screenCheck(host, expected, report);
      break;
    case "closing":
      await closingCheck(host, expected, report);
      break;
    case "fit":
      await fitCheck(host, expected, report);
      break;
    case "disk-change":
      await diskChangeCheck(host, expected, report);
      break;
    case "forms-mixed":
    case "forms":
      await formsCheck(host, phase, expected);
      break;
    case "tabs":
      await tabsCheck(host, expected);
      break;
    case "compare":
      await compareCheck(host, expected);
      break;
    case "sides":
      await sidesCheck(host, expected);
      break;
    case "views":
      await viewsCheck(host, expected);
      break;
    case "answers":
      await answersCheck(host, expected);
      break;
    case "form-beside":
      await formBesideCheck(host, expected);
      break;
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
      report.check(
        "the labelled document opened",
        opened,
        opened ? name(host.path()) : "nothing opened",
      );
      if (!opened) return;
      const counter = () =>
        document
          .querySelector('.navigation button[title="Go to page"]')
          ?.textContent?.replace(/\s+/g, " ")
          .trim() ?? "";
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
      report.check(
        "the phase is one this check knows",
        false,
        `unknown phase ${phase.slice(0, 20)}`,
      );
  }
}
