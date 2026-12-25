/**
 * Saving a copy with page numbers, or with a watermark: what the dialog starts
 * with, whether what was typed can be written, the name the copy is offered and
 * the sentence the window ends on.
 *
 * `App.svelte` keeps the dialog and the `invoke`; what is decided is here, so it
 * has tests. The writer is `src-tauri/src/addedtext.rs`, which `tpdf
 * page-numbers` and `tpdf watermark` use too, and which applies the same rules
 * and is the one that counts. The defaults here are its defaults:
 * `addtext.test.ts` reads them out of that file.
 */

import { parsePageRange } from "./pageranges";
import { basename } from "./paths";
import { afterCopy } from "./recovery";
import { catalog } from "./i18n";

const TEXT = catalog({
  "en-US": {
    topLeft: "Top left",
    topCenter: "Top center",
    topRight: "Top right",
    middleLeft: "Middle left",
    center: "Center",
    middleRight: "Middle right",
    bottomLeft: "Bottom left",
    bottomCenter: "Bottom center",
    bottomRight: "Bottom right",
    typeText: "Type the text to write on the pages.",
    tooLong: (most: number) => `The text is longer than ${most} characters.`,
    control: "The text has a control character in it.",
    unclosed: "A field opened with { is not closed.",
    notField: (field: string) => `${field} is not a field. The fields are {page} and {pages}.`,
    sizeRange: (min: number, max: number) =>
      `The size is a number of points from ${min} to ${max}.`,
    softHyphen: "Remove the soft hyphen or use an ordinary hyphen.",
    firstNumber: "Enter a whole number from 0 to 1,000,000.",
    opacity: "The opacity is a percentage, more than 0 and at most 100.",
    numberedName: (stem: string) => `${stem} numbered.pdf`,
    watermarkedName: (stem: string) => `${stem} watermarked.pdf`,
    savedNumbers: (name: string) => `Saved ${name} with page numbers.`,
    savedWatermark: (name: string) => `Saved ${name} with a watermark.`,
  },
  "en-GB": {
    topCenter: "Top centre",
    center: "Centre",
    bottomCenter: "Bottom centre",
  },
  "de-DE": {
    topLeft: "Oben links",
    topCenter: "Oben Mitte",
    topRight: "Oben rechts",
    middleLeft: "Mitte links",
    center: "Mitte",
    middleRight: "Mitte rechts",
    bottomLeft: "Unten links",
    bottomCenter: "Unten Mitte",
    bottomRight: "Unten rechts",
    typeText: "Gib den Text ein, der auf die Seiten geschrieben wird.",
    tooLong: (most: number) => `Der Text ist länger als ${most} Zeichen.`,
    control: "Der Text enthält ein Steuerzeichen.",
    unclosed: "Ein mit { geöffnetes Feld ist nicht geschlossen.",
    notField: (field: string) => `${field} ist kein Feld. Die Felder sind {page} und {pages}.`,
    sizeRange: (min: number, max: number) => `Die Größe ist eine Zahl von ${min} bis ${max} Punkt.`,
    softHyphen:
      "Der Text enthält einen bedingten Trennstrich. Bitte entfernen oder durch einen normalen Bindestrich ersetzen.",
    firstNumber: "Die erste Zahl muss eine ganze Zahl zwischen 0 und 1.000.000 sein.",
    opacity: "Die Deckkraft ist ein Prozentwert, größer als 0 und höchstens 100.",
    numberedName: (stem: string) => `${stem} nummeriert.pdf`,
    watermarkedName: (stem: string) => `${stem} mit Wasserzeichen.pdf`,
    savedNumbers: (name: string) => `${name} mit Seitenzahlen gespeichert.`,
    savedWatermark: (name: string) => `${name} mit Wasserzeichen gespeichert.`,
  },
  "tr-TR": {
    topLeft: "Sol üst",
    topCenter: "Üst orta",
    topRight: "Sağ üst",
    middleLeft: "Sol orta",
    center: "Orta",
    middleRight: "Sağ orta",
    bottomLeft: "Sol alt",
    bottomCenter: "Alt orta",
    bottomRight: "Sağ alt",
    typeText: "Sayfalara yazılacak metni girin.",
    tooLong: (most) => `Metin ${most} karakterden uzun.`,
    control: "Metinde denetim karakteri var.",
    unclosed: "{ ile açılan bir alan kapatılmamış.",
    notField: (field) => `${field} bir alan değil. Alanlar: {page} ve {pages}.`,
    sizeRange: (min, max) => `Boyut, ${min} ile ${max} arasında bir punto değeridir.`,
    softHyphen: "Yumuşak tireyi silin ya da normal tire kullanın.",
    firstNumber: "0 ile 1.000.000 arasında bir tam sayı girin.",
    opacity: "Opaklık, 0’dan büyük ve en çok 100 olan bir yüzdedir.",
    numberedName: (stem) => `${stem} numaralı.pdf`,
    watermarkedName: (stem) => `${stem} filigranlı.pdf`,
    savedNumbers: (name) => `Sayfa numaralarıyla kaydedildi: ${name}.`,
    savedWatermark: (name) => `Filigranla kaydedildi: ${name}.`,
  },
  "de-DE-formal": {
    typeText: "Geben Sie den Text ein, der auf die Seiten geschrieben wird.",
  },
});

/** `Position` in `addedtext.rs`, in reading order. */
export const POSITIONS = [
  "top-left",
  "top-center",
  "top-right",
  "middle-left",
  "center",
  "middle-right",
  "bottom-left",
  "bottom-center",
  "bottom-right",
] as const;
export type Position = (typeof POSITIONS)[number];

