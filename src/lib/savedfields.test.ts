import { describe, expect, it } from "vitest";

import type { Form, FormWidget } from "./forms";
import { pageId, type MarkView, type PageView } from "./pages";
import {
  SAVED_BASE,
  arrangeBoth,
  asMarks,
  controlRect,
  isSaved,
  leafName,
  moved,
  placed,
  properties,
  propertied,
  removed,
  renamed,
  redrawn,
  removal,
  shownAt,
  split,
  standing,
  type FieldEdited,
} from "./savedfields";

function widget(
  n: number,
  name: string,
  page: number,
  rect: [number, number, number, number],
  extra: Partial<FormWidget> = {},
): FormWidget {
  return {
    object: [n, 0],
    widget: [n, 0],
    page,
    rect: [0, 0, 0, 0],
    display_rect: rect,
    name,
    value: "",
    control: { kind: "text" },
    multiline: false,
    max_length: null,
    reason: null,
    ...extra,
  };
}

const FORM: Form = {
  widgets: [
    widget(11, "Name", 0, [20, 20, 120, 40]),
    widget(12, "Agree", 0, [20, 60, 32, 72], { control: { kind: "checkbox" } }),
    widget(13, "Notes", 1, [20, 20, 220, 90], { multiline: true }),
    widget(14, "Group.Inner", 0, [20, 100, 120, 120]),
  ],
};

// The file's two pages, in the other order, with ids that are not positions.
const PAGES: PageView[] = [
  { id: pageId(8), source: { baseline: 1 }, turns: 0 },
  { id: pageId(5), source: { baseline: 0 }, turns: 0 },
];

const state = (fields: FieldEdited[] = [], marks: MarkView[] = [], pages = PAGES) => ({
  fields,
  marks,
  pages,
});

describe("the saved fields as marks", () => {
  it("shows each field on the page it is on, under an id of its own, with its kind and name", () => {
    const marks = asMarks(FORM, state());
    expect(
      marks.map((mark) => [
        mark.id - SAVED_BASE,
        mark.page,
        mark.note,
        mark.field?.kind,
        mark.quads,
      ]),
    ).toEqual([
      [0, 5, "Name", "text", [20, 20, 120, 40]],
      [1, 5, "Agree", "checkbox", [20, 60, 32, 72]],
      [2, 8, "Notes", "multiline", [20, 20, 220, 90]],
      [3, 5, "Inner", "text", [20, 100, 120, 120]],
    ]);
    expect(marks.every((mark) => mark.kind === "field" && isSaved(mark.id))).toBe(true);
    expect(isSaved(41)).toBe(false);
    // A signature field is shown as one, so that it is held to the size of one.
    const signed: Form = {
      widgets: [
        widget(15, "Approved", 0, [20, 20, 120, 60], {
          control: { kind: "signature", signed: false },
        }),
      ],
    };
    expect(asMarks(signed, state())[0]?.field?.kind).toBe("signature");
    expect(leafName("a.b.c")).toBe("c");
    expect(leafName("plain")).toBe("plain");
  });

  it("shows a field where it was moved to and under its new name, and not one that was removed", () => {
    const edits: FieldEdited[] = [
      { object: [11, 0], page: 5, rect: [50, 50, 150, 70], name: "Full name", removed: false },
      { object: [12, 0], page: 5, removed: true },
    ];
    const marks = asMarks(FORM, state(edits));
    expect(marks.map((mark) => [mark.id - SAVED_BASE, mark.note, mark.quads])).toEqual([
      [0, "Full name", [50, 50, 150, 70]],
      [2, "Notes", [20, 20, 220, 90]],
      [3, "Inner", [20, 100, 120, 120]],
    ]);
    // The filling layer gets the same form: moved, and without the removed one.
    expect(standing(FORM, state(edits)).map((w) => [w.name, w.display_rect])).toEqual([
      ["Name", [50, 50, 150, 70]],
      ["Notes", [20, 20, 220, 90]],
      ["Group.Inner", [20, 100, 120, 120]],
    ]);
    // The control: with nothing changed it is the form.
    expect(standing(FORM, state())).toEqual(FORM.widgets);
  });

  it("shows nothing for a field whose page is gone", () => {
    const onePage = state([], [], [PAGES[1]!]);
    expect(asMarks(FORM, onePage).map((mark) => mark.note)).toEqual(["Name", "Agree", "Inner"]);
  });
});

