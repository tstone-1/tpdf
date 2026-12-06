/**
 * What every phase of the open check shares: the report, the waits, and the
 * probe of the two sides.
 *
 * One part of the open check, split out of `opencheck.ts` on 2026-12-06,
 * which runs it; that file says what the check is and how it is run.
 */

import { Report, settle } from "../checkreport";
import { basename } from "../paths";
import { SIDEBAR_CLASS } from "../sidebar";
import type { OpenCheckHost } from "../opencheck";

/** How long to wait for a document that should already be on its way. */
export const SETTLE_MS = 20_000;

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
export const VERDICT_MS = 150_000;

/** Where every verdict of every phase lands, and where every line is printed from. */
export const report = new Report();

/** The tail of a path, for a detail column that has to stay readable. */
export const name = basename;

/**
 * What the phases about the two sides of the window read: each side's row of
 * tabs and what is mounted in it, off the page, and the handles the
 * application itself uses.
 */
export function sideProbe(host: OpenCheckHost) {
  const rows = (side: "left" | "right") =>
    Array.from(
      document.querySelectorAll<HTMLElement>(`.pane[data-side="${side}"] [role="tab"]`),
    ).map((tab) => Number(tab.id.replace("document-tab-", "")));
  const frontOf = (side: "left" | "right") =>
    Number(
      document
        .querySelector<HTMLElement>(`.pane[data-side="${side}"] [role="tab"][aria-selected="true"]`)
        ?.id.replace("document-tab-", "") ?? -1,
    );
  const focusedSide = () =>
    document.querySelector<HTMLElement>(".pane.focused")?.dataset.side ?? "none";
  const split = () => document.querySelector(".pane-divider") !== null;
  const mountedAreas = () =>
    Array.from(document.querySelectorAll<HTMLElement>(".pane:not(.unused) .surface")).filter(
      (area) => area.childElementCount > 0,
    ).length;
  const shownSidebars = () =>
    Array.from(document.querySelectorAll<HTMLElement>(`.${SIDEBAR_CLASS}`)).filter(
      (panel) => panel.style.display !== "none",
    ).length;
  const check = (name: string, ok: boolean) =>
    report.check(
      name,
      ok,
      `left [${rows("left").join(",")}] front ${frontOf("left")}, right [${rows("right").join(",")}] front ${frontOf("right")}, ` +
        `in ${focusedSide()}, document ${host.edits()?.doc ?? -1}, page ${host.status()?.page ?? 0}` +
        `${host.edits()?.state.dirty ? ", edited" : ""}`,
    );
  const settled = async (what: string, when: () => boolean, within = SETTLE_MS) => {
    if (!(await settle(when, within))) throw new Error(`${what} did not happen`);
    await host.idle();
  };
  const pressIn = (side: "left" | "right") =>
    document
      .querySelector(`.pane[data-side="${side}"] .surface`)
      ?.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true, button: 0 }));
  return {
    rows,
    frontOf,
    focusedSide,
    split,
    mountedAreas,
    shownSidebars,
    check,
    settled,
    pressIn,
  };
}

/** How many sidebars are mounted. More than one is the defect `race` looks for. */
export function sidebars(): number {
  return document.querySelectorAll(`.${SIDEBAR_CLASS}`).length;
}
