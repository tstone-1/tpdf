#!/usr/bin/env python3
"""Build and test a source-pinned PDFium candidate in a NEW disposable directory.

uv run --with-requirements scripts/pdfium-fixture-tools.txt scripts/build_pdfium.py \
    --work /path/to/empty/build --output /path/to/artifacts

mac-arm64, win-x64 and linux-x64 build natively. For linux-arm64, build on
Linux x64 with --linux-arm64-python pointing to an ARM64 Python interpreter.
Chromium pins an x64 Linux compiler. QEMU runs the target tests and Python
with Ubuntu's libc6-arm64-cross runtime. macOS needs full Xcode, and Windows
needs VS 2022 with the C++ workload. --install-windows-sdk installs Microsoft's digest-checked SDK
installer on a disposable CI runner; it is never implicit on a user's machine.
On Linux the library is built against Chromium's Debian system root, so it
needs no newer glibc than that root's; --install-linux-deps runs Chromium's
install-build-deps.sh, which uses sudo, and is likewise for a disposable runner.

Source, build patches and depot_tools are pinned; Clang/GN/Ninja follow DEPS.
The host Xcode/Windows SDK and MSVC CRT are recorded, not hermetically bundled.
This is a repeatable source build, not a claim of bit-identical compiler output.
Only archives that pass the pinned RTL observation (pdfium_verify.py) and
upstream's text tests are emitted. The source is built unpatched: until
8066-tpdf.1 a control and a patched candidate were built and compared, and
pdfium_verify.py says why that ended. This script neither publishes nor changes vendor/pdfium.
"""

import argparse
import gzip
import hashlib
import json
import os
import platform
import re
import shutil
import subprocess
import sys
import tarfile
import urllib.request
from pathlib import Path

from pdfium_verify import verify

ROOT = Path(__file__).resolve().parent.parent
CONFIG = ROOT / "scripts/pdfium_build.json"

#: The builder's patches this build applies, each with the checkout it applies
#: to: PDFium's own tree, or `build`, Chromium's build tree that DEPS names.
#: `check_pdfium_builder.py` checks a candidate builder against this same list,
#: so the two cannot disagree about what a branch move has to apply.
SOURCE_PATCHES = ("shared_library.patch", "public_headers.patch")
BUILD_PATCHES = ("clang_rt.patch",)
#: The builder has no Linux build patch: its Linux recipe patches only V8,
#: which this build leaves out.
PLATFORM_BUILD_PATCHES = {"mac": "mac/build.patch", "win": "win/build.patch"}


def digest(path):
    with path.open("rb") as handle:
        return hashlib.file_digest(handle, "sha256").hexdigest()


def write_json(path, value):
    path.write_text(json.dumps(value, indent=2, sort_keys=True) + "\n", encoding="utf-8")


def run(args, cwd, env=None, *, capture=False, timeout=7200):
    print("[..] " + str(args[0]) + " " + " ".join(map(str, args[1:3])), flush=True)
    result = subprocess.run(
        list(map(str, args)),
        cwd=cwd,
        env=env,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=timeout,
        stdout=subprocess.PIPE if capture else None,
        stderr=subprocess.STDOUT if capture else None,
        check=False,
    )
    if capture and result.returncode:
        print(result.stdout, flush=True)
    result.check_returncode()
    return result.stdout or ""


def checkout(url, revision, path):
    # Refuse existing trees rather than resetting a developer's checkout.
    run(["git", "init", path], path.parent)
    run(["git", "fetch", "--depth", "1", url, revision], path)
    run(["git", "checkout", "--detach", "FETCH_HEAD"], path)
    actual = run(["git", "rev-parse", "HEAD"], path, capture=True).strip()
    if actual != revision:
        raise ValueError("Checkout does not match pinned revision")


def download(url, expected, dest):
    with urllib.request.urlopen(url, timeout=120) as response, dest.open("wb") as out:
        shutil.copyfileobj(response, out)
    if digest(dest) != expected:
        raise ValueError(f"Downloaded digest mismatch: {dest.name}")


