/**
 * The public README against the command registry, in both directions.
 *
 * WHY THIS EXISTS. On 2026-08-22 an outside review compared the README with the
 * registry and found it describing a materially less capable product than the
 * binary: editing had *just begun*, *the open file is never modified in place*
 * -- false since Save in place shipped in `26.8.5` -- and the "Not built yet"
 * list still named ink, shapes, text boxes and squiggly, all four registered
 * with keyboard shortcuts. A prospective user was being told this does less
 * than it does.
 *
 * ## The two directions, and why one of them was not enough
 *
 * **Nothing claimed absent may be registered.** Each bullet under "Not built
 * yet" carries `<!-- not-built: id -->`, so claiming a feature is missing means
 * stating the absence in a form the registry can contradict. That was the whole
 * check until 2026-08-24, and it is structurally narrow: it catches a bullet
 * whose command ships *under the name the bullet guessed*. Stamps went on being
 * listed as absent after shipping as `edit.stamp.approved` and three siblings,
 * because the bullet had guessed `edit.addStamp` -- there was nothing for the
 * check to contradict, and it was green throughout.
 *
 * **Every registered command is classified.** The invariant that catches that
 * runs the other way: a command is either named in a `<!-- built: -->` marker
 * in the README's own prose, or in {@link UNLISTED} with a reason. A capability
 * cannot then arrive unmentioned by being called something nobody predicted,
 * because there is no third state to arrive in. It is the shape
 * `viewer_sweep.py` uses for fixtures and `viewercheck.ts` uses for commands.
 *
 * ## Why this is a test rather than a gate script
 *
 * `scripts/check_readme_claims.py` held the first direction and scanned
 * `appcommands.ts` for `id: "..."` with a regex. **Eleven of the seventy-seven
 * registered commands have template-literal ids** -- seven colours mapped from
 * `PALETTE` and four stamps from an inline array -- so those ids are literals
 * nowhere on disk and that scan saw none of them. Measured on 2026-08-24: it reported
 * `[OK]` on a README claiming `edit.stamp.approved` was not built, which is the
 * exact error it was written for, and it counted 66 commands against a registry
 * holding 77.
 *
 * Importing the registry removes the second parser rather than improving it.
 * That is the same reasoning `scripts/check_mutation_test_files.py` records for
 * taking test names from `vitest list --json`: a name built in a loop cannot be
 * found by grep. The README comes in through Vite's `?raw`, so neither half
 * needs a filesystem and no Node type declarations are added to a project that
 * deliberately has none.
 *
 * ## What is still not checked
 *
 * Everything in the README that is not a command: the status paragraph, the
 * measurements, the security position. There is no honest mechanical test for
 * "does this paragraph describe the product", and a keyword list approximating
 * one would be a second inventory to drift. `BUILD.md`'s release checklist
 * carries that half, and it is a checklist rather than a check on purpose --
 * naming which half is weak beats implying both are strong.
 *
 * Nor does a `built:` marker say the prose beside it is *accurate*. It says the
 * command is claimed somewhere a reader will look. A bullet describing a
 * command wrongly passes here exactly as one describing it well.
 */

import { describe, expect, it } from "vitest";

import readme from "../../README.md?raw";
import releaseWorkflow from "../../.github/workflows/release.yml?raw";
import { registerAppCommands, type AppActions } from "./appcommands";
import { CommandRegistry } from "./commands";

/** The heading whose bullets claim a command does *not* exist. */
const ABSENT_SECTION = "## Not built yet";

/** `<!-- built: view.zoomIn view.zoomOut -->` */
const BUILT = /<!--\s*built:\s*([^>]*?)\s*-->/g;

/** `<!-- not-built: edit.redactSelection -->` */
const ABSENT = /<!--\s*not-built:\s*([^>]*?)\s*-->/g;

/** The heading in the release notes whose sentence claims commands do not exist. */
const RELEASE_ABSENT_SECTION = "**What it is not, yet.**";

/**
 * The release notes, lifted out of the workflow that publishes them.
 *
 * They are a `cat > release-notes.md <<'NOTES'` heredoc rather than a file,
 * deliberately --- `release.yml` reads nothing from `CHANGELOG.md`, so no tag can
 * pick up a heading of the wrong shape --- and the cost of that is a block of
 * prose nothing could go red about. Hence this.
 *
 * Undented by the smallest indent any non-blank line has, which is what the
 * shell does with the heredoc; the markers would still be found without it,
 * and doing it anyway keeps the extraction honest about producing the text a
 * reader gets.
 */
