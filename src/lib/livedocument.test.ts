import { describe, expect, it } from "vitest";
import { Stage, blankLive, capture, install, scoped, type Slots } from "./livedocument";
import { functionIn, missingFrom } from "./sourcetext";
import { onDiskChange } from "./diskwatch";
import app from "../App.svelte?raw";

interface Toy {
  id: number;
  name: string;
  words: string[];
}

/** Three variables and the slots over them, as `App.svelte` has them. */
function variables() {
  let id = -1;
  let name = "";
  let words: string[] = [];
  const slots: Slots<Toy> = {
    id: {
      get: () => id,
      set: (value) => {
        id = value;
      },
    },
    name: {
      get: () => name,
      set: (value) => {
        name = value;
      },
    },
    words: {
      get: () => words,
      set: (value) => {
        words = value;
      },
    },
  };
  const blank = (): Toy => ({ id: -1, name: "", words: [] });
  const stage = new Stage(slots, blank, () => id);
  return {
    slots,
    stage,
    now: (): Toy => ({ id, name, words }),
    open: (to: number, as: string) => {
      id = to;
      name = as;
      words = [as];
    },
    rename: (as: string) => {
      name = as;
    },
    close: () => {
      id = -1;
    },
  };
}

describe("capture and install", () => {
  it("move every field, and the same objects rather than copies", () => {
    const v = variables();
    v.open(4, "four");
    const record = capture(v.slots);
    expect(record).toEqual({ id: 4, name: "four", words: ["four"] });
    expect(record.words).toBe(v.now().words);

    install(v.slots, { id: 9, name: "nine", words: [] });
    expect(v.now()).toEqual({ id: 9, name: "nine", words: [] });
    // The record taken earlier is not reached by the install.
    expect(record).toEqual({ id: 4, name: "four", words: ["four"] });
  });
});

describe("the stage", () => {
  it("holds nothing before a document is opened", () => {
    const v = variables();
    expect(v.stage.focused).toBe(-1);
    expect(v.stage.holds(-1)).toBe(false);
    expect(v.stage.parked).toEqual([]);
    // No document is not the one in the variables, though both are -1.
    let ran = false;
    expect(
      v.stage.within(-1, () => {
        ran = true;
      }),
    ).toEqual({ ran: false });
    expect(ran).toBe(false);
    // Parking nothing parks nothing.
    v.stage.park();
    expect(v.stage.parked).toEqual([]);
  });

  it("parks the focused document and leaves the variables blank", () => {
    const v = variables();
    v.open(1, "one");
    v.stage.park();
    expect(v.now()).toEqual({ id: -1, name: "", words: [] });
    expect(v.stage.parked).toEqual([1]);
    expect(v.stage.holds(1)).toBe(true);
  });

  it("swaps two documents and keeps what each one held", () => {
    const v = variables();
    v.open(1, "one");
    v.stage.park();
    v.open(2, "two");

    expect(v.stage.focus(1)).toBe(true);
    expect(v.now()).toEqual({ id: 1, name: "one", words: ["one"] });
    expect(v.stage.parked).toEqual([2]);

    v.rename("one, edited");
    expect(v.stage.focus(2)).toBe(true);
    expect(v.now()).toEqual({ id: 2, name: "two", words: ["two"] });
    expect(v.stage.focus(1)).toBe(true);
    expect(v.now().name).toBe("one, edited");
  });

  it("refuses to focus a document that is not parked, and moves nothing", () => {
    const v = variables();
    v.open(1, "one");
    expect(v.stage.focus(7)).toBe(false);
    // The focused document is not parked by asking for itself either.
    expect(v.stage.focus(1)).toBe(false);
    expect(v.now().id).toBe(1);
    expect(v.stage.parked).toEqual([]);
  });

  it("clears the variables without touching a parked document", () => {
    const v = variables();
    v.open(1, "one");
    v.stage.park();
    v.open(2, "two");
    v.stage.clear();
    expect(v.now()).toEqual({ id: -1, name: "", words: [] });
    expect(v.stage.holds(2)).toBe(false);
    expect(v.stage.holds(1)).toBe(true);
  });

  it("hands a parked record over once", () => {
    const v = variables();
    v.open(1, "one");
    v.stage.park();
    expect(v.stage.take(1)).toEqual({ id: 1, name: "one", words: ["one"] });
    expect(v.stage.take(1)).toBeUndefined();
    expect(v.stage.holds(1)).toBe(false);
  });
});

