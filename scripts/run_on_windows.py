#!/usr/bin/env python3
"""Runs the Rust tests of this tree on a Windows machine reached over SSH.

    scripts/run_on_windows.py --host HOST --clone 'C:\\Users\\me\\tpdf'
        [--suite cli|lib|all] [--rev REV] [--timeout SECONDS]
        [--pictures FOLDER [--picture-arg ARG]...]
        [--window-checks [--only TEXT]...] [--nvda] [--webview-env]
        [--installed INSTALLER] [--update INSTALLER] [--update-edits INSTALLER]

WHY THIS EXISTS. `check_windows.py` type-checks the Windows tree from a Mac and
runs nothing, so behaviour that exists only on Windows is first exercised by
CI, after the push. On 2026-10-03 that cost a red `main`: two redaction checks
failed on the runner because `Windows.Media.Ocr` does not read a 16 px control
word reliably, which no check on a Mac can see. The same run on a Windows
machine takes a few minutes and would have said so before the push. It also
found something CI structurally cannot: two OCR checks that pass on an English
runner and fail on a German Windows.

Run it before pushing anything that touches redaction, OCR, printing, signing
with the certificate store, or any `#[cfg(windows)]` code.

WHAT IT SENDS. The tree as it is here, unpushed and uncommitted work included:
`git stash create` makes a commit of the tracked changes without touching the
working tree or the stash list, and the commits the remote does not have
travel as a `git bundle` on standard input. **Untracked files are not sent**;
stage a new file first, and the script says so when there are any. `--rev`
runs a commit instead, which is how a result is compared with `origin/main`.

WHERE IT RUNS. In a worktree of its own beside the clone, `<clone>-check`,
made on the first run and kept, with its own `target`, `node_modules` and
`vendor`. The clone's checkout is never moved and its files are never
changed; only its object store gains the commits sent. The first run is a cold
build and takes a quarter of an hour or more. Later runs are incremental.

WHAT THE HOST HAS TO BE. A Windows machine with git, Rust, Node and Python on
its `PATH`, whose SSH login shell is WSL's bash or Windows PowerShell. The
script asks the host which one it is before it sends anything, because what
suits one is noise to the other: until 2026-10-10 it assumed bash, and a
PowerShell host read the base64 of the bundle as one command per line.

Under bash everything goes in on standard input: `wsl.exe` as a login shell
takes no command, and a Windows program started from it reads the rest of
standard input --- which is the script --- unless its own is redirected. Its
output is written to a file and read back by a second connection for the same
reason. Under PowerShell the script and the bundle are copied with `scp` and
the run is one command, with the same result file read back the same way.

WHAT THE ANSWER MEANS. Exit 0 only when the remote run printed its own exit
marker and that marker is 0. A connection that fails, a build that does not
finish and a run that prints no marker all exit 2, never 0: a check whose
failure looks like silence is one that cannot fail.

PICTURES INSTEAD. `--pictures FOLDER` builds the checks binary there, runs
`screenshots.py --more` against it and copies the pictures back into FOLDER,
as `run_on_mac.py --pictures` does. It needs a PowerShell login shell and an
account with administrator rights, because a window can only be photographed
in the desktop session, and the run has to get one:

- Somebody must be logged in. Nothing here can log in, so the run stops and
  says so.
- A session left by Remote Desktop is *disconnected* and has no screen: a
  picture taken in it fails with "The handle is invalid". A locked session
  shows only the lock screen. Either way the run attaches the session to the
  machine's own screen with `tscon <id> /dest:console`, which leaves it
  unlocked (a locked one is disconnected first with `tsdiscon`), and locks it
  again when the pictures are taken. A session somebody is using is left as
  it is.
- `screenshots.py` runs in that session through a one-shot scheduled task
  with `/IT`; an SSH session has no desktop.

`--picture-arg` is passed on, once for each, after `--size 1000x700 --timeout
240`, so a later `--size` wins; the defaults suit a 1024 x 768 screen and a
first start that is slower than a Mac's. The exit is `screenshots.py`'s.

THE WINDOW CHECKS INSTEAD. `--window-checks` builds the checks binary the same
way, generates the fixtures as the test run does, and runs `window_checks.py`
in the desktop session, with the same session handling as `--pictures`. Every
window it starts takes the focus, so on the machine somebody is working at, a
key they press lands in tpdf: on 2026-11-12 one Page Down failed the `open`
phase with `page 13` (`docs/TRAPS.md`, *A key pressed at a machine running the
window checks moved the open check's page*). Run there, nobody's screen is
taken. Every `[FAIL]` line and the summary come back; the whole transcript
stays in `<clone>-check-run\\<run-id>\\window.txt`. `--only` is passed on. The exit is
`window_checks.py`'s.

INHERITED WEBVIEW2 SETTINGS INSTEAD. `--webview-env` builds a *normal* binary,
not the checks binary, and runs `webview_env_check.py` on it in the desktop
session the same way: tpdf started with another program's `WEBVIEW2_*`
variables. A checks build keeps those variables on purpose, so the check needs
the build a reader gets. It writes to tpdf's own WebView2 folder on the host and
puts the one setting it changes back. All of its output comes back; the exit is
the check's, 3 when it was blocked by a desktop in use.

THE NVDA CHECK INSTEAD. `--nvda` builds the checks binary and generates the
fixtures as `--window-checks` does, and runs `nvda_check.py` in the desktop
session the same way: what NVDA says while tpdf opens a labelled document and
*Extract pages* asks for a range. The host needs NVDA installed. All of its
output comes back; the speech log stays in `<clone>-check-run\\<run-id>\\nvda` there. The
exit is `nvda_check.py`'s.

AN INSTALLER INSTEAD. `--installed INSTALLER` sends that installer and runs
`installed_check.py` on it in the desktop session (`BUILD.md` step 8); the
release draft's installer is the one to give. `--update INSTALLER` sends the
installer of the release before the published one and runs `update_check.py`
(step 12). `--update-edits INSTALLER` runs `update_edit_check.py` on the same
kind of installer: edits made before, during and after an update that is
refused, held and broken. None of them builds anything: what they test is
what the installer puts on the machine. The first two need the generated
`text-wide.pdf`, so the fixtures are made as for `--window-checks`; the third
writes its own document. All three refuse a machine where tpdf is installed. They replace a scheduled-task script written by hand for each
release: on 2026-11-15 one written with `printf` turned the `\\b`, `\\t` and `\\r`
of its Windows paths into control characters, and the run waited out its whole
limit doing nothing. All of the output comes back; the exit is the check's.

NOT A GATE. It needs a second machine that is switched on, so `gates.py` does
not run it, for the reason it does not run `check_windows.py`.
"""