function releaseNotes(): string {
  const body = /cat > release-notes\.md <<'NOTES'\n([\s\S]*?)\n\s*NOTES\n/.exec(
    releaseWorkflow,
  )?.[1];
  if (body === undefined) return "";
  const lines = body.split("\n");
  const indent = Math.min(
    ...lines
      .filter((line) => line.trim() !== "")
      .map((line) => line.length - line.trimStart().length),
  );
  return lines.map((line) => line.slice(indent)).join("\n");
}

/**
 * Registered commands the README deliberately does not mention, and why.
 *
 * A reason per command rather than per group, because the groups are the part
 * that changes: `nav.goToPage` and `nav.firstPage` are excluded for the same
 * sentence today and the day one of them grows a capability worth naming is the
 * day somebody has to read its own line.
 *
 * An entry here naming a command that is no longer registered fails, in the
 * direction that matters: an exclusion list outliving its subjects is how it
 * rots into a blanket permission.
 */
const UNLISTED: Record<string, string> = {
  // Opening and reloading are what a document viewer *is*. A README bullet
  // saying tpdf can open a file would be describing the category, not the
  // product, and the Status paragraph already says what it opens.
  "file.open": "opening a document is the category, not a feature of it",
  "file.reload": "re-reading the file is the other half of opening it",
  // Application furniture. Where the version came from and where the next one
  // comes from is the Releases link at the top; a bullet for each would be the
  // menu bar transcribed.
  "app.about": "the version is a menu item, and the Releases link is what a reader wants",
  "app.checkForUpdates": "updating is described by the Releases link, not by a command",
  "app.installUpdate": "the other half of the update flow, and the same answer",
  "app.restartForUpdate": "the last step of the same flow, and the same answer again",
  // Moving about a document. Five commands for one idea, and naming them
  // individually would describe the palette rather than what the product does.
  // Following a *link* is different and is claimed above, because a viewer that
  // cannot is worse and a reader cannot tell from the outside.
  "nav.nextPage": "paging through a document is what a scroller does, not a feature",
  "nav.previousPage": "the same idea in the other direction",
  "nav.firstPage": "a shortcut to an end of the same scroll",
  "nav.lastPage": "the other end of it",
  "nav.goToPage": "typing a page number is the palette's argument form, covered where it is",
  // The Escape half of a selection. "Text selection and copy" above claims the
  // capability; clearing one is not a second capability.
  "edit.clearSelection": "dropping a selection is not a capability beside making one",
};

/**
 * Every command the application registers, by id.
 *
 * The actions are a proxy answering every property with a function, and that is
 * honest for this question rather than lazy: registration reads no action -- the
 * `enabled` and `run` closures are called by the palette, never here -- so a
 * stub with fifty members would suggest they are exercised. If registration
 * ever *does* read one, this returns `undefined` where a number belongs and the
 * failure is loud at the moment it changes.
 */
function registeredIds(): string[] {
  const registry = new CommandRegistry();
  const unused = new Proxy({}, { get: () => () => undefined });
  registerAppCommands(registry, unused as unknown as AppActions);
  return registry.all().map((command) => command.id);
}

/** Every id named by `pattern` in `text`, in the order they appear. */
function claims(text: string, pattern: RegExp): string[] {
  const found: string[] = [];
  for (const match of text.matchAll(pattern)) {
    const list = match[1];
    if (list !== undefined) found.push(...list.split(/\s+/).filter(Boolean));
  }
  return found;
}

/**
 * The README's absence section --- from its heading to the next `##` --- and
 * where it begins.
 *
 * **One spelling of the slicing rule, read by both describe blocks.** It was two,
 * and the duplication is worse here than duplication usually is: the second
 * block's whole purpose is to compare its own list against the README's, so two
 * slices that had drifted apart would disagree silently *inside* the check
 * written to catch a disagreement. `at` is `-1` when the heading is gone, which
 * is a refusal each caller states rather than a section that quietly reads
 * empty.
 */
function absentSection(text: string, heading: string) {
  const at = text.indexOf(heading);
  if (at === -1) return { at, body: "", elsewhere: text };
  const next = text.indexOf("\n## ", at + heading.length);
  const end = next === -1 ? text.length : next;
  return { at, body: text.slice(at, end), elsewhere: text.slice(0, at) + text.slice(end) };
}

/** The ids appearing more than once in `names`. */
function repeated(names: readonly string[]): string[] {
  return [...new Set(names.filter((name) => names.indexOf(name) !== names.lastIndexOf(name)))];
}

