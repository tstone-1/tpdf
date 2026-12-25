import type { EditState } from "./edits";
import type { Anchor } from "./popup";
import type { FieldEdited, FieldProps } from "./savedfields";
import { emptySignatureFields } from "./signfield";
import { catalog } from "./i18n";
import { spoken } from "./said";

const TEXT = catalog({
  "en-US": {
    answerMismatch: "The answer does not match this field.",
    chooseNoDuplicates: "Choose available options without duplicates.",
    chooseOne: "Choose one option.",
    chooseOneRadio: "Choose one radio button.",
    chooseAnOption: "Choose an option",
    answerTooBig: "A form answer is limited to 16 KB.",
    answerTooLong: "This answer exceeds the field's maximum length.",
    softHyphen: "Remove the soft hyphen or use an ordinary hyphen.",
    westernOnly: "This field supports Western European characters only.",
    oneLine: "This field accepts one line only.",
    sign: "Sign",
    signField: (name: string) => `Sign ${name}`,
    theSignatureField: "the signature field",
    signWithCertificate: (name: string) => `Sign ${name} with a certificate`,
    formField: "Form field",
    saveToChoose: "Save the document to choose this.",
    answerRefused: "This answer was refused. Correct it before saving or switching documents.",
    noFormFields: "This document has no supported editable form fields.",
  },
  "de-DE": {
    answerMismatch: "Die Antwort passt nicht zu diesem Feld.",
    chooseNoDuplicates: "Wähle verfügbare Optionen ohne Doppelungen.",
    chooseOne: "Wähle eine Option.",
    chooseOneRadio: "Wähle ein Optionsfeld.",
    chooseAnOption: "Option wählen",
    answerTooBig: "Eine Formularantwort ist auf 16 KB begrenzt.",
    answerTooLong: "Diese Antwort überschreitet die maximale Länge des Felds.",
    softHyphen:
      "Entfernen Sie den bedingten Trennstrich oder verwenden Sie einen normalen Bindestrich.",
    westernOnly: "Dieses Feld unterstützt nur westeuropäische Zeichen.",
    oneLine: "Dieses Feld nimmt nur eine Zeile auf.",
    sign: "Signieren",
    signField: (name: string) => `${name} signieren`,
    theSignatureField: "das Signaturfeld",
    signWithCertificate: (name: string) => `${name} mit einem Zertifikat signieren`,
    formField: "Formularfeld",
    saveToChoose: "Speichere das Dokument, um dies zu wählen.",
    answerRefused:
      "Diese Antwort wurde abgelehnt. Korrigiere sie, bevor du speicherst oder das Dokument wechselst.",
    noFormFields: "Dieses Dokument hat keine unterstützten bearbeitbaren Formularfelder.",
  },
  "tr-TR": {
    answerMismatch: "Yanıt bu alana uymuyor.",
    chooseNoDuplicates: "Sunulan seçenekleri yinelemeden seçin.",
    chooseOne: "Bir seçenek seçin.",
    chooseOneRadio: "Bir seçenek düğmesi seçin.",
    chooseAnOption: "Bir seçenek seçin",
    answerTooBig: "Form yanıtı 16 KB ile sınırlı.",
    answerTooLong: "Bu yanıt alanın en fazla uzunluğunu aşıyor.",
    softHyphen: "Yumuşak tireyi silin ya da normal tire kullanın.",
    westernOnly: "Bu alan yalnız Batı Avrupa karakterlerini destekliyor.",
    oneLine: "Bu alan yalnız tek satır kabul ediyor.",
    sign: "İmzala",
    signField: (name) => `İmzala: ${name}`,
    theSignatureField: "imza alanı",
    signWithCertificate: (name) => `Sertifikayla imzala: ${name}`,
    formField: "Form alanı",
    saveToChoose: "Bunu seçmek için belgeyi kaydedin.",
    answerRefused: "Bu yanıt kabul edilmedi. Kaydetmeden ya da belge değiştirmeden önce düzeltin.",
    noFormFields: "Bu belgede desteklenen, düzenlenebilir form alanı yok.",
  },
  "de-DE-formal": {
    chooseNoDuplicates: "Wählen Sie verfügbare Optionen ohne Doppelungen.",
    chooseOne: "Wählen Sie eine Option.",
    chooseOneRadio: "Wählen Sie ein Optionsfeld.",
    saveToChoose: "Speichern Sie das Dokument, um dies zu wählen.",
    answerRefused:
      "Diese Antwort wurde abgelehnt. Korrigieren Sie sie, bevor Sie speichern oder das Dokument wechseln.",
  },
});

