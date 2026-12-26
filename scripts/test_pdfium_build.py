"""Failure controls for the source-build artifact boundary and the pinned downloads.

Standard library only.
"""

import contextlib
import hashlib
import http.client
import io
import json
import os
import socket
import ssl
import tarfile
import tempfile
import threading
import unittest
import urllib.error
from copy import deepcopy
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path
from unittest import mock

import fetch_file
import fetch_pdfium
import fetch_tessdata
from build_pdfium import (
    canonical_archive,
    check_upstream_report,
    complete_licenses,
    digest,
    download,
    windows_bash,
)
from fetch_pdfium import read_stamp
from pdfium_verify import LIMITATIONS, ORDINARY, verify


def observation():
    """A manifest and an observation that verify: ordinary cases extract their
    authored text, each limitation extracts exactly its pinned wrong text."""
    names = sorted(ORDINARY | set(LIMITATIONS))
    manifest = {"cases": [{"file": name, "expected": "AB"} for name in names]}

    def seen(text):
        chars = [[ord(ch), [float(i), float(i + 1), 0.0, 1.0]] for i, ch in enumerate(text)]
        return {"text": text, "chars": chars, "pixels_sha256": "a" * 64}

    return manifest, {name: seen(LIMITATIONS.get(name, "AB")) for name in names}


class StampTests(unittest.TestCase):
    def test_only_a_one_line_stamp_uses_the_legacy_check(self):
        archive, library, name = "a" * 64, "b" * 64, "lib/libpdfium.so"
        with tempfile.TemporaryDirectory() as scratch:
            root = Path(scratch)
            for tail, expected in [
                ("", (archive, None, None)),
                (f"{library}  {name}\n", (archive, library, name)),
                (f"abcde  {name}\n", None),
                (f"{'x' * 64}  {name}\n", None),
                ("\n", None),
                (f"{library}  {name}\nextra\n", None),
            ]:
                with self.subTest(tail=tail):
                    (root / "SHA256.txt").write_text(f"{archive}  pdfium.tgz\n" + tail)
                    self.assertEqual(read_stamp(root), expected)


class ObservationTests(unittest.TestCase):
    def test_accepts_nine_correct_and_two_pinned_limitations(self):
        self.assertEqual(verify(*observation())["ordinary_correct"], 9)

    def test_rejects_an_ordinary_case_with_wrong_text(self):
        manifest, seen = observation()
        seen["arabic.pdf"]["text"] = "BA"
        seen["arabic.pdf"]["chars"].reverse()
        with self.assertRaisesRegex(ValueError, "differs from the authored text"):
            verify(manifest, seen)

    def test_rejects_missing_and_duplicate_fixtures(self):
        for alteration in ("missing", "duplicate"):
            with self.subTest(alteration=alteration):
                manifest, seen = observation()
                if alteration == "missing":
                    seen.pop(manifest["cases"].pop()["file"])
                else:
                    manifest["cases"][1] = manifest["cases"][0]
                with self.assertRaisesRegex(ValueError, "inventory"):
                    verify(manifest, seen)

    def test_rejects_missing_observation(self):
        manifest, seen = observation()
        seen.pop("latin.pdf")
        with self.assertRaisesRegex(ValueError, "inventory"):
            verify(manifest, seen)

    def test_rejects_empty_observation(self):
        manifest, seen = observation()
        seen["latin.pdf"] = {"text": "", "chars": [], "pixels_sha256": "a" * 64}
        with self.assertRaisesRegex(ValueError, "empty observation"):
            verify(manifest, seen)

    def test_rejects_character_text_disagreement(self):
        manifest, seen = observation()
        seen["arabic.pdf"]["chars"].reverse()
        with self.assertRaisesRegex(ValueError, "indices disagree"):
            verify(manifest, seen)

    def test_rejects_a_limitation_extracting_different_wrong_text(self):
        manifest, seen = observation()
        # The patched 8044 build's order for this case: Latin in place, Hebrew reversed.
        text = "Hello \u05d4\u05d9\u05d5\u05dd \u05e2\u05d5\u05dc\u05dd \u05e9\u05dc\u05d5\u05dd"
        seen["latin-prefix.pdf"]["text"] = text
        seen["latin-prefix.pdf"]["chars"] = [[ord(c), [0.0, 1.0, 0.0, 1.0]] for c in text]
        with self.assertRaisesRegex(ValueError, "known limitation changed") as raised:
            verify(manifest, seen)
        message = str(raised.exception)
        self.assertIn("observed: " + ascii(text), message)
        self.assertIn("expected: " + ascii(LIMITATIONS["latin-prefix.pdf"]), message)
        self.assertIn("authored: " + ascii("AB"), message)

    def test_an_ordinary_failure_names_both_strings(self):
        manifest, seen = observation()
        seen["arabic.pdf"]["text"] = "BA"
        seen["arabic.pdf"]["chars"].reverse()
        with self.assertRaises(ValueError) as raised:
            verify(manifest, seen)
        self.assertIn("observed: 'BA'", str(raised.exception))
        self.assertIn("expected: 'AB'", str(raised.exception))

    def test_rejects_a_limitation_that_is_now_correct(self):
        manifest, seen = observation()
        seen["latin-suffix.pdf"]["text"] = "AB"
        seen["latin-suffix.pdf"]["chars"] = [[65, [0.0, 1.0, 0.0, 1.0]], [66, [1.0, 2.0, 0.0, 1.0]]]
        with self.assertRaisesRegex(ValueError, "now extracts correctly"):
            verify(manifest, seen)


