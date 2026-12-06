/**
 * The Windows print progress line, and the shape `commands/print.rs` sends it in.
 */

import { describe, expect, it } from "vitest";

import backend from "../../src-tauri/src/commands/print.rs?raw";
import {
  FAILURE_EVENT,
  PROGRESS_EVENT,
  printFailure,
  printingLine,
  stoppable,
  type Printing,
} from "./printing";

describe("the event is commands/print.rs's", () => {
  it("has the same name", () => {
    expect(backend).toContain(`pub const PROGRESS_EVENT: &str = "${PROGRESS_EVENT}";`);
  });

  it("carries the fields the backend sends, and no other", () => {
    const body = /struct Printing \{([\s\S]*?)\n\}/.exec(backend)?.[1] ?? "";
    const fields = [...body.matchAll(/^\s{4}(\w+):/gm)].map((m) => m[1]);
    const sample: Printing = { sent: 0, of: 1, state: "printing" };
    expect(fields).toEqual(Object.keys(sample));
    for (const state of ["printing", "sent", "failed", "stopped"])
      expect(backend).toContain(`"${state}"`);
  });
});

describe("post-submission print failures", () => {
  it("uses the event shared by Windows and GTK", () => {
    expect(backend).toContain(`pub const FAILURE_EVENT: &str = "${FAILURE_EVENT}";`);
  });

  it("reports partial submission when the driver has accepted a side", () => {
    expect(printFailure({ detail: "EndPage failed", sent: 1 }, "en-US")).toBe(
      "Printing did not finish. The printer may still print the sides it received. Sent 1 side to the printer.\n\nEndPage failed",
    );
  });
  it("localizes the heading and known reasons, preserving the driver's own detail", () => {
    for (const locale of ["de-DE", "de-DE-formal"] as const) {
      expect(printFailure({ detail: "queue reports E42", sent: 0 }, locale)).toBe(
        "Das Dokument wurde nicht gedruckt.\n\nqueue reports E42",
      );
      expect(printFailure({ detail: "no printer is installed", sent: 0 }, locale)).toBe(
        "Das Dokument wurde nicht gedruckt.\n\nes ist kein Drucker installiert",
      );
    }
    expect(printFailure({ detail: "queue reports E42", sent: 0 }, "en-US")).toBe(
      "The document was not printed.\n\nqueue reports E42",
    );
  });
});

describe("printingLine", () => {
  it("names the side being drawn, counted from 1", () => {
    expect(printingLine({ sent: 0, of: 5, state: "printing" })).toBe("Printing side 1 of 5...");
    expect(printingLine({ sent: 2, of: 5, state: "printing" })).toBe("Printing side 3 of 5...");
    // The last side's report arrives before "sent"; it never reads 6 of 5.
    expect(printingLine({ sent: 5, of: 5, state: "printing" })).toBe("Printing side 5 of 5...");
  });

  it("says how many were sent once the printer has them all", () => {
    expect(printingLine({ sent: 5, of: 5, state: "sent" })).toBe("Sent 5 sides to the printer.");
    expect(printingLine({ sent: 1, of: 1, state: "sent" })).toBe("Sent 1 side to the printer.");
  });

  it("says a stopped print stopped, and whether the printer may have sides already", () => {
    expect(printingLine({ sent: 0, of: 5, state: "stopped" })).toBe(
      "Printing stopped. Nothing was sent to the printer.",
    );
    expect(printingLine({ sent: 2, of: 5, state: "stopped" })).toBe(
      "Printing stopped. The printer may still print the sides it already had.",
    );
  });

  it("offers Stop only while a print is being drawn", () => {
    expect(stoppable({ sent: 1, of: 5, state: "printing" })).toBe(true);
    for (const state of ["sent", "failed", "stopped"] as const) {
      expect(stoppable({ sent: 1, of: 5, state })).toBe(false);
    }
  });

  it("clears the line on a failure, which Windows reports in its own message", () => {
    expect(printingLine({ sent: 2, of: 5, state: "failed" })).toBeNull();
  });
});
