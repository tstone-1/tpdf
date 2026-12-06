import { afterEach, beforeEach, describe, expect, it } from "vitest";

import {
  DIALOG_CLASS,
  FieldPropertiesDialog,
  MAX_LENGTH,
  MAX_TOOLTIP,
  changeProperties,
  pickedField,
  read,
  shown,
  type PropertiesDeps,
  type Typed,
} from "./fieldprops";
import type { Form, FormWidget } from "./forms";
import { pageId, type MarkView, type PageView, type PlacedField } from "./pages";
import {
  SAVED_BASE,
  type FieldEdited,
  type FieldProperties,
  type FieldProps,
  type FieldTarget,
} from "./savedfields";
import { installFakeDom, type FakeDom, type FakeElement } from "./testdom";

const TEXT: FieldProperties = {
  name: "Name",
  tooltip: "Your name",
  required: true,
  readOnly: false,
  maxLength: 30,
  align: "center",
  options: null,
  textSize: 9,
  defaultValue: "Ada",
};
const BOX: FieldProperties = {
  name: "Agree",
  tooltip: "",
  required: false,
  readOnly: true,
  maxLength: null,
  align: null,
  options: null,
};
const CHOICE: FieldProperties = {
  name: "Colour",
  tooltip: "",
  required: false,
  readOnly: false,
  maxLength: null,
  align: "left",
  options: ["Red", "Green"],
};

