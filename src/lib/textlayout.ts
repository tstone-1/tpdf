import type { TextLayout, TextRun } from "./textedit";
import { catalog } from "./i18n";

const TEXT = catalog({
  "en-US": {
    automaticOrder:
      "The document's font; for characters it lacks, the same font if it is installed on this computer, otherwise Noto Sans",
    width: "Width (pt)",
    height: "Height (pt)",
    fontSize: "Font size (pt)",
    font: "Font",
    automatic: "Original with automatic fallback",
    originalOnly: "Original only",
    wrap: "Wrap within box",
    sizeRange: (unit: number) =>
      `Use a font size from ${unit} to ${512 * unit} pt and a box from ${0.1 * unit} to ${14400 * unit} pt.`,
  },
  "de-DE": {
    automaticOrder:
      "Die Schrift des Dokuments; für Zeichen, die ihr fehlen, dieselbe Schrift, wenn sie auf diesem Computer installiert ist, sonst Noto Sans",
    width: "Breite (pt)",
    height: "Höhe (pt)",
    fontSize: "Schriftgröße (pt)",
    font: "Schrift",
    automatic: "Original mit automatischem Ersatz",
    originalOnly: "Nur Original",
    wrap: "Im Kasten umbrechen",
    sizeRange: (unit: number) =>
      `Verwende eine Schriftgröße von ${unit.toLocaleString("de-DE")} bis ${(512 * unit).toLocaleString("de-DE")} pt und einen Kasten von ${(0.1 * unit).toLocaleString("de-DE")} bis ${(14400 * unit).toLocaleString("de-DE")} pt.`,
  },
  "tr-TR": {
    automaticOrder:
      "Belgenin yazı tipi; onda olmayan karakterler için bu bilgisayarda yüklüyse aynı yazı tipi, değilse Noto Sans",
    width: "Genişlik (pt)",
    height: "Yükseklik (pt)",
    fontSize: "Yazı boyutu (pt)",
    font: "Yazı tipi",
    automatic: "Asıl yazı tipi, gerekirse yedek",
    originalOnly: "Yalnız asıl",
    wrap: "Kutu içinde satır kaydır",
    sizeRange: (unit) =>
      `${unit.toLocaleString("tr-TR")} - ${(512 * unit).toLocaleString("tr-TR")} pt arası yazı boyutu ve ${(0.1 * unit).toLocaleString("tr-TR")} - ${(14400 * unit).toLocaleString("tr-TR")} pt arası kutu kullanın.`,
  },
  "de-DE-formal": {
    sizeRange: (unit: number) =>
      `Verwenden Sie eine Schriftgröße von ${unit.toLocaleString("de-DE")} bis ${(512 * unit).toLocaleString("de-DE")} pt und einen Kasten von ${(0.1 * unit).toLocaleString("de-DE")} bis ${(14400 * unit).toLocaleString("de-DE")} pt.`,
  },
});

/**
 * Native page dimensions along the text axes. Controls convert them to physical points.
 *
 * The width is the run's own advance, kerning and word gaps included, not the
 * width of its glyphs set again: that is the space the run occupies on the page,
 * and the writer keeps the source's own positioning for text left unchanged
 * (`layout::source_items`), so the unchanged run fits it exactly. For a kerned
 * run the glyph widths are wider, and a box that wide would claim room the line
 * never had, up to its neighbour. The size is rounded up to the thousandth the
 * control shows; the writer reads a size within that step as the source's own.
 *
 * `grow` is set, because this is the box the editor opens rather than one a
 * reader chose: the writer is free to follow the typed text past this width, as
 * far as the room after the run allows (`layout::free_width`). The width stays
 * the run's own advance all the same, and is what the box falls back to -- a
 * grown box is never narrower than the one the run already occupies, and the
 * reader still sees this number in the width control until they change it.
 */
export function defaultTextLayout(run: TextRun): TextLayout {
  const x = Math.hypot(run.matrix[0], run.matrix[1]);
  const y = Math.hypot(run.matrix[2], run.matrix[3]);
  const round = (value: number) => Math.ceil(value * 1000) / 1000;
  const sourceSize = run.size * y,
    size = round(sourceSize);
  const height = (Math.max(sourceSize * 1.25, run.minimum_height ?? 0) * size) / sourceSize;
  return {
    width: Math.max(0.1, round(run.advance * x)),
    height: Math.max(0.1, round(height)),
    size,
    wrap: false,
    font: "auto",
    grow: true,
  };
}

