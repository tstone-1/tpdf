import { describe, expect, it } from "vitest";

import { afterDiskChange } from "./diskwatch";
import app from "../App.svelte?raw";
import { functionIn, missingFrom, withoutComments } from "./sourcetext";
import {
  plainly,
  afterCopy,
  afterExtract,
  afterMerge,
  afterRedaction,
  afterRedactionReopen,
  afterRedactionCopy,
  afterRasterRedaction,
  afterRefusal,
  beforeRedactingInPlace,
  beforeReload,
  reloadAsked,
  refusalOf,
  type Offer,
} from "./recovery";

describe("refusalOf", () => {
  it("reads the message off a refusal object", () => {
    // The whole reason this exists. A command that rejects with an object gets
    // stringified to `[object Object]` by the obvious `String(e)`, and that is
    // what a reader saw the day printing's refusal stopped being a string.
    expect(refusalOf({ message: "report.pdf changed on disk", changed: true }).message).toBe(
      "report.pdf changed on disk",
    );
  });

  it("carries the flag the rules decide from", () => {
    // The message alone is the failure this seam was written for: a refusal
    // that reads correctly and arrives with no buttons is the one a reader
    // cannot act on.
    const failure = refusalOf({ message: "x", changed: true });
    expect(failure.changed).toBe(true);
    expect(afterRefusal(failure).offers).toEqual(["saveCopy", "reload"]);
  });

  it("falls back to the stringified value for a throw that is not a refusal", () => {
    // A panic, a transport failure, a `throw "boom"` in a plugin. There is no
    // object to read and the reader still has to be told something.
    expect(refusalOf("boom").message).toBe("boom");
    expect(refusalOf(new Error("boom")).message).toBe("boom");
    expect(refusalOf(null).message).toBe("null");
  });

  it("offers nothing for a throw that carries no flags", () => {
    // The control for the case above: a message with no flags behind it must
    // not acquire buttons on the way through.
    expect(afterRefusal(refusalOf("boom")).offers).toEqual([]);
  });

  it("takes a flag only where it is a boolean", () => {
    // `undefined` rather than truthy, and the direction is what matters: a
    // `reopen` of `"false"` read as true withholds both offers, leaving a
    // reader with edits, a changed file and nothing to press.
    const failure = refusalOf({ message: "x", changed: true, reopen: "false" });
    expect(failure.reopen).toBeUndefined();
    expect(afterRefusal(failure).offers).toEqual(["saveCopy", "reload"]);
  });

  it("reports an absent flag as absent rather than as false", () => {
    // `RefusalShape` draws that distinction deliberately -- the rules treat
    // the two alike and assert that they do -- so collapsing it here would move
    // a decision out of the place that is tested for it.
    const failure = refusalOf({ message: "x" });
    expect(failure.changed).toBeUndefined();
    expect(failure.reopen).toBeUndefined();
  });
});