describe("what the panel shows and reads", () => {
  it("shows a field's properties as text and ticks", () => {
    expect(shown(TEXT)).toEqual({
      tooltip: "Your name",
      required: true,
      readOnly: false,
      maxLength: "30",
      align: "center",
      options: "",
      textSize: "9",
      defaultValue: "Ada",
    });
    expect(shown({ ...TEXT, textSize: 0 }).textSize).toBe("");
    expect(shown({ ...TEXT, maxLength: 0 }).maxLength).toBe("");
    expect(shown(BOX)).toEqual({
      tooltip: "",
      required: false,
      readOnly: true,
      maxLength: "",
      align: "left",
      options: "",
      textSize: "",
      defaultValue: "",
    });
    expect(shown(CHOICE).options).toBe("Red\nGreen");
  });

  it("reads back what it showed as the same properties", () => {
    for (const now of [TEXT, BOX, CHOICE, { ...TEXT, maxLength: 0 }])
      expect(read(now, shown(now))).toEqual(now);
  });

  it("edits other choices without splitting a literal semicolon and preserves untouched producer labels", () => {
    const now = { ...CHOICE, options: ["North; East", "South"] };
    expect(read(now, { ...shown(now), options: "North; East\nWest; South" })).toMatchObject({
      options: ["North; East", "West; South"],
    });
    const imported = { ...CHOICE, options: [" North  ", "Duplicate", "Duplicate", "Two\rLines"] };
    expect(read(imported, { ...shown(imported), required: true })).toEqual({
      ...imported,
      required: true,
    });
    const multiline = { ...CHOICE, options: ["North\nEast", "South"] };
    expect(
      read(multiline, { ...shown(multiline), options: JSON.stringify(["North\nEast", "West"]) }),
    ).toMatchObject({ problem: expect.stringContaining("control character") });
    expect(
      read(multiline, { ...shown(multiline), options: JSON.stringify(["North; East", "West"]) }),
    ).toMatchObject({ options: ["North; East", "West"] });
    expect(
      read(
        { ...CHOICE, options: [" East", "South"] },
        { ...shown(CHOICE), options: " East\nWest" },
      ),
    ).toMatchObject({ problem: expect.stringContaining("spaces") });
    expect(read(now, { ...shown(now), options: "North\n\nSouth" })).toHaveProperty("problem");
  });

  it("preserves an imported character limit when only its tooltip changes", () => {
    const now = { ...TEXT, maxLength: 32767 };
    expect(read(now, { ...shown(now), tooltip: "New" })).toEqual({ ...now, tooltip: "New" });
    expect(read(now, { ...shown(now), maxLength: "32768" })).toHaveProperty("problem");
  });

  it("changes only Required on an imported multiline field", () => {
    const now = {
      ...TEXT,
      multiline: true,
      required: false,
      textSize: 9.125,
      tooltip: " Field\r\nhelp ",
      defaultValue: "North\rEast",
    };
    const typed = {
      ...shown(now),
      required: true,
      tooltip: " Field\nhelp ",
      defaultValue: "North\nEast",
    };
    expect(read(now, typed)).toEqual({ ...now, required: true });
    expect(read(now, { ...typed, defaultValue: "South\nWest" })).toEqual({
      ...now,
      required: true,
      defaultValue: "South\nWest",
    });
  });

  it("reads what a reader typed, for the parts the field's kind has", () => {
    const typed: Typed = {
      tooltip: "  Tip  ",
      required: false,
      readOnly: true,
      maxLength: " 12 ",
      align: "right",
      options: "A\nB",
      textSize: "",
      defaultValue: "",
    };
    expect(read(TEXT, typed)).toEqual({
      name: "Name",
      tooltip: "Tip",
      required: false,
      readOnly: true,
      maxLength: 12,
      align: "right",
      options: null,
      textSize: 0,
      defaultValue: "",
    });
    expect(read(BOX, typed)).toEqual({
      name: "Agree",
      tooltip: "Tip",
      required: false,
      readOnly: true,
      maxLength: null,
      align: null,
      options: null,
    });
    expect(read(CHOICE, typed)).toEqual({
      name: "Colour",
      tooltip: "Tip",
      required: false,
      readOnly: true,
      maxLength: null,
      align: "right",
      options: ["A", "B"],
    });
  });

  it("refuses what cannot be a field's, and says which", () => {
    const typed = (part: Partial<Typed>) => ({ ...shown(TEXT), ...part });
    const problem = (now: FieldProperties, part: Partial<Typed>) => {
      const got = read(now, { ...shown(now), ...part });
      return "problem" in got ? got.problem : null;
    };
    expect(problem(TEXT, { tooltip: "x".repeat(MAX_TOOLTIP + 1) })).toContain("at most 1024");
    expect(problem(TEXT, { tooltip: "x".repeat(MAX_TOOLTIP) })).toBeNull();
    expect(problem(TEXT, { tooltip: "a\tb" })).toContain("control character");
    for (const bad of ["0", "-1", "1.5", "abc", String(MAX_LENGTH + 1), "1234567"]) {
      expect(problem(TEXT, { maxLength: bad }), bad).toContain("from 1 to 16384");
    }
    expect(read(TEXT, typed({ maxLength: String(MAX_LENGTH) }))).toMatchObject({
      maxLength: MAX_LENGTH,
    });
    expect(read(TEXT, typed({ maxLength: "1", defaultValue: "" }))).toMatchObject({ maxLength: 1 });
    expect(problem(TEXT, { align: "justify" })).toContain("left, center or right");
    expect(problem(CHOICE, { options: "" })).toContain("each line");
    expect(problem(CHOICE, { options: "A\nA" })).toContain("twice");
    for (const bad of ["3.9", "144.5", "-9", "abc", "1e2", "9.555", "1234"]) {
      expect(problem(TEXT, { textSize: bad }), bad).toContain("4 to 144 points");
    }
    expect(read(TEXT, typed({ textSize: " 4 " }))).toMatchObject({ textSize: 4 });
    expect(read(TEXT, typed({ textSize: "144" }))).toMatchObject({ textSize: 144 });
    expect(read(TEXT, typed({ textSize: "10,5" }))).toMatchObject({ textSize: 10.5 });
    expect(read(TEXT, typed({ textSize: "" }))).toMatchObject({ textSize: 0 });
    // A default is kept as typed, spaces and all, and held to the limit beside it.
    expect(read(TEXT, typed({ defaultValue: " n/a " }))).toMatchObject({ defaultValue: " n/a " });
    expect(problem(TEXT, { defaultValue: "a\tb" })).toContain("control character");
    expect(problem(TEXT, { maxLength: "3", defaultValue: "four" })).toContain(
      "more than the 3 characters",
    );
    expect(problem(TEXT, { maxLength: "4", defaultValue: "four" })).toBeNull();
    expect(problem(TEXT, { maxLength: "", defaultValue: "x".repeat(MAX_LENGTH) })).toBeNull();
    expect(problem(TEXT, { maxLength: "", defaultValue: "x".repeat(MAX_LENGTH + 1) })).toContain(
      "more than the 16384",
    );
    // A part the kind does not have is not judged.
    expect(
      problem(BOX, {
        maxLength: "abc",
        align: "justify",
        options: "A\nA",
        textSize: "abc",
        defaultValue: "a\tb",
      }),
    ).toBeNull();
    expect(read(BOX, { ...shown(BOX), textSize: "9", defaultValue: "x" })).toEqual(BOX);
  });
});