/** What "Original with automatic fallback" tries, in order, for a character the
 * document's font lacks. An installed copy is used only when it is the same font
 * by exact name and agrees with the document's widths, so the same edit can come
 * out differently on a computer without it. */
export const AUTOMATIC_ORDER = TEXT().automaticOrder;

/** Native form controls also provide keyboard access to resizing and wrapping. */
export class TextLayoutControls {
  /**
   * Whether a reader has typed a width of their own.
   *
   * It is the one thing that separates "this is the box the editor opened" from
   * "this is the box I want", and the two want opposite treatment: the first
   * follows the typed text up to the room on the line, the second is the
   * reader's and is left alone. It is set from the width control's own input
   * event -- not from any control change, because choosing a font or ticking
   * wrap says nothing about the width -- and reset by `set`, which takes the
   * answer from the layout it is given rather than assuming one.
   */
  private sized = false;
  readonly root = document.createElement("div");
  readonly width = document.createElement("input");
  readonly height = document.createElement("input");
  readonly size = document.createElement("input");
  readonly font = document.createElement("select");
  readonly wrap = document.createElement("input");

  constructor(
    change: () => void,
    private readonly unit = 1,
  ) {
    this.root.style.cssText = "display:flex;flex-wrap:wrap;gap:8px;margin:8px 0";
    const text = TEXT();
    for (const [title, input, min, max] of [
      [text.width, this.width, 0.1, 14400],
      [text.height, this.height, 0.1, 14400],
      [text.fontSize, this.size, 1, 512],
    ] as const) {
      const label = document.createElement("label");
      label.textContent = title;
      input.type = "number";
      input.min = String(min * this.unit);
      input.max = String(max * this.unit);
      input.step = "0.1";
      input.style.cssText = "display:block;width:105px";
      input.setAttribute("aria-label", title);
      label.append(input);
      this.root.append(label);
      // One listener, so `sized` is already true when `change` reads the layout.
      input.addEventListener("input", () => {
        if (input === this.width) this.sized = true;
        change();
      });
    }
    const label = document.createElement("label");
    label.textContent = text.font;
    this.font.setAttribute("aria-label", text.font);
    this.font.style.cssText = "display:block;max-width:260px";
    for (const [value, title] of [
      ["auto", text.automatic],
      ["original", text.originalOnly],
      ["noto_sans", "Noto Sans"],
      ["noto_sans_bold", "Noto Sans Bold"],
      ["noto_sans_italic", "Noto Sans Italic"],
      ["noto_sans_bold_italic", "Noto Sans Bold Italic"],
      ["noto_sans_cjk_sc", "Noto Sans CJK SC"],
      ["noto_sans_cjk_sc_bold", "Noto Sans CJK SC Bold"],
    ]) {
      const option = document.createElement("option");
      option.value = value!;
      option.textContent = title!;
      // The order automatic mode tries, which the preview line then names: the
      // worker's `layout::prepare` is where it is decided.
      if (value === "auto") option.title = AUTOMATIC_ORDER;
      this.font.append(option);
    }
    label.append(this.font);
    this.root.append(label);
    this.font.addEventListener("change", change);
    const wrapping = document.createElement("label");
    wrapping.textContent = text.wrap;
    this.wrap.type = "checkbox";
    this.wrap.setAttribute("aria-label", text.wrap);
    wrapping.append(this.wrap);
    this.root.append(wrapping);
    this.wrap.addEventListener("change", change);
  }
  read(): TextLayout {
    return {
      width: Number(this.width.value) / this.unit,
      height: Number(this.height.value) / this.unit,
      size: Number(this.size.value) / this.unit,
      font: this.font.value as TextLayout["font"],
      wrap: this.wrap.checked,
      grow: !this.sized,
    };
  }
  set(value: TextLayout): void {
    this.width.value = String(value.width * this.unit);
    this.height.value = String(value.height * this.unit);
    this.size.value = String(value.size * this.unit);
    this.font.value = value.font;
    this.wrap.checked = value.wrap;
    this.sized = !value.grow;
  }
  error(): string | null {
    const { width, height, size } = this.read();
    return ![width, height, size].every(Number.isFinite) ||
      width < 0.1 ||
      width > 14400 ||
      height < 0.1 ||
      height > 14400 ||
      size < 1 ||
      size > 512
      ? TEXT().sizeRange(this.unit)
      : null;
  }
}