describe("afterRefusal", () => {
  it("offers a copy and a reload when the file changed and the document survived", () => {
    // The case the whole thing exists for. The reader's edits are in the
    // journal, the file underneath is a different file, and both moves are
    // real: write the work somewhere, or start again from what is on disk.
    const prompt = afterRefusal({ message: "x changed on disk", changed: true });
    expect(prompt.offers).toEqual(["saveCopy", "reload"]);
  });

  it("puts the copy first, because reload is the one that spends the journal", () => {
    // Order is not cosmetic here: the two buttons sit side by side and one of
    // them destroys work. A test on the set alone would pass with them swapped.
    const prompt = afterRefusal({ message: "x", changed: true });
    expect(prompt.offers[0]).toBe("saveCopy");
  });

  it("offers nothing once the document is closed, because the window reopened it", () => {
    // `reopen` means the journal is spent AND `App.svelte` has already opened
    // the file again. So Reload would reload what is on screen and Save a copy
    // would copy a freshly-opened, unedited document. A button that looks like
    // help and does nothing is worse than no button: a reader presses it and
    // concludes the application is broken.
    const prompt = afterRefusal({ message: "x", changed: true, reopen: true });
    expect(prompt.offers).toEqual([]);
  });

  it("offers nothing for a refusal that is not about the file changing", () => {
    // The control, and the one that matters most. "A document must keep at
    // least one page" is fixed by putting a page back; a Reload button beside
    // it offers to discard the reader's work in exchange for nothing.
    const prompt = afterRefusal({
      message: "a document must keep at least one page",
    });
    expect(prompt.offers).toEqual([]);
  });

  it("offers nothing when the flag is absent rather than false", () => {
    // A backend that stops sending the field must not silently start offering
    // reloads. `undefined` and `false` have to mean the same thing here.
    const prompt = afterRefusal({ message: "x", reopen: true });
    expect(prompt.offers).toEqual([]);
  });

  it("offers both to a refusal that carries no reopen at all", () => {
    // The shape a print refusal arrives in: a message and `changed`, and no
    // `reopen` field of any kind, because nothing on that path closes the
    // document. The rule reads the flags rather than which command called it,
    // so this is the same case as a save's -- pinned because the alternative
    // reading, that a missing `reopen` is an unknown state worth withholding
    // buttons for, is the one that strands the reader.
    const prompt = afterRefusal({ message: "report.pdf changed on disk", changed: true });
    expect(prompt.offers).toEqual(["saveCopy", "reload"]);
  });

  it("offers nothing to a refusal that is not about the file, reopen or not", () => {
    // A print refused because the job would not read back, or because the
    // document is encrypted. Nothing about the file on disk has changed, so
    // Reload would discard the reader's work to fetch the same document again.
    expect(
      afterRefusal({ message: "the print job could not be read back", changed: false }).offers,
    ).toEqual([]);
  });

  it("passes the message through untouched", () => {
    // The window shows what the backend said. Rewording it here would put a
    // second author on a sentence `save.rs` is careful about.
    const message =
      "report.pdf changed on disk since you opened it --- its length went from 4 to 5";
    expect(afterRefusal({ message, changed: true }).message).toBe(message);
  });
});

describe("beforeReload", () => {
  it("says nothing on an unedited document", () => {
    // Reload is also what someone reaches for when they know they changed the
    // file. Confirming a reload that costs nothing trains people to click past
    // the one that costs something.
    expect(beforeReload(false)).toBeNull();
  });

  it("warns before discarding unsaved edits, and offers the copy first", () => {
    const prompt = beforeReload(true);
    expect(prompt).not.toBeNull();
    expect(prompt?.offers).toEqual(["saveCopy", "reload"]);
  });

  it("says what is lost rather than asking whether to continue", () => {
    // "Are you sure?" is a question a reader cannot answer without knowing what
    // it costs. The sentence has to name the thing.
    const prompt = beforeReload(true);
    expect(prompt?.message).toContain("discards");
    expect(prompt?.message).toContain("not saved");
  });
});

describe("beforeRedactingInPlace", () => {
  it("always warns, where a reload only warns when there is work to lose", () => {
    // There is no unedited case. The file the reader opened is about to stop
    // holding the words they marked whatever else is true of it, so a rule with
    // a quiet branch would have one that is wrong.
    expect(beforeRedactingInPlace("report.pdf").offers).toEqual(["saveCopy", "redact"]);
  });

  it("names the file, so a reader with two windows open knows which", () => {
    expect(beforeRedactingInPlace("report.pdf").message).toContain("report.pdf");
  });

  it("says what it costs rather than asking whether to continue", () => {
    // `beforeReload`'s rule, and it matters more here: the cost is the document
    // rather than the unsaved work, and "no original left" is the half a reader
    // is most likely to assume is untrue.
    const prompt = beforeRedactingInPlace("report.pdf");
    expect(prompt.message).toContain("no undo");
    expect(prompt.message).toContain("no original left");
  });

  it("offers the copy first, which is the only way left to keep one", () => {
    // Order, not membership: the working document is still unredacted while
    // this is on screen, so Save a copy is a real escape and not a courtesy.
    // The check above asserts the pair; this one is about which leads, and it
    // would pass on the reversed list if it read `toContain`.
    expect(beforeRedactingInPlace("report.pdf").offers[0]).toBe("saveCopy");
  });
});