function widget(n: number, name: string, extra: Partial<FormWidget> = {}): FormWidget {
  return {
    object: [n, 0],
    widget: [n, 0],
    page: 0,
    rect: [0, 0, 0, 0],
    display_rect: [20, 20, 120, 40],
    name,
    value: "",
    control: { kind: "text" },
    multiline: false,
    max_length: null,
    reason: null,
    ...extra,
  };
}

const FORM: Form = { widgets: [widget(11, "Name", { tooltip: "Your name" }), widget(12, "Other")] };
const PAGES: PageView[] = [{ id: pageId(5), source: { baseline: 0 }, turns: 0 }];

/** A mark as the model reports one, a field when it is given what the field is. */
function mark(id: number, note: string, field?: PlacedField): MarkView {
  return {
    id,
    kind: field ? "field" : "square",
    stamp: null,
    page: pageId(5),
    quads: [20, 20, 120, 40],
    strokes: [],
    color: [0, 0, 0],
    width: 1,
    note,
    lines: [],
    ...(field ? { field } : {}),
  };
}

const MARKS: MarkView[] = [
  mark(3, "Placed", {
    kind: "text",
    border: true,
    tooltip: "Tip",
    max_length: 9,
    text_size: 9,
    default_value: "n/a",
  }),
  mark(4, "A box"),
  mark(5, "Pick", { kind: "dropdown", border: false, options: ["A", "B"], align: "center" }),
  mark(6, "Tick", { kind: "checkbox", border: false, required: true, read_only: true }),
];

function deps(
  update: {
    picked?: number[];
    form?: Form | null;
    marks?: MarkView[];
    fields?: FieldEdited[];
    answer?: (now: FieldProperties) => FieldProperties | null;
    /** What happens to the window while the panel is open. */
    meanwhile?: (world: { form: Form | null; marks: MarkView[]; model: object }) => void;
  } = {},
): {
  deps: PropertiesDeps;
  asked: FieldProperties[];
  made: FieldTarget[];
  fitted: [number, FieldProps][];
  said: string[];
  /** How many widgets each change to the file named. */
  sent: number[];
} {
  const sent: number[] = [];
  const asked: FieldProperties[] = [];
  const made: FieldTarget[] = [];
  const fitted: [number, FieldProps][] = [];
  const said: string[] = [];
  const world = {
    form: update.form === undefined ? FORM : update.form,
    marks: update.marks ?? MARKS,
    model: {},
  };
  return {
    asked,
    made,
    fitted,
    said,
    sent,
    deps: {
      model: () => world.model,
      picked: () => update.picked ?? [SAVED_BASE],
      form: () => world.form,
      state: () => ({ fields: update.fields ?? [], pages: PAGES, marks: world.marks }),
      refit: (id, props) => fitted.push([id, props]),
      ask: async (now) => {
        asked.push(now);
        update.meanwhile?.(world);
        return update.answer ? update.answer(now) : null;
      },
      refield: (targets) => {
        made.push(...targets);
        sent.push(targets.length);
      },
      say: (message) => said.push(message),
    },
  };
}

describe("the picked field", () => {
  it("is the one saved field that is picked", () => {
    expect(pickedField(deps().deps)).toBe(SAVED_BASE);
    expect(pickedField(deps({ picked: [SAVED_BASE + 1] }).deps)).toBe(SAVED_BASE + 1);
  });

  it("is none with nothing picked, several picked, a mark that is no field, or a field that is gone", () => {
    expect(pickedField(deps({ picked: [] }).deps)).toBeNull();
    expect(pickedField(deps({ picked: [SAVED_BASE, SAVED_BASE + 1] }).deps)).toBeNull();
    expect(pickedField(deps({ picked: [3, 5] }).deps)).toBeNull();
    expect(pickedField(deps({ picked: [4] }).deps)).toBeNull();
    expect(pickedField(deps({ picked: [7] }).deps)).toBeNull();
    expect(pickedField(deps({ picked: [SAVED_BASE + 9] }).deps)).toBeNull();
    expect(pickedField(deps({ form: null }).deps)).toBeNull();
  });

  it("is a field placed in this session, whether or not the file's fields are being changed", () => {
    expect(pickedField(deps({ picked: [3] }).deps)).toBe(3);
    expect(pickedField(deps({ picked: [3], form: null }).deps)).toBe(3);
  });
});