describe("work done within a document", () => {
  it("runs directly for the focused document", () => {
    const v = variables();
    v.open(1, "one");
    const result = v.stage.within(1, () => {
      v.rename("renamed");
      return v.now().id;
    });
    expect(result).toEqual({ ran: true, value: 1 });
    expect(v.now().name).toBe("renamed");
  });

  it("lends the variables to a parked document and keeps what the work wrote", () => {
    const v = variables();
    v.open(1, "one");
    v.stage.park();
    v.open(2, "two");

    let seen = -1;
    const result = v.stage.within(1, () => {
      seen = v.now().id;
      v.rename("one, late reply");
    });
    expect(result.ran).toBe(true);
    expect(seen).toBe(1);
    // The focused document is back and was not written to.
    expect(v.now()).toEqual({ id: 2, name: "two", words: ["two"] });
    v.stage.focus(1);
    expect(v.now().name).toBe("one, late reply");
  });

  it("does not run for a document that is not mounted", () => {
    const v = variables();
    v.open(2, "two");
    let ran = false;
    expect(
      v.stage.within(5, () => {
        ran = true;
      }),
    ).toEqual({ ran: false });
    expect(
      v.stage.within(-1, () => {
        ran = true;
      }),
    ).toEqual({ ran: false });
    expect(ran).toBe(false);
    expect(v.now().id).toBe(2);
  });

  it("puts the focused document back when the work throws", () => {
    const v = variables();
    v.open(1, "one");
    v.stage.park();
    v.open(2, "two");
    expect(() =>
      v.stage.within(1, () => {
        v.rename("half done");
        throw new Error("no");
      }),
    ).toThrow("no");
    expect(v.now()).toEqual({ id: 2, name: "two", words: ["two"] });
    v.stage.focus(1);
    expect(v.now().name).toBe("half done");
  });

  it("says the variables are lent only while a parked document has them", () => {
    const v = variables();
    v.open(1, "one");
    v.stage.park();
    v.open(2, "two");
    const seen: boolean[] = [v.stage.lent];
    v.stage.within(2, () => seen.push(v.stage.lent));
    v.stage.within(1, () => {
      seen.push(v.stage.lent);
      v.stage.within(1, () => seen.push(v.stage.lent));
    });
    expect(() =>
      v.stage.within(1, () => {
        throw new Error("no");
      }),
    ).toThrow();
    seen.push(v.stage.lent);
    expect(seen).toEqual([false, false, true, true, false]);
  });

  it("drops the record of a document the work ended", () => {
    const v = variables();
    v.open(1, "one");
    v.stage.park();
    v.open(2, "two");
    v.stage.within(1, () => v.close());
    expect(v.stage.holds(1)).toBe(false);
    expect(v.now().id).toBe(2);
  });

  it("nests, each level returning the variables to the one outside it", () => {
    const v = variables();
    v.open(1, "one");
    v.stage.park();
    v.open(2, "two");
    v.stage.park();
    v.open(3, "three");
    const seen: number[] = [];
    v.stage.within(1, () => {
      seen.push(v.now().id);
      v.stage.within(2, () => seen.push(v.now().id));
      seen.push(v.now().id);
    });
    expect(seen).toEqual([1, 2, 1]);
    expect(v.now().id).toBe(3);
    expect(v.stage.parked.sort()).toEqual([1, 2]);
  });

  it("runs work for the focused document asked for inside a lend to the other one, and both records come back", () => {
    const v = variables();
    v.open(1, "one");
    v.stage.park();
    v.open(2, "two");

    const seen: number[] = [];
    const lent: boolean[] = [];
    const held: boolean[] = [];
    let inner: { ran: boolean } = { ran: false };
    v.stage.within(1, () => {
      v.rename("one, scrolled");
      lent.push(v.stage.lent);
      held.push(v.stage.holds(2));
      // The other side's frame makes the focused viewer follow, and that
      // viewer reports its page from in here.
      inner = v.stage.within(2, () => {
        seen.push(v.now().id);
        lent.push(v.stage.lent);
        v.rename("two, followed");
        // And back out to the document whose frame this is, which is not the
        // record parked before the frame began.
        v.stage.within(1, () => {
          seen.push(v.now().id);
          v.rename(`${v.now().name}, twice`);
        });
      });
      seen.push(v.now().id);
      lent.push(v.stage.lent);
    });

    expect(inner.ran).toBe(true);
    expect(seen).toEqual([2, 1, 1]);
    expect(lent).toEqual([true, false, true]);
    expect(held).toEqual([true]);
    expect(v.stage.lent).toBe(false);
    expect(v.now()).toEqual({ id: 2, name: "two, followed", words: ["two"] });
    expect(v.stage.parked).toEqual([1]);
    v.stage.focus(1);
    expect(v.now()).toEqual({ id: 1, name: "one, scrolled, twice", words: ["one"] });
  });

  it("leaves the variables blank when work inside a lend ends the focused document", () => {
    const v = variables();
    v.open(1, "one");
    v.stage.park();
    v.open(2, "two");
    v.stage.within(1, () => {
      v.stage.within(2, () => v.close());
    });
    expect(v.now().id).toBe(-1);
    expect(v.stage.holds(2)).toBe(false);
    expect(v.stage.parked).toEqual([1]);
  });
});

