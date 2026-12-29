/**
 * The editing phases: pages imported from another file, the words after a
 * redaction, saving a signed document, and editing existing text.
 *
 * One part of the open check, split out of `opencheck.ts` on 2026-12-06,
 * which runs it; that file says what the check is and how it is run.
 */

import { call } from "../ipc";
import { filePage } from "../pages";
import { pause, settle } from "../checkreport";
import type { OpenCheckHost } from "../opencheck";
import { report, SETTLE_MS, VERDICT_MS, name } from "./common";

/**
 * The toolbar's Done while existing text is being edited, or `null`.
 *
 * In the row that names an armed tool, since 2026-10-14; it was a box over
 * the page before, inside the editor's own overlay.
 */
function textEditDone(): HTMLButtonElement | null {
  if (!document.querySelector('[data-testid="editing"]')) return null;
  return (
    [...document.querySelectorAll<HTMLButtonElement>(".tool-state button")].find(
      (button) => button.textContent?.trim() === "Done",
    ) ?? null
  );
}

/** Double-clicks a point of a page, in points from its top left, once its text is read. */
async function doubleClick(host: OpenCheckHost, page: number, x: number, y: number): Promise<void> {
  const viewer = host.viewer()!;
  await viewer.loadText(page);
  const surface = viewer.markNoteField.closest<HTMLElement>(".surface")!;
  const bounds = surface.getBoundingClientRect();
  const at = viewer.screenPoint(page, x, y);
  for (let i = 0; i < 2; i++) {
    for (const kind of ["pointerdown", "pointerup"]) {
      surface.dispatchEvent(
        new PointerEvent(kind, {
          bubbles: true,
          cancelable: true,
          pointerType: "mouse",
          pointerId: 1,
          button: 0,
          clientX: bounds.left + at.x,
          clientY: bounds.top + at.y,
        }),
      );
    }
  }
}

