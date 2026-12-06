/**
 * Source read as text, for the tests that hold a join no test can import.
 *
 * `App.svelte` is where the window's parts are joined, and nothing imports it:
 * a test can only read it. That is a weak instrument, and this module is where
 * its limits are written down once.
 *
 * **What a check made with it can see:** that a line is in the code, with the
 * comments taken out first. A line that was replaced and left behind in a
 * comment is then missing, which a search of the raw file would not notice.
 *
 * **White space is not part of what it compares.** Space, tab, CR and LF are
 * ignored on both sides, the rule `scripts/mutation_anchor.py` applies to a
 * mutation's anchor, so a line is found however a formatter wraps or indents
 * it: `f(\n    a,\n  )` holds `f(a,)`. What that gives up is the space between
 * two words: `return x` and `returnx` are the same line here, and so are
 * `a b` and `ab` inside a string. The tokens a formatter adds or removes (a
 * trailing comma, parentheses round one arrow parameter or round an `await`)
 * are not white space, so an expected line is written to stop short of them.
 *
 * **What it cannot see:** whether the line runs. A line inside `if (false)`,
 * after a `return`, or in a function nothing calls is found exactly like one
 * that works. So nothing here is to stand in for a decision. A guard, an
 * order, a choice between two answers belongs in a `src/lib` function that the
 * component calls and a test calls too; what is left for a check on text is
 * that the component still hands that function its parts. Whether the parts do
 * what they should is the window checks' to say.
 *
 * Used by tests only.
 */

/** Characters after which a `/` starts a regular expression and not a division. */
const BEFORE_REGEX = "(,=:[!&|?{};+-*%<>~^";

/**
 * Words after which a `/` starts a regular expression: `return /x/` is a
 * pattern where `total /x/` would be two divisions. Missing until 2026-10-15,
 * when the cases shared with the Python lexer (which had them) found it: a
 * `return /a\//` read its last `//` as a comment and dropped the rest of the
 * line.
 */
const AFTER_WORD = ["return", "typeof", "case"];

/**
 * `source` with its comments removed: `//` to the end of the line, `/* ... *\/`
 * and, for a component's markup, `<!-- ... -->`.
 *
 * Strings, template literals and regular expressions are kept whole, so an
 * address in a string is not cut at its `//`. The code inside a template's
 * `${...}` is read as code.
 */
export function withoutComments(source: string): string {
  let out = "";
  let i = 0;
  // The brace depth each open `${` of a template was met at.
  const templates: number[] = [];
  let depth = 0;
  let last = "";
  // The identifier the code last ended with, for the three words after which a
  // `/` starts a regular expression although a letter precedes it.
  let word = "";

  /** Copies template text from `from`; answers where code resumes. */
  const template = (from: number): number => {
    let k = from;
    while (k < source.length) {
      if (source[k] === "\\") {
        k += 2;
        continue;
      }
      if (source[k] === "`") return k + 1;
      if (source.startsWith("${", k)) {
        templates.push(depth);
        return k + 2;
      }
      k++;
    }
    return source.length;
  };

  while (i < source.length) {
    const c = source[i] as string;
    if (source.startsWith("//", i)) {
      const end = source.indexOf("\n", i);
      i = end < 0 ? source.length : end;
      continue;
    }
    if (source.startsWith("/*", i)) {
      const end = source.indexOf("*/", i + 2);
      i = end < 0 ? source.length : end + 2;
      continue;
    }
    if (source.startsWith("<!--", i)) {
      const end = source.indexOf("-->", i + 4);
      i = end < 0 ? source.length : end + 3;
      continue;
    }
    if (c === '"' || c === "'") {
      let k = i + 1;
      while (k < source.length && source[k] !== c && source[k] !== "\n")
        k += source[k] === "\\" ? 2 : 1;
      out += source.slice(i, k + 1);
      i = k + 1;
      last = c;
      word = "";
      continue;
    }
    if (c === "`") {
      const end = template(i + 1);
      out += source.slice(i, end);
      i = end;
      last = "`";
      word = "";
      continue;
    }
    if (c === "/" && (last === "" || BEFORE_REGEX.includes(last) || AFTER_WORD.includes(word))) {
      let k = i + 1;
      let inClass = false;
      while (k < source.length && source[k] !== "\n") {
        if (source[k] === "\\") {
          k += 2;
          continue;
        }
        if (source[k] === "[") inClass = true;
        else if (source[k] === "]") inClass = false;
        else if (source[k] === "/" && !inClass) break;
        k++;
      }
      out += source.slice(i, k + 1);
      i = k + 1;
      last = "/";
      word = "";
      continue;
    }
    if (c === "{") depth++;
    else if (c === "}") {
      if (templates[templates.length - 1] === depth) {
        templates.pop();
        const end = template(i + 1);
        out += source.slice(i, end);
        i = end;
        last = "`";
        word = "";
        continue;
      }
      depth--;
    }
    if (c.trim() !== "") {
      // Python's `blanked` keeps the same state the same way, and the shared
      // cases in `sourcetext.cases.json` hold the two to it.
      const ident = /[\w$]/.test(c);
      word = ident ? (/[\w$]/.test(source[i - 1] ?? "") ? word + c : c) : "";
      last = c;
    }
    out += c;
    i++;
  }
  return out;
}

/** The white space a comparison here ignores: exactly space, tab, CR and LF. */
const SPACE = /[ \t\r\n]+/g;

/** `text` with its white space taken out. */
function squeezed(text: string): string {
  return text.replace(SPACE, "");
}

/**
 * The code of the function that begins with `from`, up to the line that closes
 * it at `indent`, with comments removed.
 *
 * `from` is found with white space ignored, like a line in `missingFrom`, so a
 * signature a formatter wrapped is still the one meant; the answer starts at
 * its first character. The end is still found by indentation: the first line
 * after the start that is `indent` and a `}`.
 *
 * Throws when `from` is not there, or is there twice (overlapping matches
 * count), or has nothing but white space in it: a name that matched nothing
 * would otherwise answer the whole file, in which anything is found.
 */
export function functionIn(source: string, from: string, indent = "  "): string {
  const code = withoutComments(source);
  const wanted = squeezed(from);
  if (wanted === "") throw new Error(`nothing to find: ${JSON.stringify(from)}`);
  // The code without white space, and where each of its characters sits in `code`.
  let flat = "";
  const at: number[] = [];
  for (let k = 0; k < code.length; k++) {
    const c = code[k] as string;
    if (c === " " || c === "\t" || c === "\r" || c === "\n") continue;
    flat += c;
    at.push(k);
  }
  const first = flat.indexOf(wanted);
  if (first < 0) throw new Error(`not in the source: ${from}`);
  if (flat.indexOf(wanted, first + 1) >= 0) throw new Error(`in the source twice: ${from}`);
  const start = at[first] as number;
  const end = code.indexOf(`\n${indent}}`, start);
  if (end < 0) throw new Error(`no end found for: ${from}`);
  return code.slice(start, end);
}

/**
 * Which of `lines` are not in the code of `source`, each compared with white
 * space ignored on both sides. Empty when all are there.
 *
 * A presence check and no more: see the module comment for what that is worth,
 * and for what ignoring white space gives up.
 */
export function missingFrom(source: string, lines: readonly string[]): string[] {
  const code = squeezed(withoutComments(source));
  return lines.filter((line) => {
    const wanted = squeezed(line);
    // A line of nothing but white space is in every source, so it proves nothing.
    if (wanted === "") throw new Error(`nothing to find: ${JSON.stringify(line)}`);
    return !code.includes(wanted);
  });
}
