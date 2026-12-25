/**
 * The tabs phases: a row of tabs, their order and turns, and the page strip's
 * menu.
 *
 * One part of the open check, split out of `opencheck.ts` on 2026-12-06,
 * which runs it; that file says what the check is and how it is run.
 */

import { emit } from "@tauri-apps/api/event";
import { PROGRESS_EVENT as PRINT_PROGRESS, type Printing } from "../printing";
import { call } from "../ipc";
import { filePage } from "../pages";
import { DESTINATION_MARGIN_PT } from "../outline";
import { placedBox } from "../text";
import { pause, settle } from "../checkreport";
import { basename } from "../paths";
import { isLinux, isMac } from "../keys";
import type { OpenCheckHost } from "../opencheck";
import { report, SETTLE_MS, name, sideProbe, sidebars } from "./common";

/** Cut must leave a reply attached to the same saved annotation. */
async function checkReplyCut(host: OpenCheckHost): Promise<void> {
  await host.apply((e) =>
    e.mark("note", e.state.pages[0]!.id, [15, 15, 39, 39], [], "Thread parent"),
  );
  host.run("file.save");
  await host.idle();
  const scan = () => call("document_comments", { doc: host.edits()!.doc });
  const parent = (await scan()).items.find((item) => item.body === "Thread parent");
  if (!parent?.object) throw new Error("saved thread parent is missing");
  const object = parent.object;
  await host.apply((e) => e.reply(e.state.pages[0]!.id, object, parent.rect, "Thread reply"));
  const mark = host.edits()!.state.marks.find((item) => item.note === "Thread reply");
  if (!mark) throw new Error("new reply is missing");
  host.viewer()!.showMark(mark.id);
  const field = host.viewer()!.markNoteField;
  field.focus();
  const words = field.firstChild!;
  const range = document.createRange();
  range.setStart(words, 7);
  range.setEnd(words, 12);
  document.getSelection()!.removeAllRanges();
  document.getSelection()!.addRange(range);
  field.dispatchEvent(
    new KeyboardEvent("keydown", { key: "b", ctrlKey: true, bubbles: true, cancelable: true }),
  );
  const toolbar = field.closest('[role="dialog"]')!.querySelector(".comment-formatting")!;
  toolbar.querySelector<HTMLButtonElement>('[aria-label="More formatting"]')!.click();
  toolbar.querySelector<HTMLButtonElement>('[aria-label="Strikethrough"]')!.click();
  toolbar.querySelector<HTMLButtonElement>('[aria-label="Superscript"]')!.click();
  host.run("edit.cutMark");
  await host.idle();
  const retained = host.edits()!.state.marks.some((item) => item.id === mark.id && item.is_reply);
  const refusal =
    document.body.textContent?.includes("A reply must stay with its comment") === true;
  report.check(
    "cutting a reply explains the refusal and keeps the original",
    retained && refusal,
    `retained ${retained}, refused ${refusal}`,
  );
  host.run("file.save");
  await host.idle();
  const { items } = await scan();
  const savedParent = items.find((item) => item.body === "Thread parent");
  const savedReply = items.find((item) => item.body === "Thread reply");
  report.check(
    "the reopened reply keeps bold, strikethrough and superscript on the selected word",
    JSON.stringify(savedReply?.styles) === "[[7,12,41]]",
    JSON.stringify(savedReply?.styles) ?? "missing",
  );
  report.check(
    "the saved and reopened reply still belongs to its parent comment",
    !!savedParent && savedReply?.reply_to === savedParent.id,
    `reply to ${savedReply?.reply_to}, parent ${savedParent?.id}`,
  );
}

