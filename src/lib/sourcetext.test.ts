import { describe, expect, it } from "vitest";

import app from "../App.svelte?raw";
import shared from "./sourcetext.cases.json";
import { functionIn, missingFrom, withoutComments } from "./sourcetext";

/**
 * The cases `scripts/check_view_after_await.py` is held to as well. Two lexers
 * read `App.svelte`, one per language, and these are what keeps them reading it
 * the same way: a case one of them got wrong would make the `views` gate and the
 * join checks here disagree about one file.
 */
describe("the cases shared with the Python lexer", () => {
  // The control: an empty file passes the loop below whatever either lexer does.
  it("has cases of every kind", () => {
    expect(shared.cases.length).toBeGreaterThan(5);
    for (const kind of ["code", "comment", "literal"] as const) {
      expect(
        shared.cases.some((one) => one[kind].length > 0),
        kind,
      ).toBe(true);
    }
  });

  for (const one of shared.cases) {
    it(one.name, () => {
      const code = withoutComments(one.source);
      for (const text of one.code) expect(code, `code: ${text}`).toContain(text);
      for (const text of one.comment) expect(code, `comment: ${text}`).not.toContain(text);
      // Kept here, and blanked by the Python side: both classed it as a literal.
      for (const text of one.literal) expect(code, `literal: ${text}`).toContain(text);
    });
  }
});

describe("source with its comments removed", () => {
  it("drops a line that is only in a comment, of each kind", () => {
    const source = [
      "const sent = send({ run: 0 }); // send({ run: runs.number })",
      "/* guard(); */",
      "/**",
      " * check();",
      " */",
      "<!-- <button onclick={stop}> -->",
      "keep();",
    ].join("\n");
    const code = withoutComments(source);
    expect(code).toContain("const sent = send({ run: 0 });");
    expect(code).toContain("keep();");
    for (const gone of ["runs.number", "guard();", "check();", "onclick={stop}"]) {
      expect(code, gone).not.toContain(gone);
    }
    expect(missingFrom(source, ["send({ run: runs.number })", "keep();"])).toEqual([
      "send({ run: runs.number })",
    ]);
  });

  it("keeps what only looks like a comment", () => {
    const source = [
      "const at = \"https://example.com/a\"; const b = '//not';",
      "const c = `x // ${ y /* gone */ } // z`;",
      "const d = /^https?:\\/\\//.test(at) ? a / b : c;",
      "const e = `${ `inner // kept` }`;",
    ].join("\n");
    const code = withoutComments(source);
    expect(code).toContain('"https://example.com/a"');
    expect(code).toContain("'//not'");
    expect(code).toContain("`x // ${ y  } // z`");
    expect(code).toContain("/^https?:\\/\\//.test(at) ? a / b : c;");
    expect(code).toContain("`${ `inner // kept` }`");
  });

  it("does not see whether a line runs, which is the limit of every check built on it", () => {
    // Written down as a test so that nobody takes a presence check for more:
    // each of these is found, and none of them does anything.
    const dead = [
      "if (false) { guard(); }",
      "function unused() { other(); }",
      "return; after();",
    ].join("\n");
    expect(missingFrom(dead, ["guard();", "other();", "after();"])).toEqual([]);
  });

  it("compares a line with its white space ignored, and nothing else", () => {
    const source = "call(\n    one,\n    two,\n  );";
    expect(
      missingFrom(source, ["call( one, two, );", "call(one,two,);", "call(one, two,\r\n\t);"]),
    ).toEqual([]);
    // A token is not white space: the trailing comma a formatter adds is still missing.
    expect(missingFrom(source, ["call(one, two)"])).toEqual(["call(one, two)"]);
  });

  it("does not see the space between two words, which is what ignoring white space costs", () => {
    // Written down so that nobody relies on it: `returnx` is found in `return x`.
    expect(missingFrom("return x;", ["returnx;"])).toEqual([]);
  });

  it("refuses a line with nothing in it, which every source would hold", () => {
    expect(() => missingFrom("keep();", [" \n "])).toThrow("nothing to find");
  });

  it("reads the whole of the component without losing its end", () => {
    // The control on the scanner itself: a string or a template it failed to
    // close would swallow the rest of the file, and every line after it would
    // be reported missing for the wrong reason.
    const code = withoutComments(app);
    expect(code).toContain("</script>");
    expect(code.trimEnd().endsWith("</style>")).toBe(true);
    expect(code.length).toBeLessThan(app.length);
    expect(code).not.toContain("/**");
  });
});

describe("one function of a source", () => {
  const source = [
    "  function first(): void {",
    "    one();",
    "    // two();",
    "  }",
    "",
    "  function second(): void {",
    "    two();",
    "  }",
  ].join("\n");

  it("ends where the function does, and has no comments", () => {
    const first = functionIn(source, "function first(): void {");
    expect(first).toContain("one();");
    expect(first).not.toContain("two();");
  });

  it("refuses a beginning that is not there, or is there twice", () => {
    expect(() => functionIn(source, "function third(")).toThrow("not in the source");
    expect(() => functionIn(source, "(): void {")).toThrow("in the source twice");
    expect(() => functionIn(source, "():void{")).toThrow("in the source twice");
    expect(() => functionIn(source, " \n")).toThrow("nothing to find");
  });

  it("finds a beginning that a formatter wrapped, and starts the answer at it", () => {
    const wrapped = [
      "  function third(",
      "    a: number",
      "  ): void {",
      "    three();",
      "  }",
      "  after();",
    ].join("\n");
    const third = functionIn(wrapped, "function third(a: number): void {");
    expect(third.startsWith("function third(")).toBe(true);
    expect(third).toContain("three();");
  });
});
