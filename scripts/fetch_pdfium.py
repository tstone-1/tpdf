#!/usr/bin/env python3
"""Installs the pinned PDFium build into `vendor/pdfium`.

`vendor/pdfium/` is gitignored -- a 7.7 MB dylib does not belong in the object
store -- so a fresh clone has no PDFium and every spike binary fails to bind at
runtime. This script is what closes that gap, and it exists in preference to a
README instruction because the pin has to be enforced rather than described.

Two properties are load-bearing, and both are why the download is not just a
`curl`:

**The digest is checked before anything is extracted.** The archive is fetched
to a temporary file, hashed, and compared against the table below; a mismatch
aborts without touching `vendor/`. `docs/THREAT-MODEL.md` treats every PDF as
hostile input, which is not a serious position if the parser itself arrives
unverified over the network.

**The asset must not be a V8 build.** The source-build workflow disables V8
and XFA and checks the engine's dependency graph. The asset-name check also
remains: the former supplier distinguished V8 builds by one word in the URL.
AGENTS.md records that the vendored macOS build has zero `v8::`
symbols and zero `CXFA_` symbols, and `docs/THREAT-MODEL.md` promotes that from
a policy ("document JavaScript is disabled") to a property of the binary
("there is no engine to disable"). That claim survives exactly as long as nobody
fetches the other asset, so the name is asserted here rather than trusted.

Usage:
    scripts/fetch_pdfium.py                 # install if absent or wrong
    scripts/fetch_pdfium.py --check         # verify only, exit 1 if wrong
    scripts/fetch_pdfium.py --force         # reinstall even if correct
    scripts/fetch_pdfium.py --platform win-x64 --dest vendor/pdfium-win

Installing writes `VERSION.txt` (the dependency release tag) and `SHA256.txt`
beside the extracted tree, so an install can be checked later without the
network. The archive includes `PROVENANCE.json`, source/dependency revisions
and the patch; the installer adds the two local verification stamps.

`SHA256.txt` has **two** lines, and the second is what makes `--check` a
statement about the library rather than about the stamp:

    <sha256>  pdfium-win-x64.tgz      the archive, compared against PINS
    <sha256>  bin/pdfium.dll          the extracted library, re-hashed on check

Only the first existed until 2026-08-02, and the only other fact `--check` had
about the tree was that *something* matching `*pdfium*` sat in `lib/` or `bin/`.
On Windows `lib/pdfium.dll.lib` is an import library and satisfies that glob on
its own, so deleting or replacing `bin/pdfium.dll` -- the C++ blob that parses
every hostile document -- left the gate green. This file's own docstring already
promised otherwise; the promise is now kept rather than reworded. It is the trap
*"A directory that exists is not the library you need"* arriving inside the
script whose docstring names that very function as the one getting it wrong.

What the second line can and cannot say, stated so nobody reads more into it:
the library digest is not pinned in `PINS` -- only the archive is -- so it
catches a library that **changed after install**, which is deletion, corruption
or a swap, and it inherits its provenance from the archive check that admitted
those bytes. A stamp on its own is still worth nothing.

Bumping the pin means changing TAG and the whole PINS table together, then
re-running BUILD.md's compatibility probes, including `search-probe` on both
multilingual and encoding fixtures. PDFium 8044 changed Arabic word order;
the object-destroy, symbol and rendering probes cannot detect that regression.
A digest cannot tell you the new build still behaves.
"""

import argparse
import hashlib
import os
import platform
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import urllib.error
import urllib.request
from pathlib import Path

# The pinned source-built release. Re-run BUILD.md's compatibility probes on a bump;
# historical Phase 0 measurements describe their original build, not this one.
TAG = "pdfium-8154-tpdf.1"