/** Option indices preserve choices whose export values happen to be equal. */
export type FormValue = string | boolean | number[];
export type FormControl =
  | { kind: "text" | "checkbox" | "unsupported" }
  /** A signature field: a place for a signature while `signed` is false. */
  | { kind: "signature"; signed: boolean }
  | {
      kind: "radio";
      index: number;
      states: number[][];
      exports?: string[];
      unison: boolean;
      no_toggle_off: boolean;
    }
  | {
      kind: "choice";
      options: { export: string; label: string }[];
      combo: boolean;
      editable: boolean;
      multiple: boolean;
    };

/** The string a recipient sees when this button is the form's answer. */
export function radioExport(
  control: Extract<FormControl, { kind: "radio" }>,
  index: number,
): string {
  const explicit = control.exports?.[index];
  if (explicit !== undefined) return explicit;
  const bytes = new Uint8Array(control.states[index] ?? []);
  try {
    return new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(bytes);
  } catch {
    return Array.from(bytes, (byte) => String.fromCharCode(byte)).join("");
  }
}

/** Mirrors the worker's AcroForm reply. Object ids name shared fields. */
export interface FormWidget {
  /** Physical points per native page unit. Absent for unit scale. */
  unit?: number;
  object: [number, number];
  widget: [number, number];
  page: number;
  rect: [number, number, number, number];
  display_rect: [number, number, number, number];
  name: string;
  value: FormValue;
  control: FormControl;
  multiline: boolean;
  max_length: number | null;
  reason: string | null;
  /** Whether the annotation flags suppress this widget on screen. */
  hidden?: boolean;
  /** The field's `/TU`; empty for none. */
  tooltip?: string;
  required?: boolean;
  read_only?: boolean;
  align?: FormAlign;
  /** The text size the field declares, in points; `null` for one that follows its height. */
  text_size?: number | null;
  /** What a text field holds after a reset; empty for none. */
  default_value?: string;
  /** Quarter turns the field declares its drawing is turned by, as its page is. */
  turns?: number;
}
/** Where a field's text sits between its left and right edges. */
export type FormAlign = "left" | "center" | "right";
export interface Form {
  widgets: FormWidget[];
}
export interface FormChange {
  object: [number, number];
  value: FormValue;
}

export function fieldKey(object: readonly [number, number]): string {
  return object.join(":");
}

/** Distinguishes clearing a value from leaving it unchanged, including undo. */
export function fieldValue(widget: FormWidget, changes: readonly FormChange[]): FormValue {
  return (
    changes.find((change) => fieldKey(change.object) === fieldKey(widget.object))?.value ??
    widget.value
  );
}

/**
 * What a field's control shows: its pending answer or the file's, and for a
 * text field that would hold nothing, the default value a reader has just
 * given it. The save answers such a field with the default, so the control
 * says so before it.
 *
 * `widgets` are the form's, because a field's properties are held under one
 * of its widgets and that need not be this one. It may be one a reader has
 * removed: the field keeps what was set under it.
 */
export function shownValue(
  widget: FormWidget,
  changes: readonly FormChange[],
  fields: readonly FieldEdited[],
  widgets: readonly FormWidget[],
): FormValue {
  const value = fieldValue(widget, changes);
  if (widget.control.kind === "choice") {
    const choices = shownChoices(widget, fields, widgets);
    return Array.isArray(value) && choices
      ? standingChoice(widget.control.options, choices, value)
      : value;
  }
  if (value !== "" || widget.control.kind !== "text") return value;
  return given(widget, fields, widgets, "default_value") ?? "";
}

/** One part of the properties a reader has given a field, held under any of its widgets. */
function given<K extends keyof FieldProps>(
  widget: FormWidget,
  fields: readonly FieldEdited[],
  widgets: readonly FormWidget[],
  part: K,
): FieldProps[K] | undefined {
  // New edits address the terminal field. A widget-addressed edit from an
  // earlier caller still applies to every widget of the same field.
  const direct = fields.find((edit) => fieldKey(edit.object) === fieldKey(widget.object))?.props?.[
    part
  ];
  if (direct !== undefined || fields.length === 0) return direct;
  const own = widgets.filter((other) => fieldKey(other.object) === fieldKey(widget.object));
  return fields.find(
    (edit) =>
      edit.props?.[part] !== undefined &&
      own.some((other) => fieldKey(other.widget) === fieldKey(edit.object)),
  )?.props?.[part];
}