/** The `import` phase. */
export async function importCheck(host: OpenCheckHost, expected: string): Promise<void> {
  // `edit.insertPages`, end to end but the dialog: `first` is the opened
  // document and `other` a different file of at least three pages, whose
  // pages differ in their text from each other and from the first's, or
  // the checks on *which* page answered cannot fail. It must also carry an
  // http or https link on one of its pages, for the web-link check at the
  // end --- `testdata/links.pdf` is the one in the tree that does.
  // `tabs_check.py --phase import --other <pdf>` supplies it.
  //
  // Three passes over the same file: the question dismissed, a range, and
  // a blank answer --- every page --- which the rest of the phase reads.
  const [first, other, tagged] = expected.split("|");
  if (!first || !other || !tagged)
    throw new Error("the opened fixture and another file are required");
  await host.open(first);
  await host.idle();
  const quiet = async () => {
    if (!(await settle(() => host.viewer()?.idle === true, SETTLE_MS)))
      throw new Error("the viewer did not settle");
    await pause(100);
  };
  const model = host.edits()!;
  const before = model.state.pages.length;
  const theirs = async (doc: number, page: number) =>
    String.fromCodePoint(
      ...(await call("page_text", { doc, page: filePage(page), crop: null })).codes,
    );
  // The palette's real input, through its real listeners: the dismissal is
  // what releases the file, and a check that called the release itself
  // would be testing a second route to it.
  const field = () => document.querySelector<HTMLInputElement>(".tpdf-palette input");
  const key = (k: string) =>
    field()?.dispatchEvent(
      new KeyboardEvent("keydown", { key: k, bubbles: true, cancelable: true }),
    );
  const answer = (text: string) => {
    const input = field();
    if (!input) throw new Error("the palette has no input");
    input.value = text;
    input.dispatchEvent(new InputEvent("input", { bubbles: true }));
    key("Enter");
  };
  host.viewer()!.goToPage(0);
  await quiet();

  await host.importPages(tagged);
  report.check(
    "tagged pages are refused before the range prompt or any document edit",
    host.pendingImport() === null &&
      !model.dirty &&
      model.state.pages.length === before &&
      document.body.textContent?.includes("pages from a tagged PDF cannot be imported") === true,
    JSON.stringify({ pending: host.pendingImport(), pages: model.state.pages.length }),
  );
  await host.importPages(other);
  const asked = host.pendingImport();
  const prompt = field()?.placeholder ?? "";
  report.check(
    "the palette asks which pages of the file, naming it and its count",
    asked !== null && prompt === `Pages of ${asked.name} (1-${asked.pages}); blank for all`,
    prompt,
  );
  if (!asked) return;
  if (asked.pages < 3) throw new Error(`the other file needs three pages and has ${asked.pages}`);
  report.check(
    "asking places nothing",
    host.edits()!.state.pages.length === before,
    String(host.edits()!.state.pages.length),
  );
  key("Escape");
  key("Escape");
  await host.idle();
  report.check(
    "dismissing the question inserts nothing and forgets the file",
    host.edits()!.state.pages.length === before && host.pendingImport() === null,
    JSON.stringify({ pages: host.edits()!.state.pages.length, waiting: host.pendingImport() }),
  );
  // The dismissal's own release is posted, not awaited, so it is given a
  // moment to land. A second release then finds nothing to end; one that
  // finds the file still held means the dismissal never reached the backend.
  await pause(300);
  const stillHeld = await call("page_import_cancel", { doc: model.doc, pending: asked.pending });
  report.check("and the backend is no longer holding it", !stillHeld, String(stillHeld));

  await Promise.all([host.importPages(other), host.importPages(other)]);
  const count = host.pendingImport()?.pages ?? 0;
  answer(`2-${count}`);
  await host.idle();
  await quiet();
  const ranged = host.edits()!.state;
  const placed = ranged.pages
    .slice(1, count)
    .map((page) => ("imported" in page.source ? page.source.imported.page : -1));
  const wanted = Array.from({ length: count - 1 }, (_, index) => index + 1);
  report.check(
    "a range inserts exactly those pages of the file, in its order, after the page being read",
    ranged.pages.length === before + count - 1 &&
      placed.join() === wanted.join() &&
      !("imported" in (ranged.pages[0]?.source ?? {})),
    JSON.stringify({ pages: ranged.pages.length, placed }),
  );
  const rangedFrom = ranged.sources?.[0]?.doc;
  if (rangedFrom !== undefined) {
    const second = await theirs(rangedFrom, 1);
    report.check(
      "the file's first and second pages differ, so the next check can fail",
      second !== (await theirs(rangedFrom, 0)),
      "import",
    );
    host.viewer()!.goToPage(1);
    await quiet();
    if (!(await settle(() => host.viewer()?.textOn(1) != null, SETTLE_MS)))
      throw new Error("the ranged page's text did not arrive");
    const shownRanged = String.fromCodePoint(...host.viewer()!.textOn(1)!.codes);
    report.check(
      "the first page inserted is the file's second",
      shownRanged === second,
      JSON.stringify({ shown: shownRanged.slice(0, 40), expected: second.slice(0, 40) }),
    );
  }
  host.run("edit.undo");
  await host.idle();
  await quiet();
  report.check(
    "one undo takes the range back out",
    host.edits()!.state.pages.length === before,
    String(host.edits()!.state.pages.length),
  );
  host.viewer()!.goToPage(0);
  await quiet();

  await host.importPages(other);
  answer("");
  await host.idle();
  await quiet();
  const after = host.edits()!.state;
  const source = after.sources?.[0];
  report.check(
    "a blank answer inserts every page of the file after the page being read",
    after.pages.length === before + count && "imported" in (after.pages[1]?.source ?? {}),
    JSON.stringify({ before, after: after.pages.length }),
  );
  report.check(
    "they are drawn from a handle that is not the opened document's",
    source !== undefined && source.doc !== model.doc && after.pages[1]?.from === source.doc,
    JSON.stringify(after.sources),
  );
  if (!source) return;
  const expectedText = await theirs(source.doc, 0);
  // Page 0 of the *opened* document: the same number as the page being
  // inserted, and the page an edit routed to the wrong document would
  // land on. Read before anything is edited, so it is a control.
  const collides = await theirs(model.doc, 0);
  report.check(
    "the fixtures differ, so the next check can fail",
    expectedText !== collides,
    "import",
  );
  // Text is extracted for visible pages only (`prefetchText`), and the
  // reading page can fill the window, so the inserted page is brought on
  // screen first; waiting while parked on page 1 waits for nothing.
  host.viewer()!.goToPage(1);
  await quiet();
  if (!(await settle(() => host.viewer()?.textOn(1) != null, SETTLE_MS)))
    throw new Error("the imported page's text did not arrive");
  const shown = String.fromCodePoint(...host.viewer()!.textOn(1)!.codes);
  report.check(
    "the imported page's text is the other file's",
    shown === expectedText,
    JSON.stringify({ shown: shown.slice(0, 40), expected: expectedText.slice(0, 40) }),
  );
  const word = expectedText.split(/\s+/).find((w) => w.length > 3);
  report.check(
    "the other file's first page has a word to search for",
    word !== undefined,
    expectedText.slice(0, 40),
  );
  if (word) {
    host.viewer()!.search(word);
    if (!(await settle(() => !host.viewer()!.searching, SETTLE_MS)))
      throw new Error("the search did not finish");
    const imported = new Set(
      after.pages.flatMap((page, slot) => ("imported" in page.source ? [slot] : [])),
    );
    report.check(
      "a search finds a word on an imported page",
      host.viewer()!.searchMatches.some((match) => imported.has(match.page)),
      word,
    );
  }
  // A web link on an inserted page, which was drawn and refused until
  // 26.9.16. Read off the viewer's own list, so what is checked is the
  // translation the reader's click goes through rather than the scan. The
  // handle is the whole of it: the other file's links were scanned through
  // its handle and its tokens index its list, so a target naming the opened
  // document would open whichever address sits at the same index there --
  // a wrong open rather than a failure. Nothing is opened here; the
  // confirmation is `weblinkdialog.test.ts`'s and the browser is nobody's.
  const importedSlots = new Set(
    after.pages.flatMap((page, slot) => ("imported" in page.source ? [slot] : [])),
  );
  const onImported = host.viewer()!.linkRows.filter((row) => importedSlots.has(row.page));
  const web = onImported.find((row) => row.target.kind === "web");
  report.check(
    "the other file has a web link on an inserted page, so the next check can fail",
    web !== undefined,
    `${onImported.length} link(s) on inserted pages`,
  );
  if (web?.target.kind === "web") {
    report.check(
      "a web link on an inserted page is followed through that file's own handle",
      web.target.doc === source.doc,
      JSON.stringify({ names: web.target.doc, drawn_from: source.doc, host: web.target.host }),
    );
  }
  // Editing the text of an inserted page, which was refused until
  // 26.9.16. The reading page is slot 1, which is the inserted one.
  //
  // **The page number is the whole check.** The run's number is a page
  // number of the *other* file, and the opened document has a page of the
  // same number with different words on it --- so the journal entry has
  // to name the file, and the words have to land on the inserted page and
  // nowhere else. Undone at the end so the save below is still the save
  // the rest of this phase checks.
  const runTarget = () => document.querySelector<HTMLButtonElement>(".text-edit-run");
  const textField = () => document.querySelector<HTMLTextAreaElement>(".text-edit-popup textarea");
  host.run("edit.editText");
  if (!(await settle(() => !!runTarget() && !runTarget()!.disabled, SETTLE_MS)))
    throw new Error("no editable text appeared on the inserted page");
  runTarget()!.click();
  if (!(await settle(() => !!textField() && document.activeElement === textField(), 3000)))
    throw new Error("the text input on the inserted page did not receive focus");
  const sourceText = textField()!.value;
  // Narrower than what it replaces, so no layout is needed, and a word
  // that appears in **neither** fixture --- `links.pdf`'s body lines carry
  // every ordinary word this repository's generators use, so a plausible
  // one would already be on the page and the check that the replacement
  // arrived could not fail.
  const typed = "acme7";
  report.check(
    "the inserted page's editable run is the other file's text",
    expectedText.includes(sourceText.trim()) && sourceText.trim() !== typed,
    JSON.stringify(sourceText.slice(0, 40)),
  );
  textField()!.value = typed;
  textField()!.dispatchEvent(new Event("input", { bubbles: true }));
  const originalField = textField();
  host.run("edit.editText");
  await host.idle();
  await quiet();
  report.check(
    "reopening Edit existing text keeps the same pending draft",
    textField() === originalField &&
      document.activeElement === originalField &&
      textField()?.value === typed &&
      !host.edits()!.state.text_edits?.length,
    `same input: ${textField() === originalField}, journal entries: ${host.edits()!.state.text_edits?.length ?? 0}`,
  );
  document.querySelector<HTMLButtonElement>(".text-edit-apply")!.click();
  await host.idle();
  await quiet();
  const journalled = host.edits()!.state.text_edits?.[0];
  report.check(
    "the replacement is journalled against the file the page came from",
    journalled?.source === source.source && journalled?.replacement === typed,
    JSON.stringify(journalled && { source: journalled.source, page: journalled.page }),
  );
  textEditDone()!.click();
  if (!(await settle(() => !document.querySelector(".text-editor"), SETTLE_MS)))
    throw new Error("Done did not close text editing on the inserted page");
  if (
    !(await settle(
      () =>
        (host.viewer()!.textOn(1) ?? null) !== null &&
        String.fromCodePoint(...host.viewer()!.textOn(1)!.codes).includes(typed),
      SETTLE_MS,
    ))
  )
    throw new Error("the inserted page's text did not pick up the replacement");
  report.check(
    "the opened document's page of the same number is untouched",
    (await theirs(model.doc, 0)) === collides && !collides.includes(typed),
    JSON.stringify(collides.slice(0, 40)),
  );
  host.run("edit.undo");
  await host.idle();
  await quiet();
  report.check(
    "one undo takes the replacement back out",
    (host.edits()!.state.text_edits?.length ?? 0) === 0 &&
      host.edits()!.state.pages.length === after.pages.length,
    String(host.edits()!.state.text_edits?.length ?? 0),
  );

  // Redaction beside an inserted page, which was refused for the whole
  // document until 26.9.16. Through `Edits.redact`, which is the real
  // command over the real IPC --- there is no gesture to drive, because
  // the drag that produces these coordinates is the overlay's and no phase
  // here has ever driven it.
  //
  // **Two calls, and the accept is the one that is new.** A refusal on the
  // inserted page alone would pass against the old document-wide rule just
  // as well, so the pair is what says the narrowing happened.
  {
    const state = host.edits()!.state;
    const ownPage = state.pages[0]!.id;
    const insertedPage = state.pages[1]!.id;
    const area: [number, number, number, number] = [72, 90, 300, 108];
    const mine = await host.edits()!.redact(ownPage, area);
    report.check(
      "a region on the reader's own page is accepted beside an inserted one",
      mine.redactions.length === 1 && mine.redactions[0]!.page === ownPage,
      JSON.stringify(mine.redactions.map((row) => row.page)),
    );
    let refused = "";
    try {
      await host.edits()!.redact(insertedPage, area);
    } catch (why) {
      refused = String(why);
    }
    report.check(
      "and a region on the inserted page is refused, naming the page",
      refused.includes("that page came from another document"),
      refused.slice(0, 80),
    );
    report.check(
      "so the refused one put nothing in the review list",
      host.edits()!.state.redactions.length === 1,
      String(host.edits()!.state.redactions.length),
    );
    host.run("edit.undo");
    await host.idle();
    await quiet();
    report.check(
      "and one undo takes the accepted region back off",
      host.edits()!.state.redactions.length === 0,
      String(host.edits()!.state.redactions.length),
    );
  }

  host.run("edit.undo");
  await host.idle();
  await quiet();
  report.check(
    "one undo takes every imported page back out",
    host.edits()!.state.pages.length === before &&
      host.edits()!.state.sources?.[0]?.doc === source.doc,
    JSON.stringify(host.edits()!.state.sources),
  );
  host.run("edit.redo");
  await host.idle();
  await quiet();
  report.check(
    "redo draws them through the same handle",
    host.edits()!.state.pages.length === after.pages.length &&
      host.edits()!.state.pages[1]?.from === source.doc,
    String(host.edits()!.state.pages.length),
  );
  host.run("file.save");
  await host.idle();
  await quiet();
  const saved = host.edits()!.state;
  report.check(
    "the saved file holds the pages as its own",
    saved.pages.length === after.pages.length &&
      !saved.dirty &&
      !saved.sources?.length &&
      saved.pages.every((page) => "baseline" in page.source),
    JSON.stringify({ pages: saved.pages.length, dirty: saved.dirty }),
  );
  report.check(
    "and page 2 of it reads as the other file's first page",
    (await theirs(host.edits()!.doc, 1)) === expectedText,
    "import",
  );
}