describe("reloading one model in a split window", () => {
  it.each([false, true])(
    "settles a parked invalid draft only for a shared model (shared=%s)",
    async (shared) => {
      const v = variables();
      const left = {},
        right = shared ? left : {};
      v.open(1, "left");
      v.stage.park();
      v.open(2, "right");
      const model = () => (v.now().id === 1 ? left : right);
      const settled: number[] = [];
      const outcome: string[] = [];
      await onDiskChange({
        mode: () => "reload",
        name: () => "right.pdf",
        settle: () =>
          v.stage.settleDrafts(right, model, async () => {
            settled.push(v.now().id);
            if (v.now().id === 1) throw new Error("invalid left draft");
          }),
        dirty: () => false,
        current: () => true,
        reload: () => outcome.push("reloaded"),
        say: (prompt) => outcome.push(...prompt.offers),
      });
      expect(settled).toEqual(shared ? [2, 1] : [2]);
      expect(outcome).toEqual(shared ? ["saveCopy", "reload"] : ["reloaded"]);
      expect(v.stage.focused).toBe(2);
    },
  );
});

describe("work done as every mounted document", () => {
  it("runs once for the focused document and once for each parked one, and keeps what it wrote", () => {
    const v = variables();
    v.open(1, "one");
    v.stage.park();
    v.open(2, "two");
    const seen: number[] = [];
    v.stage.each(() => {
      seen.push(v.now().id);
      v.rename(`${v.now().name}, dark`);
    });
    // The reader's own document first: it is the one they are looking at.
    expect(seen).toEqual([2, 1]);
    expect(v.now()).toEqual({ id: 2, name: "two, dark", words: ["two"] });
    v.stage.focus(1);
    expect(v.now()).toEqual({ id: 1, name: "one, dark", words: ["one"] });
  });

  it("runs for nothing when no document is in the variables", () => {
    const v = variables();
    let ran = 0;
    v.stage.each(() => {
      ran++;
    });
    expect(ran).toBe(0);
  });
});

describe("a blank live document", () => {
  it("names no document", () => {
    const blank = blankLive();
    expect(blank.openDoc).toBe(-1);
    expect(blank.viewer).toBeNull();
    expect(blank.edits).toBeNull();
    expect(blank.title).toBe("");
    expect(blank.findTimer).toBe(0);
  });

  it("shares no collection with the one before it", () => {
    const first = blankLive();
    const second = blankLive();
    first.covered.note(1, "words");
    first.commentWords.asked.add(1);
    first.commentWords.words.set(1, "words");
    first.commentWords.filling = true;
    first.redactionWords.words.set(1, "words");
    first.redactionWords.plans.set(1, {} as never);
    first.redactionWords.filling = true;
    first.offers.push({} as never);
    first.formNames.push("name");
    expect(second.covered.size).toBe(0);
    expect(second.commentWords.asked.size).toBe(0);
    expect(second.commentWords.words.size).toBe(0);
    expect(second.commentWords.filling).toBe(false);
    expect(second.redactionWords.words.size).toBe(0);
    expect(second.redactionWords.plans.size).toBe(0);
    expect(second.redactionWords.filling).toBe(false);
    expect(second.offers).toEqual([]);
    expect(second.formNames).toEqual([]);
    expect(second.importedLinks).not.toBe(first.importedLinks);
    expect(second.degradedGate).not.toBe(first.degradedGate);
  });
});

