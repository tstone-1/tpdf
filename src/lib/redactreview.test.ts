import { describe, expect, it } from "vitest";
import { messageLines } from "./messagelines";
import { afterRasterRedaction, afterRedaction, afterRedactionCopy } from "./recovery";
import { reviewGroups, reviewLines, saidReasons } from "./redactreview";

const why = [
  "page 1: object 7 is an image",
  "Smith is still in the file, on page 4",
  "the file is encrypted",
  'page 2 has a QR code that still carries "Smith", which the redaction removed; redact the code too',
];
const kinds = ["pictures", "found", "unchecked", "found"];

describe("reviewGroups", () => {
  it("groups the reasons by kind, what the reader can fix first, in arrival order within a kind", () => {
    expect(reviewGroups(why, kinds)).toEqual([
      { kind: "found", reasons: [why[1], why[3]] },
      { kind: "pictures", reasons: [why[0]] },
      { kind: "unchecked", reasons: [why[2]] },
    ]);
  });

  it("leaves out a kind no reason has", () => {
    expect(reviewGroups([why[2]!], ["unchecked"])).toEqual([
      { kind: "unchecked", reasons: [why[2]] },
    ]);
  });

  it("answers null for kinds that do not pair one for one with the reasons", () => {
    expect(reviewGroups(why, undefined)).toBeNull();
    expect(reviewGroups(why, kinds.slice(1))).toBeNull();
    expect(reviewGroups(why, [...kinds.slice(0, 3), "elsewhere"])).toBeNull();
    expect(reviewGroups([], [])).toBeNull();
  });
});

describe("reviewLines", () => {
  it("is one labelled line a group, the advice before the reasons", () => {
    const lines = reviewLines(reviewGroups(why, kinds)!, "en-US");
    expect(lines).toHaveLength(3);
    const laid = messageLines(["head", ...lines].join("\n"));
    expect(laid.map((line) => line.label)).toEqual([
      null,
      "Still in the file",
      "Pictures and drawings to review",
      "Could not be checked",
    ]);
    expect(laid[1]!.value).toBe(
      "check the details below; if you can locate the content on a page, mark it for redaction",
    );
    expect(laid[1]!.detail).toBe(`${why[1]}; ${why[3]}`);
  });

  it("labels both legible and unchecked pictures for review", () => {
    const reasons = ["still legible", "could not be read"];
    const groups = reviewGroups(reasons, ["pictures", "pictures"])!;
    for (const [locale, label] of [
      ["en-US", "Pictures and drawings to review"],
      ["de-DE", "Zu prüfende Bilder und Zeichnungen"],
    ] as const) {
      const line = messageLines(["head", ...reviewLines(groups, locale)].join("\n"))[1]!;
      expect(line.label).toBe(label);
      expect(line.detail).toBe(reasons.join("; "));
    }
  });

  it("keeps a reason with a dash in it whole", () => {
    const dashed = "Seite 1 — ein Bild";
    const [line] = reviewLines([{ kind: "pictures", reasons: [dashed] }], "de-DE");
    expect(messageLines(`head\n${line}`)[1]!.detail).toBe(dashed);
  });

  it("speaks formally in the formal locale", () => {
    const [line] = reviewLines([{ kind: "found", reasons: ["x"] }], "de-DE-formal");
    expect(line).toContain("markieren Sie");
  });
});

describe("saidReasons", () => {
  const left = (page: number, object: number) =>
    `page ${page}: object ${object} is a drawing that also clips what is drawn after it, so it was left`;
  const same = (reason: string) => reason;

  it("says reasons that differ only in the object once, and names the others", () => {
    expect(saidReasons([left(1, 88), left(1, 89), left(1, 90)], same, "en-US")).toEqual([
      `${left(1, 88)} (likewise objects 89, 90)`,
    ]);
    expect(saidReasons([left(1, 88), left(1, 89)], same, "de-DE")).toEqual([
      `${left(1, 88)} (ebenso Objekt 89)`,
    ]);
  });

  it("keeps reasons apart that differ in the page or in what they say", () => {
    const apart = [left(1, 88), left(2, 88), "object 4 is an image", "the file is encrypted"];
    expect(saidReasons(apart, same, "en-US")).toEqual(apart);
  });

  it("names an object once, however often it arrives", () => {
    const again = [left(1, 88), left(1, 89), left(1, 88), left(1, 89)];
    expect(saidReasons(again, same, "en-US")).toEqual([`${left(1, 88)} (likewise object 89)`]);
  });

  it("is what both verdicts are built with", () => {
    const applied = {
      regions: 4,
      shows: 16,
      verified: false,
      why: [left(1, 88), left(1, 89)],
      kinds: ["pictures", "pictures"],
    };
    for (const said of [afterRedaction(applied), afterRasterRedaction(applied, "o.pdf").message])
      expect(messageLines(said)[1]!.detail).toBe(`${left(1, 88)} (likewise object 89)`);
  });
});

describe("the verdict sentences", () => {
  const applied = { regions: 2, shows: 3, verified: false, why, kinds, changed: false };

  it("lay an unverified redaction out by group", () => {
    const said = afterRedaction(applied);
    const laid = messageLines(said);
    expect(laid[0]!.value).toMatch(/^Redaction not verified\. Redacted 2 regions, 3 removals/);
    expect(laid.slice(1).map((line) => line.label)).toEqual([
      "Still in the file",
      "Pictures and drawings to review",
      "Could not be checked",
    ]);
    for (const reason of why) expect(said).toContain(reason);
  });

  it("keeps an unplaced finding actionable without assuming a page or a preserved original", () => {
    const reason = "A name is still in the file, in something no page of it reaches";
    const result = { ...applied, why: [reason], kinds: ["found"] };
    for (const message of [afterRedaction(result), afterRedactionCopy(result).message]) {
      const line = messageLines(message)[1]!;
      expect(line.detail).toBe(reason);
      expect(line.value).toContain("if you can locate the content on a page");
      expect(line.value).not.toContain("original");
    }
  });

  it("put a changed original on the first line", () => {
    const said = afterRedaction({ ...applied, changed: true });
    expect(said.split("\n")[0]).toContain("The original also changed on disk");
  });

  it("say what they always said for a reply without kinds", () => {
    const { kinds: _, ...without } = applied;
    const said = afterRedaction(without);
    expect(said).not.toContain("\n");
    expect(said).toContain(`Checks before adding the fill found: ${why.join("; ")}.`);
  });

  it("still offer the image-only copy beside the groups", () => {
    expect(afterRedactionCopy(applied).offers).toEqual(["rasterCopy"]);
  });

  it("lay the image-only copy's reasons out by group too", () => {
    const made = afterRasterRedaction({ regions: 1, verified: false, why, kinds }, "out.pdf");
    expect(made.success).toBe(false);
    const laid = messageLines(made.message);
    expect(laid[0]!.value).toMatch(/^Saved out\.pdf\..*The image-only copy is not verified/);
    expect(laid).toHaveLength(4);
  });
});