// What a reader is told after a redaction, read off the screen they read it
// from. `verify.rs` and `redact.rs` assert the *report* in Rust, and
// `scripts/redact_import_check.py` asserts it across the sandboxed worker;
// between that report and the words on screen sit `recovery.ts`'s
// `afterRedaction` and `App.svelte`'s message area, which no gate reaches
// and which `docs/TRAPS.md` records a whole shipped-inert feature living in.
//
// **Through the in-place command, because it is the only redaction with no
// file dialog in it.** `file.redactCopy` asks for a name and a phase cannot
// answer a native panel; `file.redactDocument` writes over the file that is
// open, which here is a disposable copy `tabs_check.py` made and deletes.
// Both report through `afterRedaction`, so the sentence is the same object.
//
// **The observable is the DOM, not the reply.** Asking `edits.redactDocument`
// for its `Applied` and formatting it here would be a second copy of the
// rules under test; `[data-testid="problem"]` is what the reader looks at.
//
// Four copies and one pass each: a redaction spends its regions and its
// journal, and every pass needs a document with all four words still in it.
// `testdata/make_redact_pages_pdf.py` lays out which word produces which
// answer and why.
/** The `redact-pages` phase. */
export async function redactPagesCheck(host: OpenCheckHost, expected: string): Promise<void> {
  const copies = expected.split("|").filter((path) => path !== "");
  if (copies.length < 4) throw new Error("four disposable copies of the fixture are required");
  const quiet = async () => {
    if (!(await settle(() => host.viewer()?.idle === true, SETTLE_MS)))
      throw new Error("the viewer did not settle");
    await pause(100);
  };
  /** What the message area is showing --- the reader's own sentence. */
  const shown = () => document.querySelector('[data-testid="problem"]')?.textContent ?? "";
  const offer = () => document.querySelector<HTMLButtonElement>('[data-testid="offer-redact"]');
  // Display space, `left, top, right, bottom`, which is what `Edits.redact`
  // takes. PDFium reports the fixture's lines at page y 319.87--328.75,
  // 239.86--248.63, 199.87--208.63 and 159.87--168.75 on a 360 pt page, so
  // each 20 pt band below holds exactly one of them and reaches no other
  // object --- the nearest neighbour to any band edge is 25 pt away. The
  // left edge sits outside the ink on purpose: overlap is the test, not
  // containment, and a rectangle a reader drags starts in the margin.
  const band: Record<
    "repeated" | "elsewhere" | "shared" | "control",
    [number, number, number, number]
  > = {
    repeated: [30, 26, 300, 46],
    elsewhere: [30, 106, 300, 126],
    shared: [30, 146, 300, 166],
    control: [30, 186, 300, 206],
  };
  /**
   * Marks the bands on page 1 of a fresh copy, redacts it, and returns what
   * the reader is left looking at.
   *
   * The four checks it makes itself are the ones every pass needs and none
   * of them is decoration. The first is the leftover-state control: a pass
   * that inherited the previous one's message would find a *Redact this
   * file* button already on screen and click it, and every assertion after
   * that would be about the wrong document. The second says the marks
   * reached the model, so a pass cannot pass by redacting nothing. The
   * third says the command reached its warning rather than doing anything,
   * which is the only thing standing between a reader and a file with no
   * original. The fourth says a verdict arrived at all, and carries the
   * message when one did not --- a refusal is said in the same place, so
   * without it the pass's real assertions would fail with no sign of why.
   */
  const redactInPlace = async (
    label: string,
    copy: string,
    bands: [number, number, number, number][],
  ): Promise<string> => {
    await host.open(copy);
    await host.idle();
    await quiet();
    report.check(
      `${label} starts with a clear message area`,
      shown() === "" && offer() === null,
      shown().slice(0, 80),
    );
    const model = host.edits()!;
    const page = model.state.pages[0]!.id;
    // Through `Edits.redact`, the real command over the real IPC, for the
    // reason the import phase gives: the drag that produces these
    // coordinates is the overlay's and no phase here has ever driven one.
    for (const area of bands) await model.redact(page, area);
    report.check(
      `${label} puts every region in the review list`,
      host.edits()!.state.redactions.length === bands.length,
      String(host.edits()!.state.redactions.length),
    );
    host.run("file.redactDocument");
    if (!(await settle(() => offer() !== null, 5000)))
      throw new Error(
        `${label}: redacting in place offered nothing to confirm --- ${shown().slice(0, 120)}`,
      );
    report.check(
      `${label} warns before writing over the file, naming it`,
      shown().includes(name(copy)) && shown().includes("There is no undo"),
      shown().slice(0, 120),
    );
    offer()!.click();
    await host.idle();
    const arrived = await settle(() => shown().includes("Redacted "), VERDICT_MS);
    await quiet();
    report.check(`${label} reaches a verdict`, arrived, shown().slice(0, 220));
    return shown();
  };

  // Pass 1. The second copy of `KILO-2200` sits on the page the regions
  // were marked on, so the removal visibly did not take it there --- the
  // failure a reader must not miss. Red if the scan reports the word
  // without a page (attribution gone), with another page (attribution
  // wrong), or not at all (the second copy went too, so the fixture no
  // longer makes the case).
  const marked = await redactInPlace("pass 1 (marked page)", copies[0]!, [
    band.repeated,
    band.control,
  ]);
  report.check(
    "a copy left on the marked page leaves the file unverified",
    marked.includes("Redaction not verified."),
    marked.slice(0, 140),
  );
  report.check(
    "the reader is shown the regions marked and the operations removed",
    marked.includes("Redacted 2 regions, 2 removals"),
    marked.slice(0, 140),
  );
  report.check(
    "the surviving word is named with the page it is still on",
    marked.includes("KILO-2200 is still in the file, on page 1"),
    marked.slice(0, 300),
  );
  report.check(
    "and that page is named as one regions were marked on",
    marked.includes("where regions were marked for removal"),
    marked.slice(0, 400),
  );
  // The control for every assertion above, and the reason they are evidence
  // about this fixture rather than about redaction never removing anything.
  // `NOVEMBER-5500` is covered by a region in all three passes and occurs
  // nowhere else in the document, so a verdict naming it means either the
  // removal did not take or the scan reports whatever it is handed. The
  // only other place a message quotes document text is the OCR gate, which
  // quotes what it could still *read* in a filled region --- also a failure.
  report.check(
    "a word the removal did take is named nowhere in the verdict",
    !marked.includes("NOVEMBER-5500"),
    marked.slice(0, 300),
  );

  // Pass 2. `LIMA-3300` survives only on page 2, which carries no region.
  // This is the sentence that must not read as clean: the file still holds
  // the word, so the verdict stays *not verified*, and the note says which
  // pages were proved rather than saying the file is.
  const unmarked = await redactInPlace("pass 2 (unmarked page)", copies[1]!, [
    band.elsewhere,
    band.control,
  ]);
  report.check(
    "a copy left on an unmarked page leaves the file unverified too",
    unmarked.includes("Redaction not verified."),
    unmarked.slice(0, 140),
  );
  report.check(
    "the word is placed on the page nobody marked",
    unmarked.includes("LIMA-3300 is still in the file, on page 2"),
    unmarked.slice(0, 300),
  );
  report.check(
    "the note says every finding is off the marked pages",
    unmarked.includes("every word reported above is on a page no region was marked on"),
    unmarked.slice(0, 400),
  );
  report.check(
    "and names the page that did carry the regions",
    unmarked.includes("page 1 carried the regions"),
    unmarked.slice(0, 400),
  );
  // The control that says the note is computed rather than constant: pass 1
  // earned the other branch from the same code on the same fixture, so a
  // note that always said this would have been red there.
  report.check(
    "it does not claim the removal failed where regions were marked",
    !unmarked.includes("where regions were marked for removal"),
    unmarked.slice(0, 400),
  );
  report.check(
    "and the word the removal took is named nowhere here either",
    !unmarked.includes("NOVEMBER-5500"),
    unmarked.slice(0, 300),
  );

  // Pass 3. `MIKE-4400` survives in the form object both pages draw, so no
  // page owns it. Two things follow and neither is guessable from the other
  // two passes: the sentence says the page could not be established rather
  // than naming the first page that reached the object, and the note about
  // the marked pages is withheld entirely --- `Report::placed` is `all`,
  // because one unplaced finding could be sitting on a marked page.
  const carried = await redactInPlace("pass 3 (shared carrier)", copies[2]!, [
    band.shared,
    band.control,
  ]);
  report.check(
    "a word in something two pages draw leaves the file unverified",
    carried.includes("Redaction not verified."),
    carried.slice(0, 140),
  );
  report.check(
    "the verdict says no page owns it",
    carried.includes(
      "MIKE-4400 is still in the file, carried by something more than one page draws",
    ) && carried.includes("pages 1 and 2"),
    carried.slice(0, 300),
  );
  report.check(
    "and says which page it is on could not be established",
    carried.includes("so which page it is on could not be established"),
    carried.slice(0, 300),
  );
  report.check(
    "no note compares an unplaced finding against the marked pages",
    !carried.includes("every word reported above is on a page no region was marked on") &&
      !carried.includes("where regions were marked for removal"),
    carried.slice(0, 400),
  );
  report.check(
    "and the word the removal took is named nowhere in this one",
    !carried.includes("NOVEMBER-5500"),
    carried.slice(0, 300),
  );

  // Pass 4, the only one that must come back *verified*, and without it the
  // three above pass on a machine where no redaction can ever be verified:
  // each of them expects "not verified", which is also what every region
  // says when the OCR gate cannot read. On macOS 27 that was every region
  // (`docs/TRAPS.md`, *On macOS 27 the OCR worker's Vision refuses every
  // image*), and this phase stayed green. `NOVEMBER-5500` occurs once and is
  // carried by nothing else, so marking it alone leaves a file the scan and
  // the OCR gate can both prove clean.
  const clean = await redactInPlace("pass 4 (nothing left)", copies[3]!, [band.control]);
  report.check(
    "a removal nothing survives is reported verified",
    clean.includes("tpdf read the file back and none of the removed words are in it.") &&
      !clean.includes("Redaction not verified."),
    clean.slice(0, 300),
  );
  report.check(
    "with its one region and one removal counted",
    clean.includes("Redacted 1 region, 1 removal"),
    clean.slice(0, 140),
  );
}