class ArtifactTests(unittest.TestCase):
    def test_windows_bash_belongs_to_git_installation(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            shell = root / "Git/bin/bash.exe"
            shell.parent.mkdir(parents=True)
            shell.touch()
            for relative in ("cmd/git.exe", "bin/git.exe", "mingw64/bin/git.exe"):
                self.assertEqual(windows_bash(root / "Git" / relative), shell.resolve())
            shell.unlink()
            other = root / "Windows/System32/bash.exe"
            other.parent.mkdir(parents=True)
            other.touch()
            with self.assertRaisesRegex(ValueError, "Git Bash is absent"):
                windows_bash(root / "Git/cmd/git.exe")

    def test_archive_is_identical_across_mtime_and_permission_changes(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            stage = root / "stage"
            (stage / "lib").mkdir(parents=True)
            library = stage / "lib/libpdfium.dylib"
            library.write_bytes(b"synthetic-library")
            canonical_archive(stage, root / "first.tgz")
            os.utime(library, (123, 456))
            library.chmod(0o755)
            canonical_archive(stage, root / "second.tgz")
            self.assertEqual(digest(root / "first.tgz"), digest(root / "second.tgz"))
            with tarfile.open(root / "first.tgz") as archive:
                self.assertEqual(archive.getnames(), ["lib/libpdfium.dylib"])
                library_file = archive.extractfile("lib/libpdfium.dylib")
                assert library_file is not None
                self.assertEqual(library_file.read(), b"synthetic-library")

    def test_no_skipped_or_missing_upstream_tests(self):
        valid = {
            "tests": 2,
            "failures": 0,
            "disabled": 0,
            "errors": 0,
            "testsuites": [
                {
                    "testsuite": [
                        {"status": "RUN", "result": "COMPLETED"},
                        {"status": "RUN", "result": "COMPLETED"},
                    ]
                }
            ],
        }
        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / "tests.json"
            path.write_text(json.dumps(valid))
            check_upstream_report(path, 2)
            variants = []
            for key in ("tests", "failures", "disabled", "errors"):
                bad = deepcopy(valid)
                bad[key] += 1
                variants.append(bad)
            bad = deepcopy(valid)
            bad["testsuites"][0]["testsuite"][0]["result"] = "SKIPPED"
            variants.append(bad)
            bad = deepcopy(valid)
            bad["testsuites"] = []
            variants.append(bad)
            for bad in variants:
                path.write_text(json.dumps(bad))
                with self.assertRaises(ValueError):
                    check_upstream_report(path, 2)

    def test_unknown_library_blocks_packaging(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            licenses = root / "licenses"
            licenses.mkdir()
            (licenses / "pdfium.txt").write_text("Synthetic license fixture")
            complete_licenses(root, root, "")
            complete_licenses(root, root, "[..] some ordinary output line\n")
            for line in (
                "::warning file=steps/08-licenses.sh::Unknown library unlisted",
                "::warning file=steps/08-licenses.sh::Unknown library abseil-cpp",
                # The previous builder's spelling, and any other warning shape,
                # refuse rather than pass unread.
                "WARNING: unknow library libyuv",
                "warning: something else",
                "::warning::Unknown library libyuv",
                "::error file=steps/08-licenses.sh::anything",
                "Unknown library libyuv",
            ):
                with self.subTest(line=line), self.assertRaisesRegex(ValueError, "incomplete"):
                    complete_licenses(root, root, "first line\n  " + line + "\nlast line")
            (licenses / "pdfium.txt").write_text("")
            with self.assertRaisesRegex(ValueError, "empty"):
                complete_licenses(root, root, "")

    def test_libyuv_notice_is_copied_from_its_license_file(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            (root / "licenses").mkdir()
            (root / "licenses/pdfium.txt").write_text("Synthetic PDFium license fixture")
            source = root / "third_party/libyuv/LICENSE"
            source.parent.mkdir(parents=True)
            source.write_text("Synthetic libyuv license fixture")
            complete_licenses(
                root, root, "::warning file=steps/08-licenses.sh::Unknown library libyuv"
            )
            self.assertEqual((root / "licenses/libyuv.txt").read_bytes(), source.read_bytes())

    def test_brotli_notice_is_copied_from_its_license_file(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            (root / "licenses").mkdir()
            (root / "licenses/pdfium.txt").write_text("Synthetic PDFium license fixture")
            source = root / "third_party/brotli/LICENSE"
            source.parent.mkdir(parents=True)
            source.write_text("Synthetic brotli license fixture")
            complete_licenses(
                root, root, "::warning file=steps/08-licenses.sh::Unknown library brotli"
            )
            self.assertEqual((root / "licenses/brotli.txt").read_bytes(), source.read_bytes())


BODY = b"the complete file " * 100
SHA256 = hashlib.sha256(BODY).hexdigest()
#: Replies as (status, body, declared length).
WHOLE = (200, BODY, len(BODY))
SHORT = (200, BODY[:700], len(BODY))
WRONG = (200, b"x" * len(BODY), len(BODY))


class Response(io.BytesIO):
    """The declared BODY; a cut one fails after its bytes, as a socket does on a reset."""

    def __init__(self, body, *, cut=False):
        super().__init__(body)
        self.headers = {"Content-Length": str(len(BODY))}
        self.cut = cut

    def read(self, size=-1, /):
        data = super().read(size)
        if self.cut and not data:
            raise ConnectionResetError(10054, "Verbindung zur\u00fcckgesetzt")
        return data


class DownloadTests(unittest.TestCase):
    """The shared `fetch`, then what each of the three scripts makes of its result."""

    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        self.dest = self.root / "file.bin"
        self.log = io.StringIO()
        self.enterContext(contextlib.redirect_stdout(self.log))
        self.enterContext(contextlib.redirect_stderr(io.StringIO()))
        self.sleep = self.enterContext(mock.patch("fetch_file.time.sleep"))

    def serve(self, *replies):
        """A server giving (status, body, declared length) in turn, then the last again."""
        requests = []

        class Handler(BaseHTTPRequestHandler):
            def do_GET(self):
                status, body, size = replies[min(len(requests), len(replies) - 1)]
                requests.append(self.path)
                self.send_response(status)
                self.send_header("Content-Length", str(size))
                self.end_headers()
                self.wfile.write(body)

            def log_message(self, format, *args):
                pass

        server = HTTPServer(("127.0.0.1", 0), Handler)
        thread = threading.Thread(target=server.serve_forever, kwargs={"poll_interval": 0.01})
        thread.start()
        self.addCleanup(server.server_close)
        self.addCleanup(thread.join)
        self.addCleanup(server.shutdown)
        return f"http://127.0.0.1:{server.server_port}/file.bin", requests

    def tessdata(self, url):
        """Points `fetch_tessdata` at `url` and at the scratch folder."""
        for name, value in [("DEST", self.root), ("URL", url), ("PINS", {"file.bin": SHA256})]:
            self.enterContext(mock.patch.object(fetch_tessdata, name, value))

    def assert_retries(self, count):
        lines = [line for line in self.log.getvalue().splitlines() if "[WARN]" in line]
        self.assertEqual(len(lines), count, lines)
        self.assertTrue(all(line.isascii() and "retrying" in line for line in lines), lines)
        self.assertEqual(self.sleep.call_count, count)

    def test_a_reset_in_the_middle_starts_again_from_an_empty_file(self):
        replies = [Response(b"left over" * 10, cut=True), Response(BODY)]
        with mock.patch("fetch_file.urllib.request.urlopen", side_effect=replies) as opened:
            fetch_file.fetch("https://example.invalid/file.bin", self.dest)
        self.assertEqual(opened.call_count, 2)
        self.assertEqual(self.dest.read_bytes(), BODY)
        self.assert_retries(1)

    def test_a_body_that_ends_early_is_fetched_again(self):
        url, requests = self.serve(SHORT, WHOLE)
        fetch_file.fetch(url, self.dest)
        self.assertEqual(len(requests), 2)
        self.assertEqual(self.dest.read_bytes(), BODY)
        self.assert_retries(1)

    def test_the_last_interruption_is_raised(self):
        url, requests = self.serve(SHORT)
        with self.assertRaisesRegex(ConnectionError, "ended after 700 of 1800 bytes"):
            fetch_file.fetch(url, self.dest)
        self.assertEqual(len(requests), fetch_file.ATTEMPTS)
        self.assert_retries(fetch_file.ATTEMPTS - 1)

    def assert_status_requests(self, status, count):
        url, requests = self.serve((status, b"", 0))
        with self.assertRaises(urllib.error.HTTPError) as caught:
            fetch_file.fetch(url, self.dest)
        caught.exception.close()
        self.assertEqual(caught.exception.code, status)
        self.assertEqual(len(requests), count)
        self.assert_retries(count - 1)

    def test_a_missing_file_is_not_asked_for_again(self):
        self.assert_status_requests(404, 1)

    def test_a_server_that_is_busy_is_asked_again(self):
        self.assert_status_requests(503, fetch_file.ATTEMPTS)

    def test_interruptions_are_told_from_other_failures(self):
        for error, expected in [
            (ConnectionResetError(), True),
            (TimeoutError(), True),
            (http.client.RemoteDisconnected(""), True),
            (http.client.IncompleteRead(b""), True),
            (urllib.error.URLError(ConnectionResetError()), True),
            (urllib.error.URLError(ssl.SSLEOFError()), True),
            (urllib.error.URLError(ssl.SSLCertVerificationError()), False),
            (urllib.error.URLError(socket.gaierror()), False),
            (OSError(28, "No space left on device"), False),
        ]:
            with self.subTest(error=error):
                self.assertIs(fetch_file.interrupted(error), expected)

    def test_each_script_survives_an_interruption(self):
        with self.subTest("build_pdfium"):
            url, requests = self.serve(SHORT, WHOLE)
            download(url, SHA256, self.dest)
            self.assertEqual((len(requests), self.dest.read_bytes()), (2, BODY))
        with self.subTest("fetch_pdfium"):
            url, requests = self.serve(SHORT, WHOLE)
            self.assertEqual(fetch_pdfium.download(url, self.dest), SHA256)
            self.assertEqual((len(requests), self.dest.read_bytes()), (2, BODY))
        with self.subTest("fetch_tessdata"):
            url, requests = self.serve(SHORT, WHOLE)
            self.dest.unlink()
            self.tessdata(url)
            fetch_tessdata.fetch("file.bin")
            self.assertEqual((len(requests), self.dest.read_bytes()), (2, BODY))

    def test_the_build_fetches_a_wrong_digest_once(self):
        url, requests = self.serve(WRONG)
        with self.assertRaisesRegex(ValueError, "digest mismatch"):
            download(url, SHA256, self.dest)
        self.assertEqual(len(requests), 1)

    def test_the_engine_installer_fetches_a_wrong_digest_once(self):
        url, requests = self.serve(WRONG)
        with (
            mock.patch.object(fetch_pdfium, "RELEASE_URL", url),
            mock.patch.dict(fetch_pdfium.PINS, {"win-x64": SHA256}),
        ):
            self.assertEqual(fetch_pdfium.install("win-x64", self.root / "engine", True), 1)
        self.assertEqual(len(requests), 1)
        self.assertFalse((self.root / "engine").exists())

    def test_the_language_installer_fetches_a_wrong_digest_once(self):
        url, requests = self.serve(WRONG)
        self.tessdata(url)
        with self.assertRaisesRegex(SystemExit, "has sha256"):
            fetch_tessdata.fetch("file.bin")
        self.assertEqual(len(requests), 1)
        self.assertEqual(list(self.root.iterdir()), [])

    def test_the_engine_installer_words_its_last_failure(self):
        for reply, message in [
            (SHORT, r"^\[FAIL\] could not fetch http.*: body ended after 700 of 1800 bytes$"),
            ((404, b"", 0), r"^\[FAIL\] 404 fetching http"),
        ]:
            with self.subTest(message=message):
                url, _ = self.serve(reply)
                with self.assertRaisesRegex(SystemExit, message):
                    fetch_pdfium.download(url, self.dest)
        # Neither an OSError nor wrapped in one: what a cut chunked body raises.
        with (
            mock.patch.object(
                fetch_pdfium, "fetch", side_effect=http.client.IncompleteRead(b"abc")
            ),
            self.assertRaisesRegex(SystemExit, "could not fetch .*IncompleteRead"),
        ):
            fetch_pdfium.download("https://example.invalid/file.bin", self.dest)


if __name__ == "__main__":
    unittest.main()