describe("what a change to a saved field asks for", () => {
  it("moves a field from where it now is, by widget and page id", () => {
    expect(moved(FORM, state(), SAVED_BASE, 10, -5)).toEqual({
      object: [11, 0],
      page: 5,
      patch: { rect: [30, 15, 130, 35] },
    });
    // From where an earlier move left it, not from where the file has it.
    const edits: FieldEdited[] = [
      { object: [11, 0], page: 5, rect: [50, 50, 150, 70], removed: false },
    ];
    expect(moved(FORM, state(edits), SAVED_BASE, 10, -5)?.patch.rect).toEqual([60, 45, 160, 65]);
    expect(moved(FORM, state(), SAVED_BASE + 2, 1, 1)?.page).toBe(8);
  });

  it("gives a field a rectangle, and removes one", () => {
    expect(placed(FORM, state(), SAVED_BASE + 1, [1, 2, 3, 4])).toEqual({
      object: [12, 0],
      page: 5,
      patch: { rect: [1, 2, 3, 4] },
    });
    expect(removed(FORM, state(), SAVED_BASE + 1)).toEqual({
      object: [12, 0],
      page: 5,
      patch: { removed: true },
    });
  });

  it("answers nothing for an id that names no saved field, or one whose page is gone", () => {
    expect(moved(FORM, state(), 7, 1, 1)).toBeNull();
    expect(placed(FORM, state(), SAVED_BASE + 99, [1, 2, 3, 4])).toBeNull();
    expect(removed(FORM, state([], [], [PAGES[1]!]), SAVED_BASE + 2)).toBeNull();
    expect(renamed(FORM, state(), 7, "x")).toBeNull();
  });

  it("removes a mark as a mark and a saved field as a field, and never sends the model a field's id", () => {
    // Every route that takes a mark off the page asks here: the note's
    // Remove, the Delete key and the eraser's whole-mark half.
    expect(removal(FORM, state(), 41)).toEqual({ mark: 41 });
    expect(removal(null, null, 41)).toEqual({ mark: 41 });
    expect(removal(FORM, state(), SAVED_BASE + 1)).toEqual({
      field: { object: [12, 0], page: 5, patch: { removed: true } },
    });
    // A field's id with no form to look it up in, or naming no widget, or one
    // on a page that is gone: nothing, and in particular not `{ mark }`. The
    // model never issued that id.
    expect(removal(null, state(), SAVED_BASE + 1)).toBeNull();
    expect(removal(FORM, null, SAVED_BASE + 1)).toBeNull();
    expect(removal(FORM, state(), SAVED_BASE + 99)).toBeNull();
    expect(removal(FORM, state([], [], [PAGES[1]!]), SAVED_BASE + 2)).toBeNull();
  });

  it("renames a field, and refuses a name another field will have", () => {
    expect(renamed(FORM, state(), SAVED_BASE, "Full name")).toEqual({
      object: [11, 0],
      page: 5,
      patch: { name: "Full name" },
    });
    expect(renamed(FORM, state(), SAVED_BASE, "Agree")).toBe(
      "`Agree`: another field has this name",
    );
    // Its own name is not another field's.
    expect(renamed(FORM, state(), SAVED_BASE, "Name")).toEqual({
      object: [11, 0],
      page: 5,
      patch: { name: "Name" },
    });
    // A name a removed field had is free, and so is one a field gave up.
    const freed: FieldEdited[] = [
      { object: [12, 0], page: 5, removed: true },
      { object: [13, 0], page: 8, name: "Remarks", removed: false },
    ];
    expect(typeof renamed(FORM, state(freed), SAVED_BASE, "Agree")).toBe("object");
    expect(typeof renamed(FORM, state(freed), SAVED_BASE, "Notes")).toBe("object");
    // And the name it was given is taken.
    expect(typeof renamed(FORM, state(freed), SAVED_BASE, "Remarks")).toBe("string");
    // A field placed in this session and not saved yet holds its name too.
    const placedMark = { kind: "field", note: "Fresh" } as MarkView;
    expect(typeof renamed(FORM, state([], [placedMark]), SAVED_BASE, "Fresh")).toBe("string");
    const nestedRenamed: FieldEdited[] = [
      { object: [14, 0], page: 5, name: "Leaf", removed: false },
    ];
    expect(typeof renamed(FORM, state(nestedRenamed), SAVED_BASE, "Leaf")).toBe("object");
    // A field inside a group is not compared with the top of the form.
    expect(typeof renamed(FORM, state(), SAVED_BASE + 3, "Name")).toBe("object");
  });

  it("splits an arrangement into the placed marks and the saved fields", () => {
    const moves = [
      { mark: 4, rect: [1, 1, 2, 2] as [number, number, number, number] },
      { mark: SAVED_BASE + 1, rect: [5, 5, 9, 9] as [number, number, number, number] },
      { mark: SAVED_BASE + 77, rect: [5, 5, 9, 9] as [number, number, number, number] },
    ];
    expect(split(FORM, state(), moves)).toEqual({
      marks: [{ mark: 4, rect: [1, 1, 2, 2] }],
      fields: [{ object: [12, 0], page: 5, patch: { rect: [5, 5, 9, 9] } }],
    });
  });
});