/** The phases `signed-save-cancel`, `signed-save-accept`. */
export async function signedSaveCheck(
  host: OpenCheckHost,
  phase: string,
  expected: string,
): Promise<void> {
  await host.open(expected);
  await host.idle();
  const original = host.edits()!.doc;
  const properties = await call("document_properties", { doc: original });
  report.check(
    "the fixture has a digital signature",
    properties.signatures.some((s) => s.signed),
    "signed save",
  );
  // The integrity verdict as the packaged app computes it: in a sandboxed
  // worker, through the same reply the dialog renders. The unit tests and
  // `signature-probe --mode integrity` compute it in-process.
  report.check(
    "the worker reports the signature intact",
    properties.signatures.some((s) => s.integrity?.verdict === "intact"),
    JSON.stringify(properties.signatures.map((s) => s.integrity)),
  );
  // And the trust check, from the same place: `trust.rs` asks the OS store
  // from inside the sandboxed worker, and an unreachable trust service
  // reads as `unchecked` / `unavailable`. What this asserts is that the
  // packaged worker got an answer at all, not which one --- the fixture's
  // signer is a test certificate no store trusts.
  report.check(
    "the worker's trust check reached the OS",
    properties.signatures.some((s) => s.trust !== null && s.trust.standing !== "unchecked"),
    JSON.stringify(properties.signatures.map((s) => s.trust)),
  );
  host.run("edit.rotatePageClockwise");
  await host.idle();
  report.check("the signed document has pending edits", host.edits()!.dirty, "signed save");
  host.run("file.save");
  const dialog = () => document.querySelector<HTMLDialogElement>(".signed-save-dialog[open]");
  if (!(await settle(() => !!dialog(), 5000)))
    throw new Error("the signature warning did not appear");
  report.check(
    "the warning states possible signature invalidation",
    dialog()!.textContent.includes("Saving can invalidate them"),
    "signed save",
  );
  const buttons = [...dialog()!.querySelectorAll("button")];
  report.check(
    "Cancel has initial focus",
    document.activeElement === buttons.find((b) => b.textContent === "Cancel"),
    "signed save",
  );
  const accepted = phase.endsWith("accept");
  buttons.find((b) => b.textContent === (accepted ? "Save anyway" : "Cancel"))!.click();
  await host.idle();
  report.check(
    "the reader's save choice is respected",
    accepted
      ? !host.edits()!.dirty && host.edits()!.doc !== original
      : host.edits()!.doc === original && host.edits()!.dirty,
    "signed save",
  );
}

interface TextFixture {
  page: number;
  original: string;
  replacement: string;
  /** Null for a page containing only the line being edited. */
  adjacent: string | null;
  overflow: string;
  sample: [left: number, top: number, right: number, bottom: number];
  minWidth: number;
  firstPage?: string;
}

const synthetic: TextFixture = {
  page: 0,
  original: "SYNTHETIC FIRST",
  replacement: "EDITED FIRST",
  adjacent: "SYNTHETIC SECOND",
  overflow: "S",
  sample: [35, 40, 250, 70],
  minWidth: 50,
};