describe("changing the picked field's properties", () => {
  it("asks with what the field has and makes the change that differs", async () => {
    const run = deps({ answer: (now) => ({ ...now, tooltip: "Full name", required: true }) });
    await expect(changeProperties(run.deps)).resolves.toBe(true);
    expect(run.asked).toEqual([
      {
        name: "Name",
        tooltip: "Your name",
        required: false,
        readOnly: false,
        maxLength: 0,
        align: "left",
        options: null,
        textSize: 0,
        defaultValue: "",
      },
    ]);
    expect(run.made).toEqual([
      { object: [11, 0], page: 5, patch: { props: { tooltip: "Full name", required: true } } },
    ]);
    expect(run.said).toEqual([]);
  });

  it("sends only a tooltip when a selected option has a literal semicolon and distinct export", async () => {
    const form: Form = {
      widgets: [
        widget(11, "Region", {
          value: [1],
          control: {
            kind: "choice",
            combo: true,
            editable: false,
            multiple: false,
            options: [
              { label: "South", export: "S" },
              { label: "North; East", export: "NE" },
            ],
          },
        }),
      ],
    };
    const run = deps({
      form,
      answer: (now) => {
        const to = read(now, { ...shown(now), tooltip: "Choose region" });
        if ("problem" in to) throw new Error(to.problem);
        return to;
      },
    });
    await expect(changeProperties(run.deps)).resolves.toBe(true);
    expect(run.made).toEqual([
      { object: [11, 0], page: 5, patch: { props: { tooltip: "Choose region" } } },
    ]);
  });

  it("makes nothing and says nothing when the panel is dismissed", async () => {
    const run = deps();
    await expect(changeProperties(run.deps)).resolves.toBe(false);
    expect(run.asked.length).toBe(1);
    expect(run.made).toEqual([]);
    expect(run.said).toEqual([]);
  });

  it("says so when the panel is applied with nothing changed", async () => {
    const run = deps({ answer: (now) => now });
    await expect(changeProperties(run.deps)).resolves.toBe(false);
    expect(run.made).toEqual([]);
    expect(run.said).toEqual(["Nothing about the field was changed."]);
  });

  it("does not ask with no one field picked", async () => {
    const run = deps({ picked: [], answer: (now) => ({ ...now, tooltip: "x" }) });
    await expect(changeProperties(run.deps)).resolves.toBe(false);
    expect(run.asked).toEqual([]);
  });

  it("makes nothing when the document went while the panel was open", async () => {
    const run = deps({
      answer: (now) => ({ ...now, tooltip: "x" }),
      meanwhile: (world) => {
        world.form = null;
      },
    });
    await expect(changeProperties(run.deps)).resolves.toBe(false);
    expect(run.made).toEqual([]);
  });
});

