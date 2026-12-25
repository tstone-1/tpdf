/**
 * Where a document started from a command line is shown: `--page` and
 * `--zoom`, read out of the command line by `launch.rs` and checked here.
 *
 * Checked here and not in Rust, because a page number means nothing until the
 * document says how many pages it has, and the zoom's rules are the palette's
 * (`parseZoomPercent`): one rule, whichever way the zoom is asked for. A value
 * refused is said in the window, the one place a reader who started tpdf from
 * an editor or a script can see it, and the document still opens.
 */

import { catalog, type UiLocale } from "./i18n";
import { parseZoomPercent, percentOf, MAX_ZOOM, MIN_ZOOM, type Fitted } from "./zoom";

const TEXT = catalog({
  "en-US": {
    zoom: (v: string) =>
      `tpdf was asked to open at --zoom "${v}", which is not a zoom: use fit-width, fit-page, fit-height, fit-content, or a percentage from ${percentOf(MIN_ZOOM)} to ${percentOf(MAX_ZOOM)}`,
    page: (v: string) => `tpdf was asked to open at --page "${v}", which is not a page number`,
    outside: (v: string, count: number) =>
      `tpdf was asked to open at --page "${v}", and this document has ${count} page${count === 1 ? "" : "s"}`,
  },
  "de-DE": {
    zoom: (v: string) =>
      `Der Wert "${v}" für --zoom ist ungültig. Gültig sind fit-width, fit-page, fit-height, fit-content oder ein Prozentwert von ${percentOf(MIN_ZOOM)} bis ${percentOf(MAX_ZOOM)}`,
    page: (v: string) => `Der Wert "${v}" für --page ist keine Seitennummer`,
    outside: (v: string, count: number) =>
      `Mit --page wurde Seite "${v}" angefordert. Das Dokument hat ${count} ${count === 1 ? "Seite" : "Seiten"}`,
  },
  "tr-TR": {
    zoom: (v) =>
      `tpdf’nin --zoom "${v}" ile açılması istendi; bu bir yakınlaştırma değil: fit-width, fit-page, fit-height, fit-content ya da %${percentOf(MIN_ZOOM)} ile %${percentOf(MAX_ZOOM)} arası bir yüzde kullanın`,
    page: (v) => `tpdf’nin --page "${v}" ile açılması istendi; bu bir sayfa numarası değil`,
    outside: (v, count) =>
      `tpdf’nin --page "${v}" ile açılması istendi; bu belgede ${count} sayfa var`,
  },
});

/** A document handed over from outside: `launch::Opening`. */
export interface Opening {
  path: string;
  /** `--page`, as typed; `""` when the option had no value. */
  page: string | null;
  /** `--zoom`, as typed; `""` when the option had no value. */
  zoom: string | null;
  /** `--forward-search`, `file.tex:LINE`, the file made absolute (`forward.ts`). */
  forward: string | null;
}

/** The window acknowledges this request after it has handled the document. */
export interface QueuedOpening extends Opening {
  request: number;
}

/** What a viewer has to offer for a place to be applied. */
export interface Placeable {
  goToPage(page: number): void;
  setFit(mode: Fitted): void;
  setZoomFixed(zoom: number): void;
}

/** The fits by the names a command line uses, with a space or a hyphen. */
const FITS: Record<string, Fitted> = {
  "fit-width": "width",
  "fit-page": "page",
  "fit-height": "height",
  "fit-content": "content",
};

/** A `--zoom` value: a fit, a zoom, or what is wrong with it. */
export function launchZoom(
  raw: string,
  locale?: UiLocale,
): { fit: Fitted } | { zoom: number } | { problem: string } {
  const typed = raw.trim();
  const key = typed.toLowerCase().replace(/\s+/g, "-");
  if (Object.hasOwn(FITS, key)) return { fit: FITS[key]! };
  const zoom = parseZoomPercent(typed);
  if (zoom !== null) return { zoom };
  return { problem: TEXT(locale).zoom(typed) };
}

/** A `--page` value: a page counted from 0, or what is wrong with it. */
export function launchPage(
  raw: string,
  pageCount: number,
  locale?: UiLocale,
): { page: number } | { problem: string } {
  const typed = raw.trim();
  if (!/^[0-9]+$/.test(typed)) return { problem: TEXT(locale).page(typed) };
  const page = Number(typed);
  if (page < 1 || page > pageCount) {
    return { problem: TEXT(locale).outside(typed, pageCount) };
  }
  return { page: page - 1 };
}

/**
 * Shows the opening's place on `viewer`, and says what could not be shown, or
 * `null` when everything asked for was.
 *
 * The zoom goes first, because a zoom keeps the middle of the window where it
 * was and would move the page that `--page` put at the top. Fit content is the
 * exception: it moves the view onto the content of the page in front, so it
 * goes after the page.
 */
export function applyPlace(viewer: Placeable, opening: Opening, pageCount: number): string | null {
  const problems: string[] = [];
  const zoom = opening.zoom === null ? null : launchZoom(opening.zoom);
  const page = opening.page === null ? null : launchPage(opening.page, pageCount);
  const content = zoom !== null && "fit" in zoom && zoom.fit === "content";
  if (zoom !== null && !content) {
    if ("fit" in zoom) viewer.setFit(zoom.fit);
    else if ("zoom" in zoom) viewer.setZoomFixed(zoom.zoom);
  }
  if (page !== null) {
    if ("page" in page) viewer.goToPage(page.page);
    else problems.push(page.problem);
  }
  if (content) viewer.setFit("content");
  if (zoom !== null && "problem" in zoom) problems.push(zoom.problem);
  return problems.length ? `${problems.join(". ")}.` : null;
}

/** Whether the opening asks for a place at all. */
export function hasPlace(opening: Opening): boolean {
  return opening.page !== null || opening.zoom !== null || opening.forward !== null;
}
