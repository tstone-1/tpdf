"""Failure controls for the release-only API test runner and its wiring."""

import base64
import hashlib
import json
import re
import subprocess
import sys
import tempfile
import unittest
from copy import deepcopy
from pathlib import Path
from unittest.mock import patch

import publish_release
from check_packaged_api import ROOT, RUN_SUITE, one
from check_workflow_parity import authority, job_block, packaged_api, steps
from publish_release import PACKAGE_STEP, PLATFORMS, require_audited, require_passed


def passing_steps(platform):
    names = [PACKAGE_STEP]
    if platform == "macOS (Apple Silicon)":
        names.extend(publish_release.MAC_STEPS)
    if platform == "Windows (x64)":
        names.append(publish_release.WINDOWS_STORE_STEP)
    return [{"name": name, "conclusion": "success"} for name in names]


class PackageGateTests(unittest.TestCase):
    def suite(self, body, *, origin_inside=True):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            tests = root / "test_api.py"
            tests.write_text(
                "import unittest\nclass ClientTests(unittest.TestCase):\n" + body, encoding="utf-8"
            )
            result = root / "result.json"
            # No third-party code needed: supply only the module origin that
            # the child runner checks, then exercise real unittest execution.
            origin = (
                root / "tpdf_client/__init__.py"
                if origin_inside
                else root.parent / "wrong-client.py"
            )
            setup = (
                "import sys,types; "
                f"sys.prefix={str(root)!r}; "
                f'sys.modules["tpdf_client"]=types.SimpleNamespace(__file__={str(origin)!r});\n'
            )
            process = subprocess.run(
                [sys.executable, "-I", "-c", setup + RUN_SUITE, str(tests), str(result)],
                capture_output=True,
                text=True,
                check=False,
            )
            report = json.loads(result.read_text()) if result.exists() else None
            return process, report

    @staticmethod
    def cases(statement="pass"):
        return "".join(f"    def test_{i}(self): {statement}\n" for i in range(12))

    def test_gate_step_policy_and_permission_precedence(self):
        text = (ROOT / ".github/workflows/ci.yml").read_text(encoding="utf-8")
        block = job_block(text, "gates")
        baseline = steps(block)
        for key in ["if: runner.os == 'Linux'", "continue-on-error: true"]:
            changed = [
                line.replace(
                    "      - name: Quality gates", "      - name: Quality gates\n        " + key
                )
                for line in block
            ]
            self.assertNotEqual(baseline, steps("\n".join(changed).splitlines()))
        self.assertEqual(
            baseline,
            steps([line.replace("name: Quality gates", "name: Build checks") for line in block]),
        )
        for job, workflow, safe in [
            ("write-all", "read-all", False),
            ("read-all", "write-all", True),
            ("{contents: write}", "read-all", False),
            ("{contents: read}", "write-all", True),
        ]:
            self.assertEqual(
                not authority(
                    "ci", [f"    permissions: {job}", *block], f"permissions: {workflow}"
                ),
                safe,
            )

    def test_complete_suite_passes(self):
        process, report = self.suite(self.cases())
        self.assertEqual(process.returncode, 0, process.stderr)
        self.assertEqual(report, {"tests": 12, "failures": 0, "errors": 0, "skipped": 0})

    def test_empty_suite_is_not_success(self):
        process, _ = self.suite("    pass\n")
        self.assertNotEqual(process.returncode, 0)
        self.assertIn("incomplete API suite: 0", process.stderr)

    def test_skips_and_assertion_failures_fail_the_process(self):
        for statement, field in [
            ('self.skipTest("control")', "skipped"),
            ('self.fail("control")', "failures"),
        ]:
            with self.subTest(field=field):
                process, report = self.suite(self.cases(statement))
                self.assertNotEqual(process.returncode, 0)
                assert report is not None, process.stderr
                self.assertEqual(report[field], 12)

    def test_checkout_import_is_rejected(self):
        process, _ = self.suite(self.cases(), origin_inside=False)
        self.assertNotEqual(process.returncode, 0)
        self.assertIn("client was not installed", process.stderr)

    def test_missing_and_ambiguous_packages_are_rejected(self):
        for paths in [[], [Path("one"), Path("two")]]:
            with self.assertRaisesRegex(RuntimeError, "expected exactly one"):
                one(paths, "package")

    def test_removed_or_weakened_workflow_step_is_rejected(self):
        text = (ROOT / ".github/workflows/release.yml").read_text(encoding="utf-8")
        self.assertEqual(packaged_api(text), [])
        command = "run: python scripts/check_packaged_api.py"
        self.assertEqual(text.count(command), 1)
        for replacement in [
            "run: echo skipped",
            'if: runner.os == "macOS"\n        ' + command,
            "continue-on-error: true\n        " + command,
        ]:
            with self.subTest(replacement=replacement):
                self.assertTrue(packaged_api(text.replace(command, replacement)))
        self.assertTrue(
            packaged_api(text.replace("  release:\n", "  release:\n    continue-on-error: true\n"))
        )
        self.assertTrue(packaged_api(text.replace(PACKAGE_STEP, "Renamed package check")))

    def test_publication_requires_all_platform_and_signing_steps(self):
        run = {
            "headSha": "abc",
            "headBranch": "v26.9.22",
            "status": "completed",
            "conclusion": "success",
            "jobs": [
                {"name": name, "conclusion": "success", "steps": passing_steps(name)}
                for name in sorted(PLATFORMS)
            ],
        }
        require_passed(run, "v26.9.22", "abc")
        for key, value in [
            ("headSha", "other"),
            ("headBranch", "v26.9.21"),
            ("status", "in_progress"),
            ("conclusion", "failure"),
        ]:
            with self.subTest(key=key), self.assertRaises(RuntimeError):
                require_passed({**run, key: value}, "v26.9.22", "abc")
        for jobs in [[], run["jobs"][:1], [run["jobs"][0]] * 2]:
            with self.assertRaises(RuntimeError):
                require_passed({**run, "jobs": jobs}, "v26.9.22", "abc")
        for platform in PLATFORMS:
            partial = [job for job in run["jobs"] if job["name"] != platform]
            with self.subTest(platform=platform), self.assertRaises(RuntimeError):
                require_passed({**run, "jobs": partial}, "v26.9.22", "abc")
        for step in publish_release.MAC_STEPS:
            wrong = deepcopy(run)
            mac = next(job for job in wrong["jobs"] if job["name"] == "macOS (Apple Silicon)")
            next(item for item in mac["steps"] if item["name"] == step)["conclusion"] = "skipped"
            with self.assertRaisesRegex(RuntimeError, step):
                require_passed(wrong, "v26.9.22", "abc")
        skipped = deepcopy(run)
        windows = next(job for job in skipped["jobs"] if job["name"] == "Windows (x64)")
        windows["steps"][-1]["conclusion"] = "skipped"
        with self.assertRaisesRegex(RuntimeError, publish_release.WINDOWS_STORE_STEP):
            require_passed(skipped, "v26.9.22", "abc")
        for index in range(len(PLATFORMS)):
            for state in ["skipped", "failure", "cancelled"]:
                wrong = deepcopy(run)
                wrong["jobs"][index]["steps"][0]["conclusion"] = state
                with self.assertRaises(RuntimeError):
                    require_passed(wrong, "v26.9.22", "abc")
            wrong = deepcopy(run)
            wrong["jobs"][index]["steps"] = []
            with self.assertRaises(RuntimeError):
                require_passed(wrong, "v26.9.22", "abc")

    def test_package_evidence_requires_both_linux_architectures(self):
        def download(args, **kwargs):
            dest = Path(args[args.index("--dir") + 1])
            targets = [
                ("darwin", "arm64"),
                ("win32", "amd64"),
                ("linux", "x86_64"),
                ("linux", second_linux),
            ]
            for index, (platform, machine) in enumerate(targets):
                folder = dest / f"packaged-api-{index}"
                folder.mkdir()
                (folder / "packaged-api.json").write_text(
                    json.dumps({"platform": platform, "machine": machine, "packages": [index]})
                )

        with patch.object(subprocess, "run", side_effect=download):
            second_linux = "aarch64"
            self.assertCountEqual(publish_release.tested_packages(1), range(4))
            second_linux = "x86_64"
            with self.assertRaisesRegex(RuntimeError, "incomplete platform"):
                publish_release.tested_packages(1)

    def test_publish_guard_requires_the_newest_audit_run_to_have_passed(self):
        green = {
            "databaseId": 7,
            "headSha": "abc",
            "event": "push",
            "status": "completed",
            "conclusion": "success",
            "createdAt": "2026-09-29T10:00:00Z",
        }
        self.assertEqual(require_audited([green], "abc")["databaseId"], 7)
        later = dict(green, databaseId=8, event="schedule", createdAt="2026-09-30T06:17:00Z")
        # A later green run is the one reported; an older red one does not refuse.
        self.assertEqual(
            require_audited([dict(green, conclusion="failure"), later], "abc")["databaseId"], 8
        )
        refused = [
            [],
            [dict(green, headSha="other")],
            [dict(green, event="pull_request")],
            [dict(green, status="in_progress", conclusion=None)],
            [dict(green, status="queued", conclusion="")],
            [dict(green, conclusion="failure")],
            [dict(green, conclusion="cancelled")],
            # A newer run overrules an older green one, whatever started it.
            [green, dict(later, conclusion="failure")],
            [green, dict(later, status="in_progress", conclusion=None)],
        ]
        for runs in refused:
            with self.subTest(runs=runs), self.assertRaises(RuntimeError):
                require_audited(runs, "abc")
        # An unfinished run is named as unfinished, also when GitHub already
        # reports a conclusion for it.
        with self.assertRaisesRegex(RuntimeError, "not finished"):
            require_audited([dict(green, status="in_progress")], "abc")

    def test_download_checks_the_bytes_against_the_asset_digest(self):
        payload = b"package bytes"
        asset = {"id": 12, "digest": "sha256:" + hashlib.sha256(payload).hexdigest()}
        with tempfile.TemporaryDirectory() as tmp:
            output = Path(tmp) / "package"
            for received in (payload, payload + b"x"):
                with self.subTest(received=received), patch.object(subprocess, "run") as run:
                    run.side_effect = lambda args, *, stdout, received=received, **kwargs: (
                        stdout.write(received)
                    )
                    if received == payload:
                        publish_release.download_asset(asset, output)
                        self.assertEqual(output.read_bytes(), payload)
                    else:
                        with self.assertRaisesRegex(RuntimeError, "differs from its listed digest"):
                            publish_release.download_asset(asset, output)

    def test_publish_entry_point_calls_the_guard_before_mutating(self):
        for mode in [
            "passed",
            "failed",
            "moved",
            "dry-run",
            "unaudited",
            "audit-red",
            "mismatch",
            "rc-check",
            "rc-publish",
            "unsigned",
            "missing-sig",
            "substituted",
            "stale",
            "missing-zsync",
            "stale-zsync",
            "stale-store",
            "empty-manifest",
            "half-manifest",
            "wrong-version",
            "wrong-url",
            "other-asset",
            "wrong-sidecar",
            "invalid-signature",
            "wrong-signed-version",
            "no-minisign",
        ]:
            self.check_publish_mode(mode)

    def check_publish_mode(self, mode):
        tag = "v26.9.22-rc1" if mode.startswith("rc-") else "v26.9.22"
        # One id per asset name, the same in the REST listing and in latest.json.
        ids = {}

        def asset_id(name):
            return ids.setdefault(name, 1000 + len(ids))

        packages = [
            "tpdf.app.tar.gz",
            "tpdf_26.9.22_aarch64.dmg",
            "tpdf_26.9.22_x64-setup.exe",
            "tpdf_26.9.22_amd64.deb",
            "tpdf_26.9.22_amd64.AppImage",
            "tpdf_26.9.22_arm64.deb",
            "tpdf_26.9.22_aarch64.AppImage",
            "tpdf_26.9.22_store-x64-setup.exe",
        ]
        evidence = [{"package": p, "sha256": "a" * 64} for p in packages]
        controls = [p + ".zsync" for p in packages if p.endswith(".AppImage")]
        for package in evidence:
            if package["package"].endswith(".AppImage"):
                package["zsync_sha256"] = "c" * 64
        calls = []
        reads = 0

        def fake_gh(*args):
            nonlocal reads
            calls.append(args)
            if args[0] == "api" and "/git/ref/" in args[1]:
                reads += 1
                sha = "moved" if mode == "moved" and reads == 2 else "abc"
                return {"object": {"type": "commit", "sha": sha}}
            if args == (
                "api",
                "-H",
                "Accept: application/vnd.github.raw+json",
                "repos/tstone-1/tpdf/contents/package.json?ref=abc",
            ):
                version = "26.9.21" if mode == "mismatch" else "26.9.22"
                return {"version": version}
            if args == (
                "api",
                "-H",
                "Accept: application/vnd.github.raw+json",
                "repos/tstone-1/tpdf/contents/src-tauri/tauri.conf.json?ref=abc",
            ):
                return {
                    "plugins": {"updater": {"pubkey": base64.b64encode(b"fixture-key").decode()}}
                }
            if args[:2] == ("run", "list") and "audit.yml" in args:
                if mode == "unaudited":
                    return []
                return [
                    {
                        "databaseId": 3,
                        "headSha": "abc",
                        "event": "push",
                        "status": "completed",
                        "conclusion": "failure" if mode == "audit-red" else "success",
                        "createdAt": "2026-09-29",
                    }
                ]
            if args[:2] == ("run", "list"):
                return [{"databaseId": 1, "headBranch": tag, "createdAt": "2026-09-29"}]
            if args[:2] == ("run", "view"):
                run = {
                    "headSha": "abc",
                    "headBranch": tag,
                    "status": "completed",
                    "conclusion": "failure" if mode == "failed" else "success",
                    "jobs": [
                        {"name": name, "conclusion": "success", "steps": passing_steps(name)}
                        for name in PLATFORMS
                    ],
                }
                if mode == "unsigned":
                    mac = next(job for job in run["jobs"] if job["name"] == "macOS (Apple Silicon)")
                    mac["steps"][-1]["conclusion"] = "skipped"
                return run
            if args[:2] == ("api", "graphql"):
                page_size = re.search(r"releaseAssets\(first: (\d+)\)", args[-1])
                assets = [
                    "latest.json",
                    "tpdf_26.9.22_aarch64.app.tar.gz",
                    "tpdf_26.9.22_aarch64.app.tar.gz.sig",
                    "tpdf_26.9.22_aarch64.dmg",
                    "tpdf_26.9.22_amd64.deb",
                    "tpdf_26.9.22_amd64.AppImage",
                    "tpdf_26.9.22_arm64.deb",
                    "tpdf_26.9.22_aarch64.AppImage",
                    "tpdf_26.9.22_x64-setup.exe",
                    "tpdf_26.9.22_x64-setup.exe.sig",
                    "tpdf_26.9.22_amd64.AppImage.zsync",
                    "tpdf_26.9.22_aarch64.AppImage.zsync",
                    "tpdf_26.9.22_store-x64-setup.exe",
                ]
                assert page_size is not None, args[-1]
                self.assertGreaterEqual(int(page_size[1]), len(assets))
                if mode in ("missing-sig", "substituted"):
                    assets.remove("tpdf_26.9.22_x64-setup.exe.sig")
                if mode == "missing-zsync":
                    assets.remove("tpdf_26.9.22_aarch64.AppImage.zsync")
                if mode == "substituted":
                    assets.append("unexpected.sig")
                remote = {
                    "totalCount": len(assets),
                    "nodes": [{"name": name} for name in assets],
                }
                return {
                    "data": {
                        "repository": {
                            "releases": {
                                "nodes": [
                                    {
                                        "databaseId": 2,
                                        "tagName": tag,
                                        "isDraft": True,
                                        "releaseAssets": remote,
                                    }
                                ]
                            }
                        }
                    }
                }
            if args == ("api", "repos/tstone-1/tpdf/releases/2/assets?per_page=100"):
                names = [
                    *packages[1:],
                    *controls,
                    "tpdf_26.9.22_aarch64.app.tar.gz",
                    "tpdf_26.9.22_aarch64.app.tar.gz.sig",
                    "tpdf_26.9.22_x64-setup.exe.sig",
                    "latest.json",
                ]
                stale = {
                    "stale": "tpdf_26.9.22_amd64.deb",
                    "stale-store": "tpdf_26.9.22_store-x64-setup.exe",
                    "stale-zsync": "tpdf_26.9.22_amd64.AppImage.zsync",
                }.get(mode)
                remote_digests = dict.fromkeys(names, "a" * 64)
                remote_digests.update(dict.fromkeys(controls, "c" * 64))
                if stale:
                    remote_digests[stale] = "b" * 64
                return [
                    {"name": p, "digest": "sha256:" + h, "id": asset_id(p)}
                    for p, h in remote_digests.items()
                ]
            if args[:3] == ("api", "--method", "PATCH"):
                return {"draft": False}
            raise AssertionError(args)

        installer, updater = packages[2], "tpdf_26.9.22_aarch64.app.tar.gz"

        def encoded(name):
            return base64.b64encode(("signature of " + name).encode()).decode()

        def download(asset, path):
            name = asset["name"]
            if name.endswith(".sig"):
                payload = encoded("other" if mode == "wrong-sidecar" else name[:-4])
            elif name == "latest.json":
                platforms = {}
                for platform, package in [
                    ("darwin-aarch64", updater),
                    ("darwin-aarch64-app", updater),
                    ("windows-x86_64", installer),
                    ("windows-x86_64-nsis", installer),
                ]:
                    platforms[platform] = {
                        "url": f"https://api.github.com/repos/tstone-1/tpdf/releases/assets/{asset_id(package)}",
                        "signature": encoded(package),
                    }
                if mode == "half-manifest":
                    del platforms["windows-x86_64"]
                if mode == "wrong-url":
                    platforms["windows-x86_64"]["url"] += ".old"
                if mode == "other-asset":
                    # A well-formed address of this release, but of the installer.
                    platforms["darwin-aarch64"]["url"] = platforms["windows-x86_64"]["url"]
                payload = json.dumps(
                    {
                        "platforms": platforms,
                        "version": "1" if mode == "wrong-version" else "26.9.22",
                    }
                )
                if mode == "empty-manifest":
                    payload = ""
            else:
                payload = name
            path.write_text(payload, encoding="ascii")

        def verify(args, **kwargs):
            self.assertEqual(args[:3], ["minisign", "-V", "-Q"])
            self.assertEqual(Path(args[args.index("-p") + 1]).read_bytes(), b"fixture-key")
            package = Path(args[args.index("-m") + 1]).read_text(encoding="ascii")
            self.assertEqual(
                Path(args[args.index("-x") + 1]).read_text(encoding="ascii"),
                "signature of " + package,
            )
            version = "1" if mode == "wrong-signed-version" else "26.9.22"
            return subprocess.CompletedProcess(
                args,
                int(mode == "invalid-signature"),
                stdout="timestamp:123\tversion:" + version,
                stderr="",
            )

        argv = ["publish_release.py", tag]
        if mode not in ["dry-run", "rc-check"]:
            argv.append("--publish")
        with (
            self.subTest(mode=mode),
            patch.object(publish_release, "gh", fake_gh),
            patch.object(publish_release, "tested_packages", return_value=evidence) as reports,
            patch.object(publish_release, "download_asset", download),
            patch.object(subprocess, "run", verify),
            patch.object(sys, "argv", argv),
            patch("builtins.print"),
            patch.object(
                publish_release.shutil,
                "which",
                return_value=None if mode == "no-minisign" else "minisign",
            ),
        ):
            if mode == "rc-publish":
                with patch("sys.stderr"), self.assertRaises(SystemExit):
                    publish_release.main()
                self.assertEqual(calls, [])
            elif mode == "no-minisign":
                # Refused before the first GitHub call, naming the tool.
                with self.assertRaisesRegex(RuntimeError, "minisign is not on PATH"):
                    publish_release.main()
                self.assertEqual(calls, [])
            elif mode == "empty-manifest":
                with self.assertRaisesRegex(RuntimeError, "latest.json is unreadable"):
                    publish_release.main()
            elif mode == "other-asset":
                with self.assertRaisesRegex(RuntimeError, "darwin-aarch64: updater URL"):
                    publish_release.main()
            elif mode in [
                "failed",
                "moved",
                "unaudited",
                "audit-red",
                "mismatch",
                "unsigned",
                "missing-sig",
                "substituted",
                "stale",
                "missing-zsync",
                "stale-zsync",
                "stale-store",
                "half-manifest",
                "wrong-version",
                "wrong-url",
                "wrong-sidecar",
                "invalid-signature",
                "wrong-signed-version",
            ]:
                with self.assertRaises(RuntimeError):
                    publish_release.main()
            else:
                self.assertEqual(publish_release.main(), 0)
            if mode in ("passed", "stale"):
                reports.assert_called_once_with(1)
            mutations = [args for args in calls if args[:3] == ("api", "--method", "PATCH")]
            self.assertEqual(len(mutations), int(mode == "passed"))


if __name__ == "__main__":
    unittest.main()
