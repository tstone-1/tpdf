import { describe, expect, it } from "vitest";
import {
  distance,
  endTicks,
  formatLength,
  keepOnPage,
  Measurements,
  parseKnownLength,
  sharedNotice,
  straighten,
} from "./measure";
import { pageId } from "./pages";

describe("a typed length", () => {
  it.each([
    ["195 cm", 195, "cm", 0],
    ["195cm", 195, "cm", 0],
    ["  1.95 m ", 1.95, "m", 2],
    ["1,95 m", 1.95, "m", 2],
    [",5 km", 0.5, "km", 1],
    ["12 Fuß", 12, "Fuß", 0],
    ['6"', 6, '"', 0],
    ["3'", 3, "'", 0],
  ])("%s is understood", (raw, value, unit, decimals) => {
    expect(parseKnownLength(raw)).toEqual({ value, unit, decimals });
  });

  it.each([
    "",
    "195",
    "cm",
    "0 cm",
    "0,0 cm",
    "-5 cm",
    "1.234,5 cm",
    "1 2 cm",
    "5 averyverylongunit",
    "1e3 cm",
    "Infinity m",
  ])("%j is refused", (raw) => {
    expect(parseKnownLength(raw)).toBe(null);
  });

  it("refuses a number too long to be finite rather than scaling by infinity", () => {
    expect(parseKnownLength(`${"9".repeat(400)} cm`)).toBe(null);
  });

  it("caps the decimals it keeps, so a long fraction cannot reach Intl's limit", () => {
    expect(parseKnownLength(`1.${"1".repeat(40)} m`)?.decimals).toBe(6);
  });
});

describe("a length as text", () => {
  it("rounds to the decimals asked for, and drops a trailing zero", () => {
    expect(formatLength(82.44, "cm", 1, "en-US")).toBe("82.4 cm");
    expect(formatLength(195, "cm", 1, "en-US")).toBe("195 cm");
  });

  it("writes the Turkish comma", () => {
    expect(formatLength(82.44, "cm", 1, "tr-TR")).toBe("82,4 cm");
  });

  it("writes the German comma in both forms of address", () => {
    expect(formatLength(82.44, "cm", 1, "de-DE")).toBe("82,4 cm");
    expect(formatLength(82.44, "cm", 1, "de-DE-formal")).toBe("82,4 cm");
  });

  it("puts no space before a foot or inch sign", () => {
    expect(formatLength(6, '"', 1, "en-US")).toBe('6"');
  });
});

describe("the geometry", () => {
  it("leaves the end alone without Shift", () => {
    expect(straighten({ x: 0, y: 0 }, { x: 30, y: 40 }, false)).toEqual({ x: 30, y: 40 });
  });

  it("with Shift, snaps to the axis the line is nearer to", () => {
    expect(straighten({ x: 10, y: 10 }, { x: 50, y: 20 }, true)).toEqual({ x: 50, y: 10 });
    expect(straighten({ x: 10, y: 10 }, { x: 20, y: 50 }, true)).toEqual({ x: 10, y: 50 });
  });

  it("keeps a point on the page, on all four sides", () => {
    const page = { width: 100, height: 200 };
    expect(keepOnPage({ x: -5, y: 300 }, page)).toEqual({ x: 0, y: 200 });
    expect(keepOnPage({ x: 105, y: -1 }, page)).toEqual({ x: 100, y: 0 });
    expect(keepOnPage({ x: 5, y: 6 }, page)).toEqual({ x: 5, y: 6 });
  });

  it("draws the end ticks across the line, at both ends", () => {
    expect(endTicks({ x: 0, y: 0 }, { x: 10, y: 0 }, 2)).toEqual([
      [
        { x: 0, y: -2 },
        { x: 0, y: 2 },
      ],
      [
        { x: 10, y: -2 },
        { x: 10, y: 2 },
      ],
    ]);
  });

  it("has no ticks for a line of no length, rather than dividing by zero", () => {
    expect(endTicks({ x: 3, y: 3 }, { x: 3, y: 3 }, 2)).toEqual([]);
  });
});

