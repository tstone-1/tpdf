import { afterEach, beforeEach, describe, expect, it } from "vitest";
import {
  FormLayer,
  radioExport,
  answerError,
  fieldValue,
  sameAnswer,
  shownAlign,
  shownChoices,
  shownValue,
  standingChoice,
  tabStop,
  ringFrom,
  type FormWidget,
} from "./forms";
import { emptySignatureFields } from "./signfield";
import { controlRect } from "./savedfields";
import { FakeElement, installFakeDom, type FakeDom } from "./testdom";

const text: FormWidget = {
  object: [12, 0],
  widget: [13, 0],
  page: 0,
  rect: [0, 0, 100, 20],
  display_rect: [0, 0, 100, 20],
  name: "ACME.answer",
  value: "original",
  control: { kind: "text" },
  multiline: false,
  max_length: 20,
  reason: null,
};

describe("what a field's control shows", () => {
  const empty: FormWidget = { ...text, value: "" };
  // The same field shown a second time: another widget, one object.
  const twin: FormWidget = { ...empty, widget: [14, 0] };
  const other: FormWidget = { ...empty, object: [20, 0], widget: [21, 0] };
  const all = [empty, twin, other];
  const given = (object: [number, number], value: string, removed = false) => ({
    object,
    page: 5,
    removed,
    props: { default_value: value },
  });

  it("is the answer, pending or the file's, when the field holds one", () => {
    expect(shownValue(text, [], [given([13, 0], "n/a")], [text])).toBe("original");
    expect(
      shownValue(empty, [{ object: [12, 0], value: "typed" }], [given([13, 0], "n/a")], all),
    ).toBe("typed");
    expect(shownValue(empty, [], [], all)).toBe("");
  });

  it("is the default a reader has given a field that holds nothing, as the save will answer it", () => {
    expect(shownValue(empty, [], [given([13, 0], "n/a")], all)).toBe("n/a");
    // Cleared by the reader: the save answers it with the default all the same.
    expect(shownValue(empty, [{ object: [12, 0], value: "" }], [given([13, 0], "n/a")], all)).toBe(
      "n/a",
    );
    // Held under the field's other widget, also when that one was removed.
    expect(shownValue(empty, [], [given([14, 0], "n/a")], all)).toBe("n/a");
    expect(shownValue(empty, [], [given([14, 0], "n/a", true)], all)).toBe("n/a");
    // Another field's default is not this one's, and a change with no default gives none.
    expect(shownValue(empty, [], [given([21, 0], "n/a")], all)).toBe("");
    expect(
      shownValue(
        empty,
        [],
        [{ object: [13, 0], page: 5, removed: false, props: { tooltip: "x" } }],
        all,
      ),
    ).toBe("");
    // A default taken off again.
    expect(shownValue(empty, [], [given([13, 0], "")], all)).toBe("");
  });

  it("is never a default for a field that is not a text field", () => {
    const box: FormWidget = { ...empty, value: false, control: { kind: "checkbox" } };
    expect(shownValue(box, [], [given([13, 0], "n/a")], [box])).toBe(false);
    const list: FormWidget = {
      ...empty,
      value: "",
      control: { kind: "choice", combo: true, editable: true, multiple: false, options: [] },
    };
    expect(shownValue(list, [], [given([13, 0], "n/a")], [list])).toBe("");
    // A kind that is neither text nor a list, holding an empty string.
    const odd: FormWidget = { ...empty, control: { kind: "unsupported" } };
    expect(shownValue(odd, [], [given([13, 0], "n/a")], [odd])).toBe("");
  });
});