describe("which pages are drawn again after a change to the fields", () => {
  const moved: FieldEdited = { object: [11, 0], page: 5, rect: [1, 2, 3, 4], removed: false };
  const noted: FieldEdited = { object: [13, 0], page: 8, removed: true };

  it("is the page of each widget whose change is new, different or gone", () => {
    expect(redrawn(FORM.widgets, [], [])).toEqual([]);
    expect(redrawn(FORM.widgets, [], [moved])).toEqual([0]);
    // Undone: the page is drawn again as the file has it.
    expect(redrawn(FORM.widgets, [moved], [])).toEqual([0]);
    expect(redrawn(FORM.widgets, [moved], [{ ...moved, rect: [1, 2, 3, 5] }])).toEqual([0]);
    // Standing changes are not new ones, whatever order they come in.
    expect(redrawn(FORM.widgets, [moved, noted], [noted, moved])).toEqual([]);
    expect(redrawn(FORM.widgets, [moved], [moved, noted])).toEqual([1]);
  });

  it("names a page once, and none for a widget the form does not have", () => {
    const agreed: FieldEdited = { object: [12, 0], page: 5, removed: true };
    expect(redrawn(FORM.widgets, [], [noted, moved, agreed])).toEqual([0, 1]);
    expect(redrawn(FORM.widgets, [], [{ object: [99, 0], page: 5, removed: true }])).toEqual([]);
    // The same number under another generation is another object.
    expect(redrawn(FORM.widgets, [], [{ ...moved, object: [11, 1] }])).toEqual([]);
    expect(redrawn([], [], [moved])).toEqual([]);
  });
});

describe("where a field's control is put", () => {
  it("is where the field was moved to, where the file has it, or nowhere once removed", () => {
    const name = FORM.widgets[0]!;
    expect(shownAt(name, state())).toEqual([20, 20, 120, 40]);
    expect(
      shownAt(name, state([{ object: [11, 0], page: 5, rect: [1, 2, 3, 4], removed: false }])),
    ).toEqual([1, 2, 3, 4]);
    expect(
      shownAt(name, state([{ object: [11, 0], page: 5, rect: [1, 2, 3, 4], removed: true }])),
    ).toBeNull();
    // Another widget's change is not this one's.
    expect(shownAt(name, state([{ object: [12, 0], page: 5, removed: true }]))).toEqual([
      20, 20, 120, 40,
    ]);
  });
});