def fixtures(work, pins, env):
    archive = work / "font.tar.bz2"
    download(pins["font_url"], pins["font_archive_sha256"], archive)
    # Extract only the two known regular members, never arbitrary archive paths.
    with tarfile.open(archive) as bundle:
        for member_name, local_name in [
            ("ttf/DejaVuSans.ttf", "DejaVuSans.ttf"),
            ("LICENSE", "DejaVu-LICENSE.txt"),
        ]:
            member = bundle.getmember("dejavu-fonts-ttf-2.37/" + member_name)
            if not member.isfile() or member.size > 2_000_000:
                raise ValueError("Unexpected font archive member")
            inp = bundle.extractfile(member)
            # A regular file, checked above, always has a file object.
            assert inp is not None
            with inp, (work / local_name).open("wb") as out:
                shutil.copyfileobj(inp, out)
    run(
        [
            sys.executable,
            ROOT / "testdata/make_rtl_pdf.py",
            work / "fixtures",
            "--font",
            work / "DejaVuSans.ttf",
        ],
        ROOT,
        env,
    )


def canonical_archive(tree, dest):
    """Stable archive metadata; identical input bytes yield identical archives."""
    with (
        dest.open("wb") as raw,
        gzip.GzipFile(filename="", mode="wb", fileobj=raw, mtime=0) as zipped,
        tarfile.open(fileobj=zipped, mode="w", format=tarfile.PAX_FORMAT) as bundle,
    ):
        for path in sorted(tree.rglob("*")):
            if path.is_symlink():
                raise ValueError("Package contains a symlink")
            if not path.is_file():
                continue
            info = tarfile.TarInfo(path.relative_to(tree).as_posix())
            info.size, info.mode, info.mtime = path.stat().st_size, 0o644, 0
            with path.open("rb") as inp:
                bundle.addfile(info, inp)


def complete_licenses(source, stage, log):
    # The supplier at the pinned revision only warns on these libraries. All are
    # permissive; copy notices from the actual DEPS-pinned sources. libyuv is
    # compiled in from chromium/8103 on; its LICENSE is BSD-3-Clause. Dragonbox
    # and HarfBuzz were supplemented here until the builder pin of 2026-11-06,
    # whose collector copies both itself. Brotli is compiled in from
    # chromium/8154 on; its LICENSE is MIT (read 2026-11-19 at the DEPS
    # revision, 803ac716).
    supplements = {
        "libyuv": ("third_party/libyuv/LICENSE", "libyuv.txt"),
        "brotli": ("third_party/brotli/LICENSE", "brotli.txt"),
    }
    # That builder reports an unknown library as a GitHub annotation on stdout,
    # `::warning file=steps/08-licenses.sh::Unknown library X`; the one before
    # wrote `WARNING: unknow library X` to stderr. Any warning-shaped line that
    # is not the current form refuses, so a third spelling cannot pass unread.
    for line in log.splitlines():
        line = line.strip()
        if not re.match(r"(?i)(::warning|::error|warning:)", line) and not re.search(
            r"(?i)unknown? library", line
        ):
            continue
        match = re.fullmatch(
            r"::warning file=steps/08-licenses\.sh::Unknown library ([\w.+-]+)", line
        )
        if not match or match[1] not in supplements:
            raise ValueError("License inventory incomplete: " + line)
        src, name = supplements[match[1]]
        shutil.copy2(source / src, stage / "licenses" / name)
    if not (stage / "licenses/pdfium.txt").is_file():
        raise ValueError("PDFium license is absent")
    for path in (stage / "licenses").iterdir():
        if not path.is_file() or not path.read_bytes().strip():
            raise ValueError("License inventory contains an empty or invalid notice")


def check_upstream_report(path, expected):
    report = json.loads(path.read_text(encoding="utf-8"))
    if expected is None:
        # A platform's count is pinned from its first build, so the first build
        # says what it ran instead of guessing; the pin is then checked.
        raise ValueError(
            f"No upstream text test count is pinned for this platform; this build "
            f"ran {report.get('tests')} with {report.get('failures')} failures"
        )
    if (
        report.get("tests") != expected
        or report.get("failures") != 0
        or report.get("disabled") != 0
        or report.get("errors", 0) != 0
    ):
        raise ValueError("Unexpected upstream text test count or failures")
    tests = [test for suite in report["testsuites"] for test in suite["testsuite"]]
    if len(tests) != expected or any(
        t.get("status") != "RUN" or t.get("result") != "COMPLETED" for t in tests
    ):
        raise ValueError("Upstream text tests were skipped or not completed")


