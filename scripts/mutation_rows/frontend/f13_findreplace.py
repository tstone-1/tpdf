"""Find bar replacement mutations."""

from __future__ import annotations

from .base import Mutation

ROWS = [
    # --- findreplace.ts: what is sent, and what comes next ----------------------------
    Mutation("replace: a match over two pages sent as one", "src/lib/findreplace.ts",
        "over: match.endPage !== undefined",
        "over: false",
        "groups the matches by page id, in the search's order"),
    Mutation("replace: the new words found again", "src/lib/findreplace.ts",
        "match.page !== from.page || match.start >= from.at",
        "match.page !== from.page || match.start >= 0",
        "passes over the new words and what is before them, and comes round"),
    Mutation("replace: come round before the search has looked everywhere", "src/lib/findreplace.ts",
        "next < 0 && !running && matches.length > 0",
        "next < 0 && matches.length > 0",
        "passes over the new words and what is before them, and comes round"),
    Mutation("replace: a selection keeps its old end", "src/lib/findreplace.ts",
        "Math.max(range.from, range.to + grown)",
        "Math.max(range.from, range.to)",
        "keeps a selection's end on the words it ended with"),
    Mutation("replace: the viewer starts over after each", "src/lib/viewer.ts",
        "this.searchFrom ? matchFrom(matches, this.searchFrom, running) : 0",
        "0",
        "goes past the new words, page after page, and then comes round"),
    Mutation("replace: matches left alone are not mentioned", "src/lib/findreplace.ts",
        "    whole: kept.length === 0,",
        "    whole: true,",
        "counts what was replaced, and what was not with each reason"),
]
