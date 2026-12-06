# Backlog

Planned work that is decided in principle and not yet done.

## Adopt Prettier

Format the frontend with Prettier: its defaults plus `"printWidth": 100`, with
`prettier-plugin-svelte`. A `.prettierignore` skips `*.md` (the documents keep their hand
layout), the lockfiles, build output (`dist/`, `target/`), `src-tauri/`, generated files, and
`.github/` if a test pins workflow text.

Deferred on 2026-12-05, when ESLint was adopted alone. A trial reformat that day changed 322 of
the 379 files under `src` and broke 245 mutation anchors, because an anchor was source text
compared byte for byte.

Prepared on 2026-12-06, without adopting it: the tests and gates no longer depend on the layout
Prettier changes. Measured against a real run (Prettier 3.10.2, `prettier-plugin-svelte` 4.2.0,
323 of 381 files under `src` changed), the formatted tree has all anchors aimed, `vitest` green,
and the `sinks`, `wiring` and `views` gates green with the same counts as the unformatted tree. The
whole frontend table gives the same verdict line for each of its 2,346 rows before and after
the reformat, and so do the four viewer rows Prettier touched.

- The frontend and viewer tables find an anchor with white space ignored
  (`scripts/mutation_anchor.py`); 174 of the 245 differed in nothing else.
- 79 rows were re-aimed: 71 held a token Prettier adds or removes (a comma before a closing
  bracket, redundant parentheses, parentheses round one arrow parameter) and 8 were unique only
  by their indentation. Until Prettier is adopted nothing stops a new row from holding such a
  token again, so the trial below is still run first.
- `src/lib/sourcetext.ts` compares with white space ignored, and the tests that read
  `App.svelte` as text stop short of those tokens.

What adopting still needs, in the same change:

- a trial reformat in a copy of the tree with the `anchors` gate, `vitest` and the gates that
  read source run against it, to find rows and expectations written since;
- the three `eslint-disable-next-line` comments Prettier separates from their line
  (`src/lib/duplicate.ts`, two in `src/lib/textedit.ts`): six `eslint` errors on the formatted
  tree;
- `src/lib/opencheck.ts`, which grows to 4,543 lines and passes the 3,000-line ceiling of
  `check_mutation_test_files.py`: split it or decide the ceiling;
- the reformat in a commit of its own, containing nothing else, whose hash then goes into
  `.git-blame-ignore-revs` so `git blame` skips it.