/**
 * One choice a list offers. `index` is its place among the file's choices,
 * which is what an answer names until the save; `null` for a choice a reader
 * has just added, which the file does not have yet and so cannot be chosen.
 */
export interface ShownChoice {
  label: string;
  index: number | null;
}

/**
 * The choices a reader has just given a list, or `null` when its choices are
 * the file's. A choice whose label the file has takes the first place the
 * file has that label at: the save carries what is chosen from the old
 * choices to the new ones by label, and so does this.
 */
export function shownChoices(
  widget: FormWidget,
  fields: readonly FieldEdited[],
  widgets: readonly FormWidget[],
): ShownChoice[] | null {
  if (widget.control.kind !== "choice") return null;
  const to = given(widget, fields, widgets, "options");
  if (to === undefined) return null;
  const was = widget.control.options.map((option) => option.label);
  return to.map((label) => {
    const index = was.indexOf(label);
    return { label, index: index < 0 ? null : index };
  });
}

/**
 * What stays chosen under new choices: each chosen choice whose label the new
 * choices still have, at the place a control offers that label at. The rest
 * the save takes off, and the control says so before it.
 */
export function standingChoice(
  was: readonly { label: string }[],
  choices: readonly ShownChoice[],
  value: readonly number[],
): number[] {
  const kept = value
    .map((at) => choices.find((choice) => choice.label === was[at]?.label)?.index)
    .filter((at): at is number => typeof at === "number");
  return [...new Set(kept)].sort((a, b) => a - b);
}

/** Where a field's text sits: as a reader has just set it, or as the file has it. */
export function shownAlign(
  widget: FormWidget,
  fields: readonly FieldEdited[],
  widgets: readonly FormWidget[],
): FormAlign {
  return given(widget, fields, widgets, "align") ?? widget.align ?? "left";
}

/** Reports unsupported input before a tab switch or save can close its editor. */
export function answerError(widget: FormWidget, value: FormValue): string | null {
  if (widget.reason) return spoken(widget.reason);
  const control = widget.control;
  if (Array.isArray(value)) {
    if (control.kind !== "radio" && control.kind !== "choice") return TEXT().answerMismatch;
    const length = control.kind === "radio" ? control.states.length : control.options.length;
    if (
      value.some(
        (i, at) => !Number.isInteger(i) || i < 0 || i >= length || (at > 0 && i <= value[at - 1]!),
      )
    )
      return TEXT().chooseNoDuplicates;
    if ((control.kind === "radio" || !control.multiple || control.combo) && value.length > 1)
      return TEXT().chooseOne;
    if (control.kind === "radio" && control.no_toggle_off && !value.length)
      return TEXT().chooseOneRadio;
    return null;
  }
  if (
    control.kind === "radio" ||
    (control.kind === "choice" && (!control.editable || typeof value !== "string")) ||
    control.kind === "unsupported"
  )
    return TEXT().answerMismatch;
  if (control.kind !== "choice" && typeof value !== typeof widget.value)
    return TEXT().answerMismatch;
  if (typeof value === "boolean") return null;
  if (control.kind === "choice" && control.options.some((option) => option.export === value)) {
    return spoken("This text matches an option code. Select the option from the list.");
  }
  if (new TextEncoder().encode(value).length > 16384) return TEXT().answerTooBig;
  if (widget.max_length !== null && [...value].length > widget.max_length)
    return TEXT().answerTooLong;
  if (value.includes("\u00ad")) return TEXT().softHyphen;
  if (!/^[\x20-\x7e\xa0-\xff\n]*$/.test(value)) return TEXT().westernOnly;
  if (!widget.multiline && /[\r\n]/.test(value)) return TEXT().oneLine;
  return null;
}

interface TabTarget {
  list?: HTMLSelectElement | null;
  widget: FormWidget;
  frame: HTMLElement;
  input: HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement | HTMLButtonElement;
}

interface Mounted extends TabTarget {
  input: HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement;
  accepted: FormValue;
  /** The DOM may normalize a PDF string when displaying it (for example CRLF). */
  displayed: string;
  /** An explicit choice or radio clear survives refusal until accepted or replaced. */
  picked?: number[];
  pending: number;
  /** A list's choices as the control offers them, and the element that holds them. */
  choices: ShownChoice[];
  list: HTMLSelectElement | null;
}