describe("the measurements of a document", () => {
  const one = pageId(1);
  const two = pageId(2);
  const anywhere = () => true;

  /** The example this tool was asked for: a line that is 195 cm, then another. */
  function scaled(): { measures: Measurements; first: ReturnType<Measurements["add"]> } {
    const measures = new Measurements();
    const first = measures.add(one, { x: 0, y: 0 }, { x: 390, y: 0 });
    expect(measures.setScale(first, { value: 195, unit: "cm", decimals: 0 })).toBe(true);
    return { measures, first };
  }

  it("reads in points until the page has a scale", () => {
    const measures = new Measurements();
    const line = measures.add(one, { x: 0, y: 0 }, { x: 30, y: 40 });
    expect(measures.label(line, "en-US")).toBe("50 pt");
    expect(measures.scaled(one)).toBe(false);
  });

  it("reads a second line in the unit of the first", () => {
    const { measures } = scaled();
    const second = measures.add(one, { x: 10, y: 10 }, { x: 10, y: 174.8 });
    expect(measures.label(second, "en-US")).toBe("82.4 cm");
  });

  it("names the line the scale came from", () => {
    const { measures, first } = scaled();
    expect(measures.label(first, "en-US")).toBe("195 cm (scale)");
    expect(measures.label(first, "de-DE")).toBe("195 cm (Maßstab)");
  });

  it("keeps a page's scale to that page", () => {
    const { measures } = scaled();
    const elsewhere = measures.add(two, { x: 0, y: 0 }, { x: 100, y: 0 });
    expect(measures.label(elsewhere, "en-US")).toBe("100 pt");
  });

  it("shows later lines as precisely as the reader typed the scale", () => {
    const measures = new Measurements();
    const first = measures.add(one, { x: 0, y: 0 }, { x: 100, y: 0 });
    measures.setScale(first, { value: 1.95, unit: "m", decimals: 2 });
    const second = measures.add(one, { x: 0, y: 0 }, { x: 42, y: 0 });
    expect(measures.label(second, "en-US")).toBe("0.82 m");
  });

  it("replaces a page's scale, and only one line is then the reference", () => {
    const { measures, first } = scaled();
    const second = measures.add(one, { x: 0, y: 0 }, { x: 100, y: 0 });
    measures.setScale(second, { value: 50, unit: "mm", decimals: 0 });
    expect(measures.label(second, "en-US")).toBe("50 mm (scale)");
    expect(measures.label(first, "en-US")).toBe("195 mm");
  });

  it("refuses a scale from a line of no length", () => {
    const measures = new Measurements();
    const dot = measures.add(one, { x: 5, y: 5 }, { x: 5, y: 5 });
    expect(measures.setScale(dot, { value: 1, unit: "m", decimals: 0 })).toBe(false);
    expect(measures.scaled(one)).toBe(false);
  });

  it("takes the newest line as the one a scale refers to", () => {
    const measures = new Measurements();
    measures.add(one, { x: 0, y: 0 }, { x: 1, y: 0 });
    const newest = measures.add(two, { x: 0, y: 0 }, { x: 2, y: 0 });
    expect(measures.latest(anywhere)).toBe(newest);
  });

  it("passes over a line whose page has been deleted", () => {
    const measures = new Measurements();
    const kept = measures.add(one, { x: 0, y: 0 }, { x: 1, y: 0 });
    measures.add(two, { x: 0, y: 0 }, { x: 2, y: 0 });
    expect(measures.latest((page) => page !== two)).toBe(kept);
    expect(measures.latest(() => false)).toBe(null);
  });

  it("clears the scales with the lines, so no invisible scale stays behind", () => {
    const { measures } = scaled();
    measures.clear();
    expect(measures.count).toBe(0);
    expect(measures.scaled(one)).toBe(false);
    const again = measures.add(one, { x: 0, y: 0 }, { x: 10, y: 0 });
    expect(measures.label(again, "en-US")).toBe("10 pt");
  });

  it("measures the same at any turn, since a turn moves a line and stretches nothing", () => {
    expect(distance({ x: 0, y: 0 }, { x: 30, y: 40 })).toBe(
      distance({ x: 0, y: 0 }, { x: 40, y: 30 }),
    );
  });
});

