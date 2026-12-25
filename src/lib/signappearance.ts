/**
 * What a visible signature shows: the panel between the chooser and the drag.
 *
 * When the reader picks **Visible** in *Sign document…*, this panel asks what
 * the appearance holds before any rectangle is placed --- an image (the saved
 * visual signature, one drawn or imported now through the Phase 4
 * `SignatureDialog`, or none), which of the three lines are drawn, and a reason
 * and location --- with a **live preview**. It is a module rather than markup in
 * `App.svelte` because that file is the layer no gate reaches (`AGENTS.md`):
 * the state, the preference and the order of what is asked are all here with
 * tests, and `App.svelte` supplies the preview command, the drawing dialog and
 * nothing else.
 *
 * ## The preview is the signing's own drawing
 *
 * Nothing here draws the appearance. {@link PanelShell.preview} is the
 * `sign_preview` command, which runs the worker's signing code
 * (`sign_prepare::prepare_visible`) over a blank page the size of the existing field or, for a
 * new placement, {@link PREVIEW_SIZE}. PDFium renders it (`sign_prepare::preview`).
 * So the words, the layout and every refusal the reader sees are the ones the
 * signing will apply; the panel shows the refusal as the preview's message and
 * holds *Place on page* until the choices draw. The signing lays out again for
 * the rectangle actually placed, which is the same code at another size.
 *
 * ## What is remembered, and where
 *
 * Ticking *Remember as my default* keeps the choices --- whether an image is
 * shown, which lines are on, the reason and the location --- in `localStorage`
 * under {@link PREFERENCE_KEY}, the store tpdf uses for its per-machine
 * preferences (`tablabels.ts`, `update.ts`), guarded the same way: storage that
 * throws or holds anything unexpected gives the defaults. **The image is not
 * part of it**: pixels have their own protected store (`signaturestore.ts`), and
 * a preference only says "the saved one" or "none". An image drawn for one
 * signing and not remembered there is not kept anywhere.
 */

import type { SignatureImage } from "./signature";
import { button, footer, option, paragraph, row, section } from "./dialogparts";
import { catalog } from "./i18n";
import { spokenError } from "./said";

/**
 * The panel's words. The appearance itself --- *Digitally signed by*, the
 * name and the signing time --- is drawn into the PDF by the worker
 * (`sign_prepare/appearance.rs`) and is document content: its words and its
 * date format are the worker's, whatever the window's language. So the German
 * checkbox quotes the line as it will be drawn.
 */
const TEXT = catalog({
  "en-US": {
    title: "Signature appearance",
    help:
      "Choose what the signature shows. You place it on a page next; it is laid out again " +
      "for the rectangle you drag.",
    preview: "Preview of the signature",
    image: "Image",
    savedImage: "Saved signature",
    drawnImage: "The one drawn now",
    noImage: "No image",
    draw: "Draw or import…",
    text: "Text",
    labelLine: "“Digitally signed by”",
    nameLine: "Your name, from the certificate",
    dateLine: "Date and time",
    optional: "Optional",
    reason: "Reason",
    location: "Location",
    remember: "Remember as my default",
    cancel: "Cancel",
    place: "Place on page…",
    accept: "Use appearance",
    fieldHelp: "The preview uses the size of the signature field.",
    drawing: "Drawing the preview…",
  },
  "de-DE": {
    title: "Erscheinungsbild der Signatur",
    help:
      "Wähle, was die Signatur zeigt. Danach platzierst du sie auf einer Seite; sie wird " +
      "für das Rechteck, das du aufziehst, neu angeordnet.",
    preview: "Vorschau der Signatur",
    image: "Bild",
    savedImage: "Gespeicherte Unterschrift",
    drawnImage: "Die gerade gezeichnete",
    noImage: "Kein Bild",
    draw: "Zeichnen oder importieren…",
    text: "Text",
    labelLine: "Zeile „Digitally signed by“",
    nameLine: "Dein Name aus dem Zertifikat",
    dateLine: "Datum und Uhrzeit",
    optional: "Optional",
    reason: "Grund",
    location: "Ort",
    remember: "Als meine Standardeinstellung merken",
    cancel: "Abbrechen",
    place: "Auf Seite platzieren…",
    accept: "Erscheinungsbild übernehmen",
    fieldHelp: "Die Vorschau verwendet die Größe des Signaturfelds.",
    drawing: "Die Vorschau wird gezeichnet…",
  },
  "tr-TR": {
    title: "İmza görünümü",
    help: "İmzanın neyi göstereceğini seçin. Sonra sayfaya yerleştirirsiniz; sürüklediğiniz dikdörtgene göre yeniden düzenlenir.",
    preview: "İmza önizlemesi",
    image: "Görüntü",
    savedImage: "Kayıtlı imza",
    drawnImage: "Şimdi çizilen",
    noImage: "Görüntü yok",
    draw: "Çiz ya da içe aktar…",
    text: "Metin",
    labelLine: "“Digitally signed by” satırı",
    nameLine: "Sertifikadaki adınız",
    dateLine: "Tarih ve saat",
    optional: "İsteğe bağlı",
    reason: "Neden",
    location: "Yer",
    remember: "Varsayılanım olarak hatırla",
    cancel: "Vazgeç",
    place: "Sayfaya yerleştir…",
    accept: "Bu görünümü kullan",
    fieldHelp: "Önizleme, imza alanının boyutunu kullanır.",
    drawing: "Önizleme çiziliyor…",
  },
  "de-DE-formal": {
    help:
      "Wählen Sie, was die Signatur zeigt. Danach platzieren Sie sie auf einer Seite; sie wird " +
      "für das Rechteck, das Sie aufziehen, neu angeordnet.",
    nameLine: "Ihr Name aus dem Zertifikat",
  },
});