describe("the offers these rules can return", () => {
  it("is the set App.svelte draws a button for", () => {
    // **The one check standing between a new `Offer` and a prompt with a dead
    // button.** Nothing renders `App.svelte`, so the `{#each offers}` block is
    // reachable from no unit test; what is reachable is every rule that decides
    // what goes in it, and the block's text. A variant returned by a rule and
    // given no arm turns this red, and the message says where the arm goes.
    //
    // The arms are read off the component with its comments taken out
    // (`sourcetext.ts`), and no longer written out here: a list kept in this
    // file agreed with itself whatever the markup said, so an arm taken out of
    // the component, or left behind in a comment, was found by nothing. What
    // text can say is that an arm and its button are there. That the button
    // does what the offer promises is not something it can.
    const code = withoutComments(app);
    const from = code.indexOf("{#each offers as offer (offer)}");
    expect(from, "the block that draws the offers moved or was renamed").toBeGreaterThanOrEqual(0);
    expect(
      code.indexOf("{#each offers as offer (offer)}", from + 1),
      "there are two such blocks",
    ).toBe(-1);
    const block = code.slice(from, code.indexOf("{/each}", from));
    const drawn = new Set<string>(
      [...block.matchAll(/offer === "(\w+)"/g)]
        .map((arm) => arm[1] ?? "")
        .filter((offer) => block.includes(`data-testid="offer-${offer}"`)),
    );
    const diskChange = afterDiskChange("ask", false, "a.pdf");
    const everything: Offer[] = [
      ...(diskChange && diskChange !== "reload" ? diskChange.offers : []),
      ...afterRefusal({ message: "x", changed: true }).offers,
      ...afterRefusal({ message: "x", changed: true, reopen: true }).offers,
      ...afterRefusal({ message: "x" }).offers,
      ...(beforeReload(true)?.offers ?? []),
      ...beforeRedactingInPlace("report.pdf").offers,
      ...afterRedactionCopy({
        regions: 1,
        shows: 0,
        verified: false,
        changed: false,
        why: ["synthetic unsupported graphic"],
      }).offers,
    ];
    // A rule that stopped offering anything would satisfy the loop below by
    // having nothing to check, which is the emptiness control every sweep here
    // is required to carry.
    expect(everything.length).toBeGreaterThan(0);
    for (const offer of everything) {
      expect(
        drawn.has(offer),
        `${offer} is offered by a rule and App.svelte has no arm for it`,
      ).toBe(true);
    }
  });
});

describe("reporting an in-place redaction after reopening", () => {
  for (const verified of [false, true]) {
    it.each([null, "Cannot reopen the file"])(
      "preserves the verdict with reopen result %s, verified " + verified,
      async (problem) => {
        const applied = {
          regions: 1,
          shows: 0,
          verified,
          changed: false,
          why: verified ? [] : ["unsupported graphic"],
        };
        const verdict = afterRedactionCopy(applied);
        const report = await afterRedactionReopen(
          verdict.message,
          verdict.success,
          async () => problem,
        );
        expect(report.message.split("\n")).toEqual([
          ...verdict.message.split("\n"),
          ...(problem ? [problem] : []),
        ]);
        expect(report.success).toBe(verified && !problem);
        if (!verified) expect(report.message).toContain("unsupported graphic");
      },
    );
  }
  it("attaches a successful verdict only to the matching opened snapshot", async () => {
    const check = (matches: () => Promise<boolean>) =>
      afterRedactionReopen("Verified output", true, async () => null, matches);
    expect(await check(async () => true)).toEqual({ message: "Verified output", success: true });
    for (const matches of [
      async () => false,
      async () => {
        throw Error("closed");
      },
    ]) {
      const report = await check(matches);
      expect(report.success).toBe(false);
      expect(report.message).toContain("Treat this revision as unverified");
      expect(report.message).not.toContain("Verified output");
    }
  });
  it("checks a replacement even when opening it also produced a warning", async () => {
    const check = (same: boolean | null) =>
      afterRedactionReopen(
        "Verified output",
        true,
        async () => "Open diagnostic",
        async () => same,
      );
    const replaced = await check(false);
    expect(replaced.message).toContain("Open diagnostic");
    expect(replaced.message).not.toContain("Verified output");
    expect(replaced.success).toBe(false);
    expect(await check(null)).toEqual({
      message: "Verified output\nOpen diagnostic",
      success: false,
    });
  });
  it("also retains the verdict if the reopen promise rejects", async () => {
    const report = await afterRedactionReopen("Unverified", false, async () => {
      throw new Error("unavailable");
    });
    expect(report).toEqual({ message: "Unverified\nunavailable", success: false });
  });
});

