/**
 * The landing page against the README.
 *
 * WHY THIS EXISTS. `site/index.html` restates facts the README owns: the
 * start-up time, the platforms, the publisher's name on the Windows installer,
 * the Homebrew command. They are written twice because the page is for a
 * reader who never opens the repository, and nothing held the two equal. The
 * README is the original; a figure changed there and not here would be a page
 * that advertises a measurement nobody made.
 *
 * Two rules. Each sentence in {@link SHARED} is in both. And every figure with
 * a unit that the page prints is somewhere in the README, so a number added to
 * the page later is held too without being listed here.
 *
 * `site/de/index.html` is German, so it cannot share the English sentences.
 * It is held to the README by what reads the same in both languages: the
 * commands, the publisher's name, its figures, and the invoice number it
 * tells a visitor to search for.
 */
import { describe, expect, test } from "vitest";
import page from "../../site/index.html?raw";
import german from "../../site/de/index.html?raw";
import readme from "../../README.md?raw";

/** Text as a reader sees it: no tags, no Markdown marks, single spaces. */
function words(source: string): string {
  return source
    .replace(/<style[\s\S]*?<\/style>/g, " ")
    .replace(/<[^>]+>/g, " ")
    .replace(/[`*_]/g, "")
    .replace(/\s+/g, " ");
}

const SHARED = [
  "is 276 ms, measured warm on an Apple silicon Mac",
  "brew install --cask tstone-1/tpdf/tpdf",
  "Open Source Developer Timo Stein",
  "There is no native build for Intel Macs or Windows on ARM",
  "sudo apt install ./tpdf",
  "arm64.deb",
  "aarch64.AppImage",
  "sudo snap install tpdf",
  "winget install tstone-1.tpdf",
  "store-x64-setup.exe",
  "AppImageUpdate",
  "WebView2",
  "Recognition is local and temporary: the PDF stays unchanged, and editing or leaving the view discards it",
  "INV-2026-0417",
];

/** What the German page has to say word for word, as the README does. */
const SHARED_GERMAN = [
  "brew install --cask tstone-1/tpdf/tpdf",
  "Open Source Developer Timo Stein",
  "sudo apt install ./tpdf",
  "arm64.deb",
  "aarch64.AppImage",
  "sudo snap install tpdf",
  "winget install tstone-1.tpdf",
  "store-x64-setup.exe",
  "AppImageUpdate",
  "WebView2",
];

const FIGURE = /\d[\d.,]*\s?(?:ms|MB|GB)\b/g;

describe("the landing page", () => {
  const shown = words(page);
  const original = words(readme);

  test("describes the optional signing choices", () => {
    expect(shown).toContain(
      "You can sign invisibly or show a signature on the page. A timestamp is optional. Leave the document unlocked if someone else needs to countersign.",
    );
  });

  test.each(SHARED)("says what the README says: %s", (sentence) => {
    // As booleans with a label: a failed `toContain` prints the whole README.
    expect(shown.includes(sentence), "on the page").toBe(true);
    expect(original.includes(sentence), "in the README").toBe(true);
  });

  test("prints no figure the README does not have", () => {
    const figures = shown.match(FIGURE) ?? [];
    // Without one the rule below would pass on a page that states nothing.
    expect(figures.length).toBeGreaterThan(0);
    for (const figure of figures) expect(original.includes(figure), figure).toBe(true);
  });
});

describe("the German landing page", () => {
  const shown = words(german);
  const original = words(readme);

  test("describes temporary recognition and the optional signing choices", () => {
    expect(shown).toContain(
      "Die Erkennung läuft auf Ihrem Computer und gilt nur vorübergehend: Das PDF bleibt unverändert, und eine Bearbeitung oder das Verlassen der Dokumentansicht verwirft sie.",
    );
    expect(shown).toContain(
      "Sie können unsichtbar signieren oder eine Signatur auf der Seite anzeigen lassen. Ein Zeitstempel ist optional. Lassen Sie das Dokument entsperrt, wenn eine weitere Person gegenzeichnen soll.",
    );
  });

  test.each(SHARED_GERMAN)("says what the README says: %s", (sentence) => {
    expect(shown.includes(sentence), "on the page").toBe(true);
    expect(original.includes(sentence), "in the README").toBe(true);
  });

  test("prints no figure the README does not have", () => {
    const figures = shown.match(FIGURE) ?? [];
    expect(figures.length).toBeGreaterThan(0);
    for (const figure of figures) expect(original.includes(figure), figure).toBe(true);
  });

  test("names the German invoice's number, which differs from the English one", () => {
    expect(shown.includes("RE-2026-0417")).toBe(true);
    expect(shown.includes("INV-2026-0417")).toBe(false);
  });
});

// The Microsoft Store listing is public since the 26.11.18 submission was
// certified (docs/build/release-records.md, 26.12.0). Both pages link to it, by
// the Store id, and to no other Store page.
const STORE_LISTING = "https://apps.microsoft.com/detail/XP89LWZPF8W69V";
describe.each([
  ["English", page],
  ["German", german],
])("the %s page's shops", (_language, shown) => {
  test("links the Microsoft Store listing, and only that one", () => {
    const links = [...shown.matchAll(/https:\/\/apps\.microsoft\.com\/[^"'\s<]*/g)].map(
      (m) => m[0],
    );
    expect(links).toEqual([STORE_LISTING]);
  });
});