/** Refused notes stay with their panes through focus changes and an explicit reload. */
async function checkSplitDrafts(host: OpenCheckHost, path: string): Promise<void> {
  await host.open(path);
  host.run("view.moveToOtherSide");
  const { mountedAreas, settled, focusedSide, rows, frontOf, check } = sideProbe(host);
  await settled("two mounted panes", () => mountedAreas() === 2 && focusedSide() === "right");
  const editNote = async (words: string) => {
    await host.apply((edits) =>
      edits.mark("textbox", edits.state.pages[0]!.id, [50, 100, 220, 140], [], "Original"),
    );
    const mark = host.edits()!.state.marks.at(-1)!;
    const viewer = host.viewer()!;
    viewer.showMark(mark.id);
    const field = viewer.markNoteField;
    field.value = words;
    field.dispatchEvent(new Event("input", { bubbles: true }));
    return field;
  };
  const otherSide = async (side: string) => {
    host.run("view.focusOtherSide");
    await settled("focus on " + side, () => focusedSide() === side);
  };
  const stop = () => document.querySelector('[data-testid="stop-printing"]');
  const printLine = () => document.querySelector('[data-testid="print-progress"]')?.textContent;
  await emit<Printing>(PRINT_PROGRESS, { sent: 0, of: 4, state: "printing" });
  await settled("active print job", () => !!stop());
  await otherSide("left");
  check(
    "Stop and print progress follow the window across panes",
    !!stop() && printLine()?.includes("1 of 4") === true,
  );
  await emit<Printing>(PRINT_PROGRESS, { sent: 4, of: 4, state: "sent" });
  await settled("completed print job", () => !stop());
  await otherSide("right");
  check(
    "returning to the first pane cannot restore an active print job",
    !stop() && !document.querySelector(".document-name")?.textContent?.includes("Printing side"),
  );
  const right = await editNote("Right \u0627");
  const visible = frontOf("left");
  const hidden = rows("left").find((id) => id !== visible);
  if (hidden === undefined) throw new Error("missing hidden tab beside the draft");
  await host.close(hidden);
  check(
    "closing a clean hidden tab preserves the visible refused draft",
    !host.tabs().some((tab) => tab.id === hidden) &&
      right.isConnected &&
      right.value === "Right \u0627" &&
      !right.readOnly,
  );
  await host.close(visible);
  check(
    "closing the opposite visible tab mounts its neighbour beside an invalid draft",
    mountedAreas() === 2 &&
      frontOf("left") !== visible &&
      right.isConnected &&
      right.value === "Right \u0627",
  );
  if (focusedSide() !== "left") await otherSide("left");
  await otherSide("right");
  check(
    "the refused right-hand draft is still editable on return",
    host.viewer()?.markNoteField === right &&
      right.isConnected &&
      right.value === "Right \u0627" &&
      !right.readOnly,
  );
  const partner = host.tabs().find((tab) => tab.id !== host.edits()?.doc)!;
  host.run("file.compareWith", name(partner.path).replace(/\.pdf$/i, ""));
  await host.idle();
  await host.openings();
  await host.idle();
  check(
    "comparison stops when a visible pane refuses its draft",
    !host.viewer()?.differenceMarks &&
      !host.beside()?.differenceMarks &&
      right.value === "Right \u0627",
  );
  right.value = "Corrected right";
  right.dispatchEvent(new Event("input", { bubbles: true }));
  host.run("file.save");
  await host.idle();
  let saved = host.edits()!.doc;
  const comments = await call("document_comments", { doc: saved });
  check(
    "the corrected pane draft reaches the reopened file",
    comments.items.some((item) => item.body === "Corrected right") && !host.edits()?.dirty,
  );
  await editNote("Second right note");
  await otherSide("left");
  const left = await editNote("Keep \u0628");
  await otherSide("right");
  const panels = host.saveSuggestions().length;
  host.answerSave(""); // Cancel at the picker after settling only the active PDF.
  host.run("file.saveCopy");
  await host.idle();
  check(
    "Save a Copy reaches its picker with a refused draft in the other PDF",
    host.saveSuggestions().length === panels + 1 && left.value === "Keep \u0628",
  );
  host.run("file.save");
  await host.idle();
  const reopened = host.edits()!.doc;
  const written = await call("document_comments", { doc: reopened });
  check(
    "saving the right PDF reopens its new bytes while the left has a refused draft",
    reopened !== saved &&
      !host.edits()!.dirty &&
      written.items.some((item) => item.body === "Second right note"),
  );
  saved = reopened;
  await editNote("Discard \u0627");
  host.run("file.reload");
  const confirm = () => document.querySelector<HTMLButtonElement>('[data-testid="offer-reload"]');
  await settled("the reload confirmation for a refused draft", () => !!confirm());
  check(
    "asking to reload keeps the existing file and draft",
    host.edits()?.doc === saved && host.viewer()?.markNoteField.value === "Discard \u0627",
  );
  const surface = host.viewer()!.markNoteField.closest(".surface");
  confirm()!.click();
  await Promise.resolve();
  check(
    "only the confirmed document is held while its replacement opens",
    host.edits()?.doc === saved &&
      surface?.hasAttribute("inert") === true &&
      !left.closest("[inert]"),
  );
  let editedAfterConfirmation = false;
  await host.apply((edits) => {
    editedAfterConfirmation = true;
    return edits.rotate(edits.state.pages[0]!.id, 1);
  });
  check("confirmed discard rejects edits submitted during acquisition", !editedAfterConfirmation);
  await settled("the confirmed reload", () => host.edits()?.doc !== saved && !!host.viewer());
  check(
    "confirmed reload reads the file again and discards only that document's edits",
    host.edits()?.dirty === false &&
      host.edits()?.state.marks.length === 0 &&
      host.viewer()?.markOpen === -1,
  );
  await otherSide("left");
  check(
    "the unrelated pane kept its own refused draft",
    host.viewer()?.markOpen !== -1 &&
      host.viewer()?.markNoteField === left &&
      left.value === "Keep \u0628" &&
      !left.readOnly,
  );
}

