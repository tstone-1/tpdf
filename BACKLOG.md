# Backlog

Planned work that is decided in principle and not yet done.

## Adopt Prettier

Format the frontend with Prettier: its defaults plus `"printWidth": 100`, with
`prettier-plugin-svelte`. A `.prettierignore` skips `*.md` (the documents keep their hand
layout), the lockfiles, build output (`dist/`, `target/`), `src-tauri/`, generated files, and
`.github/` if a test pins workflow text.

Deferred on 2026-12-05, when ESLint was adopted alone. A trial reformat that day changed 322 of
the 379 files under `src` and broke 245 mutation anchors: 241 of the 2,322 in
`scripts/mutate_frontend.py` and 4 of the 69 in `scripts/mutate_viewer.py`. An anchor is source
text, so a reformat moves every one it touches. Adopting Prettier therefore needs, in the same
change:

- one mechanical pass that re-aims every broken anchor at the reformatted text, with the
  `anchors` gate reporting all anchors aimed afterwards, and the `types` gate green;
- the reformat in a commit of its own, containing nothing else, whose hash then goes into
  `.git-blame-ignore-revs` so `git blame` skips it.

Before adopting, run the `anchors` gate against a trial reformat in a copy of the tree, to
measure the size of the re-aim pass on the code as it is then.