describe("changing a placed field's properties", () => {
  it("asks with what the field was placed with, by its kind", async () => {
    const asked = async (id: number) => {
      const run = deps({ picked: [id] });
      await changeProperties(run.deps);
      return run.asked[0];
    };
    await expect(asked(3)).resolves.toEqual({
      name: "Placed",
      tooltip: "Tip",
      required: false,
      readOnly: false,
      maxLength: 9,
      align: "left",
      options: null,
      textSize: 9,
      defaultValue: "n/a",
    });
    // A dropdown has a size and no default; a checkbox has neither.
    await expect(asked(5)).resolves.toEqual({
      name: "Pick",
      tooltip: "",
      required: false,
      readOnly: false,
      maxLength: null,
      align: "center",
      options: ["A", "B"],
      textSize: 0,
      defaultValue: null,
    });
    await expect(asked(6)).resolves.toEqual({
      name: "Tick",
      tooltip: "",
      required: true,
      readOnly: true,
      maxLength: null,
      align: null,
      options: null,
      textSize: null,
      defaultValue: null,
    });
    const lines = deps({
      picked: [8],
      marks: [mark(8, "Lines", { kind: "multiline", border: false })],
    });
    await changeProperties(lines.deps);
    expect(lines.asked[0]).toMatchObject({
      maxLength: 0,
      align: "left",
      options: null,
      textSize: 0,
      defaultValue: "",
    });
  });

  it("changes the mark, with the parts that differ, and not a field of the file", async () => {
    const run = deps({
      picked: [3],
      answer: (now) => ({ ...now, tooltip: "", maxLength: 0, align: "right" }),
    });
    await expect(changeProperties(run.deps)).resolves.toBe(true);
    expect(run.fitted).toEqual([[3, { tooltip: "", max_length: 0, align: "right" }]]);
    expect(run.made).toEqual([]);
    const sized = deps({
      picked: [3],
      answer: (now) => ({ ...now, textSize: 0, defaultValue: "" }),
    });
    await changeProperties(sized.deps);
    expect(sized.fitted).toEqual([[3, { text_size: 0, default_value: "" }]]);
    const choices = deps({ picked: [5], answer: (now) => ({ ...now, options: ["A", "B", "C"] }) });
    await changeProperties(choices.deps);
    expect(choices.fitted).toEqual([[5, { options: ["A", "B", "C"] }]]);
  });

  it("says so when nothing was changed, and makes nothing for a mark removed meanwhile", async () => {
    const same = deps({ picked: [3], answer: (now) => now });
    await expect(changeProperties(same.deps)).resolves.toBe(false);
    expect(same.fitted).toEqual([]);
    expect(same.said).toEqual(["Nothing about the field was changed."]);
    const gone = deps({
      picked: [3],
      answer: (now) => ({ ...now, required: true }),
      meanwhile: (world) => {
        world.marks = [];
      },
    });
    await expect(changeProperties(gone.deps)).resolves.toBe(false);
    expect(gone.fitted).toEqual([]);
    expect(gone.said).toEqual([]);
  });

  it("changes the field that was picked when the panel opened, whatever is picked when it closes", async () => {
    let picked = [3];
    const run = deps({ answer: (now) => ({ ...now, required: true }) });
    const ask = run.deps.ask;
    run.deps.picked = () => picked;
    run.deps.ask = (now) => {
      picked = [5];
      return ask(now);
    };
    await expect(changeProperties(run.deps)).resolves.toBe(true);
    expect(run.fitted).toEqual([[3, { required: true }]]);
  });

  it("changeProperties_made_after_the_document_changed_changes_nothing", async () => {
    // Mark ids start at 1 in every document, so another document's mark with
    // the id the panel was opened on is found, is a field, and differs from
    // what was typed. Only which document it is says the change is not for it.
    const placed = deps({
      picked: [3],
      answer: (now) => ({ ...now, required: true }),
      meanwhile: (world) => {
        world.model = {};
        world.marks = [mark(3, "Another document's", { kind: "text", border: false })];
      },
    });
    await expect(changeProperties(placed.deps)).resolves.toBe(false);
    expect(placed.fitted).toEqual([]);
    expect(placed.said).toEqual([]);

    // A field of the file is found by its place in the form, which is as
    // good a match in the other document's form.
    const saved = deps({
      answer: (now) => ({ ...now, tooltip: "Full name" }),
      meanwhile: (world) => {
        world.model = {};
      },
    });
    await expect(changeProperties(saved.deps)).resolves.toBe(false);
    expect(saved.made).toEqual([]);

    // The control: the same answers with the document still the one open.
    const still = deps({ picked: [3], answer: (now) => ({ ...now, required: true }) });
    await expect(changeProperties(still.deps)).resolves.toBe(true);
    expect(still.fitted).toEqual([[3, { required: true }]]);
  });
});