from __future__ import annotations

import argparse
import base64
import os
import re
import shlex
import subprocess
import sys
import tempfile
import time
import uuid
from pathlib import Path

from desktop_quiet import BLOCKED
from installed_check import NAME as INSTALLER

ROOT = Path(__file__).resolve().parent.parent
RUN_ID = uuid.uuid4().hex
MARKER = f"TPDF-REMOTE-EXIT {RUN_ID}"
REF = f"refs/tpdf-remote/{RUN_ID}"

SUITES = {
    "cli": ["cargo test --locked --test cli"],
    "lib": ["cargo test --locked --lib"],
    "all": ["cargo test --locked --lib", "cargo test --locked --test cli"],
}

# What a reader needs from a test run: every failure and skip, and each
# suite's own total. The rest stays in `cargo.txt` on the host.
SHOWN = r"\[FAIL\]|\[SKIP\]|^test result|^cli: |^error|panicked at|FAILED|could not compile"


def git(*args: str) -> str:
    return subprocess.run(
        ["git", *args], cwd=ROOT, check=True, capture_output=True, text=True
    ).stdout.strip()


def wsl_path(windows: str) -> str:
    """`C:\\Users\\me\\tpdf` as WSL mounts it: `/mnt/c/Users/me/tpdf`."""
    match = re.fullmatch(r"([A-Za-z]):[\\/](.*)", windows)
    if not match:
        raise SystemExit(f"[FAIL] --clone is a Windows path with a drive letter, not {windows!r}")
    return f"/mnt/{match[1].lower()}/" + match[2].replace("\\", "/").rstrip("/")


def tracked_tree() -> str:
    """`git stash create`: a commit of the tracked changes, or nothing when there are none.

    Tried again for a few seconds. It takes the index lock, and on 2026-10-11
    this script and its twin for the other platform were started together
    before a release: the second ended in `git stash create` with exit 1.
    """
    for attempt in range(5):
        try:
            return git("stash", "create")
        except subprocess.CalledProcessError as error:
            if attempt == 4:
                # A file added with `git add -N` is the other cause, and retrying
                # cannot help: `stash create` refuses it as "not uptodate".
                print(f"[FAIL] git stash create: {(error.stderr or '').strip()}")
                print(
                    "[FAIL] a file added with `git add -N` cannot be stashed; stage it with `git add`"
                )
                raise SystemExit(2) from error
            time.sleep(1)
    return ""


def tree_to_send(rev: str | None) -> tuple[str, str]:
    """The commit to run and how to describe it."""
    if rev:
        return git("rev-parse", "--verify", f"{rev}^{{commit}}"), rev
    untracked = [
        line[3:] for line in git("status", "--porcelain").splitlines() if line.startswith("??")
    ]
    if untracked:
        print(
            f"[WARN] {len(untracked)} untracked file(s) are not sent; stage them to include them:"
        )
        for name in untracked[:5]:
            print(f"       {name}")
    made = tracked_tree()
    if made:
        return made, "the working tree"
    return git("rev-parse", "HEAD"), "HEAD"


def bundle_of(sha: str) -> bytes | None:
    """The commits `origin/main` does not have, or `None` when it has them all."""
    base = git("merge-base", sha, "origin/main")
    if base == sha:
        return None
    git("update-ref", REF, sha)
    try:
        with tempfile.TemporaryDirectory() as scratch:
            path = Path(scratch) / "tree.bundle"
            git("bundle", "create", str(path), f"{base}..{REF}")
            return path.read_bytes()
    finally:
        git("update-ref", "-d", REF)


def run_directory(clone: str) -> str:
    return clone.rstrip("\\/") + "-check-run\\" + RUN_ID


def checkout(clone: str, sha: str) -> str:
    """The start of every remote run: the commit in the check worktree, with its packages."""
    tree = clone.rstrip("\\/") + "-check"
    run = run_directory(clone)
    return f"""$ErrorActionPreference = "Continue"
$clone = '{clone}'; $tree = '{tree}'; $run = '{run}'; $sha = '{sha}'
function Stop-Run($why, $code) {{ "[FAIL] $why"; "{MARKER} $code"; exit }}
if (-not (Test-Path "$clone\\.git")) {{ Stop-Run "there is no clone at $clone" 2 }}
$runs = Split-Path -Parent $run
try {{
  $worktreeLock = [IO.File]::Open((Join-Path $runs "worktree.lock"), "OpenOrCreate", "ReadWrite", "None")
  Set-Location -LiteralPath $clone -ErrorAction Stop
}} catch {{ Stop-Run "cannot lock or enter the clone: $_" 2 }}
git fetch --quiet origin 2>&1 | Out-Null
if (Test-Path "$run\\tree.bundle") {{ git fetch --quiet "$run\\tree.bundle" "{REF}" 2>&1 | Out-Null }}
git cat-file -e "$sha^{{commit}}" 2>&1 | Out-Null
if ($LASTEXITCODE) {{ Stop-Run "the commit $sha did not arrive in the clone" 2 }}
if (-not (Test-Path -LiteralPath $tree)) {{
  git worktree add --quiet --detach $tree $sha
  if ($LASTEXITCODE) {{ Stop-Run "cannot create the check worktree" 2 }}
}}
@'
{(ROOT / "scripts/check_worktree.py").read_text()}
'@ | python - $clone $tree
if (-not $? -or $LASTEXITCODE) {{ Stop-Run "cannot verify the check worktree" 2 }}
try {{ Set-Location -LiteralPath $tree -ErrorAction Stop }} catch {{ Stop-Run "cannot enter the check worktree: $_" 2 }}
git checkout --quiet --force --detach $sha 2>&1 | Out-Null
if ($LASTEXITCODE -or (git rev-parse HEAD) -ne $sha) {{ Stop-Run "the check worktree is not at $sha" 2 }}
"[OK] $tree is at " + (git rev-parse --short HEAD)
$lock = (Get-FileHash package-lock.json).Hash
if (-not (Test-Path node_modules) -or -not (Test-Path "$runs\\lock.txt") -or ((Get-Content "$runs\\lock.txt") -ne $lock)) {{
  npm ci --no-audit --no-fund 2>&1 | Out-Null
  if ($LASTEXITCODE) {{ Stop-Run "npm ci failed" 2 }}
  Set-Content "$runs\\lock.txt" $lock
}}
"""