describe("the README against the command registry", () => {
  const registered = registeredIds();
  const { at, body: absent, elsewhere } = absentSection(readme, ABSENT_SECTION);
  const builtClaims = claims(elsewhere, BUILT);
  const absentClaims = claims(absent, ABSENT);

  it("checks capability markers on both sides of the absence section", () => {
    const marker = (id: string) => `<!-- not-built: ${id} -->`;
    const split = absentSection(
      [marker("before"), ABSENT_SECTION, marker("inside"), "## Later", marker("after")].join("\n"),
      ABSENT_SECTION,
    );
    expect(claims(split.elsewhere, ABSENT)).toEqual(["before", "after"]);
    expect(claims(split.body, ABSENT)).toEqual(["inside"]);
  });

  // The four refusals. Each of these reads exactly like a clean run if it is
  // allowed to pass quietly: an empty registry, a missing section and a scan
  // that found no markers all produce zero disagreements.
  it("finds the registry", () => {
    expect(registered.length).toBeGreaterThan(0);
  });

  it("finds the section that carries the absence claims", () => {
    expect(at, `README.md has no '${ABSENT_SECTION}' heading`).not.toBe(-1);
    expect(absent.length).toBeGreaterThan(0);
  });

  it("finds absence claims to check", () => {
    // If the markers are ever stripped -- by a rewrite, or by somebody who
    // thought they were noise -- the check has to say so rather than agree.
    expect(absentClaims.length).toBeGreaterThan(0);
  });

  it("finds built claims to check", () => {
    expect(builtClaims.length).toBeGreaterThan(0);
  });

  it("claims nothing absent that the application registers", () => {
    const shipped = absentClaims.filter((id) => registered.includes(id));
    expect(shipped, "listed under 'Not built yet' and registered").toEqual([]);
  });

  it("claims nothing built that the application does not register", () => {
    // A renamed command leaves its marker behind, and a marker naming nothing is
    // a bullet that has quietly stopped being checked.
    const stale = builtClaims.filter((id) => !registered.includes(id));
    expect(stale, "claimed built in the README and not registered").toEqual([]);
  });

  it("claims each command once, in one direction", () => {
    expect(repeated(builtClaims), "claimed built more than once").toEqual([]);
    expect(repeated(absentClaims), "claimed absent more than once").toEqual([]);
    // The third assertion **cannot be the only red**, and that was measured
    // rather than reasoned about: an id in both lists is either registered, in
    // which case the absence check fires beside it, or not, in which case the
    // stale-marker check does. Both were run. It stays because the message
    // names the mistake -- a bullet copied from one section to the other -- and
    // the two checks that fire with it name the symptom instead.
    const both = builtClaims.filter((id) => absentClaims.includes(id));
    expect(both, "claimed built and absent at once").toEqual([]);
  });

  it("keeps the absence claims out of the prose and the built claims out of the list", () => {
    // The two markers mean opposite things, so a `built:` under "Not built yet"
    // is a contradiction the section split would otherwise swallow.
    expect(claims(absent, BUILT), "'built:' under 'Not built yet'").toEqual([]);
    expect(claims(elsewhere, ABSENT), "'not-built:' outside 'Not built yet'").toEqual([]);
  });

  it("excludes only commands that exist", () => {
    const stale = Object.keys(UNLISTED).filter((id) => !registered.includes(id));
    expect(stale, "excluded by name and not registered").toEqual([]);
  });

  it("does not both claim and exclude a command", () => {
    const both = builtClaims.filter((id) => id in UNLISTED);
    expect(both, "claimed built in the README and excluded here").toEqual([]);
  });

  it("classifies every registered command", () => {
    // The invariant the stamp episode needed: a command is claimed in the
    // README or excluded here, and there is no third place for one to sit.
    const unclassified = registered.filter((id) => !builtClaims.includes(id) && !(id in UNLISTED));
    expect(
      unclassified,
      "registered, and neither claimed in the README nor excluded with a reason",
    ).toEqual([]);
  });

  it("gives every exclusion a reason worth reading", () => {
    // A one-word reason is an allowlist doing the classifying instead of a
    // person, which is the failure mode this table has rather than drift.
    for (const [id, reason] of Object.entries(UNLISTED)) {
      expect(reason.split(/\s+/).length, `${id} has a reason of `).toBeGreaterThan(4);
    }
  });
});