# asset name -> sha256 of the archive as published under TAG.
#
# Verified artifacts from PDFium candidate run 44631377520, commit 3ed43655, all
# original three platforms from the one run. The Linux ARM64 archive uses
# the same pinned source and its own upstream and RTL verification.
# Only tpdf's architectures are built and published.
PINS = {
    "mac-arm64": "31108dbdb326849a1963c474e7da278dd5e4404ca9597ff66303ca787a8c56a4",
    "win-x64": "42ef1b74d1a89531e3c257e7dd0b63db3e40f50e0289c804e22070d25eb25ba5",
    "linux-arm64": "4a26d8265710c93509a552f37ece3fe0a91c9de494bc03ff6220a641e68f4b07",
    "linux-x64": "1f8827a3b3272d7d29988cbd8b933689cc01a3121a59484012dff0f3e8be63ff",
}

RELEASE_URL = "https://github.com/tstone-1/tpdf/releases/download"


def host_platform() -> str:
    """Returns this machine's key into PINS, or exits if it is not a target."""
    machine = platform.machine().lower()
    arm = machine in ("arm64", "aarch64")

    if sys.platform == "darwin" and arm:
        return "mac-arm64"
    if sys.platform in ("win32", "cygwin") and machine in ("amd64", "x86_64"):
        return "win-x64"
    if sys.platform.startswith("linux") and arm:
        return "linux-arm64"
    if sys.platform.startswith("linux") and machine in ("amd64", "x86_64"):
        return "linux-x64"

    sys.exit(
        f"[FAIL] no PDFium archive for {sys.platform}/{machine}; "
        f"supported targets: {', '.join(sorted(PINS))}.\n"
        f"       Pass --platform to install a cross-platform archive anyway."
    )


def library_path(key: str) -> str:
    """Returns the archive-relative path of the loadable library.

    The two platforms do not agree, and the difference is easy to miss: macOS
    ships `lib/libpdfium.dylib`, while Windows ships the runtime DLL in `bin/`
    and puts only the import library `pdfium.dll.lib` in `lib/`. Anything that
    resolves a load path by joining `vendor/pdfium/lib` -- which is what
    `pdfium_library_dir()` in `src-tauri/src/lib.rs` does today -- finds nothing
    loadable on Windows.
    """
    if key.startswith("win"):
        return "bin/pdfium.dll"
    return "lib/libpdfium.so" if key.startswith("linux") else "lib/libpdfium.dylib"


def file_digest(path: Path) -> str:
    """Returns the sha256 of a file, streamed a megabyte at a time."""
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        while chunk := handle.read(1 << 20):
            digest.update(chunk)
    return digest.hexdigest()


def read_stamp(dest: Path) -> "tuple[str, str | None, str | None] | None":
    """Reads SHA256.txt as (archive digest, library digest, library path).

    Returns None for an absent or malformed stamp.

    The last two are None for a stamp written before the library line existed.
    That case is honoured rather than rejected, and `check` says so out loud:
    treating an old stamp as "no install" would fail the gate on every machine
    holding a perfectly good tree fetched last month, which is a checker
    breaking working installs rather than finding broken ones.
    """
    stamp = dest / "SHA256.txt"
    if not stamp.is_file():
        return None

    lines = stamp.read_text(encoding="utf-8").splitlines()
    first = lines[0].split() if lines else []
    if not first or not re.fullmatch(r"[0-9a-f]{64}", first[0]):
        return None

    if len(lines) == 1:
        return first[0], None, None
    if len(lines) != 2:
        return None
    second = lines[1].split()
    if len(second) == 2 and re.fullmatch(r"[0-9a-f]{64}", second[0]):
        return first[0], second[0], second[1]
    return None


def installed_complete(key: str, dest: Path) -> bool:
    """True when `dest` holds a pin-matching install with an intact library.

    Deliberately stricter than `check`: it also requires the library digest
    line, so re-running the installer over a stamp written before that line
    existed replaces the tree and records one, instead of leaving the weaker
    check in place for as long as the machine lives.
    """
    stamp = read_stamp(dest)
    if stamp is None:
        return False

    archive, recorded, name = stamp
    library = dest / library_path(key)
    if archive != PINS[key] or recorded is None or name != library_path(key):
        return False
    return library.is_file() and file_digest(library) == recorded


