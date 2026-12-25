/**
 * *Copy a graphic* and *Save a graphic...*: the pictures and drawings lying
 * wholly inside a dragged region, on their own (`graphic.rs`).
 *
 * *Copy a region as a picture* gives everything in the rectangle at the
 * screen's sharpness, the page's white included. A logo is wanted without
 * that: alone, on a transparent background, sharp at any size, and as the
 * file it was if it is a picture. So the backend takes the page objects inside
 * the region and renders them alone at 600 dpi, or hands back a stored JPEG as
 * it is, or writes a drawing as SVG paths.
 *
 * This module holds what the window decides: the request a region becomes,
 * which formats the save panel offers, which one the chosen name asks for,
 * the name it suggests, and what the window says afterwards.
 */

import { catalog } from "./i18n";
import { regionRequest, type LaidQuad } from "./regionshot";
import type { TileSource } from "./tiles";

const TEXT = catalog({
  "en-US": {
    graphic: "graphic",
    panelTitle: "Save a graphic",
    fileName: (stem: string, page: number, ending: string) =>
      `${stem} page ${page} graphic.${ending}`,
    svgDrawing: "SVG drawing",
    pngPicture: "PNG picture",
    storedJpeg: "JPEG picture, as stored",
    copied: (width: number, height: number) =>
      `Copied the graphic, ${width} by ${height} pixels on a transparent background.`,
    savedSvg: (name: string) => `Saved the graphic as ${name}.`,
    savedPng: (name: string, width: number, height: number) =>
      `Saved the graphic as ${name}, ${width} by ${height} pixels on a transparent background.`,
    savedJpeg: (name: string) => `Saved the picture as ${name}, as the document stores it.`,
    wrongEnding: (name: string, endings: string) =>
      `${name} was not saved: choose a name ending in ${endings}.`,
  },
  "de-DE": {
    graphic: "Grafik",
    panelTitle: "Grafik speichern",
    fileName: (stem: string, page: number, ending: string) =>
      `${stem} Seite ${page} Grafik.${ending}`,
    svgDrawing: "SVG-Zeichnung",
    pngPicture: "PNG-Bild",
    storedJpeg: "JPEG-Bild, wie gespeichert",
    copied: (width: number, height: number) =>
      `Grafik kopiert, ${width} × ${height} Pixel auf transparentem Hintergrund.`,
    savedSvg: (name: string) => `Grafik als ${name} gespeichert.`,
    savedPng: (name: string, width: number, height: number) =>
      `Grafik als ${name} gespeichert, ${width} × ${height} Pixel auf transparentem Hintergrund.`,
    savedJpeg: (name: string) => `Bild als ${name} gespeichert, so wie das Dokument es enthält.`,
    wrongEnding: (name: string, endings: string) =>
      `${name} wurde nicht gespeichert: Der Name muss auf ${endings} enden.`,
  },
  "tr-TR": {
    graphic: "grafik",
    panelTitle: "Grafik kaydet",
    fileName: (stem, page, ending) => `${stem} sayfa ${page} grafik.${ending}`,
    svgDrawing: "SVG çizimi",
    pngPicture: "PNG resmi",
    storedJpeg: "JPEG resmi, saklandığı gibi",
    copied: (width, height) =>
      `Grafik saydam zeminde ${width} x ${height} piksel olarak kopyalandı.`,
    savedSvg: (name) => `Grafik kaydedildi: ${name}.`,
    savedPng: (name, width, height) =>
      `Grafik kaydedildi: ${name}, saydam zeminde ${width} x ${height} piksel.`,
    savedJpeg: (name) => `Resim belgede saklandığı gibi kaydedildi: ${name}.`,
    wrongEnding: (name, endings) =>
      `${name} kaydedilmedi: şu uzantılardan biriyle biten bir ad seçin: ${endings}.`,
  },
});

/** What the worker is asked for: `GraphicFormat` in `graphic.rs`. */
export type GraphicFormat = "describe" | "hit" | "png" | "original" | "svg";

/** A region, as `GraphicRequest` in `graphic.rs` takes it. */
export interface GraphicRequest {
  page: number;
  crop?: readonly [number, number, number, number];
  turns: number;
  /** Pixels a point of the tile `rect` is measured in. */
  scale: number;
  /** x, y, width, height in that tile's pixels. */
  rect: [number, number, number, number];
  format: GraphicFormat;
  /** One object by its index on the page, as a click found it. */
  object?: number;
}

