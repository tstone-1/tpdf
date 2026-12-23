"""Rust mutation rows: how the session file is replaced and read on Windows.

`session.rs` replaces the file with `fs::rename`, waits for a reader that shares
nothing, and does not take a file that is missing for a moment for a new session.
The refusals and the missing moment happen on Windows only, so every row runs there.
"""

from __future__ import annotations

from .base import Mutation

ROWS = [
    Mutation(
        "session file: replace through tempfile's persist",
        "src/session.rs",
        "|| fs::rename(&pending, path))",
        "|| tempfile::TempPath::from_path(&pending).persist(path).map_err(|e| { let _ = e.path.keep(); e.error }))",
        "a_save_replaces_a_file_that_is_being_read",
        only_on="windows",
    ),
    Mutation(
        "session file: give up on a save at the first refusal",
        "src/session.rs",
        "retrying(in_use, || fs::rename(&pending, path))",
        "fs::rename(&pending, path)",
        "a_save_waits_for_a_reader_that_shares_nothing",
        only_on="windows",
    ),
    Mutation(
        "session file: leave the scratch file of a refused save",
        "src/session.rs",
        "            let _ = fs::remove_file(&pending);\n",
        "",
        "a_save_waits_for_a_reader_that_shares_nothing",
        only_on="windows",
    ),
    Mutation(
        "session file: a file missing for a moment is a new session",
        "src/session.rs",
        "in_use(error) || (cfg!(windows) && error.kind() == io::ErrorKind::NotFound)",
        "in_use(error)",
        "a_session_missing_for_a_moment_is_not_a_new_one",
        only_on="windows",
    ),
    Mutation(
        "session file: an update gives up on a held file at once",
        "src/session.rs",
        "in_use(error) || (cfg!(windows) && error.kind() == io::ErrorKind::NotFound)",
        "cfg!(windows) && error.kind() == io::ErrorKind::NotFound",
        "reading_waits_for_a_file_someone_holds",
        only_on="windows",
    ),
    Mutation(
        "session file: the launch read gives up on a held file at once",
        "src/session.rs",
        "        retrying(in_use, || fs::read(path))\n",
        "        fs::read(path)\n",
        "reading_waits_for_a_file_someone_holds",
        only_on="windows",
    ),
]