/** Array identity changes at every IPC reply; equality is about the selected indices. */
export function sameAnswer(a: FormValue, b: FormValue): boolean {
  return Array.isArray(a) && Array.isArray(b)
    ? a.length === b.length && a.every((v, i) => v === b[i])
    : a === b;
}

/**
 * Where Tab takes the keyboard from the control at `at`, going `step` along
 * the controls.
 *
 * The next control that can take it, and not simply the next: one whose field
 * is being changed has no place on the page and is put away, and a control
 * that is put away or withheld takes no keyboard, so a Tab sent to it went
 * nowhere and said nothing. `placed` answers whether a control has a place at
 * all, without moving anything. `reach` brings one into view and answers
 * whether it can then take the keyboard; it is asked only of a control that is
 * placed, since it scrolls the page.
 *
 * `to` is the control, or null when none further on can take the keyboard.
 * `further` is whether there are controls further on at all: with none the
 * key is the web view's, which leaves the form as it does from any last
 * field, and with some that cannot be reached the keyboard stays where it is.
 * `moved` is whether `reach` was asked of a control that then could not take
 * it, which has scrolled the page away from the one the reader is in.
 */
export function tabStop<T>(
  controls: readonly T[],
  at: number,
  step: 1 | -1,
  placed: (control: T) => boolean,
  reach: (control: T) => boolean,
): { to: T | null; further: boolean; moved: boolean } {
  let further = false;
  let moved = false;
  if (at < 0) return { to: null, further, moved };
  for (let next = at + step; next >= 0 && next < controls.length; next += step) {
    const control = controls[next] as T;
    further = true;
    if (!placed(control)) continue;
    if (reach(control)) return { to: control, further, moved };
    moved = true;
  }
  return { to: null, further, moved };
}

/**
 * A radio group as an arrow key goes round it from the button at `at`: that
 * button first, then the others in the order the key reaches them, round the
 * end and back. {@link tabStop} then finds the first of them that is shown.
 */
export function ringFrom<T>(group: readonly T[], at: number, step: 1 | -1): T[] {
  const here = group[at];
  if (here === undefined) return [];
  const ahead =
    step === 1
      ? [...group.slice(at + 1), ...group.slice(0, at)]
      : [...group.slice(0, at).reverse(), ...group.slice(at + 1).reverse()];
  return [here, ...ahead];
}

function entryText(kind: FormWidget["control"], value: FormValue): string | undefined {
  if (typeof value === "string") return value;
  if (kind.kind === "choice" && Array.isArray(value))
    return value.map((i) => kind.options[i]!.label).join(", ");
  return undefined;
}

let nextLayerId = 0;

/** Native page controls. Editing commits once on blur; pending text survives repaint. */
export class FormLayer {
  private readonly node = document.createElement("div");
  private readonly tabOrder: TabTarget[] = [];
  private readonly controls: Mounted[] = [];
  /** A button over each empty signature field, which signs it. */
  private readonly places: { widget: FormWidget; button: HTMLButtonElement }[] = [];
  private changes: readonly FormChange[] = [];
  private fields: readonly FieldEdited[] = [];
  private disposed = false;
  private readonly pending = new Set<Promise<void>>();
  private readonly drafts = new Set<Mounted>();

  get hasDraft(): boolean {
    return this.drafts.size > 0 || this.pending.size > 0;
  }

