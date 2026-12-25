"""Rust mutation rows: find and replace, from the hits of a page to the changes
of its lines (`findreplace.rs`), and the one undo step they are (`docmodel.rs`).

Added 2026-12-25 with the feature.
"""

from __future__ import annotations

from .base import Mutation

ROWS = [
    Mutation("find and replace: a run with other hits than the page shows", "src/findreplace.rs",
        "        if hits.len() != on {",
        "        if hits.len() < on.min(1) {",
        "what_no_line_can_answer_is_counted_with_its_reason"),
    Mutation("find and replace: replace part of a letter", "src/findreplace.rs",
        "            if !query.is_all_of(&found) {",
        "            if false && !query.is_all_of(&found) {",
        "a_match_on_part_of_a_letter_is_left_alone"),
    Mutation("find and replace: a hit that goes on over the page", "src/findreplace.rs",
        "        if hit.over {",
        "        if false && hit.over {",
        "what_no_line_can_answer_is_counted_with_its_reason"),
    Mutation("find and replace: keep the text between two hits out", "src/findreplace.rs",
        "            next.extend(&letters[done..start]);",
        "            next.extend(&letters[start..start]);",
        "every_hit_in_a_line_is_replaced_by_one_change"),
    Mutation("find and replace: an edit back to the file's words stays one", "src/findreplace.rs",
        "            layout = None;",
        "            let _ = &mut layout;",
        "a_changed_line_is_changed_again_and_back"),
    Mutation("find and replace: more changed lines than a document takes", "src/findreplace.rs",
        "        if !known(&change) && *room == 0 {",
        "        if false {",
        "a_page_that_takes_only_so_many_changes_keeps_the_ones_that_fit"),
    Mutation("find and replace: a full page loses every line", "src/findreplace.rs",
        "            Some(reason) if batch.len() == 1 => {",
        "            Some(reason) if !batch.is_empty() => {",
        "a_page_that_takes_only_so_many_changes_keeps_the_ones_that_fit"),
    Mutation("find and replace: an undo for each line", "src/edits.rs",
        ".replace_text_in(PageId::from_raw(page), change, gesture(sweep))",
        ".replace_text_in(PageId::from_raw(page), change, None)",
        "what_one_find_and_replace_changed_is_one_step"),
    Mutation("find and replace: the command line drops a page's reason", "src/cli/edit.rs",
        "                tally.keep(wanted.len(), reason);\n                continue;",
        "                let _ = reason;\n                continue;",
        "find_replace_changes_the_lines_of_every_page_and_counts_the_rest"),
]