describe("where a control is put for a document", () => {
  const name = FORM.widgets[0]!;
  const movedTo = state([{ object: [11, 0], page: 5, rect: [1, 2, 3, 4], removed: false }]);

  it("is where its field is shown, by the document's own changes", () => {
    expect(controlRect(name, false, state())).toEqual([20, 20, 120, 40]);
    expect(controlRect(name, false, movedTo)).toEqual([1, 2, 3, 4]);
  });

  it("is nowhere while that document's fields are being changed", () => {
    expect(controlRect(name, true, movedTo)).toBeNull();
  });

  it("is nowhere for a document with no model", () => {
    expect(controlRect(name, false, null)).toBeNull();
  });
});

describe("an arrangement of placed marks, saved fields or both", () => {
  const rect = [1, 1, 2, 2] as [number, number, number, number];
  function recorder() {
    const calls: string[] = [];
    const reply = { fields: [], pages: PAGES, marks: [] } as never;
    return {
      calls,
      edits: {
        arrange: async (moves: { mark: number }[], sweep: number) => {
          calls.push(`arrange ${moves.map((m) => m.mark).join()} under ${sweep}`);
          return reply;
        },
        refield: async (targets: { object: [number, number] }[], sweep = 0) => {
          calls.push(`refield ${targets.map((t) => t.object[0]).join()} under ${sweep}`);
          return reply;
        },
      },
    };
  }

  it("sends placed marks alone as one arrangement", async () => {
    const { calls, edits } = recorder();
    await arrangeBoth(
      FORM,
      state(),
      edits,
      [
        { mark: 4, rect },
        { mark: 6, rect },
      ],
      9,
    );
    expect(calls).toEqual(["arrange 4,6 under 9"]);
  });

  it("sends saved fields alone as one change, and asks for no empty arrangement", async () => {
    const { calls, edits } = recorder();
    await arrangeBoth(
      FORM,
      state(),
      edits,
      [
        { mark: SAVED_BASE, rect },
        { mark: SAVED_BASE + 1, rect },
      ],
      9,
    );
    expect(calls).toEqual(["refield 11,12 under 9"]);
  });

  it("sends both under the one gesture, the marks first", async () => {
    const { calls, edits } = recorder();
    await arrangeBoth(
      FORM,
      state(),
      edits,
      [
        { mark: SAVED_BASE, rect },
        { mark: 4, rect },
      ],
      9,
    );
    expect(calls).toEqual(["arrange 4 under 9", "refield 11 under 9"]);
  });

  it("treats every move as a mark's when no form was scanned", async () => {
    const { calls, edits } = recorder();
    await arrangeBoth(null, state(), edits, [{ mark: 4, rect }], 9);
    expect(calls).toEqual(["arrange 4 under 9"]);
  });
});

