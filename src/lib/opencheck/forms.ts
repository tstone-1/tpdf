/**
 * The form phases: filling a form, and a form on the side the reader is not in.
 *
 * One part of the open check, split out of `opencheck.ts` on 2026-12-06,
 * which runs it; that file says what the check is and how it is run.
 */

import { call } from "../ipc";
import { fieldKey } from "../forms";
import { pause, settle } from "../checkreport";
import { isMac } from "../keys";
import type { OpenCheckHost } from "../opencheck";
import { report, SETTLE_MS, sideProbe } from "./common";

/** The phases `forms-mixed`, `forms`. */
export async function formsCheck(
  host: OpenCheckHost,
  phase: string,
  expected: string,
): Promise<void> {
  const check = (name: string, ok: boolean) => report.check(name, ok, "form workflow");
  const [first, second] = expected.split("|");
  if (!first || !second) throw new Error("two disposable form paths required");
  await host.open(first);
  const a = host.tabs()[0];
  if (!a) throw new Error("first document did not open");
  const field = () => document.querySelector<HTMLInputElement>('.form-fields input[type="text"]');
  if (!(await settle(() => !!field(), SETTLE_MS))) throw new Error("form controls did not mount");
  host.run("edit.fillForm");
  check("the palette focuses a form field", document.activeElement === field());
  field()!.value = "Grüße";
  // Switching while typing must flush to A before B becomes active.
  await host.open(second);
  const b = host.tabs().find((tab) => tab.id !== a.id)!;
  check("the second document has no form edits", (host.edits()?.state.forms?.length ?? 0) === 0);
  await host.activate(a.id);
  if (!(await settle(() => field()?.value === "Grüße", SETTLE_MS)))
    throw new Error("the typed answer was lost on tab switch");
  check(
    "the answer belongs to the original tab",
    host.edits()?.state.forms?.[0]?.value === "Grüße",
  );
  host.run("edit.undo");
  await host.idle();
  check("undo restores the file's answer", field()?.value === "OLD");
  host.run("edit.redo");
  await host.idle();
  check("redo restores the typed answer", field()?.value === "Grüße");
  const checkbox = document.querySelector<HTMLInputElement>('.form-fields input[type="checkbox"]')!;
  checkbox.click();
  await host.idle();
  check(
    "a checkbox records a boolean answer",
    host.edits()?.state.forms?.some((f) => f.value === true) === true,
  );
  field()!.focus();
  field()!.dispatchEvent(
    new KeyboardEvent("keydown", { key: "Tab", bubbles: true, cancelable: true }),
  );
  check("Tab reaches the next field", document.activeElement === checkbox);
  const combo = () =>
    document.querySelector<HTMLSelectElement>(".form-fields select:not([multiple])");
  const list = () => document.querySelector<HTMLSelectElement>(".form-fields select[multiple]");
  const radios = () => [
    ...document.querySelectorAll<HTMLInputElement>('.form-fields input[type="radio"]'),
  ];
  const single = () =>
    document.querySelector<HTMLSelectElement>(".form-fields select[size]:not([multiple])");
  const custom = () =>
    document.querySelector<HTMLInputElement>(".form-fields input[data-editable-choice]");
  const sourceForm = await call("document_form", { doc: a.id });
  const mixed =
    phase === "forms-mixed" ||
    sourceForm.widgets.some((widget) => widget.control.kind === "choice");
  if (mixed) {
    const hasControls = radios().length === 2 && !!combo() && !!list() && !!single() && !!custom();
    check("mixed controls were discovered", hasControls);
    if (!hasControls) return;
    radios()[1]!.click();
    await host.idle();
    check("choosing a radio clears its sibling", radios()[1]!.checked && !radios()[0]!.checked);
    host.run("edit.undo");
    await host.idle();
    check("undo restores the radio group", radios()[0]!.checked && !radios()[1]!.checked);
    host.run("edit.redo");
    await host.idle();
    check("redo restores the radio choice", radios()[1]!.checked && !radios()[0]!.checked);
    combo()!.value = "1";
    combo()!.dispatchEvent(new Event("change"));
    await host.idle();
    check(
      "dropdown uses the display label",
      combo()!.selectedOptions[0]?.textContent === "Second label",
    );
    for (const option of list()!.options)
      option.selected = option.value === "0" || option.value === "2";
    list()!.dispatchEvent(new Event("change"));
    await host.idle();
    check(
      "a list journals multiple selected indices",
      host
        .edits()
        ?.state.forms?.some((f) => Array.isArray(f.value) && f.value.join(",") === "0,2") === true,
    );
    single()!.value = "2";
    single()!.dispatchEvent(new Event("change"));
    await host.idle();
    check(
      "a single-selection list selects one item",
      single()!.selectedOptions.length === 1 && single()!.value === "2",
    );
    custom()!.value = "Custom answer";
    custom()!.dispatchEvent(new Event("change"));
    await host.idle();
    check(
      "an editable dropdown accepts custom text",
      host.edits()?.state.forms?.some((f) => f.value === "Custom answer") === true,
    );
    host.run("edit.undo");
    await host.idle();
    check("undo restores an editable dropdown option", custom()?.value === "Alpha");
    host.run("edit.redo");
    await host.idle();
    check("redo restores custom dropdown text", custom()?.value === "Custom answer");
    await host.activate(b.id);
    await host.activate(a.id);
    if (!(await settle(() => !!combo() && !!list() && radios().length === 2, SETTLE_MS)))
      throw new Error("mixed controls did not remount");
    check(
      "choice answers survive tab switching",
      combo()?.value === "1" &&
        list()?.selectedOptions.length === 2 &&
        radios()[1]?.checked === true,
    );
  }
  host.run("file.save");
  check(
    "saving freezes form edits",
    field()?.readOnly === true &&
      document.querySelector<HTMLInputElement>('.form-fields input[type="checkbox"]')?.disabled ===
        true,
  );
  await host.idle();
  if (!(await settle(() => field()?.value === "Grüße", SETTLE_MS)))
    throw new Error(
      `the saved field did not reopen: ${document.querySelector(".error")?.textContent ?? "no error shown"}`,
    );
  check("save resets the journal", host.edits()?.state.dirty === false);
  check("saved controls are editable again", field()?.readOnly === false);
  const form = await call("document_form", { doc: host.edits()!.doc });
  check(
    "both shared widgets reopen with the saved answer",
    form.widgets.filter((w) => w.value === "Grüße").length === 2,
  );
  check(
    "the checkbox reopens checked",
    form.widgets.some((w) => w.value === true),
  );
  if (mixed) {
    check("saved dropdown preserves the second duplicate export", combo()?.value === "1");
    check(
      "saved list preserves both selections",
      [...list()!.selectedOptions].map((o) => o.value).join(",") === "0,2",
    );
    check(
      "saved radio group has exactly one selected button",
      radios()[1]?.checked === true && radios()[0]?.checked === false,
    );
    check(
      "saved choices remain choice fields",
      form.widgets.filter((w) => w.control.kind === "choice").length === 4,
    );
    check(
      "single-list and custom dropdown answers reopen",
      single()?.value === "2" && custom()?.value === "Custom answer",
    );
  }
  const current = host.edits()!;
  await host.activate(b.id);
  check(
    "saving did not change the other tab",
    (host.edits()?.state.forms?.length ?? 0) === 0 && host.edits()?.state.dirty === false,
  );
  const untouched = await call("document_form", { doc: b.id });
  check(
    "the other file retains its original answer",
    untouched.widgets.some((w) => w.value === "OLD"),
  );
  await host.activate(current.doc);
  if (!(await settle(() => !!field(), SETTLE_MS))) throw new Error("form controls did not remount");
  field()!.value = "";
  field()!.dispatchEvent(new Event("blur"));
  await host.idle();
  check(
    "clearing is an edit, not an absent value",
    host.edits()?.state.forms?.some((f) => f.value === "") === true,
  );
  host.run("edit.undo");
  await host.idle();
  check("undo restores a cleared field", field()?.value === "Grüße");
  field()!.value = "x".repeat(21);
  await host.activate(b.id);
  check(
    "an invalid draft blocks tab switching",
    host.edits()?.doc === current.doc && field()?.value === "x".repeat(21),
  );
  field()!.value = "Grüße";
  await host.activate(b.id);
  check("correcting a draft permits switching again", host.edits()?.doc === b.id);
  if (!(await settle(() => !!field(), SETTLE_MS))) throw new Error("the clean form did not mount");
  const saveKey = () =>
    field()!.dispatchEvent(
      new KeyboardEvent("keydown", {
        key: "s",
        metaKey: isMac(),
        ctrlKey: !isMac(),
        bubbles: true,
        cancelable: true,
      }),
    );
  field()!.focus();
  const saveButton = () =>
    document.querySelector<HTMLButtonElement>('header button[aria-label="Save"]');
  check("the untouched form has Save disabled", saveButton()?.disabled === true);
  saveKey();
  await host.idle();
  check("Save on an untouched form keeps its handle", host.edits()?.doc === b.id);
  field()!.value = "First answer";
  field()!.dispatchEvent(new Event("input", { bubbles: true }));
  check(
    "typing the first answer enables the Save toolbar button",
    await settle(() => saveButton()?.disabled === false, SETTLE_MS),
  );
  check(
    "the first answer is still focused and has not reached the journal",
    document.activeElement === field() && host.edits()?.dirty === false,
  );
  saveKey();
  await host.idle();
  const reopened = host.edits()!;
  const written = await call("document_form", { doc: reopened.doc });
  check(
    "Save from the first field writes its answer and reopens a clean file",
    reopened.doc !== b.id &&
      !reopened.dirty &&
      written.widgets.some((w) => w.value === "First answer"),
  );
}