describe("a radio button of the file", () => {
  const bytes = (text: string) => [...new TextEncoder().encode(text)];
  const states = [bytes("Card"), bytes("Cash"), bytes("Später")];
  const button = (n: number, index: number): FormWidget => ({
    ...widget(n, "Pay", { tooltip: "How" }),
    object: [30, 0],
    value: [1],
    control: { kind: "radio", index, states, unison: false, no_toggle_off: true },
  });
  const form: Form = { widgets: [widget(11, "Name"), button(31, 0), button(32, 1), button(33, 2)] };
  const picked = (at: number) => [SAVED_BASE + at];

  it("is asked about with the value it gives its group, read from the state the file has", async () => {
    const run = deps({ form, picked: picked(3) });
    await changeProperties(run.deps);
    expect(run.asked[0]).toMatchObject({
      name: "Pay",
      tooltip: "How",
      options: ["Später"],
      single: true,
      align: null,
    });
    // And with the value a reader has just given it.
    const again = deps({
      form,
      picked: picked(3),
      fields: [{ object: [33, 0], page: 5, removed: false, value: "Later" }],
    });
    await changeProperties(again.deps);
    expect(again.asked[0]?.options).toEqual(["Later"]);
  });

  it("takes a new value as a change to that button, and the group's properties under the field", async () => {
    const valued = deps({
      form,
      picked: picked(2),
      answer: (now) => ({ ...now, options: ["Bank"] }),
    });
    await expect(changeProperties(valued.deps)).resolves.toBe(true);
    expect(valued.made).toEqual([{ object: [32, 0], page: 5, patch: { value: "Bank" } }]);
    // The property and value reach the field and widget in one undo step.
    const both = deps({
      form,
      picked: picked(2),
      answer: (now) => ({ ...now, tooltip: "Which", options: ["Bank"] }),
    });
    await changeProperties(both.deps);
    expect(both.made).toEqual([
      { object: [30, 0], page: 5, patch: { props: { tooltip: "Which" }, field_pages: [0] } },
      { object: [32, 0], page: 5, patch: { value: "Bank" } },
    ]);
    expect(both.sent).toEqual([2]);
    // The first button is also distinct from the group.
    const first = deps({
      form,
      picked: picked(1),
      answer: (now) => ({ ...now, tooltip: "Which", options: ["Bank"] }),
    });
    await changeProperties(first.deps);
    expect(first.made).toEqual([
      { object: [30, 0], page: 5, patch: { props: { tooltip: "Which" }, field_pages: [0] } },
      { object: [31, 0], page: 5, patch: { value: "Bank" } },
    ]);
    // A tooltip alone names no value, and the value is never sent as choices.
    const tip = deps({ form, picked: picked(2), answer: (now) => ({ ...now, tooltip: "Which" }) });
    await changeProperties(tip.deps);
    expect(tip.made).toEqual([
      { object: [30, 0], page: 5, patch: { props: { tooltip: "Which" }, field_pages: [0] } },
    ]);
  });

  it("keeps saved and newly placed radio export values distinct in either edit order", async () => {
    const marks = [mark(50, "Pay", { kind: "radio", border: false, options: ["Choice 2"] })];
    for (const [id, value] of [
      [SAVED_BASE + 1, "Choice 2"],
      [50, "Cash"],
    ] as const) {
      const run = deps({
        form,
        marks,
        picked: [id],
        answer: (now) => ({ ...now, options: [value] }),
      });
      await expect(changeProperties(run.deps)).resolves.toBe(false);
      expect(run.said).toEqual([`The group already has a button with the value \`${value}\``]);
      expect([...run.made, ...run.fitted]).toEqual([]);
    }
  });

  it("combines a radio value and tooltip when the widget is the terminal field", async () => {
    const radio = button(30, 0);
    const merged: Form = {
      widgets: [
        {
          ...radio,
          value: [0],
          control: {
            kind: "radio",
            index: 0,
            states: [bytes("Card")],
            unison: false,
            no_toggle_off: true,
          },
        },
      ],
    };
    const run = deps({
      form: merged,
      picked: picked(0),
      answer: (now) => ({ ...now, tooltip: "Which", options: ["Bank"] }),
    });
    await expect(changeProperties(run.deps)).resolves.toBe(true);
    expect(run.made).toEqual([
      { object: [30, 0], page: 5, patch: { props: { tooltip: "Which" }, value: "Bank" } },
    ]);
  });

  it("is refused a value another button of its group has, as the file or the reader gave it", async () => {
    const taken = deps({
      form,
      picked: picked(2),
      answer: (now) => ({ ...now, tooltip: "x", options: ["Card"] }),
    });
    await expect(changeProperties(taken.deps)).resolves.toBe(false);
    expect(taken.made).toEqual([]);
    expect(taken.said).toEqual(["The group already has a button with the value `Card`"]);
    const fields: FieldEdited[] = [{ object: [31, 0], page: 5, removed: false, value: "Giro" }];
    const given = deps({
      form,
      picked: picked(2),
      fields,
      answer: (now) => ({ ...now, options: ["Giro"] }),
    });
    await expect(changeProperties(given.deps)).resolves.toBe(false);
    // The value the first button no longer has is free, and so is one of a button taken out.
    const freed = deps({
      form,
      picked: picked(2),
      fields,
      answer: (now) => ({ ...now, options: ["Card"] }),
    });
    await expect(changeProperties(freed.deps)).resolves.toBe(true);
    const gone: FieldEdited[] = [{ object: [31, 0], page: 5, removed: true }];
    const removed = deps({
      form,
      picked: picked(2),
      fields: gone,
      answer: (now) => ({ ...now, options: ["Card"] }),
    });
    await expect(changeProperties(removed.deps)).resolves.toBe(true);
    // The value it has is no change.
    const same = deps({
      form,
      picked: picked(2),
      answer: (now) => ({ ...now, options: ["Cash"] }),
    });
    await expect(changeProperties(same.deps)).resolves.toBe(false);
    expect(same.said).toEqual(["Nothing about the field was changed."]);
  });
});