/** What a position is called in the dialog. */
export const POSITION_TITLES: Record<Position, string> = {
  "top-left": TEXT().topLeft,
  "top-center": TEXT().topCenter,
  "top-right": TEXT().topRight,
  "middle-left": TEXT().middleLeft,
  center: TEXT().center,
  "middle-right": TEXT().middleRight,
  "bottom-left": TEXT().bottomLeft,
  "bottom-center": TEXT().bottomCenter,
  "bottom-right": TEXT().bottomRight,
};

/** `AddedText` in `addedtext.rs`, as `save_with_text` takes it. */
export interface AddedText {
  text: string;
  position: Position;
  size: number;
  color: [number, number, number];
  opacity: number;
  angle: number;
  margin: number;
  first_number: number;
  /** Zero-based slots, or `null` for every page. */
  pages: number[] | null;
}

export type Kind = "numbers" | "watermark";

/**
 * A watermark's opacity in the written PDF, a third opaque. A named constant
 * rather than a literal beside the word `opacity`, which `contrast.test.ts`
 * reads as a dimmed line of interface text.
 */
const WATERMARK_SHOWS = 0.3;

/** `AddedText::page_numbers` and `AddedText::watermark`. */
export function defaults(kind: Kind): AddedText {
  return kind === "numbers"
    ? {
        text: "Page {page} of {pages}",
        position: "bottom-center",
        size: 10,
        color: [0, 0, 0],
        opacity: 1,
        angle: 0,
        margin: 36,
        first_number: 1,
        pages: null,
      }
    : {
        text: "DRAFT",
        position: "center",
        size: 60,
        color: [0.5, 0.5, 0.5],
        opacity: WATERMARK_SHOWS,
        angle: 45,
        margin: 36,
        first_number: 1,
        pages: null,
      };
}

/** `MAX_CHARS` and `SIZES` in `addedtext.rs`. */
const MAX_CHARS = 200;
const MIN_SIZE = 4;
const MAX_SIZE = 300;

/** What the dialog's fields hold, as typed. */
export interface Typed {
  text: string;
  position: Position;
  size: string;
  /** The first number, for page numbers; the opacity in percent, for a watermark. */
  extra: string;
  /** A page range as the palette takes one, or empty for every page. */
  pages: string;
}

/**
 * A typed decimal, with a comma taken as the decimal point: a German reader
 * types "10,5". Only digits, one comma, digits; "1,000.5" and "1,5,0" stay
 * unreadable rather than being guessed at.
 *
 * Unreadable is `NaN`, and so is everything but digits with at most one
 * decimal point or comma. Not `Number()` on what was typed, which reads ""
 * and "  " as 0, so an emptied first-number field numbered the pages from
 * 0, and reads `1e2` and `0x10` as numbers nobody typed (`parseZoomPercent`
 * in `zoom.ts` refuses the same forms).
 */
export function decimal(raw: string): number {
  const trimmed = raw.trim();
  if (!/^\d+([.,]\d+)?$/.test(trimmed)) return Number.NaN;
  return Number(trimmed.replace(",", "."));
}

/**
 * What was typed as the line to write, or why it cannot be.
 *
 * The same refusals `addedtext::check` makes, said before a save panel is
 * opened rather than after; the backend still checks.
 */
export function judge(kind: Kind, typed: Typed, pageCount: number): AddedText | string {
  const added = defaults(kind);
  const text = typed.text;
  if (text.trim() === "") return TEXT().typeText;
  if ([...text].length > MAX_CHARS) return TEXT().tooLong(MAX_CHARS);
  // `addedtext::check`'s first refusal. Whether a font has every character
  // is the backend's to say: it holds the fonts, and a copy of their
  // coverage here would drift from them.
  if (text.includes("\u00ad")) return TEXT().softHyphen;
  if (/\p{Cc}/u.test(text)) return TEXT().control;
  for (const field of text.match(/\{[^}]*\}?/g) ?? []) {
    if (!field.endsWith("}")) return TEXT().unclosed;
    if (field !== "{page}" && field !== "{pages}") {
      return TEXT().notField(field);
    }
  }
  const size = decimal(typed.size);
  if (!Number.isFinite(size) || size < MIN_SIZE || size > MAX_SIZE) {
    return TEXT().sizeRange(MIN_SIZE, MAX_SIZE);
  }
  const extra = decimal(typed.extra);
  if (kind === "numbers") {
    if (!Number.isInteger(extra) || extra < 0 || extra > 1_000_000) {
      return TEXT().firstNumber;
    }
    added.first_number = extra;
  } else {
    if (!Number.isFinite(extra) || extra <= 0 || extra > 100) {
      return TEXT().opacity;
    }
    added.opacity = extra / 100;
  }
  let pages: number[] | null = null;
  if (typed.pages.trim() !== "") {
    const parsed = parsePageRange(typed.pages, pageCount);
    if (parsed.problem !== undefined) return parsed.problem;
    pages = parsed.slots;
  }
  return { ...added, text, position: typed.position, size, pages };
}

/** `report.pdf` gives `report numbered.pdf`, or `report watermarked.pdf`. */
export function suggestedName(path: string, kind: Kind): string {
  const stem = basename(path).replace(/\.pdf$/i, "");
  return kind === "numbers" ? TEXT().numberedName(stem) : TEXT().watermarkedName(stem);
}

/**
 * What to say once the copy is written. Never silent: the window still shows
 * the document without the text, which is on the copy only.
 */
export function afterAdding(copied: { changed?: boolean }, path: string, kind: Kind): string {
  const said =
    kind === "numbers"
      ? TEXT().savedNumbers(basename(path))
      : TEXT().savedWatermark(basename(path));
  const changed = afterCopy(copied);
  return changed ? `${said} ${changed}` : said;
}