/** Which lines are drawn, and the reason and location. Mirrors `sign_prepare::Options`. */
export interface AppearanceOptions {
  /** *Digitally signed by*. */
  label: boolean;
  /** The certificate's subject name. Never editable: whether it is drawn, only. */
  name: boolean;
  /** The signing time. */
  date: boolean;
  /** Why it is signed; blank for none. Written as `/Reason` too. */
  reason: string;
  /** Where it was signed; blank for none. Written as `/Location` too. */
  location: string;
}

/** A drawn appearance. Mirrors `sign_prepare::Preview`. */
export interface SignaturePreview {
  /** PNG bytes, up to two pixels per point. */
  png: number[];
  /** Pixels. */
  width: number;
  /** Pixels. */
  height: number;
}

/** What the panel answers: the image to draw, if any, and the options. */
export interface Appearance {
  image: SignatureImage | null;
  options: AppearanceOptions;
}

/** Where the image comes from. `drawn` is one made in this panel. */
export type ImageSource = "saved" | "drawn" | "none";

/** One of the three switchable lines. */
export type Line = "label" | "name" | "date";

/** What is kept between signings. */
export interface Preference {
  /** Whether an image is shown: the saved one, or none. */
  image: "saved" | "none";
  options: AppearanceOptions;
}

/**
 * The rectangle the preview is drawn for, in points: three to one, the shape a
 * signature line leaves room for, and the size `sign-probe` measures by default.
 */
const PREVIEW_SIZE: [number, number] = [240, 80];

/** Where {@link Preference} lives. */
export const PREFERENCE_KEY = "tpdf.signatureAppearance";

/**
 * The longest reason or location, in characters. `appearance::MAX_NOTE_CHARS`
 * is the rule and refuses longer; this is the input's `maxlength`, and a stored
 * preference longer than it is not one tpdf wrote.
 */
export const MAX_NOTE_CHARS = 256;

/** The three lines, no reason, no location, and the saved image when there is one. */
export const DEFAULT_PREFERENCE: Preference = {
  image: "saved",
  options: { label: true, name: true, date: true, reason: "", location: "" },
};

type Store = Pick<Storage, "getItem" | "setItem">;

/** A copy of the defaults, so a caller changing it changes nothing shared. */
function defaults(): Preference {
  return { image: DEFAULT_PREFERENCE.image, options: { ...DEFAULT_PREFERENCE.options } };
}

/**
 * The remembered choices, or the defaults when there are none or they are not
 * what tpdf writes. **Whole or nothing**: one field of the wrong type means the
 * rest were not written by this code either, so none of them is trusted.
 */
export function readPreference(storage: () => Store = () => window.localStorage): Preference {
  let raw: string | null;
  try {
    raw = storage().getItem(PREFERENCE_KEY);
  } catch {
    return defaults();
  }
  if (raw === null) return defaults();
  let value: unknown;
  try {
    value = JSON.parse(raw);
  } catch {
    return defaults();
  }
  if (typeof value !== "object" || value === null) return defaults();
  const { image, options } = value as { image?: unknown; options?: unknown };
  if (image !== "saved" && image !== "none") return defaults();
  if (typeof options !== "object" || options === null) return defaults();
  const o = options as Record<string, unknown>;
  const flag = (v: unknown): v is boolean => typeof v === "boolean";
  const text = (v: unknown): v is string => typeof v === "string" && v.length <= MAX_NOTE_CHARS;
  if (!flag(o.label) || !flag(o.name) || !flag(o.date) || !text(o.reason) || !text(o.location)) {
    return defaults();
  }
  return {
    image,
    options: { label: o.label, name: o.name, date: o.date, reason: o.reason, location: o.location },
  };
}