describe("a scale used on other pages", () => {
  const one = pageId(1);
  const two = pageId(2);
  const three = pageId(3);
  const all = [one, two, three];
  /** The document's order, which gives a page the number a label names it by. */
  const numbered = (pages: readonly ReturnType<typeof pageId>[]) => (page: typeof one) => {
    const at = pages.indexOf(page);
    return at < 0 ? undefined : at + 1;
  };

  /** Page one at half a centimetre a point, every page's units read; `twos` is page two's unit. */
  async function scaled(twos = 1): Promise<Measurements> {
    const measures = new Measurements();
    await measures.prepareUnit(one, async () => 1);
    await measures.prepareUnit(two, async () => twos);
    await measures.prepareUnit(three, async () => 1);
    const line = measures.add(one, { x: 0, y: 0 }, { x: 390, y: 0 });
    measures.setScale(line, { value: 195, unit: "cm", decimals: 0 });
    return measures;
  }

  /** What a line of 100 on `page` reads. */
  const reads = (measures: Measurements, page: typeof one, pages = all) =>
    measures.lengthLabel(page, 100, "en-US", numbered(pages));

  it("reaches the pages without one, and each line there names the page it is from", async () => {
    const measures = await scaled();
    expect(measures.shareScale(one, all)).toEqual({ using: 2, kept: 0 });
    expect(reads(measures, two)).toBe("50 cm (scale: p. 1)");
    expect(reads(measures, one)).toBe("50 cm");
    const line = measures.add(three, { x: 0, y: 0 }, { x: 0, y: 100 });
    expect(measures.label(line, "de-DE", numbered(all))).toBe("50 cm (Maßstab: S. 1)");
    expect(measures.label(line, "tr-TR", numbered(all))).toBe("50 cm (ölçek: s. 1)");
  });

  it("leaves a page its own scale, and counts it", async () => {
    const measures = await scaled();
    const own = measures.add(two, { x: 0, y: 0 }, { x: 100, y: 0 });
    measures.setScale(own, { value: 7, unit: "m", decimals: 0 });
    expect(measures.shareScale(one, all)).toEqual({ using: 1, kept: 1 });
    expect(reads(measures, two)).toBe("7 m");
  });

  it("goes by the size on paper when the other page's units are another size", async () => {
    const measures = await scaled(2);
    measures.shareScale(one, all);
    // 100 units of 2 pt are 200 pt of paper, at half a centimetre a point.
    expect(reads(measures, two)).toBe("100 cm (scale: p. 1)");
    expect(reads(measures, three)).toBe("50 cm (scale: p. 1)");
  });

  it("goes by the size on paper when the scaled page's units are the larger ones", async () => {
    const measures = new Measurements();
    await measures.prepareUnit(one, async () => 2);
    await measures.prepareUnit(two, async () => 1);
    const line = measures.add(one, { x: 0, y: 0 }, { x: 100, y: 0 });
    measures.setScale(line, { value: 200, unit: "cm", decimals: 0 });
    measures.shareScale(one, all);
    expect(reads(measures, one)).toBe("200 cm");
    expect(reads(measures, two)).toBe("100 cm (scale: p. 1)");
  });

  it("is blank until the size of that page's units is known, never a guess", async () => {
    const measures = new Measurements();
    const line = measures.add(one, { x: 0, y: 0 }, { x: 100, y: 0 });
    measures.setScale(line, { value: 50, unit: "cm", decimals: 0 });
    measures.shareScale(one, all);
    await measures.prepareUnit(two, async () => 1);
    expect(reads(measures, two)).toBe("");
    await measures.prepareUnit(one, async () => 1);
    expect(reads(measures, two)).toBe("50 cm (scale: p. 1)");
    expect(reads(measures, three)).toBe("");
  });

  it("follows when the scale is corrected on the page it is from", async () => {
    const measures = await scaled();
    measures.shareScale(one, all);
    const again = measures.add(one, { x: 0, y: 0 }, { x: 100, y: 0 });
    measures.setScale(again, { value: 1.25, unit: "m", decimals: 2 });
    expect(reads(measures, two)).toBe("1.25 m (scale: p. 1)");
  });

  it("gives way to a scale set on the page itself, which later sharing leaves alone", async () => {
    const measures = await scaled();
    measures.shareScale(one, all);
    const line = measures.add(two, { x: 0, y: 0 }, { x: 100, y: 0 });
    measures.setScale(line, { value: 3, unit: "m", decimals: 0 });
    expect(measures.label(line, "en-US", numbered(all))).toBe("3 m (scale)");
    expect(reads(measures, three)).toBe("50 cm (scale: p. 1)");
    expect(measures.shareScale(one, all)).toEqual({ using: 1, kept: 1 });
    expect(reads(measures, two)).toBe("3 m");
  });

  it("is replaced on the pages that only borrowed it when another page shares its own", async () => {
    const measures = await scaled();
    measures.shareScale(one, all);
    const line = measures.add(two, { x: 0, y: 0 }, { x: 100, y: 0 });
    measures.setScale(line, { value: 3, unit: "m", decimals: 0 });
    expect(measures.shareScale(two, all)).toEqual({ using: 1, kept: 1 });
    expect(reads(measures, three)).toBe("3 m (scale: p. 2)");
    expect(reads(measures, one)).toBe("50 cm");
  });

  it("is passed on from a page that borrowed it under the name of the page it is from", async () => {
    const measures = await scaled();
    measures.shareScale(one, [one, two]);
    expect(measures.shareScale(two, all)).toEqual({ using: 2, kept: 0 });
    expect(reads(measures, three)).toBe("50 cm (scale: p. 1)");
    expect(reads(measures, one)).toBe("50 cm");
  });

  it("does not reach a page inserted afterwards, and follows a page that moves", async () => {
    const measures = await scaled();
    measures.shareScale(one, [one, two]);
    expect(reads(measures, three)).toBe("100 pt");
    expect(reads(measures, two, [two, three, one])).toBe("50 cm (scale: p. 3)");
  });

  it("stays right, and says it is another page's, when the page it is from is deleted", async () => {
    const measures = await scaled();
    measures.shareScale(one, all);
    expect(reads(measures, two, [two, three])).toBe("50 cm (scale: other page)");
  });

  it("goes with Clear measurements, so a page reads in points again", async () => {
    const measures = await scaled();
    measures.shareScale(one, all);
    measures.clear();
    expect(measures.scaled(two)).toBe(false);
    expect(measures.anyScale).toBe(false);
    // A new scale on the page it came from must not bring the sharing back.
    const line = measures.add(one, { x: 0, y: 0 }, { x: 100, y: 0 });
    measures.setScale(line, { value: 3, unit: "m", decimals: 0 });
    expect(reads(measures, two)).toBe("100 pt");
  });

  it("is refused from a page that has none, and changes nothing", async () => {
    const measures = await scaled();
    expect(measures.shareScale(two, all)).toBe(null);
    expect(reads(measures, three)).toBe("100 pt");
  });

  it("says how many pages took it and how many kept their own", () => {
    const say = (using: number, kept: number, locale?: "de-DE" | "tr-TR") =>
      sharedNotice(3, { using, kept }, locale);
    expect(say(11, 2)).toBe(
      "The scale of page 3 now applies to 11 other pages. 2 pages kept their own scale.",
    );
    expect(say(1, 1)).toBe(
      "The scale of page 3 now applies to 1 other page. 1 page kept its own scale.",
    );
    expect(say(4, 0)).toBe("The scale of page 3 now applies to 4 other pages.");
    expect(say(0, 2)).toBe("No other page uses the scale of page 3. 2 pages kept their own scale.");
    expect(say(11, 2, "de-DE")).toBe(
      "Der Maßstab von Seite 3 gilt jetzt auch für 11 weitere Seiten. 2 Seiten behalten ihren eigenen Maßstab.",
    );
    expect(say(1, 1, "de-DE")).toBe(
      "Der Maßstab von Seite 3 gilt jetzt auch für 1 weitere Seite. 1 Seite behält ihren eigenen Maßstab.",
    );
    expect(say(11, 2, "tr-TR")).toBe(
      "3. sayfanın ölçeği artık 11 sayfada daha geçerli. 2 sayfa kendi ölçeğini korudu.",
    );
  });

  it("says which page has no scale to share", () => {
    expect(sharedNotice(2, null)).toBe(
      "Page 2 has no scale. This command takes the scale of the page in view.",
    );
  });
});
