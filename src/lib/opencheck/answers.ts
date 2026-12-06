/**
 * What a document is asked once its first screen is up: the outline, the
 * comments and the links.
 *
 * One part of the open check, split out of `opencheck.ts` on 2026-12-06,
 * which runs it; that file says what the check is and how it is run.
 */

import { call } from "../ipc";
import { allLinksIn, commentsIn } from "../pages";
import { rowsOf } from "../comments";
import { settle } from "../checkreport";
import { SIDEBAR_CLASS } from "../sidebar";
import type { OpenCheckHost } from "../opencheck";
import { report, SETTLE_MS } from "./common";

/** The `answers` phase. */
export async function answersCheck(host: OpenCheckHost, expected: string): Promise<void> {
  // What a document is asked once its first screen is up, read off the
  // window: the outline in the sidebar, the comments in their panel and
  // the links the viewer holds. `first` is a document with an outline and
  // `other` one with comments and a link; `testdata/outline-simple.pdf`
  // and `testdata/comments.pdf` are the pair in the tree, and
  // `tabs_check.py --phase answers --other <pdf>` supplies them.
  //
  // Each count is held against what the backend answers for the same
  // handle, through the translation the window puts it through, and has
  // to be more than none: a panel with nothing in it agrees with a reply
  // that never arrived.
  const [first, other] = expected.split("|");
  if (!first || !other)
    throw new Error("a document with an outline and one with comments are required");
  const outlineRows = () =>
    Array.from(
      document.querySelectorAll<HTMLElement>(
        `.${SIDEBAR_CLASS} [role="tree"] [role="treeitem"][aria-level="1"]`,
      ),
    );
  const commentRows = () =>
    document.querySelectorAll('[data-sidebar-panel="comments"] [role="option"]').length;

  report.emit("[answers] opening the document with an outline");
  await host.open(first);
  await host.idle();
  const a = host.tabs()[0];
  if (!a || !host.viewer()) throw new Error("the first document did not open");
  const outline = await call("document_outline", { doc: host.edits()!.doc });
  const top = outline.items[0]?.title ?? "";
  const entries = await settle(() => outlineRows().length > 0, SETTLE_MS);
  report.check(
    "a document opened with an outline has its entries in the sidebar",
    entries && outline.items.length > 0 && outlineRows().length === outline.items.length,
    JSON.stringify({ shown: outlineRows().length, answered: outline.items.length }),
  );
  report.check(
    "and the first of them carries its title",
    top !== "" && (outlineRows()[0]?.textContent ?? "").includes(top),
    JSON.stringify({
      shown: (outlineRows()[0]?.textContent ?? "").slice(0, 40),
      answered: top.slice(0, 40),
    }),
  );

  report.emit("[answers] opening the document with comments and a link");
  await host.open(other);
  await host.idle();
  const model = host.edits();
  if (!model || host.tabs().length !== 2) throw new Error("the second document did not open");
  const comments = await call("document_comments", { doc: model.doc });
  const links = await call("document_links", { doc: model.doc });
  const listed = rowsOf(commentsIn(comments.items, model.map)).length;
  const followed = allLinksIn(links.items, new Map(), model.map).length;
  const noted = await settle(() => commentRows() > 0, SETTLE_MS);
  report.check(
    "a document opened with comments has them in the sidebar",
    noted && listed > 0 && commentRows() === listed,
    JSON.stringify({ shown: commentRows(), answered: listed }),
  );
  const linked = await settle(() => (host.viewer()?.linkCount ?? 0) > 0, SETTLE_MS);
  report.check(
    "and the viewer holds its links",
    linked && followed > 0 && host.viewer()?.linkCount === followed,
    JSON.stringify({ held: host.viewer()?.linkCount ?? -1, answered: followed }),
  );

  const comment = comments.items.find(
    (item) =>
      item.object &&
      !item.hidden &&
      !item.body_clipped &&
      item.body &&
      item.reply_to === null &&
      !comments.items.some((reply) => reply.reply_to === item.id),
  );
  if (!comment?.object) throw new Error("the comment fixture needs a standalone editable note");
  const object = comment.object;
  const page = model.map.idOf(comment.page)!;
  const viewer = host.viewer()!;
  const row = () =>
    document.querySelector<HTMLElement>(
      `[data-sidebar-panel="comments"] [data-id="${comment.id}"] [data-part="body"]`,
    );
  const checkBody = (label: string, expectedBody: string) => {
    viewer.showComment(comment.id, false);
    report.check(
      label,
      viewer.commentText.includes(expectedBody) &&
        row()?.textContent === expectedBody.replace(/\s+/g, " ").trim(),
      JSON.stringify({ popup: viewer.commentText, row: row()?.textContent }),
    );
  };
  const replacement = "Revised saved comment";
  await host.apply((edit) => edit.rewrite(object, page, replacement));
  checkBody("an edited file note reaches the popup and the sidebar", replacement);
  await host.apply((edit) => edit.discard(object, page));
  viewer.showComment(comment.id, false);
  report.check(
    "deleting the file note removes both targets",
    !row() && viewer.commentOpen === -1,
    JSON.stringify({ row: row()?.textContent, open: viewer.commentOpen }),
  );
  await host.apply((edit) => edit.undo());
  checkBody("undoing deletion restores the edited note on both surfaces", replacement);
  await host.apply((edit) => edit.undo());
  checkBody("undoing the edit restores the original note on both surfaces", comment.body);
  await host.apply((edit) => edit.redo());
  checkBody("redoing the edit refreshes both surfaces", replacement);

  report.emit("[answers] returning to the first tab");
  // The answers are not kept with the tab. They are asked again by the
  // viewer a tab comes back in, because the panel they fill went with the
  // last one.
  await host.activate(a.id);
  await host.idle();
  const again = await settle(() => outlineRows().length > 0, SETTLE_MS);
  report.check(
    "a tab returned to has its outline again",
    again && outlineRows().length === outline.items.length && host.path() === first,
    String(outlineRows().length),
  );
  const own = allLinksIn(
    (await call("document_links", { doc: a.id })).items,
    new Map(),
    host.edits()!.map,
  ).length;
  // The two documents have to differ in how many links they have, or the
  // other one's list left in the viewer would pass for this one's.
  report.check(
    "and its own links, which are not the other document's",
    own !== followed && (await settle(() => host.viewer()?.linkCount === own, SETTLE_MS)),
    JSON.stringify({ held: host.viewer()?.linkCount ?? -1, own, other: followed }),
  );
}
