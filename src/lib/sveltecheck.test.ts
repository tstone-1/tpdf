import { describe, expect, test } from "vitest";
import pkg from "../../package.json";
import { verdict } from "../../scripts/svelte_check_verdict.js";

const START = '1797947303156 START "/work/tpdf"\n';
const CLEAN = "1797947303159 COMPLETED 618 FILES 0 ERRORS 0 WARNINGS 0 FILES_WITH_PROBLEMS\n";

describe("the svelte-check wrapper", () => {
  test("passes a run that finished without errors", () => {
    expect(verdict(0, START + CLEAN)).toBe(0);
    expect(verdict(0, START + CLEAN.replace("0 WARNINGS", "3 WARNINGS"))).toBe(0);
  });

  test("fails an exit code of 0 when the run never said it finished", () => {
    expect(verdict(0, "")).toBe(1);
    expect(verdict(0, START)).toBe(1);
  });

  test("fails an exit code of 0 that contradicts the summary", () => {
    expect(verdict(0, START + CLEAN.replace("0 ERRORS", "10 ERRORS"))).toBe(1);
    expect(verdict(0, START + CLEAN.replace("618 FILES", "0 FILES"))).toBe(1);
  });

  test("keeps a failing exit code, and fails a run ended by a signal", () => {
    expect(verdict(2, START + CLEAN)).toBe(2);
    expect(verdict(null, START + CLEAN)).toBe(1);
  });

  test("is what npm run check runs", () => {
    expect(pkg.scripts.check).toBe(
      "tsc --noEmit --project tsconfig.json && node scripts/svelte_check.js --tsconfig ./tsconfig.json",
    );
  });
});