# What CI generates, by the script CI calls. Without it most checks skip, and
# a suite that skipped everything reads like one that passed; the window checks
# count a missing fixture as a failure instead.
FIXTURES = """$manifest = Join-Path $runs "borrowed-fixtures.txt"
try {
  if (Test-Path -LiteralPath $manifest) {
    foreach ($name in (Get-Content -LiteralPath $manifest -Encoding UTF8 -ErrorAction Stop)) {
      if (!$name -or [IO.Path]::GetFileName($name) -ne $name -or $name -in '.', '..') { throw "invalid fixture name" }
      # A formerly borrowed file may now be tracked by the incoming revision.
      git --literal-pathspecs ls-files --error-unmatch -- "testdata/$name" 2>$null | Out-Null
      if ($LASTEXITCODE -eq 1) {
        $path = Join-Path testdata $name
        if (Test-Path -LiteralPath $path -PathType Leaf) { Remove-Item -LiteralPath $path -ErrorAction Stop }
      } elseif ($LASTEXITCODE) { throw "cannot determine fixture ownership" }
    }
  } else {
    # The older runner recorded no ownership. Preserve ignored top-level files
    # in this run's directory and regenerate or reborrow the current inputs.
    $legacy = New-Item -ItemType Directory "$run\\previous-fixtures" -ErrorAction Stop
    foreach ($file in (Get-ChildItem testdata -File -ErrorAction Stop)) {
      git check-ignore -q -- $file.FullName
      if ($LASTEXITCODE -eq 0) { Move-Item -LiteralPath $file.FullName -Destination $legacy.FullName -ErrorAction Stop }
      elseif ($LASTEXITCODE -ne 1) { throw "cannot identify previous fixtures" }
    }
  }
  Set-Content -LiteralPath $manifest -Value @() -Encoding UTF8 -ErrorAction Stop
} catch { Stop-Run "cannot prepare supplemental fixtures: $_" 2 }
python -u scripts/ci_fixtures.py --signed --hostile 2>&1 | Select-Object -Last 1
if ($LASTEXITCODE) { Stop-Run "the fixtures could not be generated; python -m pip install -r scripts\\fixture-tools.txt installs what that needs" 2 }
# The fixtures CI cannot generate embed a system font. The clone has them if
# they were ever made there, and without them the OCR checks skip. Every file
# and not only the documents: a fixture without its manifest fails a control.
$borrowed = 0
try {
  Get-ChildItem "$clone\\testdata" -File -ErrorAction Stop | ForEach-Object {
    $target = Join-Path testdata $_.Name
    if (-not (Test-Path -LiteralPath $target)) {
      Add-Content -LiteralPath $manifest -Value $_.Name -Encoding UTF8 -ErrorAction Stop
      Copy-Item -LiteralPath $_.FullName -Destination $target -ErrorAction Stop
      $borrowed++
    }
  }
} catch { Stop-Run "cannot borrow fixtures: $_" 2 }
"[OK] fixtures: CI's generated here, $borrowed more copied from the clone's testdata"
"""


def powershell(clone: str, sha: str, suite: str) -> str:
    tests = "\n".join(
        f'{command} 2>&1 | Tee-Object -Append "$run\\cargo.txt" | '
        f"Select-String -CaseSensitive -Pattern '{SHOWN}' | ForEach-Object {{ $_.Line.Substring(0, [Math]::Min(600, $_.Line.Length)) }}\n"
        f"if ($LASTEXITCODE -ne 0) {{ $failed = 1 }}"
        for command in SUITES[suite]
    )
    return (
        checkout(clone, sha)
        + """npm run build 2>&1 | Out-Null
if ($LASTEXITCODE) { Stop-Run "the frontend did not build" 2 }
python scripts\\fetch_pdfium.py 2>&1 | Select-Object -Last 1
if ($LASTEXITCODE) { Stop-Run "PDFium could not be fetched" 2 }
"""
        + FIXTURES
        + f"""$env:CARGO_BUILD_JOBS = "2"
Set-Location src-tauri
Remove-Item "$run\\cargo.txt" -ErrorAction SilentlyContinue
$failed = 0
{tests}
"{MARKER} $failed"
"""
    )


# Before the caller's own `--picture-arg`s, so a later one wins.
PICTURE_DEFAULTS = ["--size", "1000x700", "--timeout", "240"]

# How long the scheduled task may take. 45 checks and 20 pictures took 65 s
# on 2026-10-13; the rest is room for a first start.
PICTURE_LIMIT = 900


def pictures_task(clone: str, extra: list[str]) -> str:
    """The script the scheduled task runs in the desktop session.

    The folder is emptied first: a picture left by an earlier run would be
    copied back as this one's.
    """
    tree = clone.rstrip("\\/") + "-check"
    run = run_directory(clone)
    passed = " ".join("'" + text.replace("'", "''") + "'" for text in [*PICTURE_DEFAULTS, *extra])
    return f"""$run = '{run}'
Remove-Item "$run\\pictures" -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory "$run\\pictures" | Out-Null
Set-Location '{tree}'
$env:PYTHONIOENCODING = "utf-8"
uv run --with reportlab --with pillow scripts\\screenshots.py src-tauri\\target\\release\\tpdf.exe --more --out "$run\\pictures" {passed} *> "$run\\pictures.txt"
"exit $LASTEXITCODE" | Add-Content "$run\\pictures.txt"
'done' | Set-Content "$run\\pictures.done"
"""