/** The `thumbnail-menu` phase. */
export async function thumbnailMenuCheck(host: OpenCheckHost, expected: string): Promise<void> {
  const [first] = expected.split("|");
  if (!first) throw new Error("a disposable fixture path is required");
  await host.open(first);
  await host.idle();
  const words = async () => {
    const model = host.edits()!;
    return Promise.all(
      model.state.pages.map(async (_, index) =>
        (await call("page_text", { doc: model.doc, page: filePage(index), crop: null })).codes.join(
          ",",
        ),
      ),
    );
  };
  const before = await words();
  if (before.length !== 4 || new Set(before).size !== 4)
    throw new Error("four distinct pages required");
  host.viewer()!.setSpread({ columns: 2, coverAlone: false, rightToLeft: false, continuous: true });
  host.run("view.showThumbnails");
  const row = document.querySelector<HTMLElement>('[data-sidebar-panel="pages"] [data-page="1"]');
  if (!row) throw new Error("second thumbnail missing");
  row.focus();
  row.dispatchEvent(
    new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: 40, clientY: 80 }),
  );
  const popup = document.querySelector<HTMLElement>('.context-menu[role="menu"]');
  report.check(
    "the open menu receives the thumbnail's keyboard focus",
    document.activeElement === popup,
    document.activeElement?.getAttribute("role") ?? "no focus",
  );
  for (const key of ["ArrowDown", "Enter"]) {
    document.activeElement?.dispatchEvent(
      new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true }),
    );
  }
  const turned = await settle(() => host.edits()?.state.pages[1]?.turns === 1, SETTLE_MS);
  report.check(
    "keyboard rotation changes only the thumbnail that opened the menu",
    turned && host.edits()!.state.pages.every((p, i) => p.turns === (i === 1 ? 1 : 0)),
    JSON.stringify(host.edits()?.state.pages.map((page) => page.turns)),
  );
  host.run("edit.undo");
  if (!(await settle(() => host.edits()?.dirty === false, SETTLE_MS)))
    throw new Error("undo keyboard rotation did not land");
  row.dispatchEvent(
    new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: 40, clientY: 80 }),
  );
  const menu = document.querySelectorAll<HTMLElement>('.context-menu [role="menuitem"]');
  const remove = Array.from(menu).find((item) => item.textContent?.trim() === "Delete page");
  if (!remove) throw new Error("delete command missing");
  report.check(
    "the clicked page shares a row with the first",
    host.viewer()!.position.page === 0,
    String(host.viewer()!.position.page),
  );
  remove.click();
  if (!(await settle(() => host.edits()?.state.pages.length === 3, SETTLE_MS)))
    throw new Error("delete did not land");
  const original = host.edits()!.doc;
  host.run("file.save");
  await host.idle();
  const after = await words();
  report.check(
    "saved facing-page deletion keeps pages one, three and four",
    host.edits()!.doc !== original &&
      JSON.stringify(after) === JSON.stringify([before[0], before[2], before[3]]),
    `saved page order: ${after.map((label) => before.indexOf(label) + 1).join(", ")}`,
  );
  const viewer = host.viewer()!;
  viewer.setSpread({ columns: 1, coverAlone: false, rightToLeft: false, continuous: true });
  viewer.setZoomFixed(1);
  viewer.goToDestination(0, viewer.pageSize(0).height_pt - 60);
  if (
    !(await settle(
      () => viewer.position.page === 0 && viewer.pageInView()?.number === 2,
      SETTLE_MS,
    ))
  ) {
    throw new Error("the viewport must show page two with the end of page one above it");
  }
  host.run("edit.deletePage");
  if (!(await settle(() => host.edits()?.state.pages.length === 2, SETTLE_MS)))
    throw new Error("delete did not land");
  host.run("file.save");
  await host.idle();
  const remaining = await words();
  report.check(
    "Delete in continuous view removes the page shown in the header",
    JSON.stringify(remaining) === JSON.stringify([before[0], before[3]]),
    `saved pages: ${remaining.map((label) => before.indexOf(label) + 1).join(", ")}`,
  );

  const page = host.viewer()!.frontPageId!;
  const notes = ["Paste check A", "Paste check B"];
  for (const note of notes)
    await host.apply((e) => e.mark("square", page, [30, 50, 80, 90], [], note));
  host.viewer()!.pick(
    host
      .edits()!
      .state.marks.filter((mark) => notes.includes(mark.note))
      .map((mark) => mark.id),
  );
  const saving = host.edits()!.doc;
  host.run("edit.copyMark");
  host.run("edit.pasteMark");
  host.run("file.save");
  await host.idle();
  const comments = await call("document_comments", { doc: host.edits()!.doc });
  const copies = notes.map((note) => comments.items.filter((item) => item.body === note).length);
  report.check(
    "an immediate Save reopens both originals and both pasted marks",
    saving !== host.edits()!.doc && copies.every((count) => count === 2),
    JSON.stringify(copies),
  );

  const clean = host.edits()!;
  host.run("edit.pasteMark");
  window.dispatchEvent(
    new KeyboardEvent("keydown", {
      key: "s",
      metaKey: isMac(),
      ctrlKey: !isMac(),
      bubbles: true,
      cancelable: true,
    }),
  );
  await host.idle();
  const saved = await call("document_comments", { doc: host.edits()!.doc });
  report.check(
    "the Save shortcut includes the first paste into a clean journal",
    clean !== host.edits() &&
      notes.every((note) => saved.items.filter((item) => item.body === note).length === 3),
    String(saved.items.length),
  );

  const model = host.edits()!,
    target = host.viewer()!.frontPageId!;
  const pictureNote = "Cut picture check";
  await host.apply((e) =>
    e.placePicture(
      target,
      [30, 50, 80, 90],
      { width: 1, height: 1, rgba: new Uint8Array([100, 120, 140, 255]) },
      pictureNote,
    ),
  );
  const picture = model.state.marks.find((mark) => mark.note === pictureNote)!;
  const openPicture = async () => {
    host.viewer()!.showMark(picture.id);
    if (!(await settle(() => host.viewer()?.markOpen === picture.id, SETTLE_MS)))
      throw new Error("picture popup did not open");
  };
  await openPicture();
  if (!host.run("edit.copyMark") || !host.run("edit.pasteMark") || !host.run("edit.undo")) {
    throw new Error("Copy, Paste and Undo must all be available");
  }
  await settle(() => !model.hasPendingMarks && model.state.can_redo, SETTLE_MS);
  report.check(
    "Undo after Paste keeps the original picture",
    model.state.marks.length === 1 &&
      model.state.marks[0]?.id === picture.id &&
      model.state.can_redo,
    String(model.state.marks.length),
  );
  host.run("edit.redo");
  const restored = await settle(() => model.state.marks.length === 2, SETTLE_MS);
  report.check(
    "Redo restores the pasted picture alongside the original",
    restored &&
      model.state.marks.every((mark) => mark.kind === "picture" && mark.note === pictureNote),
    model.state.marks.map((mark) => mark.kind).join(),
  );
  host.run("edit.undo");
  if (!(await settle(() => model.state.marks.length === 1, SETTLE_MS)))
    throw new Error("Undo did not remove the pasted picture");
  await openPicture();
  if (!host.run("edit.cutMark") || !host.run("edit.pasteMark") || !host.run("file.save")) {
    throw new Error("Cut, Paste and Save must all be available");
  }
  await host.idle();
  const cut = await call("document_comments", { doc: host.edits()!.doc });
  const pictures = cut.items.filter((item) => item.body === pictureNote);
  report.check(
    "Cut then Paste then Save reopens the moved picture and all six shapes",
    host.edits() !== model &&
      pictures.length === 1 &&
      pictures[0]!.rect[0] > picture.quads[0]! &&
      cut.items.length === 7 &&
      notes.every((note) => cut.items.filter((item) => item.body === note).length === 3),
    JSON.stringify({ pictureRects: pictures.map((item) => item.rect), marks: cut.items.length }),
  );

  const reading = host.viewer()!;
  reading.setSpread({ columns: 2, coverAlone: false, rightToLeft: false, continuous: true });
  reading.setZoomFixed(0.4);
  reading.goToStart();
  await settle(() => reading.idle, SETTLE_MS);
  const surface = reading.markNoteField.closest<HTMLElement>(".surface")!;
  const bounds = surface.getBoundingClientRect();
  const points = await Promise.all(
    [0, 1].map(async (slot) => {
      const text = await reading.unturnedText(slot);
      const box = text && placedBox(text.boxes, slot === 0 ? 0 : text.codes.length - 1);
      if (!box) throw new Error("the page must contain selectable text");
      const point = reading.screenPoint(
        slot,
        slot === 0 ? box.left : box.right,
        (box.top + box.bottom) / 2,
      );
      return { clientX: bounds.left + point.x, clientY: bounds.top + point.y };
    }),
  );
  for (const [event, point] of [
    ["pointerdown", points[0]],
    ["pointermove", points[1]],
    ["pointerup", points[1]],
  ] as const) {
    surface.dispatchEvent(
      new PointerEvent(event, {
        ...point,
        pointerId: 1,
        button: 0,
        buttons: event === "pointerup" ? 0 : 1,
        isPrimary: true,
        bubbles: true,
        cancelable: true,
      }),
    );
  }
  if (
    !(await settle(() => (host.status()?.selected ?? 0) > 0, SETTLE_MS)) ||
    (await reading.selectionQuadsByPage())?.length !== 2
  )
    throw new Error("a two-page text selection is required");
  host.run("edit.highlightSelection");
  host.run("file.save");
  await host.idle();
  const highlighted = await call("document_comments", { doc: host.edits()!.doc });
  const pages = highlighted.items
    .filter((item) => item.kind === "highlight")
    .map((item) => item.page)
    .sort();
  report.check(
    "Save after a multi-page highlight writes both pages",
    pages.join() === "0,1",
    pages.join(),
  );
}