/** Keeps `preference`; `false` when storage refused, which changes nothing now. */
export function writePreference(
  preference: Preference,
  storage: () => Store = () => window.localStorage,
): boolean {
  try {
    storage().setItem(PREFERENCE_KEY, JSON.stringify(preference));
    return true;
  } catch {
    return false;
  }
}

/** What the panel's state needs from outside. */
export interface PanelShell {
  /** The reader's saved visual signature, or `null` when there is none. */
  saved: SignatureImage | null;
  /** `sign_preview` for these choices. A refusal is thrown, with the signing's words. */
  preview(image: SignatureImage | null, options: AppearanceOptions): Promise<SignaturePreview>;
  /** Puts a finished preview on screen. */
  show(preview: SignaturePreview, current: () => boolean): void | Promise<void>;
  /** Where the preference is kept. */
  storage?: () => Store;
}

/** Where the preview stands, for the words under it and for *Place on page*. */
export type PreviewState =
  { kind: "drawing" } | { kind: "shown" } | { kind: "refused"; why: string };

/**
 * The panel's state, with no DOM: what is chosen, the preview's standing, and
 * what *Place on page* answers.
 *
 * **The latest preview wins.** Each change starts a preview and numbers it; an
 * answer for an earlier number is dropped, so a slow render for the choices
 * two clicks ago cannot paint over the current one --- nor, after the panel
 * has closed, paint at all.
 */
export class AppearancePanel {
  source: ImageSource;
  drawn: SignatureImage | null = null;
  options: AppearanceOptions;
  remember = false;
  state: PreviewState = { kind: "drawing" };
  #generation = 0;
  #closed = false;

  constructor(
    private readonly shell: PanelShell,
    preference: Preference = readPreference(shell.storage),
  ) {
    this.options = { ...preference.options };
    // A preference for the saved image with none saved is words alone: the
    // reader is not asked to draw one before they can sign.
    this.source = preference.image === "saved" && shell.saved ? "saved" : "none";
  }

  /** The image the choices draw. */
  image(): SignatureImage | null {
    if (this.source === "saved") return this.shell.saved;
    if (this.source === "drawn") return this.drawn;
    return null;
  }

  /** Chooses where the image comes from; a source with nothing in it is ignored. */
  setSource(source: ImageSource): boolean {
    if (source === "saved" && !this.shell.saved) return false;
    if (source === "drawn" && !this.drawn) return false;
    this.source = source;
    return true;
  }

  get hasSaved(): boolean {
    return this.shell.saved !== null;
  }

  savedChanged(image: SignatureImage | null): void {
    this.shell.saved = image;
    if (!image && this.source === "saved") this.source = "none";
  }

  /** An image drawn or imported in this panel, which becomes the one shown. */
  useDrawn(image: SignatureImage): void {
    this.drawn = image;
    this.source = "drawn";
  }

  setLine(line: Line, on: boolean): void {
    this.options[line] = on;
  }

  setReason(text: string): void {
    this.#generation++;
    this.state = { kind: "drawing" };
    this.options.reason = text;
  }

  setLocation(text: string): void {
    this.#generation++;
    this.state = { kind: "drawing" };
    this.options.location = text;
  }

  /** Whether *Place on page* may be pressed: not while the choices are refused. */
  canContinue(): boolean {
    return !this.#closed && this.state.kind !== "refused";
  }