# How long the window checks may take. The whole run took about ten minutes
# unattended on 2026-10-16; the rest is room for a first start.
WINDOW_LIMIT = 2400


def window_checks_task(clone: str, only: list[str]) -> str:
    """The script that runs `window_checks.py` in the desktop session.

    Its whole transcript stays in `window.txt` on the host. What comes back is
    every `[FAIL]` and `[BLOCKED]` line and the summary, because one viewer check alone prints
    hundreds of passing lines; a run with no summary sends its last lines, where
    the reason it stopped is (an `--only` matching nothing said so only there).
    """
    tree = clone.rstrip("\\/") + "-check"
    run = run_directory(clone)
    passed = " ".join(f"--only '{text.replace(chr(39), chr(39) * 2)}'" for text in only)
    return f"""$run = '{run}'
Remove-Item "$run\\window.txt","$run\\window-shown.txt" -ErrorAction SilentlyContinue
Set-Location '{tree}'
$env:PYTHONIOENCODING = "utf-8"
python -u scripts\\window_checks.py src-tauri\\target\\release\\tpdf.exe {passed} *> "$run\\window.txt"
$code = $LASTEXITCODE
$after = $false
$shown = foreach ($line in @(Get-Content "$run\\window.txt")) {{
  if ($line -eq '=== summary') {{ $after = $true }}
  if ($after -or $line -match '^\\[(FAIL|BLOCKED)\\]') {{ $line }}
}}
# No summary: the run stopped before it, and the reason is at the end.
if (-not $after) {{ $shown = @(Get-Content "$run\\window.txt" -Tail 12) }}
$shown | Set-Content "$run\\window-shown.txt"
"exit $code" | Add-Content "$run\\window-shown.txt"
'done' | Set-Content "$run\\window.done"
"""


# How long the NVDA walks may take: about three minutes, and NVDA's own start.
NVDA_LIMIT = 420


def nvda_check_task(clone: str) -> str:
    """The script that runs `nvda_check.py` in the desktop session. Its output is short, so all of it comes back."""
    tree = clone.rstrip("\\/") + "-check"
    run = run_directory(clone)
    return f"""$run = '{run}'
Remove-Item "$run\\nvda.txt" -ErrorAction SilentlyContinue
Set-Location '{tree}'
$env:PYTHONIOENCODING = "utf-8"
python -u scripts\\nvda_check.py src-tauri\\target\\release\\tpdf.exe --keep "$run\\nvda" *> "$run\\nvda.txt"
"exit $LASTEXITCODE" | Add-Content "$run\\nvda.txt"
'done' | Set-Content "$run\\nvda.done"
"""


# How long the inherited-settings check may take: five starts of tpdf, two of
# which wait out the launch update check, and room for a quiet desktop.
WEBVIEW_ENV_LIMIT = 600


def webview_env_task(clone: str) -> str:
    """The script that runs `webview_env_check.py` on the normal build in the desktop session."""
    tree = clone.rstrip("\\/") + "-check"
    run = run_directory(clone)
    return f"""$run = '{run}'
Remove-Item "$run\\webviewenv.txt" -ErrorAction SilentlyContinue
Set-Location '{tree}'
$env:PYTHONIOENCODING = "utf-8"
python -u scripts\\webview_env_check.py src-tauri\\target\\release\\tpdf.exe *> "$run\\webviewenv.txt"
"exit $LASTEXITCODE" | Add-Content "$run\\webviewenv.txt"
'done' | Set-Content "$run\\webviewenv.done"
"""


# The jobs that build the binary a reader gets rather than the checks binary.
NORMAL_BUILD = frozenset({"webviewenv"})


# How long an install check may take: 26 checks in about two minutes on
# 2026-11-15, and room for a slow uninstall. The update check also waits for
# the published update to download and for a second start (`update_log.py`).
INSTALLED_LIMIT = 900
UPDATE_LIMIT = 1500


def installer_task(clone: str, job: str, installer: str, more: list[str] | None = None) -> str:
    """The script that runs `installed_check.py` or `update_check.py` on an installer sent along.

    It is the installer's own name in the run folder, because both scripts
    read the version from it. All of the output comes back: about 30 lines.
    """
    tree = clone.rstrip("\\/") + "-check"
    run = run_directory(clone)
    script, extra = {
        "installed": ("installed_check.py", " testdata\\text-wide.pdf --word Ledger"),
        "update": ("update_check.py", " testdata\\text-wide.pdf"),
        "updateedit": ("update_edit_check.py", ""),
    }[job]
    # Plain words only: they are written into a PowerShell line as they are.
    extra += "".join(f" {arg}" for arg in more or [])
    return f"""$run = '{run}'
Remove-Item "$run\\{job}.txt" -ErrorAction SilentlyContinue
Set-Location '{tree}'
$env:PYTHONIOENCODING = "utf-8"
python -u scripts\\{script} "$run\\{installer}"{extra} *> "$run\\{job}.txt"
"exit $LASTEXITCODE" | Add-Content "$run\\{job}.txt"
'done' | Set-Content "$run\\{job}.done"
"""


LOCK_TASK = """rundll32.exe user32.dll,LockWorkStation
'done' | Set-Content "$PSScriptRoot\\lock.done"
"""


# What runs in the desktop session, as `<job>.ps1` ending in `<job>.done`: the task's
# name, the lines to show at the end, the transcript to show when it runs out of
# time, how long it may take, whether it needs the fixtures CI generates, and
# whether it needs a binary built: the checks binary, or for the jobs in
# `NORMAL_BUILD` the normal one. The two installer runs test what an installer
# put on the machine, so a build there would only cost time.
JOBS = {
    "pictures": ("tpdf-pictures", "pictures.txt", "pictures.txt", PICTURE_LIMIT, False, True),
    "window": ("tpdf-window", "window-shown.txt", "window.txt", WINDOW_LIMIT, True, True),
    "nvda": ("tpdf-nvda", "nvda.txt", "nvda.txt", NVDA_LIMIT, True, True),
    "webviewenv": (
        "tpdf-webview-env",
        "webviewenv.txt",
        "webviewenv.txt",
        WEBVIEW_ENV_LIMIT,
        False,
        True,
    ),
    "installed": ("tpdf-installed", "installed.txt", "installed.txt", INSTALLED_LIMIT, True, False),
    "update": ("tpdf-update", "update.txt", "update.txt", UPDATE_LIMIT, True, False),
    "updateedit": (
        "tpdf-update-edit",
        "updateedit.txt",
        "updateedit.txt",
        UPDATE_LIMIT,
        False,
        False,
    ),
}