def inherits_permissions(dest: Path) -> bool:
    """False for a Windows tree whose folder takes no permission from its parent.

    Such a tree was unpacked in a Python temporary directory, which since 3.13
    is owner-only, and moved here: a low-integrity worker cannot load the
    library from it (`install`, beside `staging`). `icacls` marks every
    inherited entry `(I)`; the flags do not change with the system language.
    """
    if os.name != "nt":
        return True
    listed = subprocess.run(["icacls", str(dest)], capture_output=True, text=True, check=False)
    if listed.returncode:
        sys.exit(f"[FAIL] could not inspect permissions on {dest}: {listed.stderr.strip()}")
    return "(I)" in listed.stdout


def download(url: str, target: Path) -> str:
    """Fetches `url` to `target`, returning its sha256. Streams; nothing buffers."""
    digest = hashlib.sha256()
    try:
        with urllib.request.urlopen(url, timeout=120) as response:  # noqa: S310
            with target.open("wb") as out:
                while chunk := response.read(1 << 20):
                    digest.update(chunk)
                    out.write(chunk)
    except urllib.error.HTTPError as exc:
        sys.exit(f"[FAIL] {exc.code} fetching {url}")
    except (urllib.error.URLError, TimeoutError) as exc:
        sys.exit(f"[FAIL] could not fetch {url}: {exc}")
    return digest.hexdigest()


def safe_extract(archive: Path, into: Path) -> None:
    """Extracts a tarball, refusing any member that escapes `into`.

    Python 3.12+ has `filter="data"`, which enforces this and more. It is used
    when present, but the explicit check runs regardless: this is the one place
    the script handles bytes it did not create, and the guarantee is cheap
    enough to state twice rather than to inherit from a version check.
    """
    with tarfile.open(archive, "r:gz") as tar:
        for member in tar.getmembers():
            name = Path(member.name)
            if name.is_absolute() or ".." in name.parts:
                sys.exit(f"[FAIL] archive member escapes its root: {member.name}")
            if member.issym() or member.islnk():
                link = Path(member.linkname)
                if link.is_absolute() or ".." in link.parts:
                    sys.exit(f"[FAIL] archive link escapes its root: {member.name}")

        if sys.version_info >= (3, 12):
            tar.extractall(into, filter="data")
        else:
            tar.extractall(into)  # noqa: S202 - members validated above