  constructor(
    host: HTMLElement,
    form: Form,
    private readonly anchor: (
      widget: FormWidget,
    ) => (Anchor & { clip?: string; scale?: number }) | null,
    private readonly change: (object: [number, number], value: FormValue) => Promise<void>,
    private readonly reveal: (widget: FormWidget) => void,
    private readonly error: (message: string) => void,
    /** Signs an empty signature field. Without it such a field is offered nothing. */
    private readonly sign?: (widget: FormWidget) => void,
  ) {
    this.node.className = "form-fields";
    this.node.style.cssText =
      "position:absolute;inset:0;pointer-events:none;overflow:hidden;z-index:3";
    host.append(this.node);
    // A split view can mount the same PDF object numbers twice in this document.
    const prefix = `form-${++nextLayerId}`;
    const signable = new Set(this.sign ? emptySignatureFields(form) : []);
    const blocked = new Set(
      form.widgets.filter((w) => w.reason !== null).map((w) => fieldKey(w.object)),
    );
    for (const widget of form.widgets) {
      // A place for a signature is pressed, not typed into.
      if (signable.has(widget)) {
        if (widget.hidden) continue;
        const button = document.createElement("button");
        button.type = "button";
        button.className = "form-sign";
        button.textContent = TEXT().sign;
        button.setAttribute(
          "aria-label",
          TEXT().signField(widget.name || TEXT().theSignatureField),
        );
        button.title = widget.tooltip || TEXT().signWithCertificate(widget.name);
        button.style.cssText =
          "position:absolute;box-sizing:border-box;margin:0;pointer-events:auto;cursor:pointer;border:1px dashed #4674be;border-radius:1px;background:#4674be1f;color:#27508f;font:12px Helvetica,Arial,sans-serif;min-width:0;min-height:0;overflow:hidden";
        button.addEventListener("pointerdown", (event) => event.stopPropagation());
        button.addEventListener("click", () => {
          if (!this.disposed) this.sign?.(widget);
        });
        const target = { widget, input: button, frame: button };
        this.tabOrder.push(target);
        button.addEventListener("keydown", (event) => {
          if (!(event.metaKey || event.ctrlKey)) event.stopPropagation();
          if (event.key === "Tab") this.tabFrom(target, event);
        });
        this.places.push({ widget, button });
        this.node.append(button);
        continue;
      }
      if (blocked.has(fieldKey(widget.object))) continue;
      const kind = widget.control;
      const input =
        kind.kind === "choice" && !kind.editable
          ? document.createElement("select")
          : widget.multiline
            ? document.createElement("textarea")
            : document.createElement("input");
      if (input instanceof HTMLInputElement) {
        input.type =
          kind.kind === "radio" ? "radio" : kind.kind === "checkbox" ? "checkbox" : "text";
        if (kind.kind === "radio")
          input.name = `${prefix}-${fieldKey(widget.object)}${kind.unison ? `-${kind.index}` : ""}`;
      }
      let list: HTMLSelectElement | null = null;
      if (kind.kind === "choice") {
        if (input instanceof HTMLSelectElement) {
          input.multiple = kind.multiple && !kind.combo;
          list = input;
        } else {
          list = document.createElement("select");
          input.dataset.editableChoice = "";
          list.setAttribute(
            "aria-label",
            `${widget.name || TEXT().formField}: ${TEXT().chooseAnOption}`,
          );
          list.style.cssText =
            "pointer-events:auto;box-sizing:border-box;min-width:0;width:1.8em;max-width:50%;font:inherit;padding:0";
        }
      }
      input.setAttribute("aria-label", widget.name || TEXT().formField);
      input.dataset.field = fieldKey(widget.object);
      input.autocomplete = "off";
      input.spellcheck = false;
      input.title = widget.tooltip || widget.name;
      if (widget.required) input.required = true;
      input.style.cssText =
        "position:absolute;box-sizing:border-box;margin:0;pointer-events:auto;border:1px solid #4674be88;border-radius:1px;background:#f4f7ff;color:#171717;padding:2px;font:12px Helvetica,Arial,sans-serif;resize:none;min-width:0;min-height:0";
      if (widget.align && widget.align !== "left") input.style.textAlign = widget.align;
      const frame = list && list !== input ? document.createElement("div") : input;
      if (frame !== input && list) {
        frame.style.position = "absolute";
        input.style.position = "static";
        input.style.flex = "1";
        frame.append(input, list);
      }
      this.node.append(frame);
      const control: Mounted = {
        widget,
        frame,
        input,
        accepted: widget.value,
        displayed: "",
        pending: 0,
        choices: [],
        list,
      };
      if (kind.kind === "choice")
        this.offer(
          control,
          kind.options.map((option, index) => ({ label: option.label, index })),
        );
      this.controls.push(control);
      this.tabOrder.push(control);
      this.put(control, widget.value);
      input.addEventListener("pointerdown", (event) => event.stopPropagation());
      const handleKey = (raw: Event) => {
        const event = raw as KeyboardEvent;
        // Save and application undo retain their usual meaning. Ordinary typing
        // must never reach the viewer's page-navigation shortcuts.
        if (!(event.metaKey || event.ctrlKey)) event.stopPropagation();
        if (kind.kind === "radio" && !kind.no_toggle_off && event.key === " ") {
          // Native radios suppress activation by Space when already checked.
          event.preventDefault();
          if (!event.repeat) input.click();
          return;
        }
        if (
          kind.kind === "radio" &&
          ["ArrowDown", "ArrowRight", "ArrowUp", "ArrowLeft"].includes(event.key)
        ) {
          const group = this.controls.filter(
            (c) => fieldKey(c.widget.object) === fieldKey(widget.object),
          );
          const direction = event.key === "ArrowDown" || event.key === "ArrowRight" ? 1 : -1;
          // The next button that is shown. An arrow key also answers, and it
          // must not answer with a button the reader cannot see.
          const ring = ringFrom(group, group.indexOf(control), direction);
          const stop = this.stopIn(ring, 0, 1);
          if (stop.to) {
            stop.to.input.focus({ preventScroll: true });
            stop.to.input.click();
          }
          if (!stop.to && stop.moved) {
            this.reveal(widget);
            this.layout();
          }
          event.preventDefault();
        }
        const withinCombo =
          frame !== input &&
          (event.shiftKey ? event.currentTarget === list : event.currentTarget === input);
        if (event.key === "Tab" && !withinCombo) {
          this.tabFrom(control, event);
        }
        if (event.key === "Escape" && (frame === input || event.currentTarget !== list)) {
          input.blur();
          event.preventDefault();
        }
      };
      input.addEventListener("keydown", handleKey);
      if (kind.kind === "radio" && !kind.no_toggle_off) {
        input.addEventListener("click", () => {
          const selected =
            Array.isArray(control.accepted) &&
            control.accepted.some(
              (index) =>
                index === kind.index ||
                (kind.unison && sameAnswer(kind.states[index]!, kind.states[kind.index]!)),
            );
          if (selected && !control.picked) {
            (input as HTMLInputElement).checked = false;
            control.picked = [];
            this.commitOne(control, false);
          }
        });
      }
      input.addEventListener("input", () => {
        if (kind.kind === "radio" && !(input as HTMLInputElement).checked) return;
        delete control.picked;
        if (sameAnswer(this.read(control), control.accepted)) this.drafts.delete(control);
        else this.drafts.add(control);
      });
      input.addEventListener("blur", () => {
        if (!this.disposed) this.commitOne(control, false);
      });
      input.addEventListener("change", () => {
        if (kind.kind === "radio" && !(input as HTMLInputElement).checked) return;
        delete control.picked;
        if (kind.kind === "radio") {
          // A new selection supersedes a refused clear on the same field.
          for (const sibling of this.controls) {
            if (
              sibling !== control &&
              sibling.picked &&
              fieldKey(sibling.widget.object) === fieldKey(widget.object)
            ) {
              delete sibling.picked;
              this.drafts.delete(sibling);
              sibling.input.setCustomValidity("");
            }
          }
        }
        if (kind.kind !== "text") this.commitOne(control, false);
      });
      if (list && list !== input) {
        const picker = list;
        picker.addEventListener("pointerdown", (event) => event.stopPropagation());
        picker.addEventListener("keydown", handleKey);
        picker.addEventListener("change", () => {
          if (picker.value === "") {
            input.value = "";
            control.picked = [];
            this.commitOne(control, false);
            return;
          }
          const index = Number(picker.value);
          const choice = control.choices.find((item) => item.index === index);
          if (!choice) return;
          input.value = choice.label;
          control.picked = [index];
          this.commitOne(control, false);
        });
      }
    }
    this.layout();
  }