/** The `tabs-rotation` phase. */
export async function tabsRotationCheck(host: OpenCheckHost, expected: string): Promise<void> {
  const [first] = expected.split("|");
  if (!first) throw new Error("a disposable fixture path is required");
  await host.open(first);
  await host.idle();
  const viewer = host.viewer()!;
  const page = host.edits()!.state.pages.length - 1;
  if (page < 2) throw new Error("rotation check needs at least three pages");
  const quiet = async () => {
    if (!(await settle(() => viewer.idle, SETTLE_MS))) throw new Error("rotation did not settle");
    await pause(100);
  };
  // Learn the unequal preceding sheets before changing their layout.
  for (let index = 0; index <= page; index++) {
    viewer.goToPage(index);
    await quiet();
  }
  for (const fit of ["page", "width"] as const) {
    viewer.goToPage(page);
    viewer.setFit(fit);
    viewer.goToPage(page);
    await quiet();
    for (let turn = 1; turn <= 4; turn++) {
      const expectedRotation = (viewer.rotation + 1) % 4;
      host.run("view.rotateClockwise");
      await host.idle();
      await quiet();
      if (viewer.rotation !== expectedRotation)
        throw new Error(`rotation did not apply for ${fit}, turn ${turn}`);
      const rotated = viewer.currentZoom;
      // A reader can explicitly return to the target and refit it. The
      // rotation itself must choose that same scale without this correction.
      viewer.goToPage(page);
      viewer.setFit(fit);
      viewer.goToPage(page);
      await quiet();
      report.check(
        `rotation keeps ${fit} on the last sheet, turn ${turn}`,
        Math.abs(rotated - viewer.currentZoom) < 0.001,
        JSON.stringify({ rotated, refitted: viewer.currentZoom }),
      );
    }
  }
  viewer.goToPage(page);
  viewer.setFit("page");
  viewer.goToPage(page);
  await quiet();
  const fitted = viewer.currentZoom;
  const retained = host.edits()!.state.pages[page]!.id;
  for (let slot = page - 1; slot >= 0; slot--) {
    host.run("edit.movePageUp");
    await host.idle();
    await quiet();
    report.check(
      `moving the reading sheet to slot ${slot} keeps its fit`,
      host.edits()!.state.pages[slot]?.id === retained &&
        viewer.pageOrder[slot]?.id === retained &&
        Math.abs(viewer.currentZoom - fitted) < 0.001,
      JSON.stringify({ fitted, moved: viewer.currentZoom }),
    );
  }
}