describe("afterRedactionCopy", () => {
  it("offers an image-only retry only when verification failed on an unchanged source", () => {
    for (const verified of [false, true]) {
      for (const changed of [false, true]) {
        const applied = { regions: 1, shows: 0, verified, changed, why: ["synthetic graphic"] };
        const prompt = afterRedactionCopy(applied);
        expect(prompt.offers).toEqual(!verified && !changed ? ["rasterCopy"] : []);
        expect(prompt.message).toBe(afterRedaction(applied));
        expect(prompt.success).toBe(verified && !changed);
      }
    }
  });
});

describe("afterMerge", () => {
  it("says how many documents went in and how many pages came out", () => {
    // The counts are the whole point: a reader who picked three files cannot
    // tell from the destination that all three were read.
    const said = afterMerge({ changed: false, pages: 47, files: 3 });
    expect(said).toContain("3 other documents");
    expect(said).toContain("47 pages");
  });

  it("says it in the singular for one document and one page", () => {
    // Not decoration. "1 other documents" is the shape a reader reads as a
    // defect in everything else on screen.
    const said = afterMerge({ changed: false, pages: 1, files: 1 });
    expect(said).toContain("1 other document ");
    expect(said).toContain("1 page ");
    expect(said).not.toContain("documents");
    expect(said).not.toContain("pages");
  });

  it("is never silent, unlike a copy", () => {
    // The deliberate asymmetry with `afterCopy`, pinned so that making the two
    // consistent later is a decision rather than a tidy-up.
    expect(afterMerge({ pages: 2, files: 1 })).not.toBe("");
    expect(afterCopy({ changed: false })).toBeNull();
  });

  it("adds the changed-source warning without dropping the counts", () => {
    // Both facts are true and the reader needs both. An early return for the
    // changed case would keep the sentence and lose the evidence.
    const said = afterMerge({ changed: true, pages: 9, files: 2 });
    expect(said).toContain("9 pages");
    expect(said).toContain("changed on disk");
  });
});

describe("afterCopy", () => {
  it("says nothing about an ordinary copy", () => {
    // Success is silent everywhere else in the copy path, and a banner over the
    // page a reader is looking at is not an acknowledgement.
    expect(afterCopy({ changed: false })).toBeNull();
    expect(afterCopy({})).toBeNull();
  });

  it("says the copy came from a newer file, and does not call it an error", () => {
    // The file is written and is the best tpdf can produce. What the reader
    // must not have to discover is which document it was built from.
    const said = afterCopy({ changed: true });
    expect(said).not.toBeNull();
    expect(said).toContain("changed on disk");
    expect(said).toContain("written");
  });
});

describe("afterExtract", () => {
  it("names how many pages went into which file", () => {
    // A copy is the whole document and stays silent; an extract is the pages
    // typed, which the folder cannot show (`afterExtract`).
    expect(afterExtract({}, "/tmp/Q4\\final.pdf", 1)).toBe("Wrote 1 page to Q4\\final.pdf.");
    expect(afterExtract({ changed: false }, "/tmp/report 3-4.pdf", 2)).toBe(
      "Wrote 2 pages to report 3-4.pdf.",
    );
    expect(afterExtract({}, "C:\\Users\\me\\one.pdf", 1)).toBe("Wrote 1 page to one.pdf.");
    expect(afterCopy({ changed: false })).toBeNull();
  });

  it("keeps the count when the source had changed", () => {
    const said = afterExtract({ changed: true }, "/tmp/x.pdf", 3);
    expect(said).toContain("Wrote 3 pages to x.pdf.");
    expect(said).toContain("changed on disk");
  });
});

