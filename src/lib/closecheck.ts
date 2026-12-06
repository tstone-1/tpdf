/**
 * Closing several tabs and reopening the last one closed, in the running
 * application: `tabs_check.py --phase closing`.
 *
 * `tabclose.test.ts` holds which tabs each command means. What only the window
 * can show is the join in `App.svelte`: each tab closed through `closeTab`,
 * one after another, and a closed document opened again by its path.
 */

import type { OpenCheckHost } from "./opencheck";
import { call } from "./ipc";
import { settle, type Report } from "./checkreport";

const SETTLE_MS = 20_000;

export async function closingCheck(
  host: OpenCheckHost,
  expected: string,
  report: Report,
): Promise<void> {
  const [first, second, third] = expected.split("|");
  if (!first || !second || !third) throw new Error("three fixture paths required");
  const paths = () => host.tabs().map((tab) => tab.path);
  const names = () =>
    paths()
      .map((path) => [first, second, third].indexOf(path) + 1)
      .join(",");
  const until = (want: string) => settle(() => names() === want, SETTLE_MS);

  report.emit("[closing] opening three documents");
  await host.open(first);
  await host.open(second);
  await host.open(third);
  await host.idle();
  report.check("three tabs are open", names() === "1,2,3", names());

  host.viewer()!.restore({ page: 1, top_pt: 72, zoom: 1.5, fit: "none", turns: 0 });
  report.check(
    "the third document was left partway down page two",
    await settle(
      () => host.status()?.page === 2 && (host.viewer()?.position.top ?? 0) > 50,
      SETTLE_MS,
    ),
    `page ${host.status()?.page}, offset ${host.viewer()?.position.top}`,
  );
  const leftAt = host.viewer()!.position;
  const middle = host.tabs()[1]!;
  await host.activate(middle.id);
  await host.idle();
  host.run("file.closeTabsRight");
  report.check(
    "Close tabs to the right closes the one after the middle tab",
    await until("1,2"),
    names(),
  );

  await host.openings();
  await host.idle();
  // The ordinary open path (also used for a drop) must restore the closed
  // tab's latest place while the first two documents remain open.
  await host.open(third);
  report.check(
    "Open restores the third tab alongside the other two",
    await until("1,2,3"),
    names(),
  );
  await host.openings();
  report.check(
    "reopening restores the page and offset left in the closed tab",
    await settle(() => {
      const position = host.viewer()?.position;
      return position?.page === leftAt.page && Math.abs(position.top - leftAt.top) < 2;
    }, SETTLE_MS),
    `left ${leftAt.page}/${leftAt.top}, reopened ${host.viewer()?.position.page}/${host.viewer()?.position.top}`,
  );

  await host.activate(host.tabs()[1]!.id);
  await host.idle();
  host.run("file.closeTabsLeft");
  report.check(
    "Close tabs to the left closes the one before the middle tab",
    await until("2,3"),
    names(),
  );

  await host.activate(host.tabs()[0]!.id);
  await host.idle();
  host.run("file.closeOtherTabs");
  report.check("Close other tabs leaves the tab in front", await until("2"), names());

  // Closed in order: the first (to the left), then the third (the others).
  // The third is the one closed last, and the first comes back after it.
  await host.openings();
  await host.idle();
  host.run("file.reopenClosedTab");
  report.check("Reopen closed tab brings back the one closed last", await until("2,3"), names());
  await host.openings();
  await host.idle();
  host.run("file.reopenClosedTab");
  report.check("and again, the one closed before it", await until("2,3,1"), names());

  // The three copies are first.pdf, second.pdf and third.pdf in one folder,
  // so from the first the next is the second, which is open already: it is
  // shown, and the tab the reader came from is closed.
  report.emit("[closing] stepping through the folder");
  await host.activate(host.tabs().find((tab) => tab.path === first)!.id);
  await host.idle();
  host.run("file.nextInFolder");
  report.check("the next PDF in the folder moves the tab on", await until("2,3"), names());
  // The tab list changes before the close behind it finishes, and a command
  // run while a tab is closing is not offered.
  await host.openings();
  await host.idle();
  host.run("file.previousInFolder");
  const back = await until("3,1");
  const said = document.querySelector('[data-testid="problem"]')?.textContent?.trim() ?? "";
  report.check(
    "and the previous one moves it back",
    back,
    `${names()}; in front: ${host.path()}${said ? `; said: ${said}` : ""}`,
  );

  report.emit("[closing] a favourite");
  await host.openings();
  await host.idle();
  const viewer = host.viewer()!;
  const settled = () => settle(() => host.viewer()?.idle === true, SETTLE_MS);
  viewer.goToPage(1);
  await settled();
  const marked = host.status()?.page ?? 0;
  host.run("nav.addFavourite", "Results");
  viewer.goToPage(0);
  await settled();
  host.run("nav.addFavourite", "Overflow");
  const refused = await settle(
    () =>
      document
        .querySelector('[data-testid="problem"]')
        ?.textContent?.includes("All 500 favorites are in use") === true,
    SETTLE_MS,
  );
  const stored = (await call("session_load")).favourites ?? [];
  report.check(
    "the full list refuses another page and the 500th favourite survives loading the session",
    refused &&
      stored.length === 500 &&
      stored.some((one) => one.name === "Results" && one.path === first) &&
      !stored.some((one) => one.name === "Overflow"),
    String(stored.length),
  );
  host.run("nav.nextFavourite");
  await settled();
  // Not page 1, or going back to page 1 below could not tell the two apart.
  report.check(
    "Next favourite goes to the page marked",
    marked > 1 && host.status()?.page === marked,
    `marked page ${marked}, now on page ${host.status()?.page}`,
  );
  host.run("nav.removeFavourite");
  viewer.goToPage(0);
  await settled();
  host.run("nav.nextFavourite");
  await settled();
  report.check(
    "and after it is removed there is none to go to",
    host.status()?.page === 1,
    `now on page ${host.status()?.page}`,
  );
}