/** The `form-beside` phase. */
export async function formBesideCheck(host: OpenCheckHost, expected: string): Promise<void> {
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
  const controlsIn = (side: "left" | "right") =>
    Array.from(
      document.querySelectorAll<Control>(
        `.pane[data-side="${side}"] .form-fields input, .pane[data-side="${side}"] .form-fields select, ` +
          `.pane[data-side="${side}"] .form-fields textarea`,
      ),
    );
  const shownIn = (side: "left" | "right") =>
    controlsIn(side).filter((control) => control.style.display !== "none").length;
  const problem = () =>
    document.querySelector('[data-testid="problem"]')?.textContent?.trim() ?? "";

  report.emit("[form-beside] two forms side by side, the reader on the right");
  await host.open(first);
  await host.open(second);
  const [a, b] = host.tabs();
  if (!a || !b || !host.viewer()) throw new Error("the two forms did not open");
  host.run("view.moveToOtherSide");
  await settled("the split", () => split() && mountedAreas() === 2 && focusedSide() === "right");
  if (!(await settle(() => shownIn("left") > 0 && shownIn("right") > 0, SETTLE_MS)))
    throw new Error("the form controls did not mount on both sides");
  const form = await call("document_form", { doc: a.id });
  const field = controlsIn("left").find(
    (control) => control instanceof HTMLInputElement && control.type === "text",
  ) as HTMLInputElement | undefined;
  const widget = form.widgets.find((entry) => fieldKey(entry.object) === field?.dataset.field);
  const leftViewer = host.beside();
  if (!field || !widget || !leftViewer)
    throw new Error("the form on the left has no text field to follow");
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
  check(
    "changing the reader's own fields leaves the other form's controls where they were",
    controlsIn("left").length === leftVisibility.length &&
      controlsIn("left").every((control, i) => control.style.display === leftVisibility[i]) &&
      inPlace(),
    { shown: shownIn("left"), of: controlsIn("left").length },
  );
  // Room to scroll in whatever the window's size is, with the field near
  // the top of the view, and then a wheel over the side the reader is not
  // in, which moves it and takes them nowhere. Up when there is anything
  // above, which keeps the field on screen.
  leftViewer.setZoomFixed(leftViewer.currentZoom * 2);
  leftViewer.showForm(widget);
  if (!(await settle(() => leftViewer.idle && inPlace(), SETTLE_MS)))
    throw new Error("the zoomed form did not settle");
  const startedAt = placedAt();
  const turn = leftViewer.offset > 80 ? -60 : 60;
  document
    .querySelector(`.pane[data-side="left"] .surface`)
    ?.dispatchEvent(new WheelEvent("wheel", { deltaY: turn, bubbles: true, cancelable: true }));
  const moved = await settle(() => Math.abs(placedAt() - startedAt) > 20 && inPlace(), SETTLE_MS);
  check(
    "a control on the side the reader is not in follows its page when that side is scrolled",
    moved,
    { started: startedAt, placed: placedAt(), field: fieldAt() },
  );
  check(
    "and the reader stays where they were",
    focusedSide() === "right" && host.edits()?.doc === b.id,
  );

  if (controlsIn("left").length < 2) throw new Error("Tab needs two form controls");
  // Tab in a control lays the layer out from the control's own handler,
  // before the keyboard arrives in the next one. Read at once: placed by
  // the focused document, whose fields are being changed, every control
  // here was hidden, and the next one could not take the keyboard.
  field.dispatchEvent(
    new KeyboardEvent("keydown", { key: "Tab", bubbles: true, cancelable: true }),
  );
  const next = controlsIn("left").find((control) => control === document.activeElement);
  const box = next?.getBoundingClientRect();
  const layer = next?.closest(".form-fields")?.getBoundingClientRect();
  check(
    "Tab in the other side's form leaves its controls in place",
    next !== field &&
      !!box &&
      !!layer &&
      box.height > 0 &&
      box.bottom > layer.top &&
      box.top < layer.bottom &&
      host.edits()?.doc === a.id,
    { shown: shownIn("left"), of: controlsIn("left").length, focused: next?.dataset.field },
  );
  // Tab can scroll the original field offscreen and moves focus before
  // Svelte paints the focused pane. Return to the right document before
  // asking it to leave field-editing mode.
  pressIn("right");
  await settled(
    "focus back on the right",
    () => focusedSide() === "right" && host.edits()?.doc === b.id,
  );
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
  check(
    "what a form says is not shown over the other document",
    focusedSide() === "right" && problem() === quiet,
    problem().slice(0, 80),
  );
  pressIn("left");
  if (!(await settle(() => focusedSide() === "left", SETTLE_MS)))
    throw new Error("the press did not reach the left side");
  const said = await settle(() => problem() !== "" && problem() !== quiet, SETTLE_MS);
  check(
    "and is shown in its own document",
    said && host.edits()?.doc === a.id,
    problem().slice(0, 80),
  );
  // The answer it had, so that nothing is left waiting to be corrected.
  field.value = was;
  field.dispatchEvent(new Event("blur"));
  await host.idle();
  check(
    "the form is left as it was opened",
    host.edits()?.state.dirty === false && field.value === was,
    field.value.slice(0, 40),
  );
}