  private tabFrom(target: TabTarget, event: KeyboardEvent): void {
    const stop = this.stopIn(this.tabOrder, this.tabOrder.indexOf(target), event.shiftKey ? -1 : 1);
    if (stop.further) event.preventDefault();
    if (stop.to) {
      const entry =
        event.shiftKey && stop.to.list && !stop.to.list.disabled ? stop.to.list : stop.to.input;
      entry.focus({ preventScroll: true });
    } else if (stop.moved) {
      this.reveal(target.widget);
      this.layout();
    }
  }

  /**
   * The next control in `order` that can take the keyboard: one with a place
   * on the page, shown once the page has been brought to it, and not
   * withheld. Tab and a radio group's arrow keys both ask here.
   */
  private stopIn<T extends TabTarget>(order: readonly T[], at: number, step: 1 | -1) {
    return tabStop(
      order,
      at,
      step,
      (one) => this.anchor(one.widget) !== null,
      (one) => {
        this.reveal(one.widget);
        this.layout();
        return one.frame.style.display !== "none" && !one.input.disabled;
      },
    );
  }

  /**
   * Fills a list with the choices it offers. One a reader has just added is
   * shown and cannot be chosen: an answer names a choice the file has.
   */
  private offer(control: Mounted, choices: ShownChoice[]): void {
    const kind = control.widget.control;
    if (kind.kind !== "choice" || !control.list) return;
    control.choices = choices;
    control.list.replaceChildren();
    if (!kind.combo) control.list.size = Math.max(2, Math.min(8, choices.length));
    if (kind.combo) {
      const empty = document.createElement("option");
      empty.value = "";
      empty.textContent = TEXT().chooseAnOption;
      control.list.append(empty);
    }
    const labels = new Set<string>();
    const duplicates = new Set<string>();
    for (const { label } of choices) {
      if (labels.has(label)) duplicates.add(label);
      labels.add(label);
    }
    for (const choice of choices) {
      const item = document.createElement("option");
      const index = choice.index;
      item.value = index === null ? "new" : String(index);
      item.textContent =
        index !== null && (duplicates.has(choice.label) || !choice.label)
          ? `${choice.label} (${kind.options[index]!.export}, #${index + 1})`
          : choice.label;
      if (index === null) {
        item.disabled = true;
        item.title = TEXT().saveToChoose;
      }
      control.list.append(item);
    }
  }

