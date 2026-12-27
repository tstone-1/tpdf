"""Controls for the remote checkout and for observations used by platform checks."""

from __future__ import annotations

import argparse
import io
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from datetime import date, timedelta
from pathlib import Path
from unittest.mock import patch

import check_classified
import check_dates
import check_doc_comments
import desktop_quiet
import fetch_pdfium
import installed_check
import mark_check
import nvda_check
import review_coverage
import run_on_mac
import run_on_windows as windows
import session_check
import stray
import viewer_check
import win_modules
import window_checks


class SourceGates(unittest.TestCase):
    def test_date_in_a_spaced_tracked_filename(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            subprocess.run(["git", "init", "-q", "-b", "main", temp], check=True)
            name = "Release notes.txt"
            path = root / name
            today = date.today()
            path.write_text((today + timedelta(days=1)).isoformat())
            subprocess.run(["git", "-C", temp, "add", "--", name], check=True)
            with (
                patch.object(check_dates, "ROOT", root),
                patch.object(check_dates, "EXEMPT", {}),
                redirect_stdout(io.StringIO()) as output,
            ):
                self.assertEqual(check_dates.main(today, today), 1)
                self.assertIn(name + ":1", output.getvalue())
                path.write_text(today.isoformat())
                self.assertEqual(check_dates.main(today, today), 0)
                path.unlink()
                self.assertEqual(check_dates.main(today, today), 2)

    def test_command_families_must_match_in_both_directions(self):
        family = "id: `edit.sample.${sample}`"
        single = 'id: "edit.one"'
        for registered, probed, expected in [(True, True, 0), (True, False, 1), (False, True, 1)]:
            registry = single + (family if registered else "")
            harness = (
                "const probes: Probe[] = ["
                + single
                + (family if probed else "")
                + "]; const registered = registry.all()"
            )
            with (
                patch.object(check_classified, "read", side_effect=[registry, harness]),
                redirect_stdout(io.StringIO()),
                redirect_stderr(io.StringIO()),
            ):
                self.assertEqual(check_classified.main(), expected)

    def test_an_unbound_final_comment_in_typescript_and_svelte(self):
        with tempfile.TemporaryDirectory() as temp:
            for name, opening, closing in [("a.ts", "", ""), ("a.svelte", "<script>", "</script>")]:
                path = Path(temp) / name
                code = opening + "\n/** Bound */\nconst x = 1;\n"
                path.write_text(code + closing)
                self.assertEqual(check_doc_comments.orphans(path), [])
                path.write_text(code + "/** Detached */\n" + closing)
                self.assertEqual(check_doc_comments.orphans(path), [(4, "Detached")])


class ReviewCoverage(unittest.TestCase):
    def test_overlapping_reviews_and_changes_since_a_full_read(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            (root / "src").mkdir()
            files = {
                "src/read.ts",
                "src/edited.ts",
                "src/skim.ts",
                "src/new.ts",
                "src-tauri/tests/cli.rs",
            }
            for name in files:
                (root / name).parent.mkdir(parents=True, exist_ok=True)
                (root / name).touch()
            reports = root / "docs" / "reviews"
            reports.mkdir(parents=True)
            report = (
                "**Scope** Clean main at `1234abcd`.\n"
                "<details><summary>Read in full (2)</summary>\n"
                "- `src/read.ts`\n- `src/edited.ts`\n</details>\n"
                "<details><summary>Skimmed or grepped only (1)</summary>\n"
                "- `src/skim.ts`\n</details>\n"
            )
            for day in (21, 22):
                (reports / f"2026-11-{day}_0900_codebase_deep.md").write_text(report)
            with (
                patch.object(review_coverage, "ROOT", root),
                patch.object(
                    review_coverage,
                    "paths_from_git",
                    side_effect=[files, {"src/edited.ts"}, {"src/edited.ts"}],
                ),
                patch.object(sys, "argv", ["coverage", "--list", "revisit"]),
                redirect_stdout(io.StringIO()) as output,
            ):
                review_coverage.main()
            result = output.getvalue()
            application = result.split("Application and client source/tests", 1)[1].split(
                "Repository code", 1
            )[0]
            self.assertIn("Fully read at least once: 2/5 (40.0%)", application)
            self.assertIn("Full read, matching current contents: 1/5 (20.0%)", application)
            self.assertIn("Only skimmed or searched: 1/5 (20.0%)", application)
            self.assertTrue(result.endswith("Application paths (revisit): 1\nsrc/edited.ts\n"))

    def test_record_survives_a_checkout_without_local_reports(self):
        with (
            tempfile.TemporaryDirectory() as temp,
            patch.object(review_coverage, "ROOT", Path(temp)),
        ):
            folder = Path(temp) / "docs" / "reviews"
            folder.mkdir(parents=True)
            report = folder / "2026-11-25_2103_codebase_deep.md"
            report.write_text(
                "**Scope** Clean main at `abcd1234`.\n"
                "<details><summary>Read in full (1)</summary>\n- `src/a.ts`\n</details>\n"
                "<details><summary>Skimmed (0)</summary>\n</details>\n"
            )
            original = review_coverage.review_history(record=True)
            self.assertEqual(original[report.name]["full"], ["src/a.ts"])
            self.assertEqual(original[report.name]["revision"], "abcd1234")
            self.assertEqual(review_coverage.review_history(record=True), original)
            report.unlink()
            self.assertEqual(review_coverage.review_history(record=False), original)

    def test_a_prior_clean_revision_does_not_certify_a_dirty_review(self):
        scope = "**Scope** main at `1234abcd` with unstaged edits. The previous review was clean."
        self.assertIsNone(review_coverage.clean_revision(scope))
        self.assertIsNone(
            review_coverage.clean_revision("**Scope** main at `1234abcd`, not clean.")
        )
        with self.assertRaisesRegex(ValueError, "paths do not match"):
            review_coverage.inventory(
                "<summary>Read in full (2)</summary>\n- `src/one.ts`\n</details>"
            )


class Observations(unittest.TestCase):
    def test_viewer_progress_is_live_and_preserves_the_validation_transcript(self):
        stream = io.StringIO()
        line = "[viewer] layout\n"
        result = line + "Größe\n[OK] rendered\n"
        prefix = line.replace("\n", "\r\n").encode() + b"Gr\xc3"

        with patch("subprocess.Popen") as launch, redirect_stdout(stream):
            app = launch.return_value

            def read(*, timeout):
                self.assertLessEqual(timeout, 2)
                if app.communicate.call_count <= 2:
                    raise subprocess.TimeoutExpired("viewer", 2, output=prefix)
                self.assertEqual(stream.getvalue(), line)
                return result, "watchdog"

            app.communicate.side_effect = read
            self.assertEqual(viewer_check._read_viewer(app, 20), (result, "watchdog"))
        self.assertEqual(stream.getvalue(), result)

    def test_viewer_timeout_preserves_partial_line_and_original_deadline(self):
        stream = io.StringIO()
        with patch("subprocess.Popen") as launch, redirect_stdout(stream):
            app = launch.return_value
            app.communicate.side_effect = [
                subprocess.TimeoutExpired("viewer", 2, output=b"layout\nre"),
                subprocess.TimeoutExpired("viewer", 1, output=b"layout\nrender"),
            ]
            with (
                patch.object(viewer_check.time, "monotonic", side_effect=[0, 0, 2, 2]),
                self.assertRaises(subprocess.TimeoutExpired),
            ):
                viewer_check._read_viewer(app, 3)
            self.assertEqual(app.communicate.call_args.kwargs["timeout"], 1)
        self.assertEqual(stream.getvalue(), "layout\nrender")

    def test_only_a_live_hidden_viewer_gets_one_focus_request(self):
        bundle = Path("tpdf Checks.app")
        hidden = b"[viewer 1] page=hidden\n"
        visible = b"[viewer 2] page=visible\n"
        for output, code, target, expected in (
            (hidden, None, bundle, 1),
            (hidden + visible, None, bundle, 0),
            (hidden, 0, bundle, 0),
            (hidden, None, None, 0),
        ):
            with (
                self.subTest(output=output, code=code, target=target),
                patch("subprocess.Popen") as launch,
                patch("subprocess.run") as request,
                redirect_stdout(io.StringIO()),
            ):
                app = launch.return_value
                app.poll.return_value = code
                app.communicate.side_effect = [
                    subprocess.TimeoutExpired("viewer", 2, output=output),
                    subprocess.TimeoutExpired("viewer", 2, output=output * 2),
                    (output.decode() * 2, ""),
                ]
                viewer_check._read_viewer(app, 20, bundle=target)
                self.assertEqual(request.call_count, expected)
                if expected:
                    self.assertEqual(
                        request.call_args.args[0], ["/usr/bin/open", "-a", str(bundle)]
                    )

    def test_uninstall_preserves_recovery_files_until_the_installation_is_gone(self):
        for registered, payload, code in [(True, False, 7), (False, True, 0), (False, False, 0)]:
            with (
                self.subTest(registered=registered, payload=payload),
                tempfile.TemporaryDirectory() as temp,
            ):
                folder = Path(temp) / "install"
                folder.mkdir()
                remover = folder / "uninstall.exe"
                remover.touch()
                if payload:
                    (folder / "tpdf.exe").touch()
                registry = {installed_check.UNINSTALL_KEY: "installed" if registered else None}
                before: dict[str, str | None] = {
                    installed_check.APP_KEY: None,
                    installed_check.PDF_CLASS: None,
                }
                checks = installed_check.Checks()
                with (
                    patch.object(installed_check, "bounded", return_value=code),
                    patch.object(installed_check, "registry", side_effect=registry.get),
                    patch.object(installed_check, "restore_app_key"),
                    redirect_stdout(io.StringIO()) as output,
                ):
                    installed_check.uninstall(checks, folder, before, run_it=True)
                self.assertEqual(remover.is_file(), registered or payload)
                self.assertEqual("the uninstaller succeeds" in checks.failed, bool(code))
                if code:
                    self.assertIn(f"exit {code}", output.getvalue())

    def test_engine_mappings_must_all_name_the_installed_file(self):
        engine = r"C:\Program Files\tpdf\pdfium\pdfium.dll"
        correct = win_modules.mapped_engines(["\\\\?\\" + engine.upper(), r"C:\pdfium-old\app.exe"])
        other = win_modules.mapped_engines([engine.replace("pdfium\\", "pdfium-old\\")])
        self.assertTrue(installed_check.installed_engine({1: correct}, engine))
        self.assertFalse(installed_check.installed_engine({1: correct | other}, engine))
        self.assertFalse(installed_check.installed_engine({1: correct, 2: other}, engine))
        self.assertFalse(installed_check.installed_engine({}, engine))
        with patch.object(win_modules, "modules_of", return_value=[r"C:\pdfium-old\tpdf.exe"]):
            self.assertEqual(win_modules.maps_parser(1), (False, 1))

    def test_failed_acl_inspection_and_reset_are_reported(self):
        folder = Path("fixture")
        denied = subprocess.CompletedProcess([], 5, "", "access denied")
        explicit = subprocess.CompletedProcess([], 0, "explicit ACE", "")
        for replies in ([denied], [explicit, denied]):
            with (
                patch.object(fetch_pdfium.os, "name", "nt"),
                patch.object(fetch_pdfium, "installed_complete", return_value=True),
                patch.object(fetch_pdfium.subprocess, "run", side_effect=replies),
                self.assertRaisesRegex(SystemExit, "access denied"),
            ):
                fetch_pdfium.install("win-x64", folder, False)

    def test_windows_stray_query_and_kill_failures_stay_visible(self):
        with patch.object(stray.sys, "platform", "win32"), redirect_stdout(io.StringIO()):
            with patch.object(
                stray.subprocess, "run", side_effect=subprocess.CalledProcessError(1, "CIM")
            ) as query:
                self.assertEqual(stray.main(["test-app"]), 2)
                self.assertTrue(query.call_args.kwargs["check"])
            with patch.object(
                stray.subprocess, "run", return_value=subprocess.CompletedProcess([], 0, "")
            ):
                self.assertEqual(stray.main(["test-app"]), 0)
            for code, expected in [(0, True), (3, False), (1, None)]:
                with patch.object(
                    stray.subprocess, "run", return_value=subprocess.CompletedProcess([], code)
                ):
                    if expected is None:
                        with self.assertRaises(subprocess.CalledProcessError):
                            stray._end(99, "test-app")
                    else:
                        self.assertIs(stray._end(99, "test-app"), expected)

    def test_nvda_walks_use_an_isolated_session(self):
        # Each walk starts tpdf itself, so each is held to it.
        for only in (None, "report"):
            with self.subTest(only=only), tempfile.TemporaryDirectory() as room:
                scratch = Path(room)
                original = scratch / "original"
                original.write_text("reader data")
                with (
                    patch.dict(os.environ, TPDF_SESSION_FILE=str(original)),
                    patch.object(nvda_check, "running", return_value=True),
                    patch.object(nvda_check.time, "sleep"),
                    patch.object(nvda_check.shutil, "copyfile"),
                    patch.object(nvda_check.subprocess, "run"),
                    patch.object(
                        nvda_check.subprocess, "Popen", side_effect=InterruptedError
                    ) as launch,
                ):
                    with self.assertRaises(InterruptedError):
                        nvda_check.walk(Path("tpdf"), scratch / "sample.pdf", scratch, only)
                    session = Path(launch.call_args.kwargs["env"]["TPDF_SESSION_FILE"])
                    session.write_text("test session")
                    self.assertEqual(session.parent, scratch)
                    self.assertNotEqual(session, original)
                    self.assertEqual(original.read_text(), "reader data")

    def test_clipboard_filename_is_an_applescript_argument(self):
        icon = Path('folder "with quotes"/icon.png')
        with (
            patch.object(mark_check.sys, "platform", "darwin"),
            patch.object(mark_check, "ICON", icon),
            patch.object(
                mark_check.subprocess, "run", return_value=subprocess.CompletedProcess([], 0)
            ) as called,
        ):
            self.assertTrue(mark_check.seed_clipboard())
        args = called.call_args.args[0]
        self.assertNotIn(str(icon), args[2])
        self.assertEqual(args[3:], [str(icon), mark_check.PASTED_TEXT])

    def test_saved_zoom_is_checked_independently_of_mode(self):
        with tempfile.TemporaryDirectory() as room, redirect_stdout(io.StringIO()):
            file = Path(room) / "session"
            pdf = str(Path(room).resolve() / "test.pdf")
            for zoom, good in [(99, False), (1.25, True)]:
                place = {
                    "path": pdf,
                    "page": session_check.EXPECTED_PAGE,
                    "turns": session_check.EXPECTED_TURNS,
                    "fit": "none",
                    "zoom": zoom,
                    "sidebar": True,
                }
                file.write_text(json.dumps({"places": [place]}))
                self.assertEqual(session_check.check_recorded_file(file, pdf), good)


def git(folder, *args):
    return subprocess.check_output(
        [
            "git",
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "core.hooksPath=/dev/null",
            "-C",
            folder,
            *args,
        ],
        text=True,
    ).strip()


class RemoteCheckout(unittest.TestCase):
    def test_standard_and_store_installer_names_carry_the_version(self):
        for name in ("tpdf_12.3.4_x64-setup.exe", "tpdf_12.3.4_store-x64-setup.exe"):
            with self.subTest(name=name):
                found = windows.INSTALLER.fullmatch(name)
                assert found is not None, name
                self.assertEqual(found.group(1), "12.3.4")
        for name in (
            "tpdf_store-x64-setup.exe",
            "tpdf_12.3.4_store-arm64-setup.exe",
            "tpdf_12.3.4_store-x64-setup.exe.bak",
        ):
            with self.subTest(name=name):
                self.assertIsNone(windows.INSTALLER.fullmatch(name))

    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name).resolve()
        self.clone = self.root / "clone"
        self.tree = self.root / "clone-check"
        self.run_dir = self.root / "clone-check-run" / windows.RUN_ID
        self.run_dir.mkdir(parents=True)
        self.clone.mkdir()
        git(self.clone, "init", "-q", "-b", "main")
        (self.clone / "sample").write_text("committed")
        git(self.clone, "add", "sample")
        git(self.clone, "commit", "-qm", "base")
        self.sha = git(self.clone, "rev-parse", "HEAD")
        (self.clone / "sample").write_text("pending")

    def script(self, extra=""):
        setup = windows.checkout(str(self.clone), self.sha).split("$lock =")[0]
        return f"Set-Alias python '{sys.executable}'\n" + setup + extra

    def powershell(self, script):
        path = self.root / "probe.ps1"
        path.write_text(script, encoding="utf-8-sig")
        done = subprocess.run(
            [
                shutil.which("pwsh") or "powershell",
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
                path,
            ],
            capture_output=True,
            text=True,
            timeout=30,
            check=False,
        )
        return done.stdout + done.stderr

    def check_cases(self, run):
        self.assertEqual(run(), 0)
        self.tree.rename(self.root / "moved")
        self.assertEqual(run(), 2, "stale Git registration")
        git(self.clone, "clone", "-q", str(self.clone), str(self.tree))
        (self.tree / "sample").write_text("another pending edit")
        self.assertEqual(run(), 2, "unrelated clone")
        self.assertEqual((self.tree / "sample").read_text(), "another pending edit")
        self.assertEqual((self.clone / "sample").read_text(), "pending")
        self.assertEqual(git(self.clone, "branch", "--show-current"), "main")

    @unittest.skipUnless(shutil.which("pwsh") or os.name == "nt", "PowerShell required")
    def test_windows_checkout_refuses_stale_and_unrelated_trees(self):
        self.check_cases(
            lambda: windows.verdict(self.powershell(self.script(f'"{windows.MARKER} 0"')))
        )

    @unittest.skipUnless(sys.platform == "darwin", "zsh receiver on Mac")
    def test_interrupted_mac_check_restores_visible_apps(self):
        script = run_on_mac.REMOTE.split('cat >"$run/hide.applescript"', 1)[1]
        script = (
            'cat >"$run/hide.applescript"' + script.split("printf '#!/bin/zsh", 1)[0]
        ).format()
        # Simulate the OS recording and changing visibility. No desktop is touched.
        setup = r"""run=$1; owned_app="$run/staged"; mkdir "$owned_app"
osascript() {
  if [[ $1 == *hide.applescript ]]; then print -l 'App One' 'App Two'
  elif [[ $1 == *show.applescript ]]; then print -r -- "shown $2" >> "$run/events"
  else print -r -- "hidden ${argv[-1]}" >> "$run/events"; fi
}
"""
        done = subprocess.run(
            ["zsh", "-c", setup + script + "kill -TERM $$", "check", self.run_dir],
            capture_output=True,
            timeout=8,
            check=False,
        )
        self.assertEqual(done.returncode, 2)
        self.assertEqual(
            (self.run_dir / "events").read_text().splitlines(),
            ["hidden App One", "hidden App Two", "shown App One", "shown App Two"],
        )
        self.assertFalse((self.run_dir / "staged").exists())

    def test_mac_script_travels_on_stdin_and_no_command_line(self):
        # From Windows, Git's MSYS ssh re-splits the command line by its own rules:
        # the shlex-quoted script arrived broken at `AppleScript's`, and a base64
        # copy of it arrived cut short (2026-12-09). Both commands are short and
        # need no quoting; the script reaches the other Mac only through stdin.
        commands = [run_on_mac.upload_command("abc123"), run_on_mac.run_command("abc123")]
        for command in commands:
            self.assertFalse(set("'\"\\") & set(command), command)
            self.assertLess(len(command), 200, command)
        path = run_on_mac.script_path("abc123")
        self.assertTrue(commands[0].endswith(f"cat > {path}"), commands[0])
        self.assertTrue(commands[1].startswith(f"zsh {path};"), commands[1])

    def test_mac_run_sends_the_script_before_the_bundle(self):
        # The guard is the CALL in main(), not the helpers: a main() that went back to
        # `zsh -c <script>` would leave the test above green.
        source = (windows.ROOT / "scripts" / "run_on_mac.py").read_text()
        body = source[source.index("def main()") :]
        self.assertIn("upload_command(run_id)", body)
        self.assertIn("input=remote(args, sha, capture, run_id).encode()", body)
        self.assertNotIn('"zsh -c "', body)

    @unittest.skipUnless(sys.platform == "darwin", "zsh receiver on Mac")
    def test_interrupt_after_bootstrap_unloads_only_the_owned_job(self):
        args = argparse.Namespace(
            only=[], pictures=False, phase=None, voiceover=False, clone="repo", timeout=15, wrap=""
        )
        receiver = run_on_mac.remote(args, "abc", "", "test-run")
        block = receiver[receiver.index('hidden=""') : receiver.index('if [[ -f "$run/timed-out"')]
        setup = r"""run=$1; tree=$run; owned_app="$run/app"; app=$owned_app
job="com.tpdf.windowchecks.test-run"
mkdir "$app"
osascript() { return 0; }
launchctl() { print -r -- "$*" >> "$run/events"; }
sleep() { kill -TERM $$; }
stop() { exit 3; }
"""
        done = subprocess.run(
            ["zsh", "-c", setup + block, "check", self.run_dir],
            capture_output=True,
            timeout=8,
            check=False,
        )
        self.assertEqual(done.returncode, 2, done.stderr)
        # Mac only, by the skipUnless above, which the checker does not read.
        domain = f"gui/{os.getuid()}"  # pyright: ignore[reportAttributeAccessIssue]
        self.assertEqual(
            (self.run_dir / "events").read_text().splitlines(),
            [
                f"bootstrap {domain} {self.run_dir}/job.plist",
                f"bootout {domain}/com.tpdf.windowchecks.test-run",
            ],
        )
        self.assertFalse((self.run_dir / "app").exists())

    @unittest.skipUnless(sys.platform == "darwin", "zsh receiver on Mac")
    def test_mac_checkout_refuses_stale_and_unrelated_trees(self):
        start = run_on_mac.REMOTE.index('[ -d "$tree" ] || git worktree')
        end = run_on_mac.REMOTE.index('echo "[OK] $tree')
        guard = run_on_mac.REMOTE[start:end].format(
            verify_worktree=(windows.ROOT / "scripts/check_worktree.py").read_text()
        )
        script = 'clone=$1; tree=$2; sha=$3; cd "$clone" || exit 2; stop() { exit 2; }\n' + guard
        self.check_cases(
            lambda: (
                subprocess.run(
                    ["zsh", "-c", script, "run", self.clone, self.tree, self.sha],
                    capture_output=True,
                    timeout=10,
                    check=False,
                ).returncode
            )
        )

    @unittest.skipUnless(shutil.which("pwsh") or os.name == "nt", "PowerShell required")
    def test_a_second_windows_check_cannot_acquire_the_first_ones_lock(self):
        lock = self.run_dir.parent / "worktree.lock"
        # A separate process owns the actual FileShare.None handle through the second checkout.
        owner = self.root / "owner.ps1"
        owner.write_text(
            f"$lock = [IO.File]::Open('{lock}', 'OpenOrCreate', 'ReadWrite', 'None')\n"
            "[Console]::WriteLine('locked')\n$null = [Console]::ReadLine()\n",
            encoding="utf-8-sig",
        )
        with subprocess.Popen(
            [
                shutil.which("pwsh") or "powershell",
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
                owner,
            ],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            text=True,
        ) as held:
            # A pipe, as asked for above.
            assert held.stdout is not None
            try:
                self.assertEqual(held.stdout.readline().strip(), "locked")
                self.assertIn("cannot lock", self.powershell(self.script()))
                self.assertFalse(self.tree.exists())
            finally:
                held.communicate("\n", timeout=5)
        self.assertEqual(windows.verdict(self.powershell(self.script(f'"{windows.MARKER} 1"'))), 1)
        self.assertEqual(windows.verdict("TPDF-REMOTE-EXIT another-run 0"), 2)

    @unittest.skipUnless(shutil.which("pwsh") or os.name == "nt", "PowerShell required")
    def test_generated_and_borrowed_fixtures_on_reuse(self):
        inputs = self.clone / "testdata"
        inputs.mkdir()
        self.tree.mkdir()
        git(self.tree, "init", "-q", "-b", "main")
        fixtures = self.tree / "testdata"
        fixtures.mkdir()
        (self.tree / ".gitignore").write_text("testdata/*\n")
        scripts = self.tree / "scripts"
        scripts.mkdir()
        (scripts / "ci_fixtures.py").write_text(
            "from pathlib import Path\nPath('testdata/local.pdf').write_bytes(b'generated')\n"
        )
        (inputs / "local.pdf").write_bytes(b"external")
        (fixtures / "withdrawn.pdf").write_bytes(b"legacy")
        prepare = (
            f"""Set-Alias python '{sys.executable}'
function Stop-Run($why, $code) {{ throw $why }}
$clone = '{self.clone}'; $run = '{self.run_dir}'; $runs = '{self.run_dir.parent}'
Set-Location -LiteralPath '{self.tree}'
"""
            + windows.FIXTURES
        )
        for version in [b"old", b"updated", None]:
            for name in ["borrowed.pdf", "borrowed.json"]:
                if version:
                    (inputs / name).write_bytes(version)
                else:
                    (inputs / name).unlink()
            self.assertIn("[OK] fixtures:", self.powershell(prepare))
            for name in ["borrowed.pdf", "borrowed.json"]:
                if version:
                    self.assertEqual((fixtures / name).read_bytes(), version)
                else:
                    self.assertFalse((fixtures / name).exists())
            self.assertEqual((fixtures / "local.pdf").read_bytes(), b"generated")
            self.assertFalse((fixtures / "withdrawn.pdf").exists())


class BusyDesktop(unittest.TestCase):
    """A check refused because somebody is using the desktop is its own outcome."""

    def test_a_blocked_check_is_counted_apart_from_a_failure(self):
        ok = ("viewer", window_checks.PASSED, "30s")
        blocked = ("marks on text", window_checks.REFUSED, "exit 3 after 40s")
        failed = ("tabs", window_checks.FAILED, "exit 1 after 20s")

        lines, code = window_checks.summary([ok, ok], 0)
        self.assertEqual(code, 0)
        self.assertEqual(lines[-1], "[OK] 2/2 window checks passed")

        lines, code = window_checks.summary([ok, blocked], 0)
        self.assertEqual(code, desktop_quiet.BLOCKED)
        self.assertNotIn("[FAIL]", "\n".join(lines))
        self.assertIn("[BLOCKED] marks on text    exit 3 after 40s", lines)
        self.assertIn(
            "[BLOCKED] 1 of 2 window checks were blocked by a desktop in use, "
            "and neither passed nor failed: marks on text",
            lines,
        )
        self.assertEqual(lines[-1], "[NOTE] 1 of 2 passed; run the blocked ones again")

        lines, code = window_checks.summary([ok, blocked, failed], 0)
        self.assertEqual(code, 1)
        self.assertEqual(lines[-1], "[FAIL] 1 of 3 window checks failed: tabs")
        self.assertIn("marks on text", lines[-2])

    def test_only_exit_3_is_read_as_blocked(self):
        self.assertEqual(
            [window_checks.outcome(code) for code in (0, 1, 2, 3, 4)],
            ["passed", "failed", "failed", "blocked", "failed"],
        )

    def test_the_remote_runner_passes_blocked_through_and_nothing_else_above_2(self):
        self.assertEqual(windows.verdict(f"{windows.MARKER} 3"), desktop_quiet.BLOCKED)
        self.assertEqual(windows.verdict(f"{windows.MARKER} 4"), 2)
        self.assertEqual(windows.verdict(f"{windows.MARKER} 1"), 1)

    def wait(self, idles: list[float | None], quiet: float = 30, limit: float = 120):
        """`wait_until_quiet` over a desktop whose idle time is read from `idles`,
        with a clock that moves only when the function sleeps."""
        now = [0.0]
        slept: list[float] = []
        readings = iter(idles)

        def sleep(seconds: float) -> None:
            slept.append(seconds)
            now[0] += seconds

        with redirect_stdout(io.StringIO()):
            reason = desktop_quiet.wait_until_quiet(
                quiet, limit, idle=lambda: next(readings), sleep=sleep, clock=lambda: now[0]
            )
        return reason, slept

    def test_a_quiet_desktop_goes_on_at_once(self):
        self.assertEqual(self.wait([45.0]), (None, []))
        # Off Windows there is no reading, and nothing to wait for.
        self.assertEqual(self.wait([None]), (None, []))

    def test_recent_input_is_waited_out(self):
        reason, slept = self.wait([2.0, 7.0, 12.0, 17.0, 22.0, 27.0, 31.0])
        self.assertIsNone(reason)
        # Never longer than until the quiet would be reached, and in steps of 5 s.
        self.assertEqual(slept, [5.0] * 5 + [3.0])

    def test_input_that_goes_on_is_refused(self):
        reason, slept = self.wait([1.0] * 100)
        self.assertIsNotNone(reason)
        self.assertIn("somebody is using this machine", reason or "")
        self.assertLessEqual(sum(slept), 120)
        self.assertGreater(len(slept), 0)

    def test_refusing_prints_one_blocked_line_and_returns_its_code(self):
        with redirect_stdout(io.StringIO()) as out:
            self.assertEqual(desktop_quiet.refuse("why"), desktop_quiet.BLOCKED)
        self.assertEqual(out.getvalue(), "[BLOCKED] why\n")

    def test_a_focus_refusal_in_the_mark_check_is_blocked_not_failed(self):
        def refuse(pid: int) -> None:
            raise mark_check.FocusRefused("The mark check's web view does not have focus")

        app = [
            sys.executable,
            "-c",
            "import time; print('MARKCHECK-REGION-READY', flush=True); time.sleep(30)",
        ]
        with (
            tempfile.TemporaryDirectory() as temp,
            patch.object(mark_check, "activate_copy", refuse),
        ):
            code, out = mark_check.windows_marks(
                app, dict(os.environ), 20, Path(temp) / "marks.log"
            )
        self.assertEqual(code, desktop_quiet.BLOCKED)
        self.assertTrue(out.startswith("[BLOCKED] The mark check's web view does not have focus"))

        def broken(pid: int) -> None:
            raise RuntimeError("something else")

        with (
            tempfile.TemporaryDirectory() as temp,
            patch.object(mark_check, "activate_copy", broken),
        ):
            code, out = mark_check.windows_marks(
                app, dict(os.environ), 20, Path(temp) / "marks.log"
            )
        self.assertEqual((code, out), (1, "[FAIL] something else\n"))


if __name__ == "__main__":
    unittest.main()