// The synthetic variants share a layout. Producer samples have their own
// rectangles in page coordinates and must name the nearby text to preserve.
const textFixtures = {
  textedit: synthetic,
  "textedit-w3c": {
    page: 0,
    original: "Dummy PDF file",
    replacement: "Dummy PDF fill",
    adjacent: null,
    overflow: "l",
    sample: [55, 68, 190, 90],
    minWidth: 5,
  },
  "textedit-dash": {
    ...synthetic,
    original: "SYNTHETIC\u2013FIRST",
    replacement: "EDITED\u2013FIRST",
  },
  "textedit-cff-unicode": {
    ...synthetic,
    original: "SYNTHETIC \u2212\u00a0\u2018\u2019\u2013£",
    replacement: "EDITED £\u2013\u2019\u2018\u00a0\u2212",
  },
  "textedit-cff-ligatures": {
    ...synthetic,
    original: "SYNTHETIC ffi ffi fi fl ff",
    replacement: "EDITED ffi fi fl ff",
  },
  "textedit-passport": {
    page: 15,
    original: "ILB 53 (09.22)",
    replacement: "ILB 53",
    adjacent: "Your passport",
    overflow: "I",
    sample: [372, 473, 388, 525],
    minWidth: 5,
  },
  "textedit-agenda": {
    page: 0,
    original: "REGULAR",
    replacement: "ANNUAL",
    adjacent: "PARISH COUNCIL",
    overflow: "R",
    sample: [370, 78, 440, 100],
    minWidth: 5,
  },
  "textedit-agenda-page2": {
    page: 1,
    original: "Community Hub",
    replacement: "Community",
    adjacent: "Parish Council",
    overflow: "C",
    sample: [110, 40, 200, 67],
    firstPage: "REGULAR",
    minWidth: 5,
  },
  // The EC factsheet edits a table cell and a body heading, both with ActualText.
  "textedit-factsheet": {
    page: 1,
    original: "Action taken",
    replacement: "Action done",
    adjacent: "Consumer",
    overflow: "a",
    sample: [55, 278, 140, 296],
    firstPage: "Consumer",
    minWidth: 5,
  },
  "textedit-factsheet-body": {
    page: 1,
    original: "Detailed results",
    replacement: "Detailed data",
    adjacent: "Consumer",
    overflow: "a",
    sample: [435, 20, 530, 37],
    firstPage: "Consumer",
    minWidth: 5,
  },
  "textedit-multipage": { ...synthetic, page: 1, firstPage: "SYNTHETIC FIRST" },
  "textedit-list-child": {
    ...synthetic,
    original: "SYNTHETIC SECOND",
    replacement: "EDITED SECOND",
    adjacent: "SYNTHETIC FIRST",
  },
  "textedit-grow": synthetic,
  "textedit-push": synthetic,
  "textedit-wide-spacing": synthetic,
  "textedit-wrapped": { ...synthetic, page: 1, firstPage: "SYNTHETIC FIRST" },
  "textedit-overhang": { ...synthetic, original: "SYNTHETIC ÄÖÜ äöü ß", replacement: "ÖÄÜ äöü ß" },
  "textedit-cid-latin1": {
    ...synthetic,
    original: "SYNTHETIC ÄÖÜ äöü ß",
    replacement: "ÄÖÜ äöü ß",
  },
  // The W-9 disallows editing in its font. The replacement uses Noto Sans.
  "textedit-w9": {
    page: 0,
    original: "Before you begin.",
    replacement: "Before you start.",
    adjacent: "For guidance",
    overflow: "S",
    sample: [30, 80, 110, 98],
    minWidth: 50,
  },
  // The Healdsburg title stays centred as it shrinks.
  "textedit-centred": {
    page: 2,
    original: "Items",
    replacement: "Item",
    adjacent: "Public Comment",
    overflow: "I",
    sample: [95, 155, 180, 205],
    minWidth: 50,
  },
  "textedit-latin1": { ...synthetic, original: "SYNTHETIC ÄÖÜ ß", replacement: "GEPRÜFT ß" },
} satisfies Record<string, TextFixture>;