describe("the choices and the alignment a control shows before the save", () => {
  const list: FormWidget = {
    ...text,
    value: [1],
    align: "right",
    control: {
      kind: "choice",
      combo: true,
      editable: false,
      multiple: false,
      options: [
        { export: "y", label: "Yes" },
        { export: "n", label: "No" },
        { export: "n2", label: "No" },
        { export: "l", label: "Later" },
      ],
    },
  };
  const twin: FormWidget = { ...list, widget: [14, 0] };
  const changed = (object: [number, number], props: object, removed = false) => ({
    object,
    page: 5,
    removed,
    props,
  });

  it("are the file's while a reader has changed neither", () => {
    expect(shownChoices(list, [], [list])).toBeNull();
    expect(shownChoices(list, [changed([13, 0], { tooltip: "x" })], [list])).toBeNull();
    expect(shownChoices(text, [changed([13, 0], { options: ["a"] })], [text])).toBeNull();
    expect(shownAlign(list, [], [list])).toBe("right");
    expect(shownAlign(text, [], [text])).toBe("left");
    // With the file's choices an answer is the file's own, two equal labels apart.
    expect(shownValue({ ...list, value: [2] }, [], [], [list])).toEqual([2]);
  });

  it("are the ones a reader has just given, each at the first place the file has its label", () => {
    const to = [changed([13, 0], { options: ["Later", "No", "Maybe"], align: "center" })];
    expect(shownChoices(list, to, [list])).toEqual([
      { label: "Later", index: 3 },
      { label: "No", index: 1 },
      { label: "Maybe", index: null },
    ]);
    expect(shownAlign(list, to, [list])).toBe("center");
    // Held under the field's other widget, also when that one was removed.
    expect(
      shownChoices(list, [changed([14, 0], { options: ["Maybe"] }, true)], [list, twin]),
    ).toEqual([{ label: "Maybe", index: null }]);
    expect(shownAlign(list, [changed([14, 0], { align: "left" })], [list, twin])).toBe("left");
    // Another field's are not this one's.
    expect(shownChoices(list, [changed([99, 0], { options: ["Maybe"] })], [list, twin])).toBeNull();
    expect(shownAlign(list, [changed([99, 0], { align: "center" })], [list, twin])).toBe("right");
  });

  it("keep chosen what the new choices still have by label, as the save does", () => {
    const to = [changed([13, 0], { options: ["Later", "No", "Maybe"] })];
    expect(shownValue(list, [], to, [list])).toEqual([1]);
    // The second "No" of the file is shown where the control offers "No".
    expect(shownValue({ ...list, value: [2] }, [], to, [list])).toEqual([1]);
    // "Yes" is gone, so nothing is chosen; a pending answer is treated as the file's is.
    expect(shownValue({ ...list, value: [0] }, [], to, [list])).toEqual([]);
    expect(shownValue(list, [{ object: [12, 0], value: [0, 3] }], to, [list])).toEqual([3]);
    expect(
      standingChoice(
        [{ label: "a" }, { label: "b" }, { label: "a" }],
        [
          { label: "b", index: 1 },
          { label: "a", index: 0 },
        ],
        [2, 1, 0],
      ),
    ).toEqual([0, 1]);
    expect(standingChoice([{ label: "a" }], [{ label: "a", index: null }], [0, 7])).toEqual([]);
    // Text typed into a list that takes it is not a choice and stays.
    expect(shownValue({ ...list, value: "own words" }, [], to, [list])).toBe("own words");
  });
});

describe("form answers", () => {
  const choice: FormWidget = {
    ...text,
    value: [0],
    control: {
      kind: "choice",
      combo: true,
      editable: false,
      multiple: false,
      options: [
        { export: "SAME", label: "First" },
        { export: "SAME", label: "Second" },
        { export: "OTHER", label: "Third" },
      ],
    },
  };
  const radio: FormWidget = {
    ...text,
    value: [0],
    control: { kind: "radio", index: 0, states: [[65], [66]], unison: false, no_toggle_off: true },
  };
  it("keeps duplicate exports distinct and compares selections across IPC replies", () => {
    expect(fieldValue(choice, [{ object: choice.object, value: [1] }])).toEqual([1]);
    expect(sameAnswer([0, 2], [0, 2])).toBe(true);
    expect(sameAnswer([0], [1])).toBe(false);
    expect(sameAnswer([], "")).toBe(false);
    expect(sameAnswer([0, 2], [0])).toBe(false);
  });
  it("validates option indices and selection cardinality", () => {
    expect(answerError(choice, [1])).toBeNull();
    expect(answerError(choice, [])).toBeNull();
    for (const answer of [[3], [-1], [0.5], [NaN], [0, 1], [1, 1], "SAME", true])
      expect(answerError(choice, answer)).not.toBeNull();
    const list: FormWidget = {
      ...choice,
      control: {
        ...(choice.control as Extract<FormWidget["control"], { kind: "choice" }>),
        combo: false,
        multiple: true,
      },
    };
    expect(answerError(list, [0, 2])).toBeNull();
    expect(answerError(list, [2, 0])).not.toBeNull();
    expect(answerError(list, [1, 1])).not.toBeNull();
    expect(answerError(radio, [1])).toBeNull();
    expect(answerError(radio, [])).not.toBeNull();
    expect(answerError(radio, [0, 1])).not.toBeNull();
    expect(answerError(radio, true)).not.toBeNull();
  });
  it("accepts custom text only in editable dropdowns", () => {
    const editable: FormWidget = {
      ...choice,
      control: {
        ...(choice.control as Extract<FormWidget["control"], { kind: "choice" }>),
        editable: true,
      },
    };
    expect(answerError(editable, "SAME")).toContain("option code");
    expect(answerError(editable, "OTHER")).toContain("option code");
    expect(answerError(editable, "Custom answer")).toBeNull();
    expect(answerError(editable, "漢")).not.toBeNull();
    expect(answerError(editable, [2])).toBeNull();
    expect(answerError(editable, false)).not.toBeNull();
  });
  it("clears a field, shares an answer, and restores the original on undo", () => {
    const other = { ...text, widget: [14, 0] as [number, number], page: 1 };
    expect(fieldValue(text, [{ object: [12, 0], value: "" }])).toBe("");
    expect(fieldValue(other, [{ object: [12, 0], value: "new" }])).toBe("new");
    expect(fieldValue(text, [])).toBe("original");
    expect(fieldValue(text, [{ object: [12, 1], value: "wrong generation" }])).toBe("original");
  });
  it("does not confuse an unchecked checkbox with an absent answer", () => {
    expect(fieldValue({ ...text, value: true }, [{ object: [12, 0], value: false }])).toBe(false);
  });
  it("accepts supported text and refuses loss, wrong types and field restrictions", () => {
    expect(answerError(text, "Grüße")).toBeNull();
    expect(answerError(text, "")).toBeNull();
    expect(answerError(text, "a\nb")).not.toBeNull();
    expect(answerError({ ...text, multiline: true }, "a\nb")).toBeNull();
    expect(answerError(text, "漢")).not.toBeNull();
    expect(answerError(text, "x".repeat(21))).not.toBeNull();
    expect(answerError(text, false)).not.toBeNull();
    expect(answerError({ ...text, reason: "Read-only" }, "new")).toBe("Read-only");
    expect(answerError({ ...text, value: false, control: { kind: "checkbox" } }, true)).toBeNull();
  });
});