  private read(control: Mounted): FormValue {
    if (control.picked) return control.picked;
    const kind = control.widget.control;
    if (kind.kind === "radio") {
      if (!(control.input as HTMLInputElement).checked) return control.accepted;
      if (
        Array.isArray(control.accepted) &&
        kind.unison &&
        control.accepted.some((i) => sameAnswer(kind.states[i]!, kind.states[kind.index]!))
      )
        return control.accepted;
      return [kind.index];
    }
    if (control.input instanceof HTMLSelectElement) {
      // The list may be reordered in field properties. The journal uses original indices.
      return [...control.input.selectedOptions]
        .filter((o) => o.value !== "")
        .map((o) => Number(o.value))
        .sort((a, b) => a - b);
    }
    if (
      (kind.kind === "text" || kind.kind === "choice") &&
      control.input.value === control.displayed
    )
      return control.accepted;
    if (kind.kind === "choice" && kind.editable) {
      if (control.input.value === "") return [];
      const matches = control.choices.filter((choice) => choice.label === control.input.value);
      const index = matches.length === 1 ? matches[0]!.index : null;
      return index === null ? control.input.value : [index];
    }
    return kind.kind === "checkbox"
      ? (control.input as HTMLInputElement).checked
      : control.input.value;
  }

  private put(control: Mounted, value: FormValue): void {
    delete control.picked;
    const kind = control.widget.control;
    if (kind.kind === "radio" && Array.isArray(value)) {
      (control.input as HTMLInputElement).checked = value.some(
        (i) =>
          i === kind.index ||
          (kind.unison && sameAnswer(kind.states[i]!, kind.states[kind.index]!)),
      );
    } else if (control.input instanceof HTMLSelectElement && Array.isArray(value)) {
      for (const option of control.input.options)
        option.selected =
          option.value === "" ? value.length === 0 : value.includes(Number(option.value));
    } else if (typeof value === "boolean") (control.input as HTMLInputElement).checked = value;
    else {
      const text = entryText(kind, value);
      if (text !== undefined) control.input.value = text;
    }
    if (control.list && control.list !== control.input) {
      control.list.value = Array.isArray(value) && value.length ? String(value[0]) : "";
    }
    control.accepted = value;
    control.displayed = control.input.value;
  }

  private commitOne(control: Mounted, throwing: boolean): void {
    const value = this.read(control);
    this.drafts.delete(control);
    if (sameAnswer(value, control.accepted)) {
      control.input.setCustomValidity("");
      return;
    }
    const error = answerError(control.widget, value);
    if (error) {
      this.drafts.add(control);
      control.input.setCustomValidity(error);
      this.error(error);
      if (throwing) throw new Error(error);
      return;
    }
    control.input.setCustomValidity("");
    control.displayed = control.input.value;
    control.accepted = value;
    control.pending += 1;
    const task = this.change(control.widget.object, value)
      .then(() => {
        control.pending -= 1;
        if (this.disposed) return;
        const confirmed = fieldValue(control.widget, this.changes);
        if (!control.pending && !sameAnswer(confirmed, value)) {
          // Earlier submissions can also have been refused. Only the journal can
          // tell us which answer the reader is retrying against.
          const shown = shownValue(
            control.widget,
            this.changes,
            this.fields,
            this.controls.map((c) => c.widget),
          );
          control.accepted = shown;
          control.displayed = entryText(control.widget.control, shown) ?? "";
          this.drafts.add(control);
          control.input.setCustomValidity(TEXT().answerRefused);
        }
        this.update({ forms: [...this.changes], fields: [...this.fields] });
      })
      .finally(() => {
        this.pending.delete(task);
      });
    this.pending.add(task);
  }