export async function textEditCheck(
  host: OpenCheckHost,
  phase: keyof typeof textFixtures,
  expected: string,
): Promise<void> {
  const fixture: TextFixture = textFixtures[phase];
  const { page, original, replacement, adjacent, sample, minWidth } = fixture;
  const passport = phase === "textedit-passport";
  const overhang = phase === "textedit-overhang";
  const wrapped = phase === "textedit-wrapped";
  const wideSpacing = phase === "textedit-wide-spacing";
  const grow = phase === "textedit-grow";
  const pushes = phase === "textedit-push";
  const w9 = phase === "textedit-w9";
  const centred = phase === "textedit-centred";
  const check = (name: string, ok: boolean) => report.check(name, ok, "text editing workflow");
  const [first, second] = expected.split("|");
  if (!first || !second) throw new Error("two disposable text fixture paths required");
  await host.open(first);
  await host.idle();
  if (passport) host.run("view.fitPage");
  host.viewer()!.goToPage(page);
  await host.idle();
  // idle() drains edits, not viewer frames. The edit command uses the page
  // reported by the viewer, so wait for the same page the reader sees.
  if (
    !(await settle(
      () =>
        host.viewer()?.idle === true &&
        document
          .querySelector('.navigation button[title="Go to page"]')
          ?.textContent?.trim()
          .startsWith(`${page + 1} /`) === true,
      SETTLE_MS,
    ))
  ) {
    throw new Error("the requested text-edit page did not settle");
  }
  const originalTab = host.tabs().find((tab) => tab.path === first)!;
  const field = () => document.querySelector<HTMLTextAreaElement>(".text-edit-popup textarea");
  const status = () =>
    document.querySelector<HTMLElement>(".text-edit-popup p[role=alert]")?.textContent ?? "";
  // A draft built to fill the line, in a character the fixture's font can
  // show. The count is not decoration: since 26.9.15 a box the reader has
  // not sized follows the text into the room after the run, so a draft only
  // has to be wider than the *room*, where 80 characters used only to have
  // to be wider than the run's own advance. Measured at `760e013` plus this
  // change, on the fixtures these phases are run with: 80 'I' now fit the
  // passport guide's vertical label, which holds 150, and 80 'l' fit the
  // W3C dummy's line -- both drafts had stopped being refused at all, and
  // only one of the two was found by running a phase. At 1,000 every one of
  // the five is refused, and refused for the room rather than for a
  // character bound (4,096) or a missing glyph.
  const overflow = fixture.overflow.repeat(1000);
  // The run's own characters, which is what a longer draft is built from
  // wherever one has to be accepted: a glyph the font lacks, or one wider
  // than the line has room for, would refuse it for a reason of its own.
  const own = [...original]
    .filter((ch) => ch.trim())
    .slice(0, 4)
    .join("");
  const target = () => {
    const targets = [...document.querySelectorAll<HTMLButtonElement>(".text-edit-run")];
    // A list label may precede the item body; select the authored text.
    return targets.find((button) =>
      [original + (wrapped ? " " : ""), replacement].some(
        (text) => button.getAttribute("aria-label") === `Edit: ${text}`,
      ),
    );
  };
  const start = async () => {
    const previous = target();
    host.run("edit.editText");
    // Discovery replaces the editor asynchronously. An old target can still
    // be visible while the command waits for the worker's fresh reply.
    if (
      !(await settle(() => {
        const current = target();
        return !!current && current !== previous && !current.disabled;
      }, SETTLE_MS))
    )
      throw new Error("fresh editable text targets did not appear");
    target()!.click();
    if (!(await settle(() => !!field() && document.activeElement === field(), 3000)))
      throw new Error("text input did not receive focus");
  };
  const read = async (index = page) =>
    String.fromCodePoint(
      ...(await call("page_text", { doc: host.edits()!.doc, page: filePage(index), crop: null }))
        .codes,
    );
  const untouched = page === 1 ? await read(0) : "";
  if (page === 1)
    check(
      "both source pages have their original text",
      untouched.includes(fixture.firstPage ?? original) && (await read(1)).includes(original),
    );
  if (pushes) {
    // Use the ordinary viewer gesture here. The remaining phases enter via the command.
    const changed = host.run("edit.doubleClickEdit");
    try {
      await doubleClick(host, page, 44, 56);
      if (!(await settle(() => !!field() && document.activeElement === field(), SETTLE_MS)))
        throw new Error("Double-click did not open the text editor");
    } finally {
      if (changed) host.run("edit.doubleClickSelect");
    }
  } else await start();
  check(
    "source text is offered for replacement",
    field()!.value === original + (wrapped ? " " : ""),
  );
  if (pushes) {
    // The line of `textedit-push.pdf` holds SYNTHETIC FIRST at 40 with 160
    // pt of room and SECOND COLUMN at 200. The draft below is 215.352 pt, so
    // the second run has to move 55.352 to 255.352, which the fixture's own
    // generator records and `text-edit-probe --roundtrip` measured. Nothing
    // here is visible anywhere but in the running application: the preview
    // the reader watches, and the status line that names what filled a line
    // when it cannot move any further.
    const preview = () =>
      document.querySelector<HTMLImageElement>(
        '.text-edit-popup img[alt="PDF preview of the replacement"]',
      );
    const type = async (text: string) => {
      field()!.value = text;
      field()!.dispatchEvent(new Event("input", { bubbles: true }));
      // 250 ms of debounce, then a worker round trip for the preview.
      await settle(() => status() !== "Preparing preview..." && status() !== "", SETTLE_MS);
    };
    const beforePush = await read();
    const longer = `${original} ${original}`;
    await type(longer);
    check(
      "a draft past the room on its line previews rather than refusing",
      status().startsWith("Preview:") && preview()?.hidden === false,
    );
    // Far past what the line can make room for even with the rest of it
    // moved: the page ends at 400 and SECOND COLUMN has 93 pt behind it.
    // Since 26.9.18 an untagged page wraps, and this line with SYNTHETIC
    // SECOND under it reads as one paragraph, so the refusal is the wrap's:
    // the lines it would add run off the page. It said "edge of the page"
    // while untagged text could not wrap at all.
    await type("S".repeat(1000));
    check(
      "a draft past what the line and its paragraph can make room for says it cannot wrap",
      status().includes("no room for more text on this line") &&
        status().includes("cannot wrap: its lines would move onto what is below it") &&
        preview()?.hidden !== false,
    );
    await type(longer);
    document.querySelector<HTMLButtonElement>(".text-edit-apply")!.click();
    await host.idle();
    const moved = await read();
    check(
      "the pushed line keeps the replacement and the run it moved",
      moved.includes(longer) && moved.includes("COLUMN"),
    );
    check("the line below the pushed one is untouched", moved.includes("SYNTHETIC SECOND"));
    host.run("edit.undo");
    await host.idle();
    check(
      "undo puts the whole line back",
      (await read()) === beforePush && (host.edits()?.state.text_edits?.length ?? 0) === 0,
    );
    return;
  }
  if (grow) {
    // The box the editor opens is the run's own advance, and it now follows
    // the text a reader types as far as the room after the line allows.
    // Nothing below can be seen anywhere but in the running application: the
    // preview and its dashed outline are what the reader reads, and the
    // status line is where a refusal names what filled the line.
    const preview = () =>
      document.querySelector<HTMLImageElement>(
        '.text-edit-popup img[alt="PDF preview of the replacement"]',
      );
    const width = () =>
      document.querySelector<HTMLInputElement>('.text-edit-popup input[aria-label="Width (pt)"]')!;
    const type = async (text: string) => {
      field()!.value = text;
      field()!.dispatchEvent(new Event("input", { bubbles: true }));
      // 250 ms of debounce, then a worker round trip for the preview.
      await settle(() => status() !== "Preparing preview..." && status() !== "", SETTLE_MS);
    };
    // Four of the run's own characters appended. `${original} AND MORE` was
    // tried first and is a worse draft: on `textedit-embedded.pdf` those
    // nine characters are wider than the 260 pt the line has, while sixteen
    // of the run's own fit, so the check failed on a fixture where growth
    // was working.
    await type(original + own);
    check(
      "a longer draft previews in a line with room after it",
      status().startsWith("Preview:") && preview()?.hidden === false,
    );
    await type(overflow);
    check(
      "a draft past the room says the line is full, not that the box is narrow",
      status().includes("no room for more text on this line") && !status().includes("the box"),
    );
    // A width the reader types is theirs from then on, and the refusal goes
    // back to naming the box they set.
    // Re-typing the number already there is still a reader typing a width.
    width().dispatchEvent(new Event("input", { bubbles: true }));
    await settle(() => status() !== "Preparing preview..." && status() !== "", SETTLE_MS);
    check(
      "a width the reader types hands the box back to them",
      status().includes("exceeds the box width") || status().includes("ink exceeds the box"),
    );
    await type(original + (wrapped ? " " : ""));
  }
  field()!.value = "DISCARDED DRAFT";
  document
    .querySelector<HTMLElement>(".text-edit-popup")!
    .dispatchEvent(
      new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }),
    );
  check("Escape returns focus to the selected text target", document.activeElement === target());
  target()!.click();
  check(
    "cancelled text is discarded when the target is reopened",
    field()!.value === original + (wrapped ? " " : ""),
  );
  field()!.value = replacement;
  const cancel = document.querySelector<HTMLButtonElement>(
    '.text-edit-popup button[aria-label="Cancel"]',
  )!;
  cancel.focus({ preventScroll: true });
  const cancelEnter = new KeyboardEvent("keydown", {
    key: "Enter",
    bubbles: true,
    cancelable: true,
  });
  cancel.dispatchEvent(cancelEnter);
  await host.idle();
  check(
    "Enter on Cancel does not apply the draft",
    !host.edits()!.dirty && (await read()).includes(original),
  );
  check("Enter on Cancel leaves button activation available", !cancelEnter.defaultPrevented);
  // Synthetic key events have no browser default click; exercise the
  // handler separately only after proving keydown did not take that action.
  cancel.click();
  target()!.click();
  check(
    "Cancel button discards the keyboard draft",
    field()!.value === original + (wrapped ? " " : "") && !host.edits()!.dirty,
  );
  const done = textEditDone();
  check(
    "the toolbar says text is being edited and offers Done",
    done !== null &&
      document
        .querySelector('[data-testid="editing"]')
        ?.textContent?.startsWith("Edit existing text") === true &&
      !document.querySelector(".text-editor")!.textContent?.includes("Edit existing text"),
  );
  done!.focus({ preventScroll: true });
  done!.click();
  if (!(await settle(() => !document.querySelector(".text-editor"), SETTLE_MS)))
    throw new Error("Done did not close text editing");
  check(
    "Done returns keyboard control to the PDF",
    document.activeElement === document.querySelector(".surface"),
  );
  check(
    "the toolbar no longer says text is being edited",
    await settle(() => textEditDone() === null, 1000),
  );
  // A tool's bare letter, pressed on the page: the window's handler takes
  // it from there (see `BINDINGS`). The unit tests call that handler
  // directly; this is the page reaching it.
  document
    .querySelector(".surface")!
    .dispatchEvent(new KeyboardEvent("keydown", { key: "c", bubbles: true, cancelable: true }));
  const armed = () => document.querySelector('[data-testid="armed"]')?.textContent ?? "";
  check(
    "c on the page arms the comment tool",
    await settle(() => armed().startsWith("Comment"), 1000),
  );
  [...document.querySelectorAll<HTMLButtonElement>(".tool-state button")]
    .find((button) => button.textContent?.trim() === "Cancel")
    ?.click();
  if (!(await settle(() => !document.querySelector('[data-testid="armed"]'), 1000)))
    throw new Error("Cancel did not put the comment tool away");
  if (passport) {
    const before = JSON.stringify(host.viewer()!.position);
    document.activeElement!.dispatchEvent(
      new KeyboardEvent("keydown", { key: "ArrowUp", bubbles: true, cancelable: true }),
    );
    check(
      "arrow keys scroll the PDF after Done",
      await settle(() => JSON.stringify(host.viewer()!.position) !== before, 1000),
    );
    host.viewer()!.goToPage(page);
    if (!(await settle(() => host.viewer()?.idle === true, SETTLE_MS)))
      throw new Error("returning after keyboard navigation did not settle");
  }
  await start();
  if (!(await settle(() => host.viewer()?.idle === true, SETTLE_MS)))
    throw new Error("text target layout did not settle");
  await pause(100);
  const hit = target()!.getBoundingClientRect();
  check(
    "the text target is visible and has area",
    hit.width > minWidth && hit.height > 5 && hit.top >= 0,
  );
  if (passport) {
    // Independent source matrix: 0 8 -8 0 382.6772 31.0394, on a
    // 555.591pt sheet. The source ink occupies this narrow vertical band.
    const viewer = host.viewer()!;
    const a = viewer.screenPoint(page, 374.6772, 473.8556),
      b = viewer.screenPoint(page, 384.6772, 524.5516);
    const editorRoot = document.querySelector<HTMLElement>(".text-editor")!;
    const editorBox = editorRoot.getBoundingClientRect();
    check("focusing the low label does not scroll the editor overlay", editorRoot.scrollTop === 0);
    check(
      "the vertical target follows the authored text matrix",
      hit.height > hit.width * 2 &&
        hit.left >= editorBox.left + a.x - 5 &&
        hit.right <= editorBox.left + b.x + 5 &&
        hit.top >= editorBox.top + a.y - 10 &&
        hit.bottom <= editorBox.top + b.y + 5,
    );
  }
  if (passport) {
    field()!.value = "DISCARDED OFFSCREEN DRAFT";
    host.viewer()!.goToStart();
    if (
      !(await settle(
        () => host.viewer()?.idle === true && host.viewer()!.position.page === 0,
        SETTLE_MS,
      ))
    )
      throw new Error("scrolling did not reach the first page");
    check("offscreen text targets leave keyboard navigation", target()!.hidden === true);
    const position = host.viewer()!.position;
    document
      .querySelector<HTMLElement>(".text-edit-popup")!
      .dispatchEvent(
        new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }),
      );
    check(
      "cancelling offscreen text focuses the PDF",
      document.activeElement === document.querySelector(".surface"),
    );
    check(
      "offscreen cancellation keeps the reading position",
      JSON.stringify(host.viewer()!.position) === JSON.stringify(position),
    );
    host.viewer()!.goToPage(page);
    if (
      !(await settle(() => host.viewer()?.idle === true && target()?.hidden === false, SETTLE_MS))
    )
      throw new Error("returning to the page did not restore its text target");
    target()!.click();
    check("offscreen cancellation discards the draft", field()!.value === original);
  }
  field()!.value = replacement;
  field()!.dispatchEvent(new Event("input", { bubbles: true }));
  // No Apply: switching tabs must drain the draft into its original document.
  await host.open(second);
  await host.idle();
  const otherTab = host.tabs().find((tab) => tab.id !== originalTab.id)!;
  check(
    "the other tab remains unedited",
    !host.edits()!.state.dirty && (host.edits()!.state.text_edits?.length ?? 0) === 0,
  );
  await host.activate(originalTab.id);
  await host.idle();
  check(
    "tab switching commits the typed replacement",
    host.edits()!.state.text_edits?.[0]?.replacement === replacement,
  );
  const pixels = async () => {
    if (!(await settle(() => host.viewer()?.idle === true, SETTLE_MS)))
      throw new Error("text tiles did not settle");
    await pause(100);
    const viewer = host.viewer()!,
      canvas = viewer.compositedSurface;
    const context = canvas?.getContext("2d", { willReadFrequently: true });
    if (!canvas || !context) throw new Error("text check needs a readable composited surface");
    const [x0, y0, x1, y1] = sample;
    const a = viewer.screenPoint(page, x0, y0);
    const b = viewer.screenPoint(page, x1, y1);
    const dpr = devicePixelRatio;
    const left = Math.round(a.x * dpr),
      top = Math.round(a.y * dpr);
    const width = Math.round((b.x - a.x) * dpr),
      height = Math.round((b.y - a.y) * dpr);
    if (
      left < 0 ||
      top < 0 ||
      width < 1 ||
      height < 1 ||
      left + width > canvas.width ||
      top + height > canvas.height
    )
      throw new Error(
        `text pixel sample is off screen: ${JSON.stringify({ left, top, width, height, canvasWidth: canvas.width, canvasHeight: canvas.height })}`,
      );
    const data = context.getImageData(left, top, width, height).data;
    if (!data.some((value, index) => index % 4 === 0 && value < 100))
      throw new Error("text pixel sample contains no ink");
    return data;
  };
  if (wrapped)
    check(
      "the journal retains the exact source space",
      host.edits()!.state.text_edits?.[0]?.original === original + " ",
    );
  if (page === 1) {
    check("the edit belongs to the second page", host.edits()!.state.text_edits?.[0]?.page === 1);
    check("editing page two preserves page one before saving", (await read(0)) === untouched);
  }
  // The wide gap separates two geometric columns in this untagged fixture.
  // Check the same reading order before/after undo, with fresh edited text.
  const selectedContains = (text: string) =>
    wideSpacing
      ? host.viewer()!.selectedText.trim() === `${text.split(" ")[0]} SYNTHETIC SECONDFIRST`
      : host.viewer()!.selectedText.includes(text);
  const editedPixels = await pixels();
  host.viewer()!.selectPage();
  if (!(await settle(() => selectedContains(replacement), SETTLE_MS)))
    throw new Error(
      `selection does not contain the replacement: ${JSON.stringify(host.viewer()!.selectedText)}`,
    );
  check("selection reads the unsaved replacement", !host.viewer()!.selectedText.includes(original));
  if (passport) {
    const selected = host.viewer()!.selectedText;
    for (let turn = 0; turn < 4; turn++) {
      const expectedRotation = (host.viewer()!.rotation + 1) % 4;
      host.run("view.rotateClockwise");
      await host.idle();
      if (host.viewer()!.rotation !== expectedRotation)
        throw new Error("the requested view rotation did not apply");
      host.viewer()!.selectPage();
      if (!(await settle(() => host.viewer()!.selectedText === selected, SETTLE_MS)))
        throw new Error("rotating the view changed mixed-direction selection order");
    }
    check("mixed-direction selection survives every view turn", true);
  }
  const edited = await read();
  if (adjacent === null) {
    check("unsaved extraction matches the entire edited line", edited.trim() === replacement);
  } else {
    check(
      "unsaved extraction sees replacement and preserves adjacent text",
      edited.includes(replacement) && !edited.includes(original) && edited.includes(adjacent),
    );
  }
  const matches = await call("search_page", {
    doc: host.edits()!.doc,
    page: filePage(page),
    query: replacement,
    options: { matchCase: true, wholeWord: false, regex: false },
  });
  check("unsaved search finds the replacement", matches.matches.length === 1);
  host.run("edit.undo");
  await host.idle();
  check(
    "undo restores source text",
    (await read()).includes(original) && !host.edits()!.state.dirty,
  );
  const originalPixels = await pixels();
  check(
    "undo repaints the original text on screen",
    originalPixels.length === editedPixels.length &&
      originalPixels.some((value, index) => value !== editedPixels[index]),
  );
  check("undo clears the stale selection", !host.viewer()!.selectedText);
  host.viewer()!.selectPage();
  if (!(await settle(() => selectedContains(original), SETTLE_MS)))
    throw new Error("selection did not return to source text after undo");
  host.run("edit.redo");
  await host.idle();
  check("redo restores edited text", (await read()).includes(replacement));
  const redoPixels = await pixels();
  check(
    "redo restores exactly the edited pixels",
    redoPixels.length === editedPixels.length &&
      redoPixels.every((value, index) => value === editedPixels[index]),
  );
  await start();
  if (w9 || centred) {
    // Where the editor puts the replacement's target, against where the
    // source's was (`hit`, measured above at the same scroll and zoom). A
    // left-aligned run keeps its left edge and a centred one its middle.
    const now = target()!.getBoundingClientRect();
    const middle = (box: DOMRect) => (box.left + box.right) / 2;
    if (w9)
      check(
        "the left-aligned replacement keeps its left edge",
        Math.abs(now.left - hit.left) < 1.5,
      );
    // The box is the one the editor opened, as wide as the source run,
    // so with a shorter text it stays where it was: text in the middle.
    else
      check(
        "the centred replacement's box keeps the line's middle",
        Math.abs(middle(now) - middle(hit)) < 1.5 && now.width > hit.width - 2,
      );
  }
  field()!.value = overflow;
  document.querySelector<HTMLButtonElement>(".text-edit-apply")!.click();
  let refused = false;
  try {
    await host.idle();
  } catch {
    refused = true;
  }
  check(
    "an overflowing draft is refused without changing the journal",
    refused && host.edits()!.state.text_edits?.[0]?.replacement === replacement,
  );
  // And refused for the room, not by some other guard. Without this the
  // check above is satisfied by a missing glyph or a character bound, which
  // is how two of these drafts could stop overflowing without anything
  // going red: they were still refused, just not by the box.
  check(
    "the overflowing draft is refused for the room on the line",
    status().includes("no room for more text on this line"),
  );
  document
    .querySelector<HTMLElement>(".text-edit-popup")!
    .dispatchEvent(
      new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }),
    );
  await host.idle();
  check(
    "cancelling a refused draft returns focus to its text target",
    document.activeElement === target(),
  );
  if (overhang) {
    await start();
    field()!.value = "ÄÖÜ äöü ß";
    field()!.dispatchEvent(new Event("input", { bubbles: true }));
    document.querySelector<HTMLButtonElement>(".text-edit-apply")!.click();
    let refusedInk = "";
    try {
      await host.idle();
    } catch (error) {
      refusedInk = String(error);
    }
    // The leading A overhangs its origin. Every edit has carried the editor's
    // layout since 26.9.9, and the layout insets such a line by its overhang
    // (0.0176 pt here) so its ink starts at the box's edge. The refusal this
    // once expected, "replacement ink would exceed the original text bounds",
    // is the byte-patch writer's, which the application no longer sends.
    check(
      "a shorter draft whose ink overhangs the left edge is inset into its box",
      refusedInk === "" && host.edits()!.state.text_edits?.[0]?.replacement === "ÄÖÜ äöü ß",
    );
    document
      .querySelector<HTMLElement>(".text-edit-popup")!
      .dispatchEvent(
        new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }),
      );
    await host.idle();
    host.run("edit.undo");
    await host.idle();
    check(
      "undo returns the line to the previous replacement",
      host.edits()!.state.text_edits?.[0]?.replacement === replacement &&
        (await read()).includes(replacement),
    );
  }
  host.run("file.save");
  await host.idle();
  if (!(await settle(() => !host.edits()?.state.dirty, SETTLE_MS)))
    throw new Error("text save did not finish");
  // A shorter replacement such as "Item" already occurs in "Items".
  check("saved and reopened text matches the unsaved revision", (await read()) === edited);
  if (page === 1) check("saving page two preserves page one", (await read(0)) === untouched);
  await host.activate(otherTab.id);
  await host.idle();
  check(
    "saving did not change the other document",
    (await read()).includes(original) && !host.edits()!.state.dirty,
  );
}