describe("where Tab takes the keyboard in a form", () => {
  const controls = ["a", "b", "c", "d"];
  /** Asks about `controls` with these put away and these out of reach, and notes what was reached for. */
  const from = (at: number, step: 1 | -1, away: string[] = [], unreachable: string[] = []) => {
    const reached: string[] = [];
    const stop = tabStop(
      controls,
      at,
      step,
      (one) => !away.includes(one),
      (one) => {
        reached.push(one);
        return !unreachable.includes(one);
      },
    );
    return { ...stop, reached };
  };

  it("is the next control, and the one before with Shift", () => {
    expect(from(1, 1)).toEqual({ to: "c", further: true, moved: false, reached: ["c"] });
    expect(from(1, -1)).toEqual({ to: "a", further: true, moved: false, reached: ["a"] });
  });

  it("passes over a control that is put away, without scrolling to it", () => {
    // Its field is being changed and it has no place on the page: reaching
    // for it would move the page for a control that cannot be shown.
    expect(from(0, 1, ["b", "c"])).toEqual({
      to: "d",
      further: true,
      moved: false,
      reached: ["d"],
    });
    expect(from(3, -1, ["c"])).toEqual({ to: "b", further: true, moved: false, reached: ["b"] });
  });

  it("passes over a control that could not be brought to the keyboard, and says the page moved", () => {
    expect(from(0, 1, [], ["b"])).toEqual({
      to: "c",
      further: true,
      moved: true,
      reached: ["b", "c"],
    });
  });

  it("is nowhere when no control further on can take it, and says there were some", () => {
    expect(from(1, 1, ["c", "d"])).toEqual({ to: null, further: true, moved: false, reached: [] });
    expect(from(1, 1, ["c"], ["d"])).toEqual({
      to: null,
      further: true,
      moved: true,
      reached: ["d"],
    });
  });

  it("is the web view's from the last control and from the first with Shift", () => {
    expect(from(3, 1)).toEqual({ to: null, further: false, moved: false, reached: [] });
    expect(from(0, -1)).toEqual({ to: null, further: false, moved: false, reached: [] });
    // A control that is not one of these has no next.
    expect(from(-1, 1)).toEqual({ to: null, further: false, moved: false, reached: [] });
  });
});

describe("a radio group as an arrow key goes round it", () => {
  it("is the rest of the group in the order an arrow key reaches it", () => {
    expect(ringFrom(["a", "b", "c", "d"], 1, 1)).toEqual(["b", "c", "d", "a"]);
    expect(ringFrom(["a", "b", "c", "d"], 1, -1)).toEqual(["b", "a", "d", "c"]);
    expect(ringFrom(["a"], 0, 1)).toEqual(["a"]);
    expect(ringFrom(["a", "b"], -1, 1)).toEqual([]);
  });
});