def powershell_desktop(clone: str, sha: str, job: str) -> str:
    """Builds the checks binary when the job needs it, gets a screen, runs `<job>.ps1` there, locks again."""
    task, shown, progress, limit, fixtures, build = JOBS[job]
    # Only the inherited-settings check wants the build a reader gets: the
    # checks build keeps the `WEBVIEW2_*` variables that check is about.
    config, kind = (
        ("", "normal")
        if job in NORMAL_BUILD
        else (" --config src-tauri/tauri.checks.conf.json", "checks")
    )
    built = (
        """python scripts\\fetch_pdfium.py 2>&1 | Select-Object -Last 1
if ($LASTEXITCODE) { Stop-Run "PDFium could not be fetched" 2 }
"""
        + (FIXTURES if fixtures else "")
        + """$env:CARGO_BUILD_JOBS = "2"
npm run tauri build --"""
        + config
        + """ --no-bundle *> "$run\\build.txt"
if ($LASTEXITCODE) { Get-Content "$run\\build.txt" -Tail 12; Stop-Run "the """
        + kind
        + """ build failed" 2 }
"[OK] built the """
        + kind
        + """ tpdf.exe " + (Get-Item src-tauri\\target\\release\\tpdf.exe).LastWriteTime
"""
    )
    return (
        checkout(clone, sha)
        + (built if build else FIXTURES if fixtures else "")
        + f"""

# Runs a script in the desktop session and waits for its marker file. The
# marker is removed first: one left by an earlier run ends the wait at once
# and reads as this run's. `conhost.exe --headless` hosts PowerShell with no
# window: where Windows Terminal is the default console, `-WindowStyle Hidden`
# leaves its window up, and on TEENYWEENY (2026-12-16) that window held the
# foreground through all three mark checks, with nobody at the machine.
function Invoke-InSession($name, $script, $done, $limit) {{
  Remove-Item $done -ErrorAction SilentlyContinue
  $name = "$name-{RUN_ID}"
  schtasks /Create /TN $name /TR "conhost.exe --headless powershell.exe -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File $script" /SC ONCE /ST 23:59 /IT /F 2>&1 | Out-Null
  if ($LASTEXITCODE) {{ return $false }}
  schtasks /Run /TN $name 2>&1 | Out-Null
  $waited = 0
  while (-not (Test-Path $done) -and $waited -lt $limit) {{ Start-Sleep 1; $waited++ }}
  if (-not (Test-Path $done)) {{ schtasks /End /TN $name 2>&1 | Out-Null }}
  schtasks /Delete /TN $name /F 2>&1 | Out-Null
  return (Test-Path $done)
}}
function Get-Locked($id) {{
  @(Get-Process LogonUI -ErrorAction SilentlyContinue | Where-Object {{ $_.SessionId -eq $id }}).Count -gt 0
}}

# `quser` names the session as `console`, `rdp-tcp#N` or nothing when it is
# disconnected, so the name is optional and the id is the first number.
$found = $null
foreach ($line in @(quser 2>$null)) {{
  if ($line -match "^\\s*>?$([regex]::Escape($env:USERNAME))\\s+(?:\\S+\\s+)?(\\d+)\\s+(Active|Disc)") {{ $found = $Matches }}
}}
if (-not $found) {{ Stop-Run "nobody is logged in as $env:USERNAME, and a window can only be opened in a desktop session; log in once, by Remote Desktop or at the machine" 2 }}
$session = [int]$found[1]; $state = $found[2]
$attached = $false
if ($state -eq "Disc" -or (Get-Locked $session)) {{
  if ($state -ne "Disc") {{ tsdiscon $session 2>&1 | Out-Null; Start-Sleep 2 }}
  tscon $session /dest:console 2>&1 | Out-Null
  if ($LASTEXITCODE) {{ Stop-Run "tscon could not attach session $session to the screen; it needs administrator rights" 2 }}
  $attached = $true
  Start-Sleep 4
  "[OK] session $session was $(if ($state -eq 'Disc') {{ 'disconnected' }} else {{ 'locked' }}); attached to the screen"
}} else {{
  "[OK] session $session is in use; left as it is"
}}

$code = 2
if (Get-Locked $session) {{
  "[FAIL] session $session still shows the lock screen"
}} elseif (-not (Invoke-InSession "{task}" "$run\\{job}.ps1" "$run\\{job}.done" {limit})) {{
  "[FAIL] the {job} run did not finish within {limit} s in session $session"
  if (Test-Path "$run\\{progress}") {{ Get-Content "$run\\{progress}" -Tail 12 }}
}} else {{
  $lines = @(Get-Content "$run\\{shown}")
  $lines | Where-Object {{ $_ -notmatch "^exit " }}
  $last = $lines | Where-Object {{ $_ -match "^exit (\\d+)$" }} | Select-Object -Last 1
  # 3 is a check refused because the desktop was in use (`desktop_quiet.py`).
  if ($last -match "^exit (\\d+)$") {{ $code = if ([int]$Matches[1] -eq 3) {{ 3 }} else {{ [Math]::Min([int]$Matches[1], 2) }} }}
}}

# Locked again only when this run unlocked it.
if ($attached) {{
  $ran = Invoke-InSession "tpdf-lock" "$run\\lock.ps1" "$run\\lock.done" 30
  Start-Sleep 2
  if ($ran -and (Get-Locked $session)) {{
    "[OK] session $session is locked again"
  }} else {{
    "[FAIL] session $session could not be locked again; lock it by hand"
    $code = 2
  }}
}}
"{MARKER} $code"
"""
    )