/** The `tabs-position` phase. */
export async function tabsPositionCheck(host: OpenCheckHost, expected: string): Promise<void> {
  const [first, second] = expected.split("|");
  if (!first || !second) throw new Error("two disposable fixture paths required");
  await host.open(first);
  await host.idle();
  const firstTab = host.tabs().find((tab) => tab.path === first)!;
  const lastPage = host.edits()!.state.pages.length - 1;
  if (lastPage < 2) throw new Error("position check needs at least three pages");
  const quiet = async () => {
    if (!(await settle(() => host.viewer()?.idle === true, SETTLE_MS)))
      throw new Error("position did not settle");
    await pause(100);
  };
  for (const page of [1, lastPage]) {
    for (const fit of ["page", "width", "none"] as const) {
      const before = host.viewer()!;
      before.goToPage(page);
      await quiet();
      if (fit === "none") before.setZoomFixed(1.25);
      else before.setFit(fit);
      if (page === 1) before.goToDestination(page, 240 + DESTINATION_MARGIN_PT);
      else before.goToPage(page);
      await quiet();
      const saved = { ...before.position, zoom: before.currentZoom, fit: before.fitMode };
      const point = before.screenPoint(page, 50, 50);
      for (let round = 0; round < 2; round++) {
        await host.open(second);
        await host.idle();
        const away = host.edits();
        if (!away || away.doc === firstTab.id || host.path() !== second)
          throw new Error("tab position check did not leave the first document");
        await host.activate(firstTab.id);
        await host.idle();
        if (host.edits()?.doc !== firstTab.id || host.path() !== first)
          throw new Error("tab position check did not return to the first document");
        await quiet();
        const after = host.viewer()!;
        const actual = { ...after.position, zoom: after.currentZoom, fit: after.fitMode };
        const returned = after.screenPoint(page, 50, 50);
        report.check(
          `tab position page ${page + 1}, ${fit}, round ${round + 1}`,
          actual.page === saved.page &&
            Math.abs(actual.top - saved.top) < 1 &&
            Math.abs(actual.zoom - saved.zoom) < 0.001 &&
            actual.fit === saved.fit &&
            Math.abs(point.x - returned.x) < 1 &&
            Math.abs(point.y - returned.y) < 1,
          JSON.stringify({ saved, actual, point, returned }),
        );
      }
    }
  }
}