describe("what to say after a redaction", () => {
  const clean = { regions: 2, shows: 3, verified: true, why: [] };

  it("always says something, unlike a copy", () => {
    // The asymmetry with `afterCopy`, pinned so that making the two agree is a
    // decision somebody has to take rather than a tidy-up. A copy that worked
    // is silent because the file appearing is the acknowledgement; a redaction
    // has destroyed content on the strength of a claim, and the claim is what
    // the reader needs to see.
    expect(afterCopy({ changed: false })).toBeNull();
    expect(afterRedaction(clean)).not.toBe("");
  });

  it("says the file was read back and the words are not in it", () => {
    expect(afterRedaction(clean)).toBe(
      "Redacted 2 regions, 3 removals. tpdf read the file back and none of the " +
        "removed words are in it.",
    );
  });

  it("counts one region and one removal without saying regions", () => {
    expect(afterRedaction({ ...clean, regions: 1, shows: 1 })).toContain("1 region, 1 removal.");
  });

  it("names every reason it could not prove the file clean", () => {
    // Never a bare success is half of `docs/PLAN.md` §6 step 4; this is the
    // other half, and the sentence has to carry what the reader does next.
    const said = afterRedaction({
      regions: 1,
      shows: 1,
      verified: false,
      why: ["page 3: object 0 is of kind image", "a stream would not decode"],
    });
    expect(said.startsWith("Redaction not verified")).toBe(true);
    expect(said).toContain("could not prove the file is clean");
    expect(said).toContain("Checks before adding the fill");
    expect(said).toContain("page 3: object 0 is of kind image");
    expect(said).toContain("a stream would not decode");
    expect(said).toContain("Treat it as unredacted");
  });

  it("adds the changed-source note without dropping the verdict", () => {
    // Two facts, and neither replaces the other: what was written, and which
    // document it was built from.
    const said = afterRedaction({ ...clean, changed: true });
    expect(said).toContain("read the file back");
    expect(said).toContain("changed on disk");
  });
});

describe("what to say after an image-only redaction", () => {
  it("names the masked regions and keeps the original out of the claim", () => {
    expect(
      afterRasterRedaction(
        {
          regions: 2,
          verified: true,
          why: [],
        },
        "report redacted image-only.pdf",
      ),
    ).toEqual({
      message:
        "Saved report redacted image-only.pdf. Created an image-only PDF with 2 masked " +
        "regions. The original is unchanged.",
      success: true,
    });
  });

  it("says a code that still holds the name, and is not a success", () => {
    const made = afterRasterRedaction(
      {
        regions: 1,
        verified: false,
        why: ["the QR code on page 1 still holds 4711-0815"],
        notes: [],
      },
      "a.pdf",
    );
    expect(made.success).toBe(false);
    expect(made.message).toContain("Saved a.pdf.");
    expect(made.message).toContain("not verified");
    expect(made.message).toContain("the QR code on page 1 still holds 4711-0815");
    expect(made.message).toContain("Treat it as unredacted");
  });

  it("says what qualifies a clean verdict beside it", () => {
    const made = afterRasterRedaction(
      {
        regions: 1,
        verified: true,
        why: [],
        notes: ["1 code was read"],
      },
      "a.pdf",
    );
    expect(made.message).toContain("Note: 1 code was read.");
    expect(made.success).toBe(false);
  });
});

describe("reloadAsked", () => {
  it("settles drafts before it reads dirty, so a draft the settle commits gets the prompt", async () => {
    let dirty = false;
    const prompt = await reloadAsked({
      settle: async () => {
        dirty = true;
      },
      dirty: () => dirty,
    });
    expect(prompt?.offers).toEqual(["saveCopy", "reload"]);
  });

  it("reloads without a word when nothing is at stake once the drafts are settled", async () => {
    expect(await reloadAsked({ settle: async () => {}, dirty: () => false })).toBeNull();
  });

  it("treats a draft that cannot be committed as work at stake", async () => {
    const prompt = await reloadAsked({
      settle: async () => {
        throw new Error("no such field");
      },
      dirty: () => false,
    });
    expect(prompt).not.toBeNull();
  });
});