def run_desktop(
    host: str,
    clone: str,
    sha: str,
    bundle: bytes | None,
    job: str,
    task: str,
    timeout: float,
    send: Path | None = None,
) -> subprocess.CompletedProcess[str] | str:
    """`run_under_powershell` for a run in the desktop session: three scripts, one command.

    `send` is one more file for the run folder, under its own name: the
    installer an installer run is about.
    """
    if "'" in clone or " " in clone:
        raise SystemExit(
            "[FAIL] --clone with a quote or a space in it cannot be passed to schtasks"
        )
    run = run_directory(clone)
    made = ssh_command(
        host,
        f"New-Item -ItemType Directory -Force -ErrorAction Stop '{run}' | Out-Null; "
        f"Remove-Item '{run}\\result.txt','{run}\\tree.bundle' -ErrorAction SilentlyContinue; exit 0",
        120,
    )
    if made.returncode != 0:
        return made
    with tempfile.TemporaryDirectory() as scratch:
        scripts = {
            "run.ps1": powershell_desktop(clone, sha, job),
            f"{job}.ps1": task,
            "lock.ps1": LOCK_TASK,
        }
        files = []
        for name, text in scripts.items():
            files.append(Path(scratch) / name)
            files[-1].write_text(text, encoding="utf-8-sig", newline="\r\n")
        if bundle is not None:
            files.append(Path(scratch) / "tree.bundle")
            files[-1].write_bytes(bundle)
        if send is not None:
            files.append(send)
        copied = subprocess.run(
            ["scp", "-q", *SSH_OPTIONS, *map(str, files), f"{host}:{run.replace(chr(92), '/')}/"],
            stdin=subprocess.DEVNULL,
            capture_output=True,
            text=True,
            timeout=600,
            check=False,
        )
    if copied.returncode != 0:
        return copied
    ran = ssh_command(
        host,
        f"powershell -NoProfile -ExecutionPolicy Bypass -File '{run}\\run.ps1' "
        f"*> '{run}\\result.txt'; exit 0",
        timeout,
    )
    if ran.returncode != 0:
        return ran
    return ssh_command(host, f"Get-Content '{run}\\result.txt'", 120).stdout


def copy_pictures(host: str, clone: str, folder: Path) -> bool:
    """The pictures into `folder`. The remote folder was emptied before the run."""
    folder.mkdir(parents=True, exist_ok=True)
    source = (run_directory(clone) + "/pictures").replace("\\", "/")
    got = subprocess.run(
        ["scp", "-q", "-r", *SSH_OPTIONS, f"{host}:{source}/.", str(folder)],
        stdin=subprocess.DEVNULL,
        capture_output=True,
        text=True,
        timeout=600,
        check=False,
    )
    return got.returncode == 0


def bash(clone: str, sha: str, suite: str, bundle: bytes | None) -> str:
    run = wsl_path(run_directory(clone))
    windows_run = run_directory(clone)
    lines = [
        f"mkdir -p {shlex.quote(run)} && cd {shlex.quote(run)} || exit 1",
        "rm -f result.txt tree.bundle",
    ]
    if bundle is not None:
        lines += [
            "base64 -d > tree.bundle <<'TPDF_PAYLOAD'",
            base64.encodebytes(bundle).decode().rstrip("\n"),
            "TPDF_PAYLOAD",
        ]
    lines += [
        "cat > run.ps1 <<'TPDF_SCRIPT'",
        "\ufeff" + powershell(clone, sha, suite).rstrip("\n"),
        "TPDF_SCRIPT",
        # Its standard input is redirected, or it reads the rest of this script.
        (
            f"powershell.exe -NoProfile -ExecutionPolicy Bypass -File '{windows_run}\\run.ps1' "
            "> result.txt 2>&1 < /dev/null"
        ),
    ]
    return "\n".join(lines) + "\n"


SSH_OPTIONS = ["-o", "ConnectTimeout=15", "-o", "BatchMode=yes", "-o", "ServerAliveInterval=30"]


def ssh(host: str, script: str, timeout: float) -> subprocess.CompletedProcess[str]:
    """Runs `script` as the login shell's standard input."""
    return subprocess.run(
        ["ssh", "-T", *SSH_OPTIONS, host],
        input=script,
        capture_output=True,
        text=True,
        timeout=timeout,
        check=False,
    )


def ssh_command(host: str, command: str, timeout: float) -> subprocess.CompletedProcess[str]:
    """Runs one command. Only a PowerShell login shell takes one."""
    return subprocess.run(
        ["ssh", "-T", *SSH_OPTIONS, host, command],
        stdin=subprocess.DEVNULL,
        capture_output=True,
        text=True,
        timeout=timeout,
        check=False,
    )


SHELL_PROBE = 'echo "TPDF-SHELL [$BASH_VERSION] [$PSEdition]"\nexit\n'


def shell_named(output: str) -> str | None:
    """`bash` or `powershell` from the probe's answer, or `None` for neither.

    An interactive PowerShell prints the line it was given before it runs it,
    so the answer is the line where neither name is still a variable.
    """
    for bash_version, edition in re.findall(r"TPDF-SHELL \[([^\]]*)\] \[([^\]]*)\]", output):
        if "$" in bash_version or "$" in edition:
            continue
        if bash_version and not edition:
            return "bash"
        if edition and not bash_version:
            return "powershell"
    return None


def run_under_bash(
    host: str, clone: str, sha: str, suite: str, bundle: bytes | None, timeout: float
) -> subprocess.CompletedProcess[str] | str:
    """The result file's text, or the connection that failed."""
    ran = ssh(host, bash(clone, sha, suite, bundle), timeout)
    if ran.returncode != 0:
        return ran
    return ssh(
        host, f"cat {shlex.quote(wsl_path(run_directory(clone)) + '/result.txt')}\n", 120
    ).stdout


