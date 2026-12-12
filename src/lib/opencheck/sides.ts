/**
 * The phases with two sides: two documents side by side, one document in two
 * views, and *Compare with*.
 *
 * One part of the open check, split out of `opencheck.ts` on 2026-12-06,
 * which runs it; that file says what the check is and how it is run.
 */

import { call } from "../ipc";
import { pause, settle } from "../checkreport";
import { isMac } from "../keys";
import type { Viewer } from "../viewer";
import type { OpenCheckHost } from "../opencheck";
import { report, SETTLE_MS, VERDICT_MS, name, sideProbe, sidebars } from "./common";

/**
 * Makes the next open fail after it has torn the outgoing document down and
 * before it has a tab: the wait for a frame that `openDocument` makes between
 * the two throws once. `fired` says whether it has.
 *
 * No file can do this. A file that does not open fails before anything is
 * torn down, which is the `tabs` phase's failed open. The wait is told from
 * every other request for a frame by what it hands over: a promise's own
 * resolver, which is a function of no source and has no name, where the
 * viewers and this harness hand over functions of theirs.
 */
function failNextFrameWait(): { fired: () => boolean } {
  // eslint-disable-next-line @typescript-eslint/unbound-method -- saved to be put back on the same object; called through .call(window)
  const real = window.requestAnimationFrame;
  let fired = false;
  window.requestAnimationFrame = (callback) => {
    if (
      !fired &&
      callback.name === "" &&
      Function.prototype.toString.call(callback).includes("[native code]")
    ) {
      fired = true;
      window.requestAnimationFrame = real;
      throw new Error("synthetic: no frame for this open");
    }
    return real.call(window, callback);
  };
  return { fired: () => fired };
}

/**
 * Makes the next viewer fail while it is being built, which is after the open
 * has given the document its tab: the canvas a viewer draws its selection on
 * is refused once. It is the one canvas asked for with no options that takes
 * no pointer and is hidden from a screen reader.
 */
function failNextViewer(): { fired: () => boolean } {
  // eslint-disable-next-line @typescript-eslint/unbound-method -- saved to be put back on the same object; called through .apply(this)
  const real = HTMLCanvasElement.prototype.getContext;
  let fired = false;
  HTMLCanvasElement.prototype.getContext = function (this: HTMLCanvasElement, ...args: unknown[]) {
    if (
      !fired &&
      args.length === 1 &&
      this.style.pointerEvents === "none" &&
      this.getAttribute("aria-hidden") === "true"
    ) {
      fired = true;
      HTMLCanvasElement.prototype.getContext = real;
      throw new Error("synthetic: no canvas for this viewer");
    }
    return (real as (...given: unknown[]) => unknown).apply(this, args);
  } as typeof real;
  return { fired: () => fired };
}