describe("the release notes against the command registry", () => {
  /*
   * **The same invariant over a second document, and it is here rather than in
   * a gate script of its own because the second document restates the first.**
   *
   * `release.yml`'s notes said "Signature verification, inserting pages, true
   * redaction, forms and text editing are not built" --- a hand-kept copy of the
   * list the README already carries and this file already checks both ways. One
   * copy was checked on every commit and the other was prose in a YAML string,
   * and it is the unchecked one that has been wrong three releases running:
   * stamps in `26.8.8`, *Merge documents* in `26.8.10`, and **true redaction**
   * in `26.8.11`, which was published *as* the release that ships it.
   *
   * Nothing new is imported to do this. The registry is already here, and the
   * workflow comes in through the same `?raw` the README does, so there is no
   * second parser and no filesystem.
   *
   * ## The half this does not own, named rather than implied
   *
   * `26.8.10`'s failure was the other direction: *Merge documents* shipped and
   * the notes never mentioned it. That is **not** checked and should not be ---
   * a release body is prose, and requiring it to name all of the registry would
   * make it the palette transcribed. Step 11 of `BUILD.md` still says to read
   * it, and that half stays human.
   *
   * Nor is every phrase in the sentence covered. "Signature verification" names
   * no command, because verifying a signature is a behaviour rather than
   * something in the palette --- so the marker carries the three that are
   * commands and that phrase is checked by nobody. Saying so beats a marker
   * that guesses an id nothing registers, which is what the stamp episode was.
   */
  const registered = registeredIds();
  const notes = releaseNotes();
  const at = notes.indexOf(RELEASE_ABSENT_SECTION);
  const absentClaims = claims(notes, ABSENT);

  // The refusals, and they matter more here than in the README's half: this
  // text is extracted from a YAML file by a regex, so an edit to the workflow's
  // shape can leave the extraction matching nothing --- which looks exactly like
  // a release body that claims nothing wrong.
  it("finds the release notes inside the workflow", () => {
    expect(notes.length, "no `cat > release-notes.md` heredoc in release.yml").toBeGreaterThan(0);
  });

  it("puts the right installer links for each platform above the release history", () => {
    const header = notes.split("\n\n", 2).join("\n\n");
    expect(header).toMatch(/^## Downloads\n/);
    const rows = header.split("\n").filter((line) => line.includes("@ASSET@"));
    expect(
      rows.map((row) => [
        row.split("|")[1]?.trim(),
        ...Array.from(row.matchAll(/\]\(@ASSET@_([^)]+)\)/g), (match) => match[1]),
      ]),
    ).toEqual([
      ["Windows x64", "x64-setup.exe"],
      ["macOS Apple silicon", "aarch64.dmg"],
      ["Linux x64", "amd64.AppImage", "amd64.deb"],
      ["Linux ARM64", "aarch64.AppImage", "arm64.deb"],
    ]);
  });

  it("finds the sentence that carries the absence claims", () => {
    expect(at, `the release notes have no '${RELEASE_ABSENT_SECTION}' paragraph`).not.toBe(-1);
  });

  it("finds unbuilt markers in the notes to check", () => {
    expect(absentClaims.length, "no not-built markers in the release notes").toBeGreaterThan(0);
  });

  it("calls nothing unbuilt that the application registers", () => {
    // The one that would have caught 26.8.11 before it was published.
    const shipped = absentClaims.filter((id) => registered.includes(id));
    expect(shipped, "called unbuilt in the release notes and registered").toEqual([]);
  });

  it("claims each command absent once", () => {
    expect(repeated(absentClaims), "called unbuilt more than once").toEqual([]);
  });

  it("agrees with the README about what is not built", () => {
    // **The check that makes this worth having rather than a second list to
    // keep.** Two documents can each be free of registered commands and still
    // disagree with one another, and a reader who meets both then gets two
    // answers. The README's list is the one with a classification behind it ---
    // every registered command is claimed there or excluded with a reason --- so
    // it is the one this defers to.
    const readmeAbsent = claims(absentSection(readme, ABSENT_SECTION).body, ABSENT);
    expect(
      readmeAbsent.length,
      "the README's own list is empty, so there is nothing to agree with",
    ).toBeGreaterThan(0);
    const only = absentClaims.filter((id) => !readmeAbsent.includes(id));
    expect(only, "called unbuilt in the release notes and not in the README").toEqual([]);
  });

  it("keeps the built markers out of the release notes", () => {
    // There are none, and there should be none: the notes describe a release
    // rather than inventory the registry, so a `built:` marker here would be
    // the start of the second list this check exists to prevent.
    expect(claims(notes, BUILT), "'built:' in the release notes").toEqual([]);
  });
});