def run_under_powershell(
    host: str, clone: str, sha: str, suite: str, bundle: bytes | None, timeout: float
) -> subprocess.CompletedProcess[str] | str:
    """The same run where the login shell is PowerShell: files by `scp`.

    Each command ends in `exit 0`: `powershell -c` exits 1 when its last
    statement failed, which removing a file that is not there does, and the
    verdict is the run's own marker in the result file and never this exit.
    """
    if "'" in clone:
        raise SystemExit("[FAIL] --clone with a single quote in it cannot be quoted for PowerShell")
    run = run_directory(clone)
    made = ssh_command(
        host,
        f"New-Item -ItemType Directory -Force -ErrorAction Stop '{run}' | Out-Null; "
        f"Remove-Item '{run}\\result.txt','{run}\\tree.bundle' -ErrorAction SilentlyContinue; exit 0",
        120,
    )
    if made.returncode != 0:
        return made
    with tempfile.TemporaryDirectory() as scratch:
        files = [Path(scratch) / "run.ps1"]
        files[0].write_text(powershell(clone, sha, suite), encoding="utf-8-sig", newline="\r\n")
        if bundle is not None:
            files.append(Path(scratch) / "tree.bundle")
            files[1].write_bytes(bundle)
        copied = subprocess.run(
            ["scp", "-q", *SSH_OPTIONS, *map(str, files), f"{host}:{run.replace(chr(92), '/')}/"],
            stdin=subprocess.DEVNULL,
            capture_output=True,
            text=True,
            timeout=600,
            check=False,
        )
    if copied.returncode != 0:
        return copied
    ran = ssh_command(
        host,
        f"powershell -NoProfile -ExecutionPolicy Bypass -File '{run}\\run.ps1' "
        f"*> '{run}\\result.txt'; exit 0",
        timeout,
    )
    if ran.returncode != 0:
        return ran
    return ssh_command(host, f"Get-Content '{run}\\result.txt'", 120).stdout


def verdict(output: str) -> int:
    """The remote run's own exit, or 2 when it never said one.

    0, 1 and 2 as the run said them, anything above 2 as 2, except 3: a window
    check that refused because somebody was using the desktop
    (`desktop_quiet.BLOCKED`), which is neither a pass nor a failure.
    """
    found = re.findall(rf"^{MARKER} (\d+)\s*$", output, flags=re.MULTILINE)
    if not found:
        return 2
    code = int(found[-1])
    return code if code == BLOCKED else min(code, 2)