describe("a failure as a reader is shown it", () => {
  it("drops the operating system's number and begins with a capital", () => {
    expect(plainly('could not open "/a/b.pdf": No such file or directory (os error 2)')).toBe(
      'Could not open "/a/b.pdf": No such file or directory',
    );
  });

  it("leaves a sentence written for a reader as it is", () => {
    const said = "Saved a.pdf. Text was added to 1 of 1 page (40 words).";
    expect(plainly(said)).toBe(said);
  });

  it("does not raise the first letter of a file's name", () => {
    expect(plainly("a.pdf could not be read (os error 5)")).toBe("a.pdf could not be read");
    expect(plainly("report was not saved")).toBe("report was not saved");
  });

  it("is what the window shows, wherever the message was set", () => {
    // Applied where a message is drawn and not where one is set. It was put
    // in `say` first, and a picture of the window still showed `(os error 2)`:
    // a failed open sets the message by another road. Held as text, because
    // no test builds the component.
    const markup = withoutComments(app);
    expect(markup.split('<p class="error">{plainly(error)}</p>').length - 1).toBe(1);
    // Once more as it came, under "Technical details", which is where a
    // number to look up belongs.
    expect(markup.split("{error}</p>").length - 1).toBe(1);
    expect(
      missingFrom(app, [
        '<summary>{TEXT().technicalDetails}</summary><p class="error">{error}</p>',
      ]),
    ).toEqual([]);
  });
});

// What arrives on its own (`unasked.ts`) and what was typed in a box and
// refused (`edithold.ts`) are both said in the message bar this suite reads,
// so their wiring is held here. Rows: `f10_app_wiring.py`.
describe("App.svelte sends what arrives on its own through `whereUnasked`", () => {
  it("decides from the message on screen", () => {
    expect(
      missingFrom(functionIn(app, "function sayUnasked("), [
        'if (whereUnasked(error) === "message") say(text);',
        "else tell(spoken(text));",
      ]),
    ).toEqual([]);
  });

  it("says the links notice, a form that would not read and a shortened file through it", () => {
    const links = functionIn(app, "function readLinks(");
    expect(missingFrom(links, ["if (said) sayUnasked(said);"])).toEqual([]);
    expect(links).not.toMatch(/\bsay\(/);
    const form = functionIn(app, "function readForm(");
    expect(missingFrom(form, ["if (viewer === mounted) sayUnasked(String(error));"])).toEqual([]);
    expect(form).not.toMatch(/\bsay\(/);
    expect(missingFrom(app, ["onGone: (message) => { sayUnasked(message); },"])).toEqual([]);
  });

  it("holds the disk watch's prompt and its unasked reload back while a message is on screen", () => {
    expect(
      missingFrom(app, [
        "const current = () => doc === openDoc && !opening && !documentBusy && promptUnaskedNow(error);",
      ]),
    ).toEqual([]);
  });

  it("says the tabs a launch could not open through it", () => {
    expect(
      missingFrom(app, [
        "const said = afterLaunch(unopened, basename); if (said) sayUnasked(said);",
      ]),
    ).toEqual([]);
  });
});

describe("App.svelte sends the edits that lost something when refused through `ranOr`", () => {
  it("says what a note, a comment rewritten or a reply would have added", () => {
    expect(
      missingFrom(functionIn(app, "async function typedEdit("), [
        // Up to the last argument: a formatter may put a comma after it.
        "const state = await ranOr((edit) => applyEdit(edit, view), write, () => { asDocument(view, () => say(typedNotTaken(words))); }",
      ]),
    ).toEqual([]);
    expect(
      missingFrom(app, [
        "if (!isSaved(mark)) return typedEdit((e) => e.renote(mark, commentBody(note, styles)), note);",
        "return to ? typedEdit((e) => e.refield([to]), note) : undefined;",
        "return to ? typedEdit((e) => e.rewrite(to.object, to.page, commentBody(body, styles)), body) : typedNotTaken(body);",
      ]),
    ).toEqual([]);
    // A regular expression for the reply, since a formatter may put a comma
    // after `body`, its last argument.
    expect(withoutComments(app)).toMatch(
      /return to\s*\? typedEdit\(\s*\(e\) => e\.reply\(to\.page, to\.object, comment\.rect, commentBody\(body, styles\)\),\s*body,?\s*\)\s*: typedNotTaken\(body\);/,
    );
  });

  it("releases an insert's file when its edit never ran", () => {
    expect(
      missingFrom(functionIn(app, "async function insertChosenPages("), [
        "await ranOr(applyEdit, (e) => {",
        // The closing parenthesis left out: a formatter may put a comma before it.
        "}, release",
      ]),
    ).toEqual([]);
  });
});