def install(key: str, dest: Path, force: bool) -> int:
    """Installs the pinned build for `key` into `dest`. Returns an exit code."""
    expected = PINS[key]
    asset = f"pdfium-{key}.tgz"

    # Asserted, not assumed -- see the module docstring. A v8 asset would sail
    # through the digest check, since it would be pinned to its own digest.
    if "v8" in asset:
        sys.exit(f"[FAIL] refusing a V8 build: {asset}")

    if not force and installed_complete(key, dest):
        # A tree installed before 0be47c6f is complete and unreadable by a
        # worker, and nothing else would ever replace it.
        if not inherits_permissions(dest):
            reset = subprocess.run(["icacls", str(dest), "/reset", "/T", "/Q"], capture_output=True, text=True)
            if reset.returncode:
                sys.exit(f"[FAIL] could not reset permissions on {dest}: {reset.stderr.strip()}")
            if not inherits_permissions(dest):
                sys.exit(f"[FAIL] {dest} takes no permission from its folder, and resetting them failed;"
                         " a worker cannot load the library from it. Run with --force.")
            print(f"[OK] {dest} now inherits its folder's permissions, so a worker can load the library")
        print(f"[OK] pdfium {TAG} {key} already installed at {dest}")
        return 0

    url = f"{RELEASE_URL}/{TAG.replace('/', '%2F')}/{asset}"
    print(f"[..] fetching {asset} from {TAG}")

    with tempfile.TemporaryDirectory(prefix="tpdf-pdfium-") as tmp:
        archive = Path(tmp) / asset
        actual = download(url, archive)

        if actual != expected:
            print(f"[FAIL] digest mismatch for {asset}", file=sys.stderr)
            print(f"       expected {expected}", file=sys.stderr)
            print(f"       actual   {actual}", file=sys.stderr)
            print(
                "       Nothing was installed. Either the release was re-cut "
                "upstream\n       or the download is not what it claims to be; "
                "do not 'fix' this\n       by pasting the actual digest into "
                "PINS without finding out which.",
                file=sys.stderr,
            )
            return 1

        # Unpacked beside `dest`, not in `tmp`. Since Python 3.13 a temporary
        # directory on Windows gets an owner-only DACL, and a move on the same
        # volume keeps it, so a tree unpacked in `tmp` arrives readable by no
        # low-integrity worker: the Windows print worker failed `print-probe`
        # with LoadLibraryExW error 5 from such a tree on 2026-10-21. A plain
        # mkdir here inherits `vendor`'s permissions.
        dest.parent.mkdir(parents=True, exist_ok=True)
        staging = dest.parent / f".{dest.name}-staging"
        if staging.exists():
            shutil.rmtree(staging)
        staging.mkdir()
        try:
            safe_extract(archive, staging)
        except BaseException:
            shutil.rmtree(staging, ignore_errors=True)
            raise

        library = staging / library_path(key)
        if not library.is_file():
            shutil.rmtree(staging, ignore_errors=True)
            sys.exit(f"[FAIL] {asset} contains no {library_path(key)}")

        (staging / "VERSION.txt").write_text(f"{TAG}\n", encoding="utf-8")
        # Two lines: the archive, and the library extracted from it. The second
        # is hashed here, while the bytes are still the ones the pinned archive
        # produced and nothing else has been near them.
        (staging / "SHA256.txt").write_text(
            f"{expected}  {asset}\n{file_digest(library)}  {library_path(key)}\n",
            encoding="utf-8",
        )

        # Swap late: the old tree stays usable until the new one is complete.
        if dest.exists():
            shutil.rmtree(dest)
        staging.rename(dest)

    size = (dest / library_path(key)).stat().st_size
    print(f"[OK] pdfium {TAG} {key} -> {dest} ({size:,} bytes)")
    return 0