/**
 * The `find-replace` phase: the find bar's own field and buttons, on
 * `testdata/textedit-push.pdf`, whose words SYNTHETIC and SECOND are each
 * there twice, on two lines.
 *
 * `expected` is `document|directory`, the second an empty one for the copy
 * that *Replace all* within a selection is read back from.
 */
export async function findReplaceCheck(host: OpenCheckHost, expected: string): Promise<void> {
  const check = (name: string, ok: boolean) => report.check(name, ok, "find and replace");
  const [first, directory] = expected.split("|");
  if (!first || !directory)
    throw new Error("a disposable text fixture and a directory are required");
  await host.open(first);
  await host.idle();
  const at = <T extends HTMLElement>(id: string) =>
    document.querySelector<T>(`[data-testid="${id}"]`);
  const read = async () =>
    String.fromCodePoint(
      ...(await call("page_text", { doc: host.edits()!.doc, page: filePage(0), crop: null })).codes,
    );
  const until = async (what: string, met: () => boolean | undefined) => {
    if (!(await settle(() => met() === true, SETTLE_MS))) throw new Error(`waited for ${what}`);
  };
  const type = (field: HTMLInputElement, text: string) => {
    field.value = text;
    field.dispatchEvent(new Event("input", { bubbles: true }));
  };
  const press = async (id: string) => {
    await until(`${id} to be enabled`, () => at<HTMLButtonElement>(id)?.disabled === false);
    at<HTMLButtonElement>(id)!.click();
  };
  const search = () => host.status()?.search;
  const matched = (count: number) => () => !host.viewer()!.searching && search()?.total === count;

  host.run("find.open");
  await until("the find bar", () => at("replace-with") !== null);
  type(document.querySelector<HTMLInputElement>("input.find")!, "synthetic");
  await until("two matches", matched(2));
  check("the search goes to the first match", search()?.index === 1);
  type(at<HTMLInputElement>("replace-with")!, "EDITED");
  await press("replace-one");
  await until("one replacement", () => host.edits()!.state.text_edits?.length === 1);
  await until("one match left", matched(1));
  const once = await read();
  check(
    "Replace changes the match shown and no other",
    once.includes("EDITED FIRST") && once.includes("SYNTHETIC SECOND"),
  );
  await until("the next match", () => search()?.index === 1);
  await press("replace-one");
  await until("both replacements", () => host.edits()!.state.text_edits?.length === 2);
  check("and then the next", (await read()).includes("EDITED SECOND"));
  host.run("edit.undo");
  host.run("edit.undo");
  await host.idle();
  check("each has its own undo", !host.edits()!.state.dirty);

  await until("the matches again", matched(2));
  await press("replace-all");
  await until("every replacement", () => host.edits()!.state.text_edits?.length === 2);
  const all = await read();
  check(
    "Replace all changes every match",
    all.includes("EDITED FIRST") && all.includes("EDITED SECOND") && !all.includes("SYNTHETIC"),
  );
  check("the next line is as it was", all.includes("SECOND COLUMN"));
  host.run("edit.undo");
  await host.idle();
  check(
    "one undo takes all of them back",
    !host.edits()!.state.dirty && (await read()).includes("SYNTHETIC FIRST"),
  );

  // Only the second SYNTHETIC selected, at 40 to 108 pt on the line 90 pt down.
  await until("the matches of the whole document", matched(2));
  await doubleClick(host, 0, 44, 86);
  host.run("find.inSelection");
  await until("the match in the selection", matched(1));
  const scope = host.viewer()!.searchScopeRanges ?? [];
  const letters = [...(await read())];
  const confined = scope.map((range) => letters.slice(range.from, range.to).join(""));
  const starts = letters.join("").lastIndexOf("SYNTHETIC");
  check(
    "the search is confined to the second match, which is selected",
    confined.join("|") === "SYNTHETIC" && scope[0]?.from === starts && starts > 0,
  );
  await press("replace-all");
  await until("the replacement in the selection", () => !!host.edits()!.state.text_edits?.length);
  await host.idle();
  const within = await read();
  check(
    "Replace all within a selection leaves the match outside it",
    within.includes("SYNTHETIC FIRST") && within.includes("EDITED SECOND"),
  );
  const original = host.tabs().find((tab) => tab.path === first);
  if (!original) throw new Error("the fixture has no tab");
  const copy = `${directory}/replaced.pdf`;
  host.answerSave(copy);
  host.run("file.saveCopy");
  await host.idle();
  await host.open(copy);
  await host.idle();
  const saved = await read();
  check(
    "the saved copy has that one replacement when it is opened",
    host.tabs().length === 2 &&
      !host.edits()!.state.dirty &&
      saved.includes("SYNTHETIC FIRST") &&
      saved.includes("EDITED SECOND"),
  );
  await host.activate(original.id);
  await host.idle();
  check("the original is still unsaved", host.edits()!.state.dirty);
  host.run("edit.undo");
  await host.idle();
  const undone = await read();
  check(
    "one undo restores both lines of the original and clears its unsaved mark",
    !host.edits()!.state.dirty &&
      undone.includes("SYNTHETIC FIRST") &&
      undone.includes("SYNTHETIC SECOND"),
  );

  // More than the line has room for: said, and nothing changed. The undo let
  // go of the selection and of its search, so the words are searched again.
  host.run("find.open");
  await until("the find bar again", () => at("replace-with") !== null);
  type(document.querySelector<HTMLInputElement>("input.find")!, "synthetic");
  await until("the matches once more", matched(2));
  type(at<HTMLInputElement>("replace-with")!, "W".repeat(400));
  await press("replace-all");
  await until("the reason", () => document.body.textContent?.includes("2 not replaced: "));
  check("a replacement with no room is refused with its reason", !host.edits()!.state.dirty);

  host.run("find.regex");
  await until("replacing to be off", () => at<HTMLButtonElement>("replace-all")?.disabled);
  check("a regular expression cannot be replaced", at<HTMLButtonElement>("replace-one")!.disabled);
  host.run("find.regex");
}