/** The `sides` phase. */
export async function sidesCheck(host: OpenCheckHost, expected: string): Promise<void> {
  // Two documents side by side, driven through the commands, a tab's own
  // menu and a press in a page area. Every check reads the window or the
  // handles the application itself uses: what is under test is the join in
  // `App.svelte` between the pane model, the stage and the two viewers.
  const [first, second, third] = expected.split("|");
  if (!first || !second || !third) throw new Error("three fixture paths required");
  const {
    rows,
    frontOf,
    focusedSide,
    split,
    mountedAreas,
    shownSidebars,
    check,
    settled,
    pressIn,
  } = sideProbe(host);

  report.emit("[sides] opening three documents");
  await host.open(first);
  await host.open(second);
  await host.open(third);
  const [a, b, c] = host.tabs();
  if (!a || !b || !c || !host.viewer()) throw new Error("the three documents did not open");
  check("one side before anything is moved", !split() && mountedAreas() === 1 && sidebars() === 1);

  report.emit("[sides] moving the tab in front to the right");
  host.run("view.moveToOtherSide");
  await settled("the split", () => split() && mountedAreas() === 2 && host.edits()?.doc === c.id);
  check("moving a tab to the right shows two documents", mountedAreas() === 2 && sidebars() === 2);
  check(
    "each side lists its own tabs",
    rows("left").join() === [a.id, b.id].join() && rows("right").join() === [c.id].join(),
  );
  check(
    "the side it left shows its neighbour",
    frontOf("left") === b.id && frontOf("right") === c.id,
  );
  check(
    "the reader is in the moved document",
    focusedSide() === "right" && host.edits()?.doc === c.id,
  );
  // A fresh session starts with the sidebar hidden. Track the actual panel
  // through a round trip so zero panels or a stale panel cannot pass.
  host.run("view.toggleSidebar");
  await host.idle();
  const [rightPanel] = shownSidebars();
  check("only the right sidebar is shown", shownSidebars().length === 1);
  host.run("view.focusOtherSide");
  await host.idle();
  const leftPanels = shownSidebars();
  check(
    "the left document shows its own sidebar",
    host.edits()?.doc === b.id && leftPanels.length === 1 && leftPanels[0] !== rightPanel,
  );
  host.run("view.focusOtherSide");
  await host.idle();
  const returned = shownSidebars();
  check(
    "the right document gets its sidebar back",
    host.edits()?.doc === c.id && returned.length === 1 && returned[0] === rightPanel,
  );
  host.run("view.toggleSidebar");
  await host.idle();
  check("hiding the sidebar hides both panels", shownSidebars().length === 0);
  const rightViewer = host.viewer();

  // Focus and Paste in the same event turn, while Copy is waiting for
  // the source document's page scale.
  const page = host.edits()!.state.pages[0]!.id;
  const note = "cross-tab copy check";
  await host.apply((edits) => edits.mark("square", page, [20, 30, 60, 70], [], note));
  const original = host.edits()!.state.marks.find((mark) => mark.note === note)!;
  rightViewer!.pick([original.id]);
  host.run("edit.copyMark");
  host.run("view.focusOtherSide");
  host.run("edit.pasteMark");
  await settled(
    "the cross-tab paste",
    () => host.edits()?.state.marks.some((mark) => mark.note === note) === true,
  );
  check(
    "a mark copied before switching tabs is pasted into the destination document",
    host.edits()?.doc === b.id &&
      host.edits()?.state.marks.some((mark) => mark.note === note) === true,
  );
  host.run("edit.undo");
  await settled("the pasted mark is undone", () => host.edits()?.state.dirty === false);
  host.run("view.focusOtherSide");
  host.run("edit.undo");
  await settled("the original mark is undone", () => host.edits()?.state.dirty === false);

  report.emit("[sides] inverting the page colours");
  // The colours are the window's, and each viewer holds its own copy of
  // them: set on the focused one alone, the other side stayed as it was.
  const plain = host.viewer()!.inverted;
  host.run("view.invertPages");
  await host.idle();
  check(
    "inverting the page colours inverts both sides",
    host.viewer()?.inverted === !plain && host.beside()?.inverted === !plain,
  );
  host.run("view.invertPages");
  await host.idle();
  check(
    "and both sides go back together",
    host.viewer()?.inverted === plain && host.beside()?.inverted === plain,
  );

  report.emit("[sides] editing on the right, then pressing in the left");
  host.run("edit.rotatePageClockwise");
  await settled("the rotation", () => host.edits()?.state.dirty === true);
  host.viewer()!.goToPage(2);
  await settled("the jump", () => host.status()?.page === 3);
  pressIn("left");
  // The variables change in the press itself; the row of tabs that says
  // which side the reader is in is drawn after it.
  const atOnce = host.edits()?.doc;
  await host.idle();
  check("the press itself changes the document, before anything is drawn", atOnce === b.id);
  check(
    "a press in a side makes it the one the commands act on",
    focusedSide() === "left" && host.edits()?.doc === b.id && host.viewer() !== rightViewer,
  );
  check("the other document's edit is not this one's", host.edits()?.state.dirty === false);
  // The right document keeps drawing while the reader is on the left. Its
  // frames must land in its own status and not in the header's.
  await pause(400);
  check("the header reads the focused document's page", host.status()?.page === 1);
  host.run("edit.rotatePageCounterClockwise");
  await settled("the second rotation", () => host.edits()?.state.dirty === true);

  host.run("view.focusOtherSide");
  await host.idle();
  check(
    "Go to other side returns to the right document",
    focusedSide() === "right" && host.edits()?.doc === c.id && host.viewer() === rightViewer,
  );
  check(
    "each document kept its own place and its own edit",
    host.status()?.page === 3 && host.edits()?.state.dirty === true,
  );

  report.emit("[sides] scrolling the two sides together");
  // The right document is at page 3 and the left at page 1: two pages apart.
  const line = (viewer: Viewer | null) => {
    const at = viewer?.reading;
    return at ? at.page + at.fraction : NaN;
  };
  const apart = () => line(host.viewer()) - line(host.beside());
  const near = (got: number, want: number) => Math.abs(got - want) < 0.02;
  const lockButton = () => document.querySelector<HTMLElement>('[data-testid="sync-scroll"]');
  host.run("view.syncScrolling");
  await host.idle();
  check("the lock is shown on the divider", lockButton()?.getAttribute("aria-pressed") === "true");
  const held = apart();
  host.viewer()!.goToPage(5);
  await settled("the led jump", () => host.status()?.page === 6);
  check(
    "the other side follows, as far behind as it was",
    near(held, 2) && near(apart(), held) && near(line(host.beside()), 3),
  );
  pressIn("left");
  await host.idle();
  host.viewer()!.goToPage(1);
  await settled("the jump on the left", () => host.status()?.page === 2);
  check("either side leads", near(line(host.beside()), 3) && near(apart(), -held));

  // Led from the side the reader is not in, as a wheel turned over it
  // does. The focused document follows inside the other one's frame and
  // reports its new page from in there, while the variables are lent to
  // the document that led. The header has to take that report: dropped,
  // it is not sent again, and the header keeps the page the reader left.
  host.beside()!.goToPage(5);
  await settled("the jump led from the other side", () => near(line(host.viewer()), 3));
  await pause(150);
  check("the reader stays in their side when the other one leads", focusedSide() === "left");
  check(
    "the header reads the focused document's page after the other side led",
    host.status()?.page === 4,
  );
  host.beside()!.goToPage(3);
  await settled("the way back led from the other side", () => near(line(host.viewer()), 1));
  await pause(150);
  check("and reads it again on the way back", host.status()?.page === 2);

  // A wheel turned with Alt held moves its own side and nothing else.
  const stayed = line(host.beside());
  document
    .querySelector(`.pane[data-side="left"] .surface`)
    ?.dispatchEvent(
      new WheelEvent("wheel", { deltaY: 400, altKey: true, bubbles: true, cancelable: true }),
    );
  // The wheel moves this side at once and the frame that would move the
  // other one comes after, so that frame is waited for: read before it,
  // the other side has not moved under any rule.
  await settled("the scroll alone", () => line(host.viewer()) > 1.05);
  await pause(150);
  check("Alt scrolls one side alone", near(line(host.beside()), stayed));
  const reset = apart();
  await pause(400);
  host.viewer()!.goToPage(3);
  await settled("the jump after it", () => host.status()?.page === 4);
  check(
    "and the new distance is the one kept",
    !near(reset, -held) && near(line(host.beside()), 3 - reset),
  );

  const zoomBefore = { here: host.viewer()!.currentZoom, there: host.beside()!.currentZoom };
  host.viewer()!.setZoomFixed(zoomBefore.here * 1.25);
  await settled("the zoom across", () => near(host.beside()!.currentZoom / zoomBefore.there, 1.25));
  check(
    "a zoom step on one side is made on the other, and they stay in step",
    near(host.beside()!.currentZoom / zoomBefore.there, 1.25) && near(apart(), reset),
  );

  host.viewer()!.goToEnd();
  // The other side is moved in this side's next frame, which is not yet.
  await settled("the end", () => line(host.beside()) > 700);
  const atEnd = line(host.beside());
  host.viewer()!.goToPage(3);
  await settled("the way back", () => host.status()?.page === 4);
  check(
    "a document held at its end is back in step when the other returns",
    atEnd > 700 && near(line(host.beside()), 3 - reset),
  );

  host.run("view.syncScrolling");
  await host.idle();
  const left = line(host.beside());
  host.viewer()!.goToPage(9);
  await settled("the jump with the lock off", () => host.status()?.page === 10);
  check(
    "with the lock off each side scrolls alone",
    lockButton()?.getAttribute("aria-pressed") === "false" && near(line(host.beside()), left),
  );
  // The right document goes back to where the checks below expect it.
  host.viewer()!.goToPage(0);
  host.run("view.focusOtherSide");
  await host.idle();

  report.emit("[sides] switching sides");
  const partner = host.beside();
  host.run("view.switchSides");
  await host.idle();
  check(
    "switching sides moves the tabs across",
    rows("left").join() === [c.id].join() && rows("right").join() === [a.id, b.id].join(),
  );
  check(
    "and rebuilds neither viewer, with the reader in the same document",
    partner !== null &&
      host.beside() === partner &&
      host.viewer() === rightViewer &&
      host.edits()?.doc === c.id &&
      focusedSide() === "left" &&
      mountedAreas() === 2,
  );

  report.emit("[sides] bringing a background tab forward on the other side");
  await host.activate(a.id);
  check(
    "a tab shown from the other side's row puts the reader there",
    focusedSide() === "right" &&
      host.edits()?.doc === a.id &&
      frontOf("right") === a.id &&
      frontOf("left") === c.id,
  );
  check(
    "the tab it replaced kept its edit",
    host.tabs().find((tab) => tab.id === b.id)?.dirty === true,
  );

  report.emit("[sides] closing a side's last tab");
  // Its edit is undone first: closing a document with unsaved work asks in
  // a native dialog, which nothing here can answer.
  host.run("view.focusOtherSide");
  host.run("edit.undo");
  await settled(
    "the undo",
    () => host.edits()?.doc === c.id && host.edits()?.state.dirty === false,
  );
  host.run("view.focusOtherSide");
  await host.close(c.id);
  await settled("the end of the split", () => !split());
  check(
    "closing a side's last tab ends the split",
    mountedAreas() === 1 && sidebars() === 1 && host.tabs().length === 2,
  );
  check(
    "the reader is in the document that was beside it",
    host.edits()?.doc === a.id && host.hasViewer(),
  );

  report.emit("[sides] asking for a partner by name");
  host.run("view.sideBySide", "second");
  await settled(
    "the second split",
    () => split() && mountedAreas() === 2 && host.edits()?.doc === b.id,
  );
  check(
    "Show side by side with... puts the named document beside this one",
    frontOf("left") === a.id && frontOf("right") === b.id && focusedSide() === "right",
  );
  check("the named document came back with its edit", host.edits()?.state.dirty === true);

  report.emit("[sides] moving the tab back from its own menu");
  document
    .getElementById(`document-tab-${b.id}`)
    ?.dispatchEvent(
      new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: 30, clientY: 80 }),
    );
  const items = Array.from(
    document.querySelectorAll<HTMLElement>('.context-menu [role="menuitem"]'),
  );
  check(
    "a tab's menu names the side it would move to",
    items.some((item) => item.textContent?.trim() === "Move to left side") &&
      items.some((item) => item.textContent?.trim() === "Move to start") &&
      items.some((item) => item.textContent?.trim() === "Move to end"),
  );
  items.find((item) => item.textContent?.trim() === "Move to left side")?.click();
  await settled("the move back", () => !split() && host.edits()?.doc === b.id);
  check(
    "moving the right side's only tab back ends the split",
    mountedAreas() === 1 && sidebars() === 1 && host.tabs().length === 2,
  );

  report.emit("[sides] closing every tab from a split");
  host.run("edit.undo");
  await settled("the second undo", () => host.edits()?.state.dirty === false);

  report.emit("[sides] dragging a tab onto a side");
  // Pointer events at the tab and then at the window, which is where the
  // application follows a drag. `nearly` is a move too short to be one.
  const dropMark = () =>
    document.querySelector<HTMLElement>('[data-testid="drop-side"]')?.dataset.side ?? "none";
  const pagesBox = () => document.querySelector<HTMLElement>(".panes")!.getBoundingClientRect();
  const over = (share: number) => {
    const box = pagesBox();
    return { clientX: box.left + box.width * share, clientY: box.top + box.height / 2 };
  };
  const carry = async (
    id: number,
    to: { clientX: number; clientY: number },
    end: "drop" | "escape",
  ) => {
    const tab = document.getElementById(`document-tab-${id}`);
    if (!tab) throw new Error(`no tab ${id} to drag`);
    const box = tab.getBoundingClientRect();
    const from = { clientX: box.left + box.width / 2, clientY: box.top + box.height / 2 };
    // Deliver the focus transfer a real mouse press causes after pointerdown.
    document.querySelector<HTMLButtonElement>(`button[role="tab"]:not([id="${tab.id}"])`)?.focus();
    tab.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true, button: 0, ...from }));
    tab.focus();
    window.dispatchEvent(new PointerEvent("pointermove", { ...from, clientX: from.clientX + 3 }));
    await pause(50);
    const nearly = dropMark();
    window.dispatchEvent(new PointerEvent("pointermove", to));
    await pause(50);
    const shown = dropMark();
    if (end === "escape") {
      window.dispatchEvent(
        new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }),
      );
    }
    window.dispatchEvent(new PointerEvent("pointerup", to));
    await pause(50);
    await host.idle();
    return { nearly, shown, after: dropMark() };
  };
  const sides = () =>
    `${rows("left").join(",")}|${rows("right").join(",")}|${focusedSide()}|${host.edits()?.doc ?? -1}`;

  let carried = await carry(a.id, over(0.75), "drop");
  await settled(
    "the dragged split",
    () => split() && mountedAreas() === 2 && host.edits()?.doc === a.id,
  );
  check("a tab pressed is not dragged before it has travelled", carried.nearly === "none");
  check(
    "a tab carried over the right half is shown where it would land",
    carried.shown === "right" && carried.after === "none",
  );
  check(
    "a tab dropped on the right half is shown beside the others",
    sides() === `${b.id}|${a.id}|right|${a.id}`,
  );

  carried = await carry(a.id, over(0.75), "drop");
  check(
    "a tab let go over its own side stays there",
    carried.shown === "none" && sides() === `${b.id}|${a.id}|right|${a.id}`,
  );
  carried = await carry(a.id, over(0.25), "escape");
  check(
    "Esc ends a drag and nothing is dropped",
    carried.shown === "left" &&
      carried.after === "none" &&
      sides() === `${b.id}|${a.id}|right|${a.id}`,
  );
  const above = { clientX: over(0.25).clientX, clientY: pagesBox().top - 300 };
  carried = await carry(a.id, above, "drop");
  check(
    "a tab let go outside the pages is not dropped",
    carried.shown === "none" && sides() === `${b.id}|${a.id}|right|${a.id}`,
  );

  carried = await carry(a.id, over(0.25), "drop");
  await settled("the split ended by a drag", () => !split() && host.edits()?.doc === a.id);
  check(
    "the right side's only tab dragged to the left ends the split",
    carried.shown === "left" && mountedAreas() === 1 && sidebars() === 1,
  );

  carried = await carry(b.id, over(0.25), "drop");
  await settled(
    "the split from the left half",
    () => split() && mountedAreas() === 2 && host.edits()?.doc === b.id,
  );
  check(
    "a tab dropped on the left half takes the left and the others the right",
    carried.shown === "left" && sides() === `${b.id}|${a.id}|left|${b.id}`,
  );
  host.run("view.moveToOtherSide");
  await settled("the end of the dragged split", () => !split() && host.edits()?.doc === b.id);
  host.run("view.moveToOtherSide");
  await settled("the third split", () => split() && mountedAreas() === 2);
  host.run("file.closeAll");
  await settled("the empty window", () => host.tabs().length === 0);
  check(
    "closing every tab from a split leaves an empty window",
    host.tabs().length === 0 &&
      !host.hasViewer() &&
      sidebars() === 0 &&
      !split() &&
      host.path() === "",
  );
}