describe("a placed radio button's properties", () => {
  const BUTTON = mark(9, "Pay", {
    kind: "radio",
    border: false,
    options: ["Card"],
    required: true,
  });
  const NOW: FieldProperties = {
    name: "Pay",
    tooltip: "",
    required: true,
    readOnly: false,
    maxLength: null,
    align: null,
    options: ["Card"],
    single: true,
    textSize: null,
    defaultValue: null,
  };

  it("are the group's name, its flags, and the one value the button gives", async () => {
    const run = deps({ picked: [9], marks: [BUTTON] });
    await changeProperties(run.deps);
    expect(run.asked).toEqual([NOW]);
    expect(shown(NOW).options).toBe("Card");
    expect(read(NOW, shown(NOW))).toEqual(NOW);
  });

  it("take one literal value, which is not Off", () => {
    const problem = (options: string) => {
      const got = read(NOW, { ...shown(NOW), options });
      return "problem" in got ? got.problem : null;
    };
    expect(problem("Cash")).toBeNull();
    expect(problem("")).toBe("The value this button gives its group");
    expect(problem("Card; Cash")).toBeNull();
    expect(problem("Card\nCash")).toContain("one value");
    expect(problem("Off")).toContain("nothing is chosen");
    // Off is an ordinary label in a dropdown.
    expect(read(CHOICE, { ...shown(CHOICE), options: "Off\nOn" })).toMatchObject({
      options: ["Off", "On"],
    });
  });

  it("send the new value as the button's one choice", async () => {
    const run = deps({
      picked: [9],
      marks: [BUTTON],
      answer: (now) => ({ ...now, options: ["Cash"] }),
    });
    await expect(changeProperties(run.deps)).resolves.toBe(true);
    expect(run.fitted).toEqual([[9, { options: ["Cash"] }]]);
  });
});