describe("Tab in the form's controls", () => {
  let dom: FakeDom;
  let previous: [unknown, unknown];
  const globals = globalThis as unknown as Record<string, unknown>;

  beforeEach(() => {
    dom = installFakeDom();
    // The layer asks which element it made. Every one here is a text input.
    previous = [globals.HTMLInputElement, globals.HTMLSelectElement];
    globals.HTMLInputElement = FakeElement;
    globals.HTMLSelectElement = class {};
  });

  afterEach(() => {
    [globals.HTMLInputElement, globals.HTMLSelectElement] = previous;
    dom.restore();
  });

  /** Three text fields one under another, the ones named in `away` with no place on the page. */
  function form(away: Set<number>, below = new Set<number>()) {
    const widgets = [0, 1, 2].map((at): FormWidget => ({
      ...text,
      object: [30 + at, 0],
      widget: [40 + at, 0],
      name: `Field ${at}`,
    }));
    const revealed: string[] = [];
    // One in `below` has a place the page never scrolls to: the layer's
    // `reveal` here moves nothing.
    const top = (at: number) => (below.has(at) ? 5000 : 20) + 30 * at;
    const layer = new FormLayer(
      dom.root as unknown as HTMLElement,
      { widgets },
      (widget) =>
        away.has(widgets.indexOf(widget))
          ? null
          : {
              left: 10,
              right: 110,
              top: top(widgets.indexOf(widget)),
              bottom: top(widgets.indexOf(widget)) + 20,
            },
      async () => {},
      (widget) => void revealed.push(widget.name),
      () => {},
    );
    const node = dom.root.children[0]!;
    node.clientHeight = 700;
    layer.layout();
    const inputs = node.children;
    const tab = (at: number, shiftKey = false) => {
      let prevented = 0;
      inputs[at]!.dispatch("keydown", {
        key: "Tab",
        shiftKey,
        preventDefault: () => {
          prevented++;
        },
      });
      return prevented;
    };
    return { layer, inputs, revealed, tab };
  }

  it("enters an editable combo at the text box forwards and the picker backwards", () => {
    const combo: FormWidget = {
      ...text,
      object: [24, 0],
      value: "",
      control: {
        kind: "choice",
        combo: true,
        editable: true,
        multiple: false,
        options: [{ label: "First", export: "first" }],
      },
    };
    const layer = new FormLayer(
      dom.root as unknown as HTMLElement,
      { widgets: [text, combo, { ...text, object: [25, 0] }] },
      () => ({ left: 10, right: 110, top: 20, bottom: 40 }),
      async () => {},
      () => {},
      () => {},
    );
    const node = dom.root.children[0]!;
    node.clientHeight = 700;
    layer.layout();
    const [first, frame, last] = node.children;
    first!.dispatch("keydown", { key: "Tab", shiftKey: false });
    expect(frame!.children[0]!.focused).toBe(true);
    last!.dispatch("keydown", { key: "Tab", shiftKey: true });
    expect(frame!.children[1]!.focused).toBe(true);
    layer.destroy();
  });

  it("tabs through visible signature fields in either direction and signs the selected field", () => {
    const signature: FormWidget = {
      ...text,
      name: "Witness",
      object: [70, 0],
      value: "",
      reason: "This field type is not supported yet",
      control: { kind: "signature", signed: false },
    };
    const hidden: FormWidget = {
      ...signature,
      name: "Invisible approval",
      object: [71, 0],
      hidden: true,
    };
    const form = { widgets: [text, hidden, signature, { ...text, name: "Last" }] };
    expect(emptySignatureFields(form).map((field) => field.name)).toEqual([
      "Invisible approval",
      "Witness",
    ]);
    const signed: string[] = [];
    const layer = new FormLayer(
      dom.root as unknown as HTMLElement,
      form,
      () => ({ left: 10, right: 110, top: 20, bottom: 40 }),
      async () => {},
      () => {},
      () => {},
      (field) => signed.push(field.name),
    );
    const node = dom.root.children[0]!;
    node.clientHeight = 700;
    layer.layout();
    expect(node.children.map((child) => child.getAttribute("aria-label"))).toEqual([
      text.name,
      "Sign Witness",
      "Last",
    ]);
    for (const [from, to] of [
      [0, 1],
      [1, 2],
      [2, 1],
      [1, 0],
    ] as const) {
      const next = node.children[to]!;
      next.focused = false;
      node.children[from]!.dispatch("keydown", { key: "Tab", shiftKey: from > to });
      expect(next.focused).toBe(true);
    }
    node.children[1]!.dispatch("click", {});
    expect(signed).toEqual(["Witness"]);
  });

  it("offers only a signature field that can be signed by its unique name", () => {
    const signature: FormWidget = {
      ...text,
      name: "Witness",
      value: "",
      reason: "This field type is not supported yet",
      control: { kind: "signature", signed: false },
    };
    const widgets = [
      signature,
      { ...signature, widget: [61, 0] as [number, number] },
      { ...signature, object: [62, 0] as [number, number], name: "Approval" },
    ];
    const signed: string[] = [];
    new FormLayer(
      dom.root as unknown as HTMLElement,
      { widgets },
      () => null,
      async () => {},
      () => {},
      () => {},
      (widget) => signed.push(widget.name),
    );
    const buttons = dom.root.children[0]!.children;
    expect(buttons.map((button) => button.getAttribute("aria-label"))).toEqual(["Sign Approval"]);
    buttons[0]!.dispatch("click", {});
    expect(signed).toEqual(["Approval"]);
  });

  it("keeps radio groups separate across two mounted views", () => {
    const radio: FormWidget = {
      ...text,
      value: [0],
      control: {
        kind: "radio",
        index: 0,
        states: [[65]],
        unison: false,
        no_toggle_off: true,
      },
    };
    for (let i = 0; i < 2; i++) {
      new FormLayer(
        dom.root as unknown as HTMLElement,
        { widgets: [radio] },
        () => null,
        async () => {},
        () => {},
        () => {},
      );
    }
    const inputs = dom.root.children.map((node) => node.children[0] as unknown as HTMLInputElement);
    expect(inputs[0]!.name).not.toBe(inputs[1]!.name);
  });

  it("keeps empty labels and normalized line endings until the reader edits them", async () => {
    const create = document.createElement.bind(document);
    document.createElement = (tag: string) => {
      const element = create(tag);
      if (tag === "textarea") {
        let value = "";
        Object.defineProperty(element, "value", {
          get: () => value,
          set: (raw: string) => {
            value = raw.replace(/\r\n?/g, "\n");
          },
        });
      }
      return element;
    };
    const combo: FormWidget = {
      ...text,
      object: [24, 0],
      value: [0],
      control: {
        kind: "choice",
        combo: true,
        editable: true,
        multiple: false,
        options: [
          { label: "", export: "empty-label" },
          { label: "Same", export: "first" },
          { label: "Same", export: "second" },
        ],
      },
    };
    const writes: unknown[] = [];
    const layer = new FormLayer(
      dom.root as unknown as HTMLElement,
      { widgets: [{ ...text, multiline: true, value: "A\r\nB\rC" }, combo] },
      () => null,
      async (_, value) => {
        writes.push(value);
      },
      () => {},
      () => {},
    );
    const [area, frame] = dom.root.children[0]!.children;
    const [entry, picker] = frame!.children;
    expect(area!.value).toBe("A\nB\nC");
    layer.commit();
    await layer.settle();
    expect(writes).toEqual([]);
    expect(picker!.children.map((option) => option.value)).toEqual(["", "0", "1", "2"]);
    expect(picker!.children[2]!.textContent).not.toBe(picker!.children[3]!.textContent);
    for (const index of [2, 1]) {
      picker!.value = String(index);
      picker!.dispatch("change", {});
      expect(entry!.value).toBe("Same");
      expect(writes.at(-1)).toEqual([index]);
    }
    entry!.value = "free text";
    entry!.dispatch("change", {});
    expect(writes.at(-1)).toBe("free text");
  });

  it.each([["B"], ["B", "C"]])(
    "retries the first refused answer after overlapping edits (%s)",
    async (...answers) => {
      const replies: Array<() => void> = [];
      const writes: unknown[] = [];
      let recovered = false;
      const layer = new FormLayer(
        dom.root as unknown as HTMLElement,
        { widgets: [text] },
        () => null,
        async (object, value) => {
          writes.push(value);
          if (recovered) layer.update({ forms: [{ object, value }], fields: [] });
          else await new Promise<void>((resolve) => replies.push(resolve));
        },
        () => {},
        () => {},
      );
      const input = dom.root.children[0]!.children[0]!;
      const type = (value: string) => {
        input.value = value;
        input.dispatch("input", {});
        input.dispatch("blur", {});
      };
      for (const answer of answers) type(answer);
      for (const reply of replies) {
        reply();
        await Promise.resolve();
      }
      await expect(layer.settle()).rejects.toThrow();
      recovered = true;
      type("B");
      layer.commit();
      await layer.settle();
      expect(writes).toEqual([...answers, "B"]);
      expect(input.value).toBe("B");
      expect(layer.hasDraft).toBe(false);
    },
  );

  it("retries a refused option by index when two labels look identical", async () => {
    const combo: FormWidget = {
      ...text,
      value: [0],
      control: {
        kind: "choice",
        combo: true,
        editable: true,
        multiple: false,
        options: [
          { label: "Same", export: "first" },
          { label: "Same", export: "second" },
        ],
      },
    };
    let allow = false;
    const writes: unknown[] = [];
    const layer = new FormLayer(
      dom.root as unknown as HTMLElement,
      { widgets: [combo] },
      () => null,
      async (object, value) => {
        writes.push(value);
        if (allow) layer.update({ forms: [{ object, value }], fields: [] });
      },
      () => {},
      () => {},
    );
    const [entry, picker] = dom.root.children[0]!.children[0]!.children;
    picker!.value = "1";
    picker!.dispatch("change", {});
    await expect(layer.settle()).rejects.toThrow();
    layer.commit();
    await expect(layer.settle()).rejects.toThrow();
    expect(layer.hasDraft).toBe(true);
    allow = true;
    layer.commit();
    await layer.settle();
    expect(writes).toEqual([[1], [1], [1]]);
    expect(layer.hasDraft).toBe(false);
    layer.update({ forms: [], fields: [] });
    expect(picker!.value).toBe("0");
    allow = false;
    picker!.value = "1";
    picker!.dispatch("change", {});
    await expect(layer.settle()).rejects.toThrow();
    picker!.value = "0";
    picker!.dispatch("change", {});
    layer.commit();
    await layer.settle();
    expect(layer.hasDraft).toBe(false);
    entry!.value = "typed";
    entry!.dispatch("input", {});
    allow = true;
    layer.commit();
    await layer.settle();
    expect(writes.at(-1)).toBe("typed");
    layer.destroy();
  });

  it("withholds the visible sibling of an unfillable widget and permits an unrelated answer", () => {
    new FormLayer(
      dom.root as unknown as HTMLElement,
      {
        widgets: [
          text,
          { ...text, reason: "This field is hidden" },
          { ...text, object: [66, 0], name: "Other" },
        ],
      },
      () => null,
      async () => {},
      () => {},
      () => {},
    );
    expect(dom.root.children[0]!.children.map((input) => input.getAttribute("aria-label"))).toEqual(
      ["Other"],
    );
  });

  it("retries an explicitly cleared radio while an unchecked sibling stays idle", async () => {
    const control = {
      kind: "radio" as const,
      states: [[65], [66]],
      unison: false,
      no_toggle_off: false,
    };
    const widgets = [0, 1].map((index) => ({
      ...text,
      value: [0],
      control: { ...control, index },
    }));
    const writes: unknown[] = [];
    let allow = false;
    const layer = new FormLayer(
      dom.root as unknown as HTMLElement,
      { widgets },
      () => null,
      async (object, value) => {
        writes.push(value);
        if (allow) layer.update({ forms: [{ object, value }], fields: [] });
      },
      () => {},
      () => {},
    );
    const first = dom.root.children[0]!.children[0]!;
    first.dispatch("click", {});
    first.dispatch("input", {});
    first.dispatch("change", {});
    await expect(layer.settle()).rejects.toThrow();
    layer.commit();
    await expect(layer.settle()).rejects.toThrow();
    expect(layer.hasDraft).toBe(true);
    allow = true;
    layer.commit();
    await layer.settle();
    expect(writes).toEqual([[], [], []]);
    expect(layer.hasDraft).toBe(false);
    expect(first.checked).toBe(false);
    layer.update({ forms: [], fields: [] });
    expect(first.checked).toBe(true);
  });

  it("clears only a radio that allows toggling off, and decodes its export like the CLI", () => {
    const control = {
      kind: "radio" as const,
      index: 0,
      states: [[0xe9], [0xc3, 0xa9]],
      unison: false,
      no_toggle_off: false,
    };
    expect(radioExport(control, 0)).toBe("é");
    expect(radioExport(control, 1)).toBe("é");
    expect(radioExport({ ...control, exports: ["export"] }, 0)).toBe("export");
    const writes: unknown[] = [];
    for (const no_toggle_off of [true, false]) {
      new FormLayer(
        dom.root as unknown as HTMLElement,
        { widgets: [{ ...text, value: [0], control: { ...control, no_toggle_off } }] },
        () => null,
        async (_, value) => {
          writes.push(value);
        },
        () => {},
        () => {},
      );
      const button = dom.root.children.at(-1)!.children[0]!;
      let clicks = 0;
      Object.assign(button, {
        click() {
          clicks++;
          button.dispatch("click", {});
        },
      });
      button.dispatch("keydown", { key: " ", preventDefault: () => {} });
      expect(clicks).toBe(no_toggle_off ? 0 : 1);
    }
    expect(writes).toEqual([[]]);
  });

  it("accepts an unchanged multi-selection after its choices are reordered", async () => {
    // Native selectedOptions enumerates in display order, including after option replacement.
    class Select extends FakeElement {
      get options() {
        return this.children as unknown as HTMLOptionElement[];
      }
      get selectedOptions() {
        return this.options.filter((option) => option.selected);
      }
    }
    const create = document.createElement.bind(document);
    globals.HTMLSelectElement = Select;
    document.createElement = (tag: string) =>
      tag === "select" ? (new Select(tag) as unknown as HTMLSelectElement) : create(tag);
    const list: FormWidget = {
      ...text,
      value: [0, 1],
      control: {
        kind: "choice",
        combo: false,
        editable: false,
        multiple: true,
        options: [
          { label: "A", export: "a" },
          { label: "B", export: "b" },
        ],
      },
    };
    const writes: unknown[] = [];
    const layer = new FormLayer(
      dom.root as unknown as HTMLElement,
      { widgets: [list] },
      () => null,
      async (_, value) => {
        writes.push(value);
      },
      () => {},
      () => {},
    );
    const fields = [
      { object: list.widget, page: 0, removed: false, props: { options: ["B", "A"] } },
    ];
    layer.update({ forms: [], fields });
    const control = dom.root.children[0]!.children[0]! as Select;
    expect(control.selectedOptions.map((option) => option.value)).toEqual(["1", "0"]);
    layer.commit();
    await expect(layer.settle()).resolves.toBeUndefined();
    expect(writes).toEqual([]);
  });

  it("keeps a soft-hyphen draft until corrected with an ordinary hyphen", async () => {
    const writes: unknown[] = [];
    const layer = new FormLayer(
      dom.root as unknown as HTMLElement,
      { widgets: [text] },
      () => null,
      async (object, value) => {
        writes.push(value);
        layer.update({ forms: [{ object, value }], fields: [] });
      },
      () => {},
      () => {},
    );
    const input = dom.root.children[0]!.children[0]!;
    input.value = "co\u00adoperate";
    input.dispatch("input", {});
    expect(() => layer.commit()).toThrow(/soft hyphen/i);
    await expect(layer.settle()).rejects.toThrow(/soft hyphen/i);
    expect(layer.hasDraft).toBe(true);
    expect(writes).toEqual([]);
    input.value = "co-operate";
    input.dispatch("input", {});
    layer.commit();
    await layer.settle();
    expect(writes).toEqual(["co-operate"]);
    expect(layer.hasDraft).toBe(false);
    layer.destroy();
  });

  it("settles an untouched empty required field and reports a refused draft", async () => {
    const widget = { ...text, value: "", required: true };
    let writes = 0;
    const layer = new FormLayer(
      dom.root as unknown as HTMLElement,
      { widgets: [widget] },
      () => null,
      async () => {
        writes++;
      },
      () => {},
      () => {},
    );
    const input = dom.root.children[0]!.children[0]!;
    expect(input.validationMessage).not.toBe("");
    layer.commit();
    await expect(layer.settle()).resolves.toBeUndefined();
    expect(writes).toBe(0);
    expect(layer.hasDraft).toBe(false);
    input.value = "a".repeat(21);
    input.dispatch("input", {});
    expect(layer.hasDraft).toBe(true);
    expect(() => layer.commit()).toThrow();
    await expect(layer.settle()).rejects.toThrow();
    expect(layer.hasDraft).toBe(true);
    input.value = "";
    input.dispatch("input", {});
    expect(layer.hasDraft).toBe(false);
    layer.commit();
    await expect(layer.settle()).resolves.toBeUndefined();
    layer.destroy();
  });

  it("moves an arrow key's answer to the next button that is shown", () => {
    // Mutation: the handler taking the neighbour whatever it shows. An arrow
    // key in a radio group also answers, so it answered with a button the
    // reader could not see.
    const away = new Set<number>([1]);
    const widgets = [0, 1, 2].map((at): FormWidget => ({
      ...text,
      widget: [50 + at, 0],
      value: [0],
      control: {
        kind: "radio",
        index: at,
        states: [[65], [66], [67]],
        unison: false,
        no_toggle_off: true,
      },
    }));
    const layer = new FormLayer(
      dom.root as unknown as HTMLElement,
      { widgets },
      (widget) =>
        away.has(widgets.indexOf(widget))
          ? null
          : {
              left: 10,
              right: 30,
              top: 20 + 30 * widgets.indexOf(widget),
              bottom: 40 + 30 * widgets.indexOf(widget),
            },
      async () => {},
      () => {},
      () => {},
    );
    const node = dom.root.children[0]!;
    node.clientHeight = 700;
    layer.layout();
    const inputs = node.children;
    const clicked: number[] = [];
    inputs.forEach((input, at) => {
      (input as unknown as { click: () => void }).click = () => {
        clicked.push(at);
      };
    });
    expect(inputs[1]!.style.display).toBe("none");

    inputs[0]!.dispatch("keydown", { key: "ArrowDown", preventDefault: () => {} });

    expect(clicked).toEqual([2]);
    expect(inputs.map((input) => input.focused)).toEqual([false, false, true]);
    layer.destroy();
  });

  it("focuses the first surviving field even when it starts off-screen", () => {
    const second: FormWidget = { ...text, object: [30, 0], widget: [30, 0] };
    let scroll = 0;
    const layer = new FormLayer(
      dom.root as unknown as HTMLElement,
      { widgets: [text, second] },
      (widget) =>
        widget === text
          ? null
          : { left: 10, right: 110, top: 1520 - scroll, bottom: 1540 - scroll },
      async () => {},
      (widget) => {
        if (widget === second) scroll = 1520;
      },
      () => {},
    );
    const node = dom.root.children[0]!;
    node.clientHeight = 700;
    layer.layout();
    expect(node.children.map((input) => input.style.display)).toEqual(["none", "none"]);
    layer.focus();
    expect(node.children.map((input) => input.style.display)).toEqual(["none", "block"]);
    expect(node.children[1]!.focused).toBe(true);
    layer.destroy();
  });

  it("tabs to a moved field after scrolling its effective rectangle into view", () => {
    const second: FormWidget = { ...text, object: [30, 0], widget: [30, 0] };
    const state = {
      fields: [
        {
          object: second.widget,
          page: 0,
          removed: false,
          rect: [10, 1520, 110, 1540] as [number, number, number, number],
        },
      ],
    };
    let scroll = 0;
    const layer = new FormLayer(
      dom.root as unknown as HTMLElement,
      { widgets: [text, second] },
      (widget) => {
        const [left, top, right, bottom] = controlRect(widget, false, state)!;
        return { left, right, top: top - scroll, bottom: bottom - scroll };
      },
      async () => {},
      (widget) => {
        scroll = controlRect(widget, false, state)![1];
      },
      () => {},
    );
    const node = dom.root.children[0]!;
    node.clientHeight = 700;
    layer.layout();
    expect(node.children[1]!.style.display).toBe("none");
    node.children[0]!.dispatch("keydown", { key: "Tab", shiftKey: false, preventDefault() {} });
    expect(scroll).toBe(1520);
    expect(node.children[1]!.style.display).toBe("block");
    expect(node.children[1]!.focused).toBe(true);
    layer.destroy();
  });

  it("goes to the next control that is shown, past one that is put away", () => {
    // Mutation: the handler focusing `controls[at + 1]` whatever it shows. A
    // control that is put away takes no keyboard, so the key was taken and
    // the keyboard went nowhere.
    const away = new Set<number>();
    const { layer, inputs, revealed, tab } = form(away);
    expect(inputs.map((input) => input.style.display)).toEqual(["block", "block", "block"]);
    away.add(1);
    layer.layout();
    expect(inputs[1]!.style.display).toBe("none");

    expect(tab(0)).toBe(1);

    expect(inputs.map((input) => input.focused)).toEqual([false, false, true]);
    // Brought into view, and the one put away was not scrolled to.
    expect(revealed).toEqual(["Field 2"]);
    layer.destroy();
  });

  it("leaves the keyboard where it is when no control further on is shown", () => {
    const { layer, inputs, revealed, tab } = form(new Set([1, 2]));
    // Taken, so the web view does not move the keyboard out of the form past
    // controls that are only put away for now.
    expect(tab(0)).toBe(1);
    expect(inputs.map((input) => input.focused)).toEqual([false, false, false]);
    expect(revealed).toEqual([]);
    layer.destroy();
  });

  it("goes back to the control the keyboard is in after looking for one it could not reach", () => {
    const { layer, inputs, revealed, tab } = form(new Set([2]), new Set([1]));
    expect(inputs[1]!.style.display).toBe("none");
    expect(tab(0)).toBe(1);
    expect(inputs.map((input) => input.focused)).toEqual([false, false, false]);
    // Reaching for the second scrolled the page, so the first is shown again.
    expect(revealed).toEqual(["Field 1", "Field 0"]);
    layer.destroy();
  });

  it("passes over a control that is withheld while the file is written", () => {
    const { layer, inputs, tab } = form(new Set());
    (inputs[1] as unknown as { disabled: boolean }).disabled = true;
    expect(tab(0)).toBe(1);
    expect(inputs.map((input) => input.focused)).toEqual([false, false, true]);
    layer.destroy();
  });

  it("leaves the key to the web view from the last control", () => {
    const { layer, inputs, tab } = form(new Set());
    expect(tab(2)).toBe(0);
    expect(tab(0, true)).toBe(0);
    expect(inputs.map((input) => input.focused)).toEqual([false, false, false]);
    layer.destroy();
  });
});