/** The `views` phase. */
export async function viewsCheck(host: OpenCheckHost, expected: string): Promise<void> {
  // One document on both sides: two tabs, two viewers, one handle and one
  // edit model. What is under test is that an edit made in either view is
  // drawn in the other, that closing a view closes no document, and that a
  // save leaves both views on the file as it is afterwards.
  const [first, second] = expected.split("|");
  if (!first || !second) throw new Error("two fixture paths required");
  const { rows, frontOf, focusedSide, split, mountedAreas, check, settled, pressIn } =
    sideProbe(host);
  const drawnBeside = () => host.beside()?.pageOrder.length ?? -1;
  const drawnHere = () => host.viewer()?.pageOrder.length ?? -1;
  const labelOf = (id: number) =>
    document.querySelector(`#document-tab-${id} .tab-name`)?.textContent?.trim() ?? "";
  // Whether the backend has let go of a handle, asked until it has: the
  // release is issued after the tab has left the row.
  const released = async (doc: number) => {
    const deadline = performance.now() + SETTLE_MS;
    for (;;) {
      try {
        await call("edit_state", { doc });
      } catch {
        return true;
      }
      if (performance.now() > deadline) return false;
      await pause(50);
    }
  };

  report.emit("[views] opening two documents");
  await host.open(second);
  await host.open(first);
  const [b, a] = host.tabs();
  if (!a || !b || !host.viewer()) throw new Error("the two documents did not open");
  const pages = host.edits()?.state.pages.length ?? 0;
  if (pages < 4) throw new Error("the fixture needs four pages or more");
  host.viewer()!.goToPage(2);
  await settled("the jump", () => host.status()?.page === 3);

  report.emit("[views] showing the document on both sides");
  host.run("view.bothSides");
  await settled(
    "the second view",
    () => split() && mountedAreas() === 2 && host.tabs().length === 3,
  );
  const twin = host.tabs().find((tab) => tab.path === first && tab.id !== a.id);
  if (!twin) throw new Error("the document has no second tab");
  check(
    "a document shown on both sides has a tab on each",
    rows("left").join() === [b.id, a.id].join() &&
      rows("right").join() === [twin.id].join() &&
      host
        .tabs()
        .map((tab) => tab.id)
        .join() === [b.id, a.id, twin.id].join(),
  );
  check("the reader is in the new view", focusedSide() === "right" && frontOf("right") === twin.id);
  check(
    "both views are of one document, on one handle",
    host.edits()?.doc === a.id && host.beside() !== null && host.beside() !== host.viewer(),
  );
  // Its first frame is what says where it is, and that comes after the mount.
  await settle(() => host.status()?.page === 3, SETTLE_MS);
  check(
    "the new view starts on the page the first was on",
    host.status()?.page === 3 && (host.beside()?.position.page ?? -1) === 2,
  );
  check(
    "both tabs carry the file's name and not its path",
    labelOf(a.id) !== "" && labelOf(a.id) === labelOf(twin.id) && !/[\\/]/.test(labelOf(a.id)),
  );
  check(
    "the other document's tab is as it was",
    labelOf(b.id) !== labelOf(a.id) && host.tabs()[0]?.id === b.id,
  );

  report.emit("[views] editing in one view");
  const firstPage = host.edits()?.state.pages[0]?.id ?? -1;
  // Park the view reading page C, then remove A through its twin.
  await host.activate(b.id);
  await host.activate(twin.id);
  await host.apply((edits) => edits.delete(firstPage));
  await host.activate(a.id);
  await settled("the hidden view remounts on C", () => host.status()?.page === 2);
  check("the remounted view follows its original page", host.viewer()?.position.page === 1);
  host.run("edit.undo");
  await settled(
    "the original pages return",
    () => drawnHere() === pages && drawnBeside() === pages,
  );
  await host.activate(twin.id);
  await host.apply((edits) => edits.delete(firstPage));
  await settled("the deletion", () => drawnHere() === pages - 1);
  check("an edit made in one view is drawn in the other", drawnBeside() === pages - 1);
  check(
    "both tabs say the document has unsaved work",
    host
      .tabs()
      .filter((tab) => tab.path === first)
      .every((tab) => tab.dirty === true) &&
      host.tabs().find((tab) => tab.id === b.id)?.dirty === false,
  );
  pressIn("left");
  await host.idle();
  check(
    "the first view is on the same edit model",
    focusedSide() === "left" && host.edits()?.state.dirty === true,
  );
  host.run("edit.undo");
  await settled("the undo", () => drawnHere() === pages);
  check("an undo in the first view is drawn in the second", drawnBeside() === pages);

  report.emit("[views] closing one view of an edited document");
  await host.apply((edits) => edits.delete(firstPage));
  await settled(
    "the second deletion",
    () => drawnHere() === pages - 1 && drawnBeside() === pages - 1,
  );
  // No dialog: a native one would stop the phase here, since nothing can
  // answer it, and the document's unsaved work is not being discarded.
  await host.close(twin.id);
  await settled("the end of the split", () => !split() && host.tabs().length === 2);
  check(
    "closing one view leaves the document open with its unsaved work",
    host.edits()?.doc === a.id &&
      host.edits()?.state.dirty === true &&
      host.hasViewer() &&
      drawnHere() === pages - 1 &&
      mountedAreas() === 1,
  );
  let held = true;
  try {
    await call("edit_state", { doc: a.id });
  } catch {
    held = false;
  }
  check("and the backend still holds it", held);

  report.emit("[views] saving with two views open");
  host.run("view.bothSides");
  await settled(
    "the second view again",
    () => split() && mountedAreas() === 2 && host.tabs().length === 3,
  );
  const again = host.tabs().find((tab) => tab.path === first && tab.id !== a.id);
  if (!again) throw new Error("the document has no second tab");
  check(
    "a second view asked for again is a new tab on the same document",
    again.id !== twin.id && host.edits()?.doc === a.id && drawnHere() === pages - 1,
  );
  const measuredPage = host.edits()!.state.pages[0]!.id;
  const measures = host.beside()!.measurements;
  const line = measures.add(measuredPage, { x: 0, y: 0 }, { x: 10, y: 0 });
  check(
    "the other view has a calibrated line before saving",
    measures.setScale(line, { value: 2, unit: "mm", decimals: 1 }) && measures.scaled(measuredPage),
  );
  host.run("view.focusOtherSide");
  await settled("left view before typing", () => focusedSide() === "left");
  await host.apply((edits) =>
    edits.mark("textbox", measuredPage, [50, 100, 220, 140], [], "Original"),
  );
  const mark = host.edits()!.state.marks.at(-1)!;
  host.viewer()!.showMark(mark.id);
  const draft = host.viewer()!.markNoteField;
  draft.value = "Twin α";
  draft.dispatchEvent(new Event("input", { bubbles: true }));
  host.run("view.focusOtherSide");
  await settled("right view before saving", () => focusedSide() === "right");
  host.run("file.save");
  await host.idle();
  check(
    "Save considers a refused draft in the other view of the same PDF",
    host.edits()?.doc === a.id &&
      host.edits()?.dirty === true &&
      draft.isConnected &&
      draft.value === "Twin α" &&
      document.querySelector('[data-testid="problem"]')?.textContent?.includes("Helvetica") ===
        true,
  );
  host.run("view.focusOtherSide");
  await settled("left view for correction", () => focusedSide() === "left");
  draft.value = "Corrected twin";
  draft.dispatchEvent(new Event("input", { bubbles: true }));
  host.run("view.focusOtherSide");
  await settled("right view for save", () => focusedSide() === "right");
  host.run("file.save");
  await host.idle();
  await settled(
    "the save",
    () =>
      host.edits()?.state.dirty === false &&
      mountedAreas() === 2 &&
      host.edits()?.doc !== a.id &&
      drawnBeside() === pages - 1,
  );
  const saved = host.edits()?.doc ?? -1;
  check(
    "a save leaves both views mounted, on the file as it is now",
    split() &&
      host.tabs().length === 3 &&
      drawnHere() === pages - 1 &&
      drawnBeside() === pages - 1 &&
      host
        .tabs()
        .filter((tab) => tab.path === first)
        .every((tab) => tab.dirty === false),
  );
  check(
    "both viewers start the new model without lines or calibration",
    [host.viewer(), host.beside()].every(
      (v) => v && v.measurements.count === 0 && !v.measurements.scaled(measuredPage),
    ),
  );
  check("the reader is still in the view they saved from", focusedSide() === "right");
  check("the handle from before the save is released", await released(a.id));
  host.run("view.focusOtherSide");
  await host.idle();
  check(
    "the other view is on the new handle too",
    host.edits()?.doc === saved && focusedSide() === "left",
  );
  await host.apply((edits) => edits.rotate(host.edits()?.state.pages[0]?.id ?? -1, 1));
  await settled("the edit after the save", () => host.edits()?.state.dirty === true);
  check(
    "an edit after the save reaches both tabs",
    host
      .tabs()
      .filter((tab) => tab.path === first)
      .every((tab) => tab.dirty === true),
  );
  // The save before was made from the second view. This one is made
  // from the first, whose tab is the one named by the old handle.
  host.run("file.save");
  await host.idle();
  await settled(
    "the save from the first view",
    () =>
      host.edits()?.state.dirty === false &&
      mountedAreas() === 2 &&
      host.edits()?.doc !== saved &&
      drawnBeside() === pages - 1,
  );
  const resaved = host.edits()?.doc ?? -1;
  check(
    "a save from the first view leaves both views mounted too",
    split() &&
      host.tabs().length === 3 &&
      focusedSide() === "left" &&
      drawnHere() === pages - 1 &&
      host
        .tabs()
        .filter((tab) => tab.path === first)
        .every((tab) => tab.dirty === false),
  );
  check("and releases the handle it replaced", await released(saved));
  pressIn("right");
  await host.idle();
  check(
    "the second view is on the handle of the second save",
    host.edits()?.doc === resaved && focusedSide() === "right",
  );

  report.emit("[views] a reload that fails after its document was torn down");
  // The reader is in the second view. The reload gets a new handle, tears
  // both views down and fails before the handle has a tab: the first view
  // went down for a handle that never arrived and is dropped, and the tab
  // the reader was in is mounted again on the handle it had.
  const keptView = frontOf("right");
  const frameless = failNextFrameWait();
  host.run("file.reload");
  await settled(
    "the failed reload",
    () =>
      frameless.fired() &&
      split() &&
      mountedAreas() === 2 &&
      host.hasViewer() &&
      host.tabs().length === 2,
  );
  check(
    "a reload that fails after the teardown leaves the document on the handle it had",
    host.edits()?.doc === resaved && focusedSide() === "right" && frontOf("right") === keptView,
  );
  check(
    "and the row holds the tabs that are left and no other",
    host
      .tabs()
      .map((tab) => tab.id)
      .join() === [b.id, keptView].join() &&
      rows("left").join() === [b.id].join() &&
      rows("right").join() === [keptView].join(),
  );
  // Mounting the tab again puts back the message that tab kept, which was
  // none, over the reason the reload left in the variables it failed in.
  const shownProblem = () => document.querySelector('[data-testid="problem"]')?.textContent ?? "";
  check(
    "and the reader is told why, in the document that is shown",
    shownProblem().includes("no frame for this open"),
  );

  report.emit("[views] the copy chord with a message selected and the keyboard on the page");
  // The one moment this phase has a message and a document on screen at
  // once. The web view's selection is the document's wherever the keyboard
  // is, so the chord on the page has to say which of the two it is for.
  const message = document.querySelector<HTMLElement>('[data-testid="problem"] .error');
  const page = document.querySelector<HTMLElement>(".pane.focused .surface");
  if (!message || !page) throw new Error("no message and page to copy from");
  const selectMessage = () => {
    document.getSelection()?.selectAllChildren(message);
    if (document.getSelection()?.type !== "Range")
      throw new Error("the message could not be selected");
  };
  const copyChord = () =>
    page.dispatchEvent(
      new KeyboardEvent("keydown", {
        key: "c",
        code: "KeyC",
        metaKey: isMac(),
        ctrlKey: !isMac(),
        bubbles: true,
        cancelable: true,
      }),
    );
  const copied: string[] = [];
  // eslint-disable-next-line @typescript-eslint/unbound-method -- saved to be put back on the same object
  const clipboardWrite = navigator.clipboard.writeText;
  try {
    navigator.clipboard.writeText = async (value) => {
      copied.push(value);
    };
    host.viewer()!.clearSelection();
    page.focus();
    selectMessage();
    copyChord();
    await settle(() => copied.length === 1, SETTLE_MS);
    report.check(
      "a selected message is copied with the keyboard on a page that has nothing selected",
      copied.length === 1 && (copied[0] ?? "").includes("no frame for this open"),
      JSON.stringify(copied),
    );

    host.viewer()!.selectPage();
    if (!(await settle(() => host.viewer()!.selectedText.trim() !== "", SETTLE_MS)))
      throw new Error("the page was not selected");
    const words = host.viewer()!.selectedText;
    // Still selected: nothing about selecting the page touches the web
    // view's selection, which is the state under test.
    const stale = document.getSelection()?.type === "Range";
    copyChord();
    await settle(() => copied.length === 2, SETTLE_MS);
    report.check(
      "a page's selection is copied over a message left selected",
      stale &&
        copied.length === 2 &&
        copied[1] === words &&
        !(copied[1] ?? "").includes("no frame for this open"),
      `message still selected ${stale}, ${copied.length} copies, the last ${JSON.stringify((copied[1] ?? "").slice(0, 60))}`,
    );
  } finally {
    navigator.clipboard.writeText = clipboardWrite;
  }
  selectMessage();
  pressIn("right");
  await host.idle();
  report.check(
    "a press on the page ends a selection of interface text",
    document.getSelection()?.type !== "Range",
    `the selection is a ${document.getSelection()?.type ?? "nothing"}`,
  );

  host.viewer()!.goToPage(1);
  await settled("the jump after the failed reload", () => host.status()?.page === 2);
  check("and the window still moves the document it kept", host.status()?.page === 2);

  report.emit("[views] closing every tab with a document shown twice");
  host.run("file.closeAll");
  await settled("the empty window", () => host.tabs().length === 0);
  check(
    "closing every tab leaves an empty window",
    !host.hasViewer() && sidebars() === 0 && !split() && host.path() === "",
  );
  check("and the document shown twice is released once and for good", await released(resaved));

  report.emit("[views] a reload that fails once its new handle has the tab");
  // The document alone in the window, on both sides. This time the open
  // fails while its viewer is built: the new handle has taken the tab over
  // and the old one is released, so no view has a document left and the
  // row has to be drawn after the last of them has gone. Drawn before the
  // second view went, it kept that tab over an empty window.
  await host.open(first);
  host.run("view.bothSides");
  await settled(
    "the document alone on both sides",
    () => split() && mountedAreas() === 2 && host.tabs().length === 2,
  );
  const before = host.edits()?.doc ?? -1;
  const unbuilt = failNextViewer();
  host.run("file.reload");
  if (!(await settle(() => unbuilt.fired() && !host.hasViewer() && host.path() === "", SETTLE_MS)))
    throw new Error("the reload did not fail while its viewer was built");
  await host.idle();
  check(
    "a reload that fails with its document on both sides leaves no tab of it in the row",
    host.tabs().length === 0 && rows("left").length === 0 && rows("right").length === 0 && !split(),
  );
  check(
    "the reader is told why",
    (document.querySelector('[data-testid="problem"]')?.textContent ?? "").includes(
      "no canvas for this viewer",
    ),
  );
  check("and the handle the document had is released", await released(before));
  await host.open(first);
  check(
    "the window opens a document again after it",
    host.tabs().length === 1 && host.hasViewer() && host.path() === first && sidebars() === 1,
  );
}