  /** Flush before save, switching tabs, or closing the document. */
  commit(): void {
    for (const control of this.controls) this.commitOne(control, true);
  }

  /** Freeze editing during file writes without blurring an uncommitted draft. */
  setBusy(busy: boolean): void {
    for (const { button } of this.places) button.disabled = busy;
    for (const { widget, input, list } of this.controls) {
      if (list) list.disabled = busy;
      if (
        input instanceof HTMLSelectElement ||
        widget.control.kind === "radio" ||
        widget.control.kind === "checkbox"
      )
        input.disabled = busy;
      else input.readOnly = busy;
    }
  }

  /** Wait for validation before any operation can discard the mounted controls. */
  async settle(): Promise<void> {
    await Promise.all([...this.pending]);
    const invalid = this.controls.find((control) => control.input.validity.customError);
    if (invalid) throw new Error(invalid.input.validationMessage);
  }

  /** Backend state is authoritative after undo, redo and each completed edit. */
  update(state: Pick<EditState, "forms" | "fields">): void {
    this.changes = state.forms ?? [];
    this.fields = state.fields ?? [];
    const widgets = this.controls.map((control) => control.widget);
    for (const control of this.controls) {
      const clean =
        !control.pending &&
        sameAnswer(this.read(control), control.accepted) &&
        !control.input.validity.customError;
      const kind = control.widget.control;
      if (kind.kind === "choice") {
        const choices =
          shownChoices(control.widget, this.fields, widgets) ??
          kind.options.map((option, index) => ({ label: option.label, index }));
        if (JSON.stringify(choices) !== JSON.stringify(control.choices))
          this.offer(control, choices);
      }
      const align = shownAlign(control.widget, this.fields, widgets);
      control.input.style.textAlign = align === "left" ? "" : align;
      if (clean) this.put(control, shownValue(control.widget, this.changes, this.fields, widgets));
    }
    this.layout();
  }

  /** Uses the viewer's crop and rotation mapping; no second page layout. */
  layout(): void {
    const height = this.node.clientHeight;
    for (const control of this.controls) {
      const box = this.anchor(control.widget);
      const visible = box && box.bottom >= 0 && box.top <= height;
      const display = visible ? (control.frame === control.input ? "block" : "flex") : "none";
      if (control.frame.style.display !== display) control.frame.style.display = display;
      if (!box || !visible) continue;
      const scale = box.scale ?? 1;
      Object.assign(control.frame.style, {
        fontSize: `${12 * scale}px`,
        clipPath: box.clip ?? "none",
        left: `${box.left}px`,
        top: `${box.top}px`,
        width: `${box.right - box.left}px`,
        height: `${box.bottom - box.top}px`,
      });
      control.input.style.fontSize = `${12 * scale}px`;
      control.input.style.padding = `${2 * scale}px`;
    }
    for (const { widget, button } of this.places) {
      const box = this.anchor(widget);
      const visible = box && box.bottom >= 0 && box.top <= height;
      const display = visible ? "block" : "none";
      if (button.style.display !== display) button.style.display = display;
      if (!box || !visible) continue;
      Object.assign(button.style, {
        fontSize: `${12 * (box.scale ?? 1)}px`,
        clipPath: box.clip ?? "none",
        left: `${box.left}px`,
        top: `${box.top}px`,
        width: `${box.right - box.left}px`,
        height: `${box.bottom - box.top}px`,
      });
    }
  }

  /** Palette access also brings an off-screen field into view. */
  focus(): void {
    const first = this.controls.find((control) => this.anchor(control.widget) !== null);
    if (!first) {
      this.error(TEXT().noFormFields);
      return;
    }
    this.reveal(first.widget);
    this.layout();
    first.input.focus({ preventScroll: true });
  }

  destroy(): void {
    this.disposed = true;
    this.node.remove();
  }
}