describe("a walk's state in the window", () => {
  it("is one slot per walk, so a change of side takes its set, its answers and its flag together", () => {
    // `Slots<LiveDocument>` makes the window name a variable for every field,
    // so what the walks keep moves between sides as the fields it is. A walk's
    // flag left in a variable of its own stayed with the window when the walk
    // went with its document, and the other side's walk then stood down.
    const fields = Object.keys(blankLive());
    for (const gone of ["wordsAsked", "redactionPlans", "fillingWords", "fillingRedactionWords"]) {
      expect(fields).not.toContain(gone);
    }
    expect(
      missingFrom(app, [
        // Each slot up to the brace that closes it, before which a formatter may put a comma.
        "covered: { get: () => covered, set: (value) => { covered = value; }",
        "commentWords: { get: () => commentWords, set: (value) => { commentWords = value; }",
        "redactionWords: { get: () => redactionWords, set: (value) => { redactionWords = value; }",
      ]),
    ).toEqual([]);
  });

  it("is held by each walk for its length, not read from the variables again after a wait", () => {
    expect(
      missingFrom(functionIn(app, "async function fillCommentWords("), [
        "const id = openView, reader = viewer, walk = commentWords;",
        "await walk.fill({",
      ]),
    ).toEqual([]);
    expect(
      missingFrom(functionIn(app, "async function fillRedactionWords("), [
        "const id = openView, reader = viewer, panel = sidebar, walk = redactionWords;",
        "await walk.fill({",
      ]),
    ).toEqual([]);
  });
});

describe("scoped callbacks", () => {
  const through =
    (log: string[]) =>
    <R>(work: () => R): R | undefined => {
      log.push("in");
      try {
        return work();
      } finally {
        log.push("out");
      }
    };

  it("run every function through the runner, nested groups included", () => {
    const log: string[] = [];
    const options = scoped(
      {
        count: 3,
        onStatus: (next: string) => {
          log.push(`status ${next}`);
        },
        marks: {
          onPick: (id: number) => {
            log.push(`pick ${id}`);
            return id * 2;
          },
        },
      },
      through(log),
    );
    options.onStatus("ready");
    expect(options.marks.onPick(4)).toBe(8);
    expect(options.count).toBe(3);
    expect(log).toEqual(["in", "status ready", "out", "in", "pick 4", "out"]);
  });

  it("do not run for a document the runner refuses", () => {
    let ran = false;
    const options = scoped(
      {
        onGone: () => {
          ran = true;
          return 1;
        },
      },
      () => undefined,
    );
    expect(options.onGone()).toBeUndefined();
    expect(ran).toBe(false);
  });

  it("hand arrays, class instances and null through untouched", () => {
    const pages = [{ width_pt: 1 }];
    const when = new Date(0);
    const map = new Map([[1, () => 1]]);
    const options = scoped({ pages, when, map, nothing: null, text: "x" }, through([]));
    expect(options.pages).toBe(pages);
    expect(options.when).toBe(when);
    expect(options.map).toBe(map);
    expect(options.nothing).toBeNull();
    expect(options.text).toBe("x");
  });

  it("leave the object they were given as it was", () => {
    const onPick = () => 1;
    const given = { group: { onPick } };
    const options = scoped(given, through([]));
    expect(given.group.onPick).toBe(onPick);
    expect(options.group).not.toBe(given.group);
  });
});

describe("the window's settings in App.svelte", () => {
  // Read as text with the comments taken out, because `App.svelte` is the join
  // and nothing imports it. That sees that a line is there and not whether it
  // runs (`sourcetext.ts`): whether both viewers change is the window checks'.
  it("sets the page colours and the nib on every mounted viewer", () => {
    expect(
      missingFrom(functionIn(app, "function toggleInvert() {"), [
        "stage.each(() => viewer?.setInverted(invertPages));",
      ]),
    ).toEqual([]);
    expect(
      missingFrom(functionIn(app, "function chooseNib(id: string): void {"), [
        "stage.each(() => viewer?.setNib(chosen.pt));",
      ]),
    ).toEqual([]);
  });
});

describe("the place a tab keeps, in App.svelte", () => {
  // A tab brought forward gets a new viewer and this place restored into it,
  // so a field left out here is a part of the view that resets on every switch.
  it("records the sideways pan with the page and the offset down it", () => {
    expect(
      missingFrom(functionIn(app, "function currentPlace(inFile = true): Place | null {"), [
        "top_pt: where.top,",
        "left_pt: viewer.panPt,",
      ]),
    ).toEqual([]);
  });
});