def windows_bash(git):
    # PATH can resolve bash.exe to the WSL launcher, even inside a Git Bash
    # workflow step. Use the shell from this Git for Windows installation.
    for parent in Path(git).resolve().parents[:3]:
        shell = parent / "bin/bash.exe"
        if shell.is_file():
            return shell
    raise ValueError("Git Bash is absent from the Git for Windows installation")


def build(work, output, install_sdk, install_linux_deps=False, linux_arm64_python=None):
    pins = json.loads(CONFIG.read_text(encoding="utf-8"))
    key = {
        ("darwin", "arm64"): "mac-arm64",
        ("win32", "amd64"): "win-x64",
        ("linux", "x86_64"): "linux-x64",
    }.get((sys.platform, platform.machine().lower()))
    if key is None:
        raise ValueError("Build on a native mac-arm64, win-x64 or linux-x64 host")
    if linux_arm64_python is not None:
        if key != "linux-x64" or not linux_arm64_python.is_file():
            raise ValueError("--linux-arm64-python requires a Linux x64 host and an ARM64 Python")
        key = "linux-arm64"
    if work.exists() and any(work.iterdir()):
        raise ValueError("Build directory must be empty; no existing work is reset")
    if output.exists() and any(output.iterdir()):
        raise ValueError("Artifact directory must be empty; stale artifacts are not reusable")
    work.mkdir(parents=True, exist_ok=True)
    windows = key == "win-x64"
    linux = key.startswith("linux-")
    target_os, target_cpu = key.split("-")
    env = dict(
        os.environ,
        DEPOT_TOOLS_UPDATE="0",
        DEPOT_TOOLS_WIN_TOOLCHAIN="0",
        VPYTHON_BYPASS="",
        GCLIENT_PY3="1",
    )
    git = shutil.which("git")
    if not git:
        raise ValueError("Git is absent")
    shell = windows_bash(git) if windows else "bash"
    preflight = "command -v sed sort cp mkdir"
    if windows:
        preflight = "case $(uname -s) in MINGW*|MSYS*) ;; *) exit 1 ;; esac; " + preflight
    run([shell, "-eu", "-c", preflight], work, env)
    # No signing credentials or repository tokens are needed by any build step.
    builder, depot = work / "builder", work / "depot_tools"
    checkout("https://github.com/bblanchon/pdfium-binaries.git", pins["builder"], builder)
    checkout(
        "https://chromium.googlesource.com/chromium/tools/depot_tools.git",
        pins["depot_tools"],
        depot,
    )
    env["PATH"] = str(depot) + os.pathsep + env["PATH"]
    sdk = {}
    if windows:
        sdk_root = (
            Path(os.environ.get("ProgramFiles(x86)", "C:/Program Files (x86)")) / "Windows Kits/10"
        )
        sdk_bin = sdk_root / "bin" / pins["windows_sdk_version"] / "x64"
        if install_sdk:
            installer = work / "winsdksetup.exe"
            download(pins["windows_sdk_url"], pins["windows_sdk_installer_sha256"], installer)
            run(
                [
                    installer,
                    "/features",
                    "OptionId.DesktopCPPx64",
                    "OptionId.WindowsDesktopDebuggers",
                    "/ceip",
                    "off",
                    "/quiet",
                    "/norestart",
                ],
                work,
                env,
            )
        if not (sdk_bin / "rc.exe").is_file():
            raise ValueError(
                "Pinned Windows SDK is absent; use --install-windows-sdk on a disposable runner"
            )
        env["PATH"] = str(sdk_bin) + os.pathsep + env["PATH"]
        env["WINDOWSSDKDIR"] = str(sdk_root)
        sdk["windows_sdk"] = pins["windows_sdk_version"]
        # depot_tools intentionally invokes git.bat, which Git for Windows does
        # not supply outside a depot_tools-configured shell.
        shim = work / "shims"
        shim.mkdir()
        # git_common.py parses the final line, which must start with a quote,
        # not @. Keep echo suppression on its own line (Windows experiment).
        (shim / "git.bat").write_text('@echo off\n"' + git + '" %*\n', encoding="utf-8")
        env["PATH"] = str(shim) + os.pathsep + env["PATH"]
    elif not linux:
        sdk["xcode"] = run(["xcodebuild", "-version"], work, env, capture=True).strip()
        sdk["macos_sdk"] = run(
            ["xcrun", "--sdk", "macosx", "--show-sdk-version"], work, env, capture=True
        ).strip()
    client = depot / ("gclient.bat" if windows else "gclient")
    run(
        [
            client,
            "config",
            "--unmanaged",
            "https://pdfium.googlesource.com/pdfium.git",
            "--custom-var",
            "checkout_configuration=minimal",
        ],
        work,
        env,
    )
    if linux_arm64_python is not None:
        # Parallel DEPS downloads can outlast depot_tools' 30-second lock on
        # the first gsutil install. Finish that bootstrap before starting them.
        run([depot / "vpython3", depot / "gsutil.py", "version"], work, env)
    run([client, "sync", "-r", pins["pdfium"], "--no-history", "--shallow"], work, env)
    source = work / "pdfium"
    if run(["git", "rev-parse", "HEAD"], source, env, capture=True).strip() != pins["pdfium"]:
        raise ValueError("PDFium checkout differs from source pin")
    run([client, "revinfo", "--actual", "--output-json", work / "dependencies.json"], work, env)
    target_runner = []
    if linux:
        # The builder's Linux recipe (steps/04-install-extras.sh): the host's
        # build packages, then the system root the library links against.
        if install_linux_deps:
            run(["bash", "build/install-build-deps.sh", "--no-prompt"], source, env)
        run(
            [
                sys.executable,
                "build/linux/sysroot_scripts/install-sysroot.py",
                f"--arch={target_cpu}",
            ],
            source,
            env,
        )
        sdk["glibc_host"] = run(["ldd", "--version"], work, env, capture=True).splitlines()[0]
        if linux_arm64_python is not None:
            # GN builds some tools for the x64 host too.
            run(
                [sys.executable, "build/linux/sysroot_scripts/install-sysroot.py", "--arch=x64"],
                source,
                env,
            )
            # Chromium's link sysroot contains stripped loader stubs. Execute
            # against the Ubuntu ARM64 runtime, as the application will.
            runtime = env.get("QEMU_LD_PREFIX", "/usr/aarch64-linux-gnu")
            target_runner = ["qemu-aarch64-static", "-L", runtime]
            run([*target_runner, linux_arm64_python, "-c", "import ctypes"], work, env)
        sdk["sysroot"] = sorted(p.name for p in (source / "build/linux").glob("*-sysroot"))
    patches = [(name, source) for name in SOURCE_PATCHES]
    patches += [(name, source / "build") for name in BUILD_PATCHES]
    if target_os in PLATFORM_BUILD_PATCHES:
        patches.append((PLATFORM_BUILD_PATCHES[target_os], source / "build"))
    applied = {}
    for name, directory in patches:
        patch = builder / "patches" / name
        run(["git", "apply", "--check", patch], directory, env)
        run(["git", "apply", patch], directory, env)
        applied[name] = digest(patch)
    if windows:
        resource = (builder / "patches/win/resources.rc").read_text(encoding="utf-8")
        # From the pin, so the library's version resource names the branch it was built
        # from. It was the literal 8066 until 2026-10-10, which a later pin would have kept.
        branch, _, build = pins["version"].partition("-tpdf.")
        if not (branch.isdigit() and build.isdigit()):
            raise SystemExit(
                f"[FAIL] the pinned version {pins['version']!r} is not <branch>-tpdf.<n>"
            )
        resource = resource.replace("$VERSION_CSV", f"0,0,{branch},{build}").replace(
            "$VERSION", f"0.0.{branch}.{build}"
        )
        resource = resource.replace("$YEAR", "2026").replace(
            "compiled by github.com/bblanchon", "tpdf compatibility build"
        )
        (source / "resources.rc").write_text(resource, encoding="utf-8")
    build_dir = source / "out/Release"
    build_dir.mkdir(parents=True)
    gn_args = (
        "\n".join(
            [
                "clang_use_chrome_plugins = false",
                "is_component_build = false",
                "is_debug = false",
                "pdf_enable_v8 = false",
                "pdf_enable_xfa = false",
                "pdf_is_standalone = true",
                "pdf_use_partition_alloc = false",
                f'target_cpu = "{target_cpu}"',
                f'target_os = "{target_os}"',
                "treat_warnings_as_errors = false",
            ]
        )
        + "\n"
    )
    (build_dir / "args.gn").write_text(gn_args, encoding="utf-8")
    gn = source / (
        "buildtools/win/gn.exe"
        if windows
        else "buildtools/linux64/gn"
        if linux
        else "buildtools/mac/gn"
    )
    ninja = source / ("third_party/ninja/ninja.exe" if windows else "third_party/ninja/ninja")
    run([gn, "gen", "out/Release"], source, env)
    deps = run([gn, "desc", "out/Release", "//:pdfium", "deps", "--all"], source, env, capture=True)
    if "//core/" not in deps or re.search(r"//(?:v8|xfa)/", deps):
        raise ValueError("PDFium dependencies empty or contain V8/XFA")
    (work / "pdfium-deps.txt").write_text(deps, encoding="utf-8")
    fixtures(work, pins, env)
    filename = "pdfium.dll" if windows else "libpdfium.so" if linux else "libpdfium.dylib"
    run([ninja, "-C", "out/Release", "-j", "4", "pdfium", "pdfium_embeddertests"], source, env)
    library_dir = work / "built"
    library_dir.mkdir()
    shutil.copy2(build_dir / filename, library_dir / filename)
    test_report = work / "upstream.json"
    test_filter = "FPDFTextEmbedderTest.*"
    if windows:
        # This platform-specific test is disabled in the upstream source.
        test_filter += "-FPDFTextEmbedderTest.DISABLED_TextSearchLatinExtended"
    run(
        [
            *target_runner,
            build_dir / ("pdfium_embeddertests.exe" if windows else "pdfium_embeddertests"),
            f"--gtest_filter={test_filter}",
            f"--gtest_output=json:{test_report}",
        ],
        source,
        env,
    )
    check_upstream_report(test_report, pins["upstream_text_tests"].get(key))
    record = work / "observed.json"
    probe = subprocess.run(
        [
            *target_runner,
            linux_arm64_python or sys.executable,
            str(ROOT / "scripts/pdfium_rtl_check.py"),
            "--lib",
            str(library_dir / filename),
            "--fixtures",
            str(work / "fixtures"),
            "--record",
            str(record),
        ],
        cwd=ROOT,
        env=env,
        timeout=120,
        check=False,
    )
    if probe.returncode != 1:
        raise ValueError("Probe did not report the expected known limitations")
    verdict = verify(
        json.loads((work / "fixtures/manifest.json").read_text(encoding="utf-8")),
        json.loads(record.read_text(encoding="utf-8")),
    )
    stage = builder / "staging"
    stage.mkdir()
    libdir = stage / ("bin" if windows else "lib")
    libdir.mkdir()
    shutil.copy2(library_dir / filename, libdir / filename)
    if windows:
        (stage / "lib").mkdir()
        shutil.copy2(build_dir / "pdfium.dll.lib", stage / "lib/pdfium.dll.lib")
    shutil.copytree(source / "public", stage / "include")
    shutil.copy2(builder / "LICENSE", stage / "LICENSE")
    shutil.copy2(build_dir / "args.gn", stage / "args.gn")
    license_env = dict(
        env,
        PDFium_SOURCE_DIR=source.as_posix(),
        PDFium_BUILD_DIR=build_dir.as_posix(),
        PDFium_ENABLE_V8="false",
    )
    # Explicit flags: invoking bash does not apply the script's shebang -eu.
    license_log = run([shell, "-eu", "steps/08-licenses.sh"], builder, license_env, capture=True)
    complete_licenses(source, stage, license_log)
    # The engine archive is also distributed independently of the application,
    # and its build scripts and packaging are tpdf's, under tpdf's licence.
    shutil.copy2(ROOT / "LICENSE", stage / "licenses/tpdf.txt")
    clang = (
        source
        / "third_party/llvm-build/Release+Asserts/bin"
        / ("clang-cl.exe" if windows else "clang")
    )
    sdk["clang"] = run([clang, "--version"], source, env, capture=True).splitlines()[0]
    if windows:
        # The environment block is generated by GN from vcvarsall. Record the
        # actual selected toolset, without publishing its machine-local path.
        environment = (build_dir / "environment.x64").read_bytes().decode("utf-8", errors="replace")
        versions = set(re.findall(r"MSVC[\\/]+(14\.\d+\.\d+)", environment, re.IGNORECASE))
        if len(versions) != 1:
            raise ValueError("Could not identify the actual MSVC CRT toolset")
        sdk["msvc_crt"] = versions.pop()
    provenance = {
        "schema": 1,
        "version": pins["version"],
        "platform": key,
        "pdfium": pins["pdfium"],
        "builder": pins["builder"],
        "depot_tools": pins["depot_tools"],
        "packaging_patches": applied,
        "toolchain": sdk,
        "inputs_sha256": {
            name: digest(ROOT / name)
            for name in (
                "LICENSE",
                ".github/workflows/pdfium.yml",
                "scripts/build_pdfium.py",
                "scripts/pdfium_build.json",
                "scripts/pdfium_verify.py",
                "scripts/pdfium_rtl_check.py",
                "scripts/pdfium-fixture-tools.txt",
                "testdata/make_rtl_pdf.py",
                "testdata/make_multilingual_pdf.py",
                "testdata/make_text_pdf.py",
            )
        },
        "gn_args": gn_args,
        "library_sha256": digest(libdir / filename),
        "verification": verdict,
        "upstream_tests": pins["upstream_text_tests"][key],
        "runner_image": os.environ.get("ImageVersion"),
        "repository_commit": os.environ.get("GITHUB_SHA"),
        "workflow_run": os.environ.get("GITHUB_RUN_ID"),
    }
    write_json(stage / "PROVENANCE.json", provenance)
    dependencies = json.loads((work / "dependencies.json").read_text(encoding="utf-8"))
    if len(dependencies) < 10 or dependencies.get("pdfium", {}).get("rev") != pins["pdfium"]:
        raise ValueError("Dependency provenance is empty or has the wrong source revision")
    write_json(stage / "DEPENDENCIES.json", dependencies)
    output.mkdir(parents=True, exist_ok=True)
    asset = output / f"pdfium-{key}.tgz"
    canonical_archive(stage, asset)
    # LF on every host: text mode on Windows writes CRLF, and `shasum -c` elsewhere then looks
    # for a file named "pdfium-win-x64.tgz\r". Both sidecars of 8044-tpdf.1 and 8066-tpdf.1 did.
    (output / (asset.name + ".sha256")).write_text(
        f"{digest(asset)}  {asset.name}\n", encoding="ascii", newline="\n"
    )
    shutil.copy2(stage / "PROVENANCE.json", output / "PROVENANCE.json")
    for name in ("observed.json", "upstream.json", "pdfium-deps.txt"):
        shutil.copy2(work / name, output / name)
    shutil.copytree(work / "fixtures", output / "fixtures")
    shutil.copy2(work / "DejaVu-LICENSE.txt", output / "DejaVu-LICENSE.txt")
    print(f"[OK] {key}: tested candidate archive {asset.name}, sha256 {digest(asset)}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--work", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--install-windows-sdk", action="store_true")
    parser.add_argument("--install-linux-deps", action="store_true")
    parser.add_argument("--linux-arm64-python", type=Path)
    args = parser.parse_args()
    build(
        args.work.resolve(),
        args.output.resolve(),
        args.install_windows_sdk,
        args.install_linux_deps,
        args.linux_arm64_python,
    )


if __name__ == "__main__":
    main()