describe("FieldPropertiesDialog", () => {
  let dom: FakeDom;
  beforeEach(() => {
    dom = installFakeDom();
  });
  afterEach(() => {
    dom.restore();
  });

  function open() {
    const dialog = new FieldPropertiesDialog(dom.root as unknown as HTMLElement);
    const backdrop = dom.root.children.find((c) => c.classList.contains(DIALOG_CLASS));
    const panel = backdrop?.children[0];
    if (!backdrop || !panel) throw new Error("the dialog did not mount");
    const problem = panel.children.find((c) => c.getAttribute("role") === "alert")!;
    const buttons = panel.children.find((c) => c.children.some((b) => b.tagName === "button"))!;
    const [cancel, apply] = buttons.children as [FakeElement, FakeElement];
    /** The rows, by their caption, and whether each is shown. */
    const rows = () =>
      Object.fromEntries(
        panel.children
          .filter((c) => c.tagName === "label")
          .map((row) => [
            row.children[row.children.length - 1]!.getAttribute("aria-label") ?? row.textContent,
            row.style.display,
          ]),
      );
    return { dialog, backdrop, panel, problem, cancel, apply, rows };
  }

  it("shows the field's name and applies what the controls hold", async () => {
    const { dialog, panel, apply } = open();
    const answer = dialog.ask(TEXT);
    expect(panel.children[0]!.textContent).toBe("Properties of Name");
    expect(dialog.isOpen).toBe(true);
    dialog.put({
      ...shown(TEXT),
      tooltip: "Full name",
      maxLength: "",
      textSize: "10.5",
      defaultValue: "Bob",
    });
    apply.dispatch("click", {});
    await expect(answer).resolves.toEqual({
      ...TEXT,
      tooltip: "Full name",
      maxLength: 0,
      textSize: 10.5,
      defaultValue: "Bob",
    });
    expect(dialog.isOpen).toBe(false);
  });

  it("leaves Enter to the focused button or the multiline choices", async () => {
    const { dialog, backdrop, cancel, apply, panel } = open();
    const choices = panel.children
      .filter((c) => c.tagName === "label")
      .at(-1)
      ?.querySelector("textarea");
    expect(choices).not.toBeNull();
    for (const button of [cancel, apply]) {
      const answer = dialog.ask(CHOICE);
      dialog.put({ ...shown(CHOICE), tooltip: "Changed" });
      for (const target of [choices, button]) {
        let prevented = false;
        backdrop.dispatch("keydown", {
          key: "Enter",
          target,
          preventDefault: () => {
            prevented = true;
          },
        });
        expect(prevented).toBe(false);
        expect(dialog.isOpen).toBe(true);
      }
      button.dispatch("click", {});
      await expect(answer).resolves.toEqual(
        button === cancel ? null : { ...CHOICE, tooltip: "Changed" },
      );
    }
  });

  it("applies what it showed, unchanged, on Enter", async () => {
    const { dialog, backdrop } = open();
    const answer = dialog.ask(CHOICE);
    backdrop.dispatch("keydown", { key: "Enter" });
    await expect(answer).resolves.toEqual(CHOICE);
  });

  it("shows only the rows the field's kind has", () => {
    const { dialog, rows } = open();
    void dialog.ask(BOX);
    expect(rows()).toMatchObject({
      "Most characters": "none",
      Alignment: "none",
      Choices: "none",
      "Text size": "none",
      "Default value": "none",
    });
    void dialog.ask(TEXT);
    expect(rows()).toMatchObject({
      "Most characters": "block",
      Alignment: "block",
      Choices: "none",
      "Text size": "block",
      "Default value": "block",
    });
    // A field of choices in the file has a size and no default.
    void dialog.ask({ ...CHOICE, textSize: 0, defaultValue: null });
    expect(rows()).toMatchObject({
      "Most characters": "none",
      Alignment: "block",
      Choices: "block",
      "Text size": "block",
      "Default value": "none",
    });
    // One that says nothing about either, as a field placed in this session.
    void dialog.ask(CHOICE);
    expect(rows()).toMatchObject({
      Choices: "block",
      "Text size": "none",
      "Default value": "none",
    });
  });

  it("captions the choices as a value for a radio button, and as choices again after", () => {
    const { dialog, panel } = open();
    const caption = () =>
      panel.children.filter((c) => c.tagName === "label").at(-1)!.children[0]!.textContent;
    void dialog.ask({ ...CHOICE, name: "Pay", align: null, options: ["Card"], single: true });
    expect(caption()).toBe("Value this button gives its group");
    void dialog.ask(CHOICE);
    expect(caption()).toBe("Choices, one per line");
    void dialog.ask({ ...CHOICE, options: ["North\nEast"] });
    expect(caption()).toContain("quoted choices");
    expect(
      panel.children
        .filter((c) => c.tagName === "label")
        .at(-1)
        ?.querySelector("textarea")?.value,
    ).toBe(JSON.stringify(["North\nEast"], null, 2));
  });

  it("stays open and says why when a value cannot be the field's, then takes the correction", async () => {
    const { dialog, apply, problem } = open();
    let settled = false;
    const answer = dialog.ask(TEXT).then((to) => {
      settled = true;
      return to;
    });
    dialog.put({ ...shown(TEXT), maxLength: "many" });
    apply.dispatch("click", {});
    await Promise.resolve();
    expect(settled).toBe(false);
    expect(dialog.isOpen).toBe(true);
    expect(problem.textContent).toContain("from 1 to 16384");
    dialog.put({ ...shown(TEXT), maxLength: "8" });
    apply.dispatch("click", {});
    await expect(answer).resolves.toMatchObject({ maxLength: 8 });
    // And the next field does not open with the last one's complaint.
    void dialog.ask(BOX);
    expect(problem.textContent).toBe("");
  });

  it.each([
    ["Cancel", (c: ReturnType<typeof open>) => c.cancel.dispatch("click", {})],
    ["Escape", (c: ReturnType<typeof open>) => c.backdrop.dispatch("keydown", { key: "Escape" })],
    [
      "the backdrop",
      (c: ReturnType<typeof open>) => c.backdrop.dispatch("click", { target: c.backdrop }),
    ],
    ["close()", (c: ReturnType<typeof open>) => c.dialog.close()],
    ["a second ask", (c: ReturnType<typeof open>) => void c.dialog.ask(BOX)],
  ])("resolves with null when dismissed by %s", async (_name, dismiss) => {
    const controls = open();
    const answer = controls.dialog.ask(TEXT);
    dismiss(controls);
    await expect(answer).resolves.toBeNull();
  });

  it("does not dismiss on a click inside the panel, and keeps keys from the window", () => {
    const controls = open();
    void controls.dialog.ask(TEXT);
    controls.backdrop.dispatch("click", { target: controls.panel });
    expect(controls.dialog.isOpen).toBe(true);
    for (const key of ["a", "Enter", "Escape"]) {
      void controls.dialog.ask(TEXT);
      let stopped = 0;
      controls.backdrop.dispatch("keydown", {
        key,
        preventDefault: () => {},
        stopPropagation: () => {
          stopped += 1;
        },
      });
      expect(stopped, key).toBe(1);
    }
  });
});
