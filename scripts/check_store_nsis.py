#!/usr/bin/env python3
"""The NSIS folder the signed Store installer copies is the one the Tauri CLI uses.

`build_store_installer.ps1 -Sign` copies the bundler's cached NSIS toolset out of
`%LOCALAPPDATA%\\tauri\\<folder>` to sign the stock `nsExec.dll` plugin. That branch
runs only on a release tag, so the v26.12.0 tag was the first run to find that
Tauri 2.13 had renamed the folder from `NSIS` to `NSIS-3.13`; the Windows leg
failed at `Copy-Item`, the draft had to be deleted and the tag cut again.

The folder name is a constant in the bundler (`NSIS_CACHE_DIRECTORY`), compiled
into the CLI's native module for Windows only, so it is a string this check can
find there: once in the 2.13.0 module, and nowhere in 2.11.0, whose folder was
plain `NSIS`. It reads the module npm installed, so it runs on Windows (the CI
leg) and says SKIP elsewhere: the macOS and Linux modules carry no NSIS code.

When it fails, the bundler moved to another NSIS: set `$nsis` in the script to
the new folder, and check that `nsExec.dll` in that NSIS still has the pinned
SHA-256 (the script refuses one that does not).

`--module <path>` reads a given module instead, on any platform; that is how a
control with an older CLI is run.
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "scripts" / "build_store_installer.ps1"
WINDOWS_MODULE = ROOT / "node_modules" / "@tauri-apps" / "cli-win32-x64-msvc"


def pinned_folder() -> str:
    found = re.findall(
        r"^\s*\$nsis = '([^']+)'\s*$", SCRIPT.read_text(encoding="utf-8"), re.MULTILINE
    )
    if len(found) != 1:
        raise SystemExit(
            f"[FAIL] expected one `$nsis = '...'` line in {SCRIPT.name}, found {len(found)}"
        )
    return found[0]


def main() -> int:
    parser = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    parser.add_argument("--module", type=Path, help="a Windows CLI .node file to read")
    args = parser.parse_args()

    folder = pinned_folder()
    if args.module is not None:
        module = args.module
    elif sys.platform == "win32":
        modules = sorted(WINDOWS_MODULE.glob("*.node"))
        if len(modules) != 1:
            print(f"[FAIL] expected one Tauri CLI module in {WINDOWS_MODULE}, found {len(modules)}")
            return 1
        module = modules[0]
    else:
        print(
            f"[SKIP] the Windows Tauri CLI is not installed on {sys.platform}; CI's Windows leg runs this"
        )
        return 0

    # The whole set, not a substring count: `NSIS` alone occurs all over the
    # module, so `$nsis = 'NSIS'` would pass a `folder in module` test.
    named = sorted({m.decode() for m in re.findall(rb"NSIS-\d+(?:\.\d+)+", module.read_bytes())})
    if named != [folder]:
        print(
            f"[FAIL] {module.name} names the NSIS folder(s) {named}, but {SCRIPT.name} copies "
            f"{folder!r}; the bundler moved to another NSIS (see this script's docstring)"
        )
        return 1
    print(f"[OK] {module.name} names one NSIS folder, {folder!r}, the one {SCRIPT.name} copies")
    return 0


if __name__ == "__main__":
    sys.exit(main())