/** What a region holds: `GraphicFound` in `graphic.rs`. */
export interface GraphicFound {
  objects: number;
  /** `jpg` or `png` when the region holds one picture and nothing else. */
  original: "jpg" | "png" | null;
  /** Why no SVG can be made, or `null` when one can. */
  no_svg: string | null;
  width: number;
  height: number;
  /** The ending of the bytes made; empty for a description. */
  extension: string;
  /** For a click: the index of the graphic under it, `null` for none. */
  object: number | null;
  /** For a click: its rectangle in the request's tile pixels, left, top, right, bottom. */
  rect: [number, number, number, number] | null;
}

/** Half the side, in points, of the square a click is sent as. */
const CLICK_HALF = 0.5;

/**
 * The request a click at `x, y` (laid-out points) becomes: a point-sized
 * square, which the worker reads as its centre (`hit` in `graphic.rs`).
 */
export function clickRequest(
  source: TileSource,
  x: number,
  y: number,
  screenScale: number,
): { doc: number; request: GraphicRequest } {
  const quad = {
    left: x - CLICK_HALF,
    top: y - CLICK_HALF,
    right: x + CLICK_HALF,
    bottom: y + CLICK_HALF,
  };
  return graphicRequest(source, quad, screenScale, "hit");
}

/**
 * The selected graphic's rectangle in laid-out points, from the worker's
 * answer in the request's tile pixels; `null` when the click found nothing.
 */
export function clickedBox(
  request: GraphicRequest,
  found: GraphicFound,
): { left: number; top: number; right: number; bottom: number } | null {
  if (found.object === null || !found.rect) return null;
  const [left, top, right, bottom] = found.rect;
  const scale = request.scale;
  return { left: left / scale, top: top / scale, right: right / scale, bottom: bottom / scale };
}

/**
 * The document and the request for the objects inside `quad`.
 *
 * The rectangle is measured in the pixels of the tile *Copy a region* would
 * render, so both commands read a drag the same way; the backend turns it
 * back into points with the page's own geometry.
 */
export function graphicRequest(
  source: TileSource,
  quad: LaidQuad,
  screenScale: number,
  format: GraphicFormat,
): { doc: number; request: GraphicRequest } {
  const tile = regionRequest(source, quad, screenScale);
  const request: GraphicRequest = {
    page: tile.page,
    turns: tile.turns ?? 0,
    scale: tile.scale,
    rect: [tile.x, tile.y, tile.width, tile.height],
    format,
  };
  if (tile.crop) request.crop = tile.crop;
  return { doc: tile.doc, request };
}

/** One format the save panel offers. */
export interface GraphicChoice {
  format: Exclude<GraphicFormat, "describe" | "hit">;
  name: string;
  extensions: string[];
}

/**
 * The formats a region can be saved as, the one to suggest first.
 *
 * Offer SVG for supported graphics, then the original JPEG when available.
 * PNG is available for every graphic.
 */
export function graphicChoices(found: GraphicFound): GraphicChoice[] {
  const choices: GraphicChoice[] = [];
  if (found.no_svg === null)
    choices.push({ format: "svg", name: TEXT().svgDrawing, extensions: ["svg"] });
  if (found.original === "jpg")
    choices.push({ format: "original", name: TEXT().storedJpeg, extensions: ["jpg", "jpeg"] });
  choices.push({ format: "png", name: TEXT().pngPicture, extensions: ["png"] });
  return choices;
}

/** The format a chosen file name asks for, among `choices`; `null` for none of them. */
export function formatFor(
  path: string,
  choices: readonly GraphicChoice[],
): GraphicChoice["format"] | null {
  const ending = /\.([^./\\]+)$/.exec(path)?.[1]?.toLowerCase();
  if (!ending) return null;
  return choices.find((choice) => choice.extensions.includes(ending))?.format ?? null;
}

/** The refusal for a name none of `choices` ends in. */
export function wrongEnding(name: string, choices: readonly GraphicChoice[]): string {
  const endings = choices.flatMap((choice) => choice.extensions.map((ending) => `.${ending}`));
  return TEXT().wrongEnding(name, endings.join(", "));
}

/** The name the save panel offers: the document's, the page, and the first choice's ending. */
export function graphicName(
  documentName: string,
  pageNumber: number,
  choice: GraphicChoice,
): string {
  const stem = documentName.replace(/\.pdf$/i, "") || TEXT().graphic;
  return TEXT().fileName(stem, pageNumber, choice.extensions[0]!);
}

/** The save panel's title. */
export function saveGraphicTitle(): string {
  return TEXT().panelTitle;
}

/** What the window says once a graphic is copied, or saved as `saved`. */
export function graphicSaid(found: GraphicFound, saved?: string): string {
  if (saved === undefined) return TEXT().copied(found.width, found.height);
  if (found.extension === "svg") return TEXT().savedSvg(saved);
  if (found.extension === "jpg") return TEXT().savedJpeg(saved);
  return TEXT().savedPng(saved, found.width, found.height);
}