/** The `compare` phase. */
export async function compareCheck(host: OpenCheckHost, expected: string): Promise<void> {
  // *Compare with*, driven through the palette's command with the partner
  // named as a reader types it, and read off both viewers and both
  // sidebars: what is under test is the join in `App.svelte` between the
  // comparison, the two documents and the panes. The two fixtures differ
  // in their words; which words is `compare.rs`'s, tested there and
  // through `tpdf compare`.
  const [older, newer, scan] = expected.split("|");
  if (!older || !newer || !scan) throw new Error("two fixture paths and a scan required");
  const { split, check, settled } = sideProbe(host);
  const rowsIn = () =>
    Array.from(
      document.querySelectorAll<HTMLElement>('[data-sidebar-panel="changes"] button[data-index]'),
    );
  const said = () =>
    Array.from(
      document.querySelectorAll<HTMLElement>('[data-sidebar-panel="changes"] [role="status"]'),
    )
      .map((status) => status.textContent ?? "")
      .join(" | ");

  report.emit("[compare] opening two documents");
  await host.open(older);
  await host.open(newer);
  const [a, b] = host.tabs();
  if (!a || !b) throw new Error("the two documents did not open");
  await host.activate(a.id);
  await host.idle();
  check("the older document is the one the reader is in", host.edits()?.doc === a.id);

  report.emit("[compare] comparing with the other by name");
  host.run("file.compareWith", name(newer).replace(/\.pdf$/, ""));
  await settled(
    "the comparison",
    () =>
      split() && host.viewer()?.differenceMarks != null && host.beside()?.differenceMarks != null,
  );
  const left = host.viewer()!.differenceMarks!,
    right = host.beside()!.differenceMarks!;
  check(
    "the two documents are side by side, the older still in front",
    split() && host.edits()?.doc === a.id,
  );
  check(
    "the older side is painted as removed and the newer as added",
    left.side === "removed" && right.side === "added",
  );
  check("both sides have words painted", left.spans.length > 0 && right.spans.length > 0);
  check("both sides are on the first change", left.current === 0 && right.current === 0);
  const panels = Array.from(document.querySelectorAll('[data-sidebar-panel="changes"]'));
  const identities = panels.map((panel) =>
    Array.from(panel.querySelectorAll<HTMLElement>("button[data-index]"), (row) => [
      row.dataset.index,
      row.textContent,
    ]),
  );
  const rows = rowsIn().length;
  check(
    "both sidebars list the changes, the same rows on each",
    identities.length === 2 &&
      (identities[0]?.length ?? 0) > 0 &&
      JSON.stringify(identities[0]) === JSON.stringify(identities[1]),
  );
  report.check(
    "the list says only the words were compared",
    said().includes("Only the words were compared."),
    said().slice(0, 300),
  );

  report.emit("[compare] stepping to the next change");
  host.run("nav.nextChange");
  await settled("the step", () => host.viewer()?.differenceMarks?.current === 1);
  check("next change moves both sides", host.beside()?.differenceMarks?.current === 1);
  host.run("nav.previousChange");
  await settled("the step back", () => host.viewer()?.differenceMarks?.current === 0);

  // Exercise native page recognition on the macOS fixture. The comparison
  // reads temporary words from this viewer and loses them when it unmounts.
  if (isMac()) {
    const compareAgain = async () => {
      host.run("file.compareWith", name(newer).replace(/\.pdf$/, ""));
      await settled(
        "the refreshed comparison",
        () => host.viewer()?.differenceMarks != null && host.beside()?.differenceMarks != null,
      );
    };
    host.run("file.recognisePage");
    // The first recognition a new build asks for compiles Vision's models,
    // and `compare` is the first window check that asks.
    await settled("page recognition", () => host.viewer()?.hasRecognisedText === true, VERDICT_MS);
    check(
      "recognising a page invalidates both sides",
      host.viewer()?.differenceMarks === null &&
        host.beside()?.differenceMarks === null &&
        said().includes("has changed since it was compared"),
    );
    document.querySelector<HTMLButtonElement>('[data-testid="problem-dismiss"]')?.click();
    await compareAgain();
    await host.open(scan);
    await host.open(older);
    await host.idle();
    check(
      "losing the recognised text invalidates the refreshed comparison",
      host.viewer()?.hasRecognisedText === false &&
        host.viewer()?.differenceMarks === null &&
        host.beside()?.differenceMarks === null &&
        said().includes("has changed since it was compared"),
    );
    await compareAgain();
  }

  report.emit("[compare] editing the older document");
  host.run("edit.rotatePageClockwise");
  await settled("the rotation", () => host.edits()?.state.dirty === true);
  check(
    "an edit takes the paint off both sides",
    host.viewer()?.differenceMarks === null && host.beside()?.differenceMarks === null,
  );
  report.check(
    "and the list says it is out of date",
    said().includes("has changed since it was compared"),
    said().slice(0, 300),
  );
  check("the rows stay", rowsIn().length === rows);

  report.emit("[compare] closing the newer document");
  await host.close(b.id);
  await host.idle();
  check(
    "closing one ends the comparison in the other",
    rowsIn().length === 0 && host.viewer()?.differenceMarks === null,
  );

  // A picture of a page and no text: `refusal` in `comparison.ts` turns it
  // away, and what is under test is that `App.svelte` asks it and says its
  // answer before any comparison is drawn.
  report.emit("[compare] comparing with a scan");
  const shown = () => document.querySelector('[data-testid="problem"]')?.textContent ?? "";
  await host.open(scan);
  await host.idle();
  await host.activate(a.id);
  await host.idle();
  report.check(
    "the message area is clear before comparing with the scan",
    shown() === "",
    shown().slice(0, 120),
  );
  host.run("file.compareWith", name(scan).replace(/\.pdf$/, ""));
  const refused = await settle(() => shown().includes("none of its pages has text"), SETTLE_MS);
  report.check(
    "a document with no text on any page is refused, named, with the reason",
    refused && shown().includes(name(scan)),
    shown().slice(0, 200),
  );
  check(
    "and nothing is compared: no rows, no paint on either side",
    rowsIn().length === 0 &&
      host.viewer()?.differenceMarks == null &&
      host.beside()?.differenceMarks == null,
  );
}