  /** Draws the current choices; resolves when this preview is shown, refused or superseded. */
  async refresh(): Promise<void> {
    if (this.#closed) return;
    const generation = ++this.#generation;
    this.state = { kind: "drawing" };
    const options = { ...this.options };
    try {
      const preview = await this.shell.preview(this.image(), options);
      if (this.#closed || generation !== this.#generation) return;
      await this.shell.show(preview, () => !this.#closed && generation === this.#generation);
      if (this.#closed || generation !== this.#generation) return;
      this.state = { kind: "shown" };
    } catch (error) {
      if (this.#closed || generation !== this.#generation) return;
      this.state = { kind: "refused", why: spokenError(error) };
    }
  }

  /** The answer for *Place on page*, keeping the choices first when asked to. */
  finish(): Appearance {
    this.#closed = true;
    if (this.remember) {
      writePreference(
        { image: this.source === "none" ? "none" : "saved", options: { ...this.options } },
        this.shell.storage,
      );
    }
    return { image: this.image(), options: { ...this.options } };
  }

  /** Cancel: nothing is remembered, and no preview still on its way is shown. */
  cancel(): void {
    this.#closed = true;
  }
}

/** Paints a preview's PNG onto a canvas, decoded by the webview. */
export async function paintPreview(
  canvas: HTMLCanvasElement,
  preview: SignaturePreview,
  current: () => boolean,
): Promise<void> {
  const bitmap = await createImageBitmap(
    new Blob([new Uint8Array(preview.png)], { type: "image/png" }),
  );
  try {
    if (!current()) return;
    canvas.width = preview.width;
    canvas.height = preview.height;
    const context = canvas.getContext("2d");
    context?.clearRect(0, 0, canvas.width, canvas.height);
    context?.drawImage(bitmap, 0, 0);
  } finally {
    bitmap.close();
  }
}

/** What {@link askAppearance} needs from the shell. */
export interface AskShell {
  saved: SignatureImage | null;
  fieldSize?: [number, number] | null;
  preview(
    image: SignatureImage | null,
    options: AppearanceOptions,
    size: [number, number],
  ): ReturnType<PanelShell["preview"]>;
  /** The Phase 4 drawing dialog: an image, or `null` when it was cancelled. */
  draw(savedChanged: (image: SignatureImage | null) => void): Promise<SignatureImage | null>;
  storage?: () => Store;
  /** Replaces {@link paintPreview}, for a test with no decoder. */
  paint?: (
    canvas: HTMLCanvasElement,
    preview: SignaturePreview,
    current: () => boolean,
  ) => void | Promise<void>;
  /** How long typing waits before the preview is redrawn, in milliseconds. */
  typingDelay?: number;
}

/**
 * The panel as a modal dialog: the preview, the image, the three lines, the
 * reason and location, *Remember as my default*, Cancel and *Place on page*.
 *
 * Built from `textContent` and `value` only. Answers the choices, or `null`
 * for Cancel or Escape --- after which nothing is remembered and nothing still
 * drawing is shown.
 */
export function askAppearance(shell: AskShell): Promise<Appearance | null> {
  const previous = document.activeElement as HTMLElement | null;
  const canvas = document.createElement("canvas");
  const paint = shell.paint ?? paintPreview;
  const size = shell.fieldSize ?? PREVIEW_SIZE;
  const displayScale = Math.min(1, 320 / Math.max(1, size[0]), 180 / Math.max(1, size[1]));
  const panel = new AppearancePanel({
    saved: shell.saved,
    preview: (image, options) => shell.preview(image, options, size),
    show: (preview, current) => paint(canvas, preview, current),
    ...(shell.storage ? { storage: shell.storage } : {}),
  });

  const dialog = document.createElement("dialog");
  dialog.className = "sign-appearance-dialog tpdf-dialog";
  const said = TEXT();
  dialog.setAttribute("aria-label", said.title);
  const heading = document.createElement("h2");
  heading.textContent = said.title;
  const help = paragraph("tpdf-dialog-intro", shell.fieldSize ? said.fieldHelp : said.help);

  canvas.setAttribute("role", "img");
  canvas.setAttribute("aria-label", said.preview);
  canvas.width = Math.max(1, Math.round(size[0] * displayScale * 2));
  canvas.height = Math.max(1, Math.round(size[1] * displayScale * 2));
  canvas.style.cssText =
    `max-width:100%;width:${size[0] * displayScale}px;height:auto;display:block;margin:0 auto;` +
    "background:white;border:1px solid #999;border-radius:6px;margin-top:14px";
  const status = paragraph("tpdf-dialog-hint", "");
  status.setAttribute("role", "status");
  status.style.cssText = "min-height:1.5em;margin:6px 0 0;text-align:center";

  const sets: HTMLDivElement[] = [];
  /**
   * A section in `dialog.css`, a group a screen reader names by its label,
   * with its controls in one row that wraps. Answers the row. Not a fieldset:
   * WebKit draws a legend into the fieldset's border, which took the line
   * between sections away and left a gap under each label.
   */
  const group = (label: string) => {
    const set = section(label);
    set.setAttribute("role", "group");
    set.setAttribute("aria-label", label);
    const controls = row();
    set.append(controls);
    sets.push(set);
    return controls;
  };

  // The image.
  const images = group(said.image);
  const radio = (value: ImageSource, text: string) => {
    const input = document.createElement("input");
    input.type = "radio";
    input.name = "sign-appearance-image";
    input.value = value;
    images.append(option(input, text));
    return input;
  };
  const saved = radio("saved", said.savedImage);
  const drawn = radio("drawn", said.drawnImage);
  const none = radio("none", said.noImage);
  const draw = button(said.draw);
  images.append(draw);

  // The lines.
  const lines = group(said.text);
  const check = (line: Line, text: string) => {
    const input = document.createElement("input");
    input.type = "checkbox";
    input.name = `sign-appearance-${line}`;
    lines.append(option(input, text));
    return input;
  };
  const checks: Record<Line, HTMLInputElement> = {
    label: check("label", said.labelLine),
    name: check("name", said.nameLine),
    date: check("date", said.dateLine),
  };

  // The reason and location.
  const notes = group(said.optional);
  const field = (name: string, text: string) => {
    const input = document.createElement("input");
    input.type = "text";
    input.name = name;
    input.maxLength = MAX_NOTE_CHARS;
    input.placeholder = text;
    input.setAttribute("aria-label", text);
    notes.append(input);
    return input;
  };
  const reason = field("sign-appearance-reason", said.reason);
  const location = field("sign-appearance-location", said.location);

  const remember = document.createElement("input");
  remember.type = "checkbox";
  remember.name = "sign-appearance-remember";
  const keeping = option(remember, said.remember);
  keeping.style.marginTop = "14px";

  const cancel = button(said.cancel);
  const place = button(shell.fieldSize ? said.accept : said.place, true);

  dialog.append(heading, help, canvas, status, ...sets, keeping, footer(cancel, place));
  document.body.append(dialog);

  /** Puts the state back on the controls. */
  const render = () => {
    saved.disabled = !panel.hasSaved;
    drawn.disabled = !panel.drawn;
    saved.checked = panel.source === "saved";
    drawn.checked = panel.source === "drawn";
    none.checked = panel.source === "none";
    for (const line of ["label", "name", "date"] as const)
      checks[line].checked = panel.options[line];
    const state = panel.state;
    status.textContent =
      // A refusal is the worker's sentence, shown as it came.
      state.kind === "drawing" ? said.drawing : state.kind === "refused" ? state.why : "";
    place.disabled = !panel.canContinue();
  };
  let pending: Promise<void>;
  let typing: ReturnType<typeof setTimeout> | undefined;
  const redraw = () => {
    clearTimeout(typing);
    typing = undefined;
    pending = panel.refresh();
    render();
    void pending.then(render);
  };
  const redrawSoon = () => {
    render();
    clearTimeout(typing);
    typing = setTimeout(redraw, shell.typingDelay ?? 200);
  };

  reason.value = panel.options.reason;
  location.value = panel.options.location;
  for (const input of [saved, drawn, none]) {
    input.addEventListener("change", () => {
      if (input.checked) panel.setSource(input.value as ImageSource);
      redraw();
    });
  }
  for (const line of ["label", "name", "date"] as const) {
    checks[line].addEventListener("change", () => {
      panel.setLine(line, checks[line].checked);
      redraw();
    });
  }
  reason.addEventListener("input", () => {
    panel.setReason(reason.value);
    redrawSoon();
  });
  location.addEventListener("input", () => {
    panel.setLocation(location.value);
    redrawSoon();
  });
  remember.addEventListener("change", () => {
    panel.remember = remember.checked;
  });
  draw.addEventListener("click", () => {
    void shell
      .draw((image) => {
        panel.savedChanged(image);
        redraw();
      })
      .then((image) => {
        if (image) panel.useDrawn(image);
        redraw();
      });
  });

  return new Promise((resolve) => {
    let settled = false;
    const finish = (answer: Appearance | null) => {
      if (settled) return;
      settled = true;
      clearTimeout(typing);
      if (answer === null) panel.cancel();
      dialog.close();
      dialog.remove();
      previous?.focus();
      resolve(answer);
    };
    cancel.addEventListener("click", () => finish(null));
    const placeChosen = async (): Promise<void> => {
      if (typing !== undefined) redraw();
      const validating = pending;
      await validating;
      // A cancellation or a later change supersedes the choices accepted here.
      if (settled || typing !== undefined || validating !== pending || panel.state.kind !== "shown")
        return;
      finish(panel.finish());
    };
    place.addEventListener("click", () => void placeChosen());
    dialog.addEventListener("cancel", (event) => {
      event.preventDefault();
      finish(null);
    });
    dialog.addEventListener("close", () => finish(null));
    dialog.addEventListener("keydown", (event) => event.stopPropagation());
    dialog.showModal();
    redraw();
    place.focus();
  });
}