def check(key: str, dest: Path) -> int:
    """Verifies the install matches the pin, without the network.

    Three questions, and until 2026-08-02 this asked only the first: is the
    recorded archive the pinned one, is the loadable library actually there,
    and is it still the library that was extracted. The second is asked about
    `library_path(key)` by name rather than about a directory or a glob, for
    the reason the module docstring gives.
    """
    stamp = read_stamp(dest)
    if stamp is None:
        print(f"[FAIL] no pdfium install at {dest}", file=sys.stderr)
        print("       Run scripts/fetch_pdfium.py", file=sys.stderr)
        return 1

    archive, recorded, name = stamp
    library = dest / library_path(key)

    # **`TAG` was printed and never checked**, so `--check` answered
    # `[OK] pdfium chromium/9999 ... verified` for a tree holding 7881 ---
    # measured 2026-09-02 by `scripts/mutate_python.py`, which is the first
    # thing ever to ask this gate a question it could get wrong.
    #
    # The archive digest below does carry the real guarantee: `PINS[key]`
    # identifies one published archive, so a tree matching it *is* the pinned
    # build whatever this constant says. What was missing is that the two must
    # agree with each other. The module docstring states it as a rule --- "bumping
    # the pin means changing TAG and the whole PINS table together" --- and a rule
    # with nothing enforcing it is one this repository has been bitten by often
    # enough to have an entry for. Half a bump leaves the gate green and its own
    # output naming a version the tree is not.
    stated = dest / "VERSION.txt"
    if not stated.is_file():
        # An install predating the version stamp. Weaker, and it says which
        # check it ran, for the same reason the library-digest branch below does.
        print(
            f"[WARN] {dest}/VERSION.txt is missing, so this run did not verify\n"
            f"       that the installed tree is {TAG}.",
            file=sys.stderr,
        )
    else:
        installed = stated.read_text(encoding="utf-8").strip()
        if installed != TAG:
            print(
                f"[FAIL] {dest} was installed from {installed}, but this script\n"
                f"       pins {TAG}. TAG and PINS are bumped together or not at\n"
                "       all. Run scripts/fetch_pdfium.py --force, or put TAG back.",
                file=sys.stderr,
            )
            return 1

    if archive != PINS[key]:
        print(f"[FAIL] {dest} is not the pinned build", file=sys.stderr)
        print(f"       expected {PINS[key]} ({TAG} {key})", file=sys.stderr)
        print(f"       recorded {archive}", file=sys.stderr)
        return 1

    if not library.is_file():
        print(
            f"[FAIL] {dest} has a stamp and no library: {library_path(key)} "
            "is missing.\n"
            "       A stamp without the artefact it stamps is worth nothing. "
            "Run\n       scripts/fetch_pdfium.py --force",
            file=sys.stderr,
        )
        return 1

    if recorded is None:
        # An install predating the library line. The tree is the one the pinned
        # archive produced -- that was checked when it was fetched -- so this is
        # not a failure, but the check is the weaker one and has to say which
        # check it just ran. Refusing here would turn a good tree on a machine
        # that fetched it last month into a red gate.
        print(
            f"[WARN] {dest}/SHA256.txt predates the library digest line, so "
            "this run\n       verified that "
            f"{library_path(key)} exists, not that it is unaltered.\n"
            "       Run scripts/fetch_pdfium.py to re-fetch and record it.",
            file=sys.stderr,
        )
        print(f"[OK] pdfium {TAG} {key} present at {dest} (archive pin matches)")
        return 0

    if name != library_path(key):
        print(
            f"[FAIL] {dest} is stamped for {name}, but {key} loads "
            f"{library_path(key)}.\n"
            "       This tree was installed for a different platform.",
            file=sys.stderr,
        )
        return 1

    actual = file_digest(library)
    if actual != recorded:
        print(
            f"[FAIL] {library_path(key)} is not the library that was installed",
            file=sys.stderr,
        )
        print(f"       recorded {recorded}", file=sys.stderr)
        print(f"       on disk   {actual}", file=sys.stderr)
        print(
            "       The archive digest still matches the pin, so the stamp is "
            "the pinned\n       build and the library beside it is not. Run "
            "scripts/fetch_pdfium.py --force.",
            file=sys.stderr,
        )
        return 1

    print(f"[OK] pdfium {TAG} {key} verified at {dest} ({library_path(key)} unaltered)")
    return 0


def main() -> int:
    """Parses arguments and dispatches to install or check."""
    repo_root = Path(__file__).resolve().parent.parent

    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument(
        "--platform",
        choices=sorted(PINS),
        help="target to install (default: this machine)",
    )
    parser.add_argument(
        "--dest",
        type=Path,
        help="install directory (default: <repo>/vendor/pdfium)",
    )
    parser.add_argument(
        "--check",
        action="store_true",
        help="verify an existing install and exit; download nothing",
    )
    parser.add_argument(
        "--force",
        action="store_true",
        help="reinstall even when the pin already matches",
    )
    args = parser.parse_args()

    key = args.platform or host_platform()
    dest = args.dest or repo_root / "vendor" / "pdfium"
    dest = Path(os.path.abspath(dest))

    return check(key, dest) if args.check else install(key, dest, args.force)


if __name__ == "__main__":
    sys.exit(main())