/** The `tabs` phase. */
export async function tabsCheck(host: OpenCheckHost, expected: string): Promise<void> {
  const check = (name: string, ok: boolean) =>
    report.check(name, ok, `${host.tabs().length} tabs, active ${basename(host.path())}`);
  const [first, second, alias, extra, fourth] = expected.split("|");
  if (!first || !second || !alias || !extra || !fourth || first === second)
    throw new Error("two distinct fixtures and an alias required");
  report.emit("[tabs] opening the first fixture");
  await host.open(first);
  const a = host.tabs()[0];
  if (!a || !host.viewer()) throw new Error("first document did not open");
  report.emit("[tabs] editing the first tab");
  host.viewer()!.setZoomFixed(1.25);
  host.run("edit.rotatePageClockwise");
  if (!(await settle(() => host.edits()?.state.dirty === true, SETTLE_MS)))
    throw new Error("rotation did not reach the document");
  host.run("edit.addComment");
  document
    .querySelector(".surface")
    ?.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
  if (!(await settle(() => (host.viewer()?.markOpen ?? -1) >= 0, SETTLE_MS)))
    throw new Error("note did not open");
  const note = host.viewer()!.markNoteField;
  note.value = "Synthetic tab note";
  note.dispatchEvent(new Event("input", { bubbles: true }));
  report.emit("[tabs] opening the second fixture");
  await host.open(second);
  const b = host.tabs().find((tab) => tab.id !== a.id);
  check("both documents retain a tab", host.tabs().length === 2 && !!b);
  check(
    "the second tab has no inherited edits",
    host.edits()?.state.dirty === false && host.edits()?.state.marks.length === 0,
  );
  if (!b) return;
  const background = document.getElementById(`document-tab-${a.id}`);
  background?.dispatchEvent(
    new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: 30, clientY: 80 }),
  );
  const tabActions = Array.from(
    document.querySelectorAll<HTMLElement>('.context-menu [role="menuitem"]'),
  );
  // Four since 26.9.18 added *Close all tabs* after the separator; this
  // phase was not run again until the 26.9.21 release, which found it red.
  // Five since 26.10.2 added *Copy file name* below the path. Eight since
  // the three moves joined it with the two sides, declared with them. Ten
  // since 7.4 (2026-10-15) added the close entries that close something:
  // the clicked tab is the first of two, so *Close other tabs* and *to the
  // right* are there and *to the left* is not. Found red on the first
  // Windows run after 7.4, 2026-10-16; this phase had not run since.
  // The reveal entry is named per platform, spelled here rather than read
  // from `revealTitle`; Linux's "Show in Folder" was missing from this
  // check until its first Linux run, 2026-10-18.
  const wanted = [
    "Copy file path",
    "Copy file name",
    "Move to start",
    "Move to end",
    "Move to right side",
    "Close",
    "Close other tabs",
    "Close tabs to the right",
    "Close all tabs",
  ];
  report.check(
    "tab menu offers reveal, copy path, copy name, the three moves, and the closes that close something",
    tabActions.length === 1 + wanted.length &&
      tabActions[0]?.textContent ===
        (isMac() ? "Show in Finder" : isLinux() ? "Show in Folder" : "Show in Explorer") &&
      wanted.every((text, at) => tabActions[at + 1]?.textContent === text),
    tabActions.map((item) => item.textContent).join(" | "),
  );
  check("right-clicking a background tab keeps the active document", host.edits()?.doc === b.id);
  check(
    "the header does not repeat the document filename",
    !document.querySelector("header .title"),
  );
  let copiedPath = "";
  // eslint-disable-next-line @typescript-eslint/unbound-method -- saved to be put back on the same object
  const clipboardWrite = navigator.clipboard.writeText;
  try {
    navigator.clipboard.writeText = async (value) => {
      copiedPath = value;
    };
    tabActions[1]?.click();
    await pause(50);
    check(
      "copy path uses the clicked background tab",
      copiedPath === first && host.edits()?.doc === b.id,
    );
    // The menu closed on that click, so the name entry needs it opened again.
    background?.dispatchEvent(
      new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: 30, clientY: 80 }),
    );
    document.querySelectorAll<HTMLElement>('.context-menu [role="menuitem"]')[2]?.click();
    await pause(50);
    check(
      "copy name copies the clicked tab's file name alone",
      copiedPath === name(first) && copiedPath !== first && host.edits()?.doc === b.id,
    );
  } finally {
    navigator.clipboard.writeText = clipboardWrite;
  }
  const commands = [...document.querySelectorAll("button")].find(
    (b) => b.textContent === "Commands",
  );
  const paletteInput = document.querySelector<HTMLInputElement>(".tpdf-palette input");
  if (!commands || !paletteInput) throw new Error("palette controls missing");
  const enter = () =>
    paletteInput.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
  const askExtract = () => {
    commands.click();
    paletteInput.value = "Extract pages...";
    paletteInput.dispatchEvent(new Event("input", { bubbles: true }));
    enter();
    if (!paletteInput.getAttribute("aria-label")?.startsWith("Extract pages:"))
      throw new Error("no extract question");
    paletteInput.value = "1";
    paletteInput.dispatchEvent(new Event("input", { bubbles: true }));
  };
  askExtract();
  const button = document.getElementById(`document-tab-${a.id}`);
  button?.click();
  if (!(await settle(() => host.path() === first && !!host.viewer(), SETTLE_MS)))
    throw new Error("clicking the first tab did not activate it");
  await pause(200);
  const priorPanels = host.saveSuggestions().length;
  host.answerSave("");
  paletteInput.focus();
  enter();
  await host.idle();
  check(
    "a range entered on the previous tab never reaches the extract writer",
    host.saveSuggestions().length === priorPanels,
  );
  askExtract();
  host.answerSave("");
  enter();
  await host.idle();
  check(
    "answering Extract on its original tab reaches the save dialog",
    host.saveSuggestions().length === priorPanels + 1,
  );
  check("switching keeps the original backend handle", host.edits()?.doc === a.id);
  check("switching keeps page edits", host.edits()?.state.pages[0]?.turns === 1);
  check(
    "switching commits the open note to its own tab",
    host.edits()?.state.marks[0]?.note === "Synthetic tab note",
  );
  check(
    "switching restores fixed zoom",
    Math.abs((host.viewer()?.currentZoom ?? 0) - 1.25) < 0.001 && host.viewer()?.fitMode === "none",
  );
  await host.open(first);
  check(
    "opening an existing path reuses its tab",
    host.tabs().length === 2 && host.edits()?.doc === a.id,
  );
  await host.open(alias);
  check(
    "opening a filesystem alias keeps the edited tab and its handle",
    host.tabs().length === 2 &&
      host.edits()?.doc === a.id &&
      host.edits()?.state.pages[0]?.turns === 1,
  );
  await host.open(`${first}.missing`);
  check(
    "a failed open leaves both tabs and the active document intact",
    host.tabs().length === 2 && host.edits()?.doc === a.id && host.hasViewer(),
  );
  await host.apply((edits) =>
    edits.mark("textbox", edits.state.pages[0]!.id, [50, 100, 220, 140], [], "Original text"),
  );
  const mark = host.edits()?.state.marks.find((item) => item.kind === "textbox");
  if (!mark) throw new Error("the text box is missing");
  const shown = host.viewer()!;
  shown.showMark(mark.id);
  const field = shown.markNoteField;
  // Greek is writable with Noto. Arabic alef still needs shaping.
  const unsupported = "Coefficient \u0627";
  field.value = unsupported;
  field.dispatchEvent(new Event("input", { bubbles: true }));
  host.run("file.save");
  await host.idle();
  const refused = document.querySelector('[data-testid="problem"]')?.textContent ?? "";
  check("Save reports the character the text box cannot draw", refused.includes("\u0627"));
  check(
    "a refused note stops Save with its words still editable",
    host.edits()?.doc === a.id &&
      shown.markOpen === mark.id &&
      field.value === unsupported &&
      !field.readOnly,
  );
  check(
    "the refused save left the source bytes alone",
    (await call("document_differs", { doc: a.id, path: first })) === false,
  );
  const corrected = "Corrected tab note α";
  field.value = corrected;
  field.dispatchEvent(new Event("input", { bubbles: true }));
  host.run("view.showMarks");
  const row = document.querySelector<HTMLElement>(
    `[role="listbox"][aria-label="Marks"] [data-id="${mark.id}"]`,
  );
  if (!row) throw new Error("the textbox row is missing");
  row.dispatchEvent(
    new PointerEvent("pointerdown", { button: 0, bubbles: true, cancelable: true }),
  );
  check("reselecting the same mark keeps its correction", field.value === corrected);
  host.run("file.save");
  await host.idle();
  check(
    "saving replaces only the active handle",
    host.tabs().length === 2 &&
      host.tabs()[0]?.path === first &&
      host.tabs()[1]?.id === b.id &&
      host.edits()?.doc !== a.id,
  );
  check("saving resets the active journal", host.edits()?.state.dirty === false);
  const comments = await call("document_comments", { doc: host.edits()!.doc });
  check(
    "correcting the refused note saves its new words",
    comments.items.some((entry) => entry.body === corrected),
  );
  await host.activate(b.id);
  check(
    "saving leaves the other tab usable",
    host.path() === second && host.edits()?.doc === b.id && host.hasViewer(),
  );
  const saved = host.tabs().find((tab) => tab.path === first);
  if (!saved) throw new Error("saved tab disappeared");
  document
    .getElementById(`document-tab-${saved.id}`)
    ?.dispatchEvent(
      new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: 30, clientY: 80 }),
    );
  Array.from(document.querySelectorAll<HTMLElement>('.context-menu [role="menuitem"]'))
    .find((item) => item.textContent === "Close")
    ?.click();
  if (!(await settle(() => host.tabs().length === 1, SETTLE_MS)))
    throw new Error("tab menu did not close the background tab");
  await host.idle();
  check(
    "closing a background tab keeps the active document",
    host.tabs().length === 1 && host.edits()?.doc === b.id,
  );
  let released = false;
  try {
    await call("edit_state", { doc: saved.id });
  } catch {
    released = true;
  }
  check("closing releases the backend edit model", released);
  await host.close(b.id);
  check(
    "closing the last tab leaves an empty window",
    host.tabs().length === 0 && !host.hasViewer() && host.path() === "",
  );
  await host.open(second);
  check("opening after the last close still works", host.tabs().length === 1 && host.hasViewer());
  check("only one sidebar is mounted", sidebars() === 1);
  await checkReplyCut(host);
  await host.open(extra);
  await host.open(fourth);
  await host.open(second);
  await checkSplitDrafts(host, first);
}