def main() -> int:
    parser = argparse.ArgumentParser(description=(__doc__ or "").split("\n\n")[0])
    parser.add_argument(
        "--host",
        default=os.environ.get("TPDF_WINDOWS_HOST"),
        help="the SSH host; TPDF_WINDOWS_HOST when not given",
    )
    parser.add_argument(
        "--clone",
        default=os.environ.get("TPDF_WINDOWS_CLONE"),
        help="the tpdf clone on that host, as a Windows path; TPDF_WINDOWS_CLONE",
    )
    parser.add_argument("--suite", choices=sorted(SUITES), default="cli")
    parser.add_argument("--rev", help="run this commit, not the working tree")
    parser.add_argument("--timeout", type=float, default=5400.0)
    parser.add_argument(
        "--pictures",
        type=Path,
        help="build the checks binary, run screenshots.py --more there and copy "
        "its pictures into this folder, instead of the tests",
    )
    parser.add_argument(
        "--picture-arg",
        action="append",
        default=[],
        help="passed to screenshots.py, once for each argument",
    )
    parser.add_argument(
        "--window-checks",
        action="store_true",
        help="build the checks binary and run window_checks.py there, instead of the tests",
    )
    parser.add_argument(
        "--only", action="append", default=[], help="passed to window_checks.py, once for each"
    )
    parser.add_argument(
        "--nvda",
        action="store_true",
        help="build the checks binary and run nvda_check.py there, instead of the tests",
    )
    parser.add_argument(
        "--webview-env",
        action="store_true",
        help="build the normal binary and run webview_env_check.py there, instead of the tests",
    )
    parser.add_argument(
        "--installed",
        type=Path,
        metavar="INSTALLER",
        help="send the standard or Store x64 installer and run installed_check.py "
        "on it there, instead of the tests",
    )
    parser.add_argument(
        "--update",
        type=Path,
        metavar="INSTALLER",
        help="send the installer of the release before the published one and run "
        "update_check.py on it there, instead of the tests",
    )
    parser.add_argument(
        "--update-edits",
        type=Path,
        metavar="INSTALLER",
        help="send the installer of a release before the published one and run "
        "update_edit_check.py on it there, instead of the tests",
    )
    parser.add_argument(
        "--check-arg",
        action="append",
        default=[],
        help="passed to the installer check, once for each; letters, digits, "
        "'-', '=' and '.' only (--control edit-after, for example)",
    )
    args = parser.parse_args()
    if any(not re.fullmatch(r"[A-Za-z0-9=.\-]+", arg) for arg in args.check_arg):
        print("[FAIL] --check-arg takes letters, digits, '-', '=' and '.' only")
        return 2
    if args.check_arg and not (args.installed or args.update or args.update_edits):
        print("[FAIL] --check-arg is for --installed, --update and --update-edits")
        return 2
    modes = (
        args.pictures,
        args.window_checks,
        args.nvda,
        args.webview_env,
        args.installed,
        args.update,
        args.update_edits,
    )
    if sum(map(bool, modes)) > 1:
        print(
            "[FAIL] --pictures, --window-checks, --nvda, --webview-env, --installed, --update "
            "and --update-edits are separate runs; ask for one"
        )
        return 2
    installer = args.installed or args.update or args.update_edits
    if installer is not None and not INSTALLER.match(installer.name):
        print(
            f"[FAIL] expected tpdf_<version>_x64-setup.exe or "
            f"tpdf_<version>_store-x64-setup.exe, got {installer.name}"
        )
        return 2
    if installer is not None and not installer.is_file():
        print(f"[FAIL] no {installer}")
        return 2
    if args.only and not args.window_checks:
        print("[FAIL] --only is for --window-checks")
        return 2
    if args.clone and any(ch in args.clone for ch in "'\u2018\u2019\u201a\u201b\r\n"):
        print("[FAIL] the clone path cannot contain a quote or newline")
        return 2
    if not args.host or not args.clone:
        print(
            "[FAIL] name the machine: --host HOST --clone 'C:\\Users\\me\\tpdf', "
            "or TPDF_WINDOWS_HOST and TPDF_WINDOWS_CLONE"
        )
        return 2

    print(f"[INFO] remote run directory: {run_directory(args.clone)}")
    sha, what = tree_to_send(args.rev)
    bundle = bundle_of(sha)
    sent = "already on origin/main" if bundle is None else f"{len(bundle):,} bytes of commits sent"
    job = (
        "pictures"
        if args.pictures
        else "window"
        if args.window_checks
        else "nvda"
        if args.nvda
        else "webviewenv"
        if args.webview_env
        else "installed"
        if args.installed
        else "update"
        if args.update
        else "updateedit"
        if args.update_edits
        else None
    )
    doing = {
        "pictures": "pictures",
        "window": "window checks",
        "nvda": "NVDA check",
        "webviewenv": "inherited WebView2 settings check",
        "installed": f"install check of {installer.name if installer else ''}",
        "update": f"update check from {installer.name if installer else ''}",
        "updateedit": f"update-with-edits check from {installer.name if installer else ''}",
    }.get(job or "", f"suite {args.suite}")
    print(f"[..] {what} ({sha[:9]}, {sent}) on {args.host}: {doing}")
    try:
        asked = ssh(args.host, SHELL_PROBE, 60)
        shell = shell_named(asked.stdout)
        if shell is None:
            print(
                f"[FAIL] {args.host} did not say whether its login shell is bash or PowerShell, "
                f"so nothing was sent: {(asked.stderr or asked.stdout).strip()[-400:]}"
            )
            return 2
        if job and shell != "powershell":
            flag = {
                "pictures": "--pictures",
                "window": "--window-checks",
                "nvda": "--nvda",
                "webviewenv": "--webview-env",
                "installed": "--installed",
                "update": "--update",
                "updateedit": "--update-edits",
            }[job]
            print(
                f"[FAIL] {flag} needs a PowerShell login shell, and {args.host}'s is bash: "
                "the scheduled task that reaches the desktop is started from PowerShell"
            )
            return 2
        if job == "pictures":
            read = run_desktop(
                args.host,
                args.clone,
                sha,
                bundle,
                job,
                pictures_task(args.clone, args.picture_arg),
                args.timeout,
            )
        elif job == "window":
            read = run_desktop(
                args.host,
                args.clone,
                sha,
                bundle,
                job,
                window_checks_task(args.clone, args.only),
                args.timeout,
            )
        elif job == "nvda":
            read = run_desktop(
                args.host, args.clone, sha, bundle, job, nvda_check_task(args.clone), args.timeout
            )
        elif job == "webviewenv":
            read = run_desktop(
                args.host, args.clone, sha, bundle, job, webview_env_task(args.clone), args.timeout
            )
        elif job in ("installed", "update", "updateedit") and installer is not None:
            read = run_desktop(
                args.host,
                args.clone,
                sha,
                bundle,
                job,
                installer_task(args.clone, job, installer.name, args.check_arg),
                args.timeout,
                send=installer,
            )
        else:
            run = run_under_bash if shell == "bash" else run_under_powershell
            read = run(args.host, args.clone, sha, args.suite, bundle, args.timeout)
        if not isinstance(read, str):
            print(
                f"[FAIL] the connection to {args.host} ended with {read.returncode}: "
                f"{(read.stderr or read.stdout).strip()[-400:]}"
            )
            return 2
    except subprocess.TimeoutExpired:
        print(f"[FAIL] no answer from {args.host} within {args.timeout:.0f} s")
        return 2
    output = read.replace("\r", "")
    for line in output.splitlines():
        if not line.startswith(MARKER):
            print(f"     {line}")
    code = verdict(output)
    if args.pictures:
        if code == 2:
            print(
                f"[FAIL] the run on {args.host} did not take the pictures, so none were copied back"
            )
            return 2
        if not copy_pictures(args.host, args.clone, args.pictures):
            print("[FAIL] the pictures could not be copied back")
            return 2
        count = len(list(args.pictures.glob("*.png")))
        print(
            f"[{'OK' if code == 0 else 'FAIL'}] {count} pictures in {args.pictures}; "
            f"screenshots.py exited {code} on {args.host}"
        )
        return code
    if job in ("installed", "update", "updateedit"):
        what = {
            "installed": "installed_check.py",
            "update": "update_check.py",
            "updateedit": "update_edit_check.py",
        }[job]
        if code == 0:
            print(f"[OK] {what} passed on {args.host}")
        elif code == 1:
            print(f"[FAIL] {what} failed on {args.host}")
        else:
            print(f"[FAIL] the {what} run on {args.host} could not start or did not finish")
        return code
    if job == "webviewenv":
        verdicts = {
            0: "[OK] webview_env_check.py passed on",
            1: "[FAIL] webview_env_check.py failed on",
            3: "[BLOCKED] webview_env_check.py was blocked by a desktop in use on",
        }
        print(
            f"{verdicts.get(code, '[FAIL] the inherited-settings run did not finish on')} {args.host}"
        )
        return code
    if job == "nvda":
        verdicts = {
            0: "[OK] NVDA said what tpdf should on",
            1: "[FAIL] NVDA did not say what tpdf should on",
        }
        print(f"{verdicts.get(code, '[FAIL] the NVDA walk did not finish on')} {args.host}")
        return code
    if job == "window":
        if code == 0:
            print(f"[OK] window_checks.py passed on {args.host}")
        elif code == BLOCKED:
            print(
                f"[BLOCKED] window_checks.py failed nothing on {args.host}, but some checks "
                "were refused because somebody was using the desktop; run them again later"
            )
        elif code == 1:
            print(
                f"[FAIL] window_checks.py failed on {args.host}; "
                f"the whole transcript is in {run_directory(args.clone)}\\window.txt there"
            )
        else:
            print(f"[FAIL] the run on {args.host} did not finish, so no window was checked")
        return code
    if code == 0:
        print(f"[OK] the {args.suite} suite passes on {args.host}")
    elif code == 1:
        print(
            f"[FAIL] the {args.suite} suite fails on {args.host}; "
            f"the full output is in {run_directory(args.clone)}\\cargo.txt there"
        )
    else:
        print(f"[FAIL] the run on {args.host} did not finish, so nothing was tested")
    return code


if __name__ == "__main__":
    sys.exit(main())