describe("a saved field's properties", () => {
  const CHOICES = {
    kind: "choice",
    combo: true,
    editable: false,
    multiple: false,
    options: [
      { export: "r", label: "Red" },
      { export: "Green", label: "Green" },
    ],
  } as const;
  const form: Form = {
    widgets: [
      widget(11, "Name", 0, [20, 20, 120, 40], {
        tooltip: "Your name",
        required: true,
        max_length: 30,
        align: "center",
        text_size: 9,
        default_value: "Ada",
      }),
      widget(12, "Agree", 0, [20, 60, 32, 72], { control: { kind: "checkbox" }, read_only: true }),
      widget(13, "Colour", 0, [20, 90, 120, 110], {
        control: { ...CHOICES, options: [...CHOICES.options] },
        value: [],
      }),
      // One field shown twice: two widgets, one object.
      { ...widget(21, "Twice", 0, [20, 130, 120, 150]), object: [20, 0] },
      { ...widget(22, "Twice", 0, [20, 160, 120, 180]), object: [20, 0] },
      // As a worker that does not send the new parts would.
      widget(14, "Plain", 0, [20, 190, 120, 210]),
    ],
  };
  const id = (at: number) => SAVED_BASE + at;

  it("reads what the file has, and only the parts the field's kind has", () => {
    expect(properties(form, state(), id(0))).toEqual({
      name: "Name",
      tooltip: "Your name",
      required: true,
      readOnly: false,
      maxLength: 30,
      align: "center",
      options: null,
      textSize: 9,
      defaultValue: "Ada",
    });
    // A checkbox has no text: no size and no default.
    expect(properties(form, state(), id(1))).toEqual({
      name: "Agree",
      tooltip: "",
      required: false,
      readOnly: true,
      maxLength: null,
      align: null,
      options: null,
      textSize: null,
      defaultValue: null,
    });
    // A field of choices has a size and no default.
    expect(properties(form, state(), id(2))).toEqual({
      name: "Colour",
      tooltip: "",
      required: false,
      readOnly: false,
      maxLength: null,
      align: "left",
      options: ["Red", "Green"],
      textSize: 0,
      defaultValue: null,
    });
    expect(properties(form, state(), id(5))).toEqual({
      name: "Plain",
      tooltip: "",
      required: false,
      readOnly: false,
      maxLength: 0,
      align: "left",
      options: null,
      textSize: 0,
      defaultValue: "",
    });
    // A size the file leaves to the field is nought.
    const auto = { widgets: [{ ...form.widgets[0]!, text_size: null }] };
    expect(properties(auto, state(), id(0))?.textSize).toBe(0);
    expect(properties(form, state(), id(9))).toBeNull();
    expect(properties(form, state(), 3)).toBeNull();
  });

  it("lays what a reader has changed over the file, and the new name too", () => {
    const edits: FieldEdited[] = [
      {
        object: [11, 0],
        page: 5,
        name: "Full name",
        removed: false,
        props: {
          tooltip: "",
          required: false,
          read_only: true,
          max_length: 0,
          align: "right",
          text_size: 0,
          default_value: "",
        },
      },
      { object: [13, 0], page: 5, removed: false, props: { options: ["Blue"] } },
    ];
    expect(properties(form, state(edits), id(0))).toEqual({
      name: "Full name",
      tooltip: "",
      required: false,
      readOnly: true,
      maxLength: 0,
      align: "right",
      options: null,
      textSize: 0,
      defaultValue: "",
    });
    expect(properties(form, state(edits), id(2))?.options).toEqual(["Blue"]);
  });

  it("reads a field shown twice the same from either widget", () => {
    const edits: FieldEdited[] = [
      { object: [20, 0], page: 5, removed: false, props: { tooltip: "Both" } },
    ];
    expect(properties(form, state(edits), id(3))?.tooltip).toBe("Both");
    expect(properties(form, state(edits), id(4))?.tooltip).toBe("Both");
    // And not a field that only shares a page with it.
    expect(properties(form, state(edits), id(5))?.tooltip).toBe("");
  });

  it("names only the parts that differ, and nothing when none does", () => {
    const now = properties(form, state(), id(0))!;
    expect(propertied(form, state(), id(0), now)).toBeNull();
    expect(propertied(form, state(), id(0), { ...now, tooltip: "Other" })).toEqual({
      object: [11, 0],
      page: 5,
      patch: { props: { tooltip: "Other" } },
    });
    expect(propertied(form, state(), id(0), { ...now, required: false })?.patch.props).toEqual({
      required: false,
    });
    expect(propertied(form, state(), id(0), { ...now, readOnly: true })?.patch.props).toEqual({
      read_only: true,
    });
    expect(propertied(form, state(), id(0), { ...now, maxLength: 0 })?.patch.props).toEqual({
      max_length: 0,
    });
    expect(propertied(form, state(), id(0), { ...now, align: "left" })?.patch.props).toEqual({
      align: "left",
    });
    expect(propertied(form, state(), id(0), { ...now, textSize: 0 })?.patch.props).toEqual({
      text_size: 0,
    });
    expect(propertied(form, state(), id(0), { ...now, textSize: 9.5 })?.patch.props).toEqual({
      text_size: 9.5,
    });
    expect(propertied(form, state(), id(0), { ...now, defaultValue: "" })?.patch.props).toEqual({
      default_value: "",
    });
    expect(propertied(form, state(), id(0), { ...now, defaultValue: "Bob" })?.patch.props).toEqual({
      default_value: "Bob",
    });
    // A panel that says nothing about them changes neither.
    const { textSize: _size, defaultValue: _default, ...older } = now;
    expect(propertied(form, state(), id(0), older)).toBeNull();
    // A part the kind does not have is not sent, whatever is asked.
    expect(propertied(form, state(), id(0), { ...now, options: ["A"] })).toBeNull();
    const box = properties(form, state(), id(1))!;
    expect(
      propertied(form, state(), id(1), {
        ...box,
        maxLength: 5,
        align: "right",
        textSize: 9,
        defaultValue: "x",
      }),
    ).toBeNull();
    const colour = properties(form, state(), id(2))!;
    expect(
      propertied(form, state(), id(2), { ...colour, textSize: 8, defaultValue: "Red" })?.patch
        .props,
    ).toEqual({ text_size: 8 });
    expect(propertied(form, state(), id(9), now)).toBeNull();
  });

  it("keeps one shared target after removing a widget or deleting its page", () => {
    const shared: Form = { widgets: [form.widgets[3]!, { ...form.widgets[4]!, page: 1 }] };
    const first = SAVED_BASE,
      second = first + 1;
    const changed = { ...properties(shared, state(), second)!, tooltip: "Both" };
    const expected = { props: { tooltip: "Both" }, field_pages: [0, 1] };
    expect(propertied(shared, state(), first, changed)).toEqual({
      object: [20, 0],
      page: 5,
      patch: expected,
    });
    expect(propertied(shared, state(), second, changed)).toEqual({
      object: [20, 0],
      page: 8,
      patch: expected,
    });
    const gone: FieldEdited[] = [{ object: [21, 0], page: 5, removed: true }];
    expect(propertied(shared, state(gone), second, changed)?.object).toEqual([20, 0]);
    expect(propertied(shared, state([], [], [PAGES[0]!]), second, changed)?.object).toEqual([
      20, 0,
    ]);
    expect(renamed(shared, state(), first, "First")).toEqual({
      object: [20, 0],
      page: 5,
      patch: { name: "First", field_pages: [0, 1] },
    });
    const edited = state([...gone, { object: [20, 0], page: 5, name: "First", removed: false }]);
    expect(asMarks(shared, edited)[0]?.note).toBe("First");
    expect(properties(shared, edited, second)?.name).toBe("First");
    expect(renamed(shared, edited, second, "Last")).toEqual({
      object: [20, 0],
      page: 8,
      patch: { name: "Last", field_pages: [0, 1] },
    });
  });

  it("sends new choices when one differs, is added or is taken away", () => {
    const now = properties(form, state(), id(2))!;
    const sent = (options: string[]) =>
      propertied(form, state(), id(2), { ...now, options })?.patch.props?.options;
    expect(sent(["Red", "Green"])).toBeUndefined();
    expect(sent(["Green", "Red"])).toEqual(["Green", "Red"]);
    expect(sent(["Red"])).toEqual(["Red"]);
    expect(sent(["Red", "Green", "Blue"])).toEqual(["Red", "Green", "Blue"]);
    // Compared with what a reader has already changed, not with the file.
    const edits: FieldEdited[] = [
      { object: [13, 0], page: 5, removed: false, props: { options: ["Blue"] } },
    ];
    const later = properties(form, state(edits), id(2))!;
    expect(propertied(form, state(edits), id(2), later)).toBeNull();
    expect(
      propertied(form, state(edits), id(2), { ...later, options: ["Red", "Green"] })?.patch.props
        ?.options,
    ).toEqual(["Red", "Green"]);
  });
});
