#!/usr/bin/env python3
"""Changes the display scale of Windows under an open document and compares the pixels.

    uv run --with playwright scripts/scale_check.py <checks-binary> testdata/text-heavy.pdf \\
        --change-display-scale

IT CHANGES THE SCALE OF THE MAIN MONITOR, as the Settings app does, and puts it back at
the end, also after an error. Every open window is resized while it runs, about a minute,
so run it on a machine nobody is working at; without `--change-display-scale` it refuses.

WHY IT EXISTS. The page used to keep the scale factor it was opened at, so a window moved
from a 100 % monitor to a 200 % one showed the page drawn at half the pixels and stretched,
beside a sharp toolbar.

WHAT IT HOLDS. tpdf opens the PDF, a word is searched for so that the overlay has matches
to paint, and the scale is taken up and down through 100, 125, 150 and 200 % (or 175 %, on
a monitor that offers no more). At each step the page and the overlay must have the pixels
of a tpdf that was *started* at that scale and never had to follow a change. Pixels rather
than sizes: a page stretched to the right size is the defect. Further down the document,
the page shown must be the same one after each change. The controls: the pictures of two
scales differ, the page picture holds ink and the overlay picture holds matches.

NOT OVER THE DEBUGGING PORT. `Emulation.setDeviceMetricsOverride` changes
`devicePixelRatio` too, but WebView2 159 then often sends the page no event at all, which
no real change did (`docs/TRAPS.md`, *An emulated scale factor changes the ratio and tells
the page nothing*). The port is used here only to read the canvases and to type into the
page, so the window needs no focus. Playwright only connects and needs no browser.

It needs a checks build, as `tabs_check.py` does: a normal build removes the variable that
opens the port. No other tpdf of that build may run.
"""

from __future__ import annotations

import argparse
import contextlib
import ctypes
import os
import re
import socket
import subprocess
import sys
import tempfile
import time
from collections.abc import Iterator
from pathlib import Path
from typing import Any

from win_display_scale import display_scale

#: The window's inside in device pixels, the same at every scale, so that a followed
#: change and a fresh start lay the page out in the same space.
CLIENT = (1200, 850)

#: The two canvases of the viewer: device size, size on screen, a digest of the pixels,
#: how many pixels are dark and how many are painted at all.
READ = """async () => {
  const out = [];
  for (const canvas of document.querySelectorAll('.surface canvas')) {
    const box = canvas.getBoundingClientRect();
    if (!box.width || !box.height) continue;
    const data = canvas.getContext('2d').getImageData(0, 0, canvas.width, canvas.height).data;
    const hash = new Uint8Array(await crypto.subtle.digest('SHA-256', data));
    let dark = 0, painted = 0;
    for (let at = 0; at < data.length; at += 4) {
      if (data[at + 3] === 0) continue;
      painted++;
      if (data[at] < 128) dark++;
    }
    out.push({
      size: [canvas.width, canvas.height], css: [box.width, box.height],
      digest: [...hash].map((b) => b.toString(16).padStart(2, '0')).join(''), dark, painted,
    });
  }
  return { ratio: devicePixelRatio, canvases: out, text: Array.from(document.querySelectorAll('button'), b => b.textContent).join(' ') };
}"""

failures = 0


def check(label: str, condition: object, detail: object = "") -> None:
    """Print one result, with what was found."""
    global failures
    if not condition:
        failures += 1
    print(f"[{'OK' if condition else 'FAIL'}] {label}{f'  {detail}' if detail else ''}", flush=True)


def free_port() -> int:
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        return probe.getsockname()[1]


def window_of(pid: int) -> int:
    """The document window of `pid`: its largest, as helper windows are visible too."""
    assert sys.platform == "win32"
    user32 = ctypes.WinDLL("user32")
    found: list[tuple[int, int]] = []

    @ctypes.WINFUNCTYPE(ctypes.c_bool, ctypes.c_void_p, ctypes.c_void_p)
    def look(handle: int, _: int) -> bool:
        owner, box = ctypes.c_uint32(), (ctypes.c_long * 4)()
        user32.GetWindowThreadProcessId(ctypes.c_void_p(handle), ctypes.byref(owner))
        if owner.value == pid and user32.IsWindowVisible(ctypes.c_void_p(handle)):
            user32.GetClientRect(ctypes.c_void_p(handle), box)
            found.append((box[2] * box[3], handle))
        return True

    user32.EnumWindows(look, None)
    if not found:
        raise SystemExit("[FAIL] tpdf has no visible window")
    return max(found)[1]


def fit(window: int) -> None:
    """Gives the window's inside the size `CLIENT`, without taking the focus."""
    assert sys.platform == "win32"
    user32, handle = ctypes.WinDLL("user32"), ctypes.c_void_p(window)
    outer, inner = (ctypes.c_long * 4)(), (ctypes.c_long * 4)()
    # Windows can update the non-client area after a DPI change. Recompute
    # the frame from the new measurements until the client size holds.
    for _ in range(12):
        if not user32.GetWindowRect(handle, outer) or not user32.GetClientRect(handle, inner):
            raise SystemExit("[FAIL] cannot measure the checks window")
        width = CLIENT[0] + outer[2] - outer[0] - inner[2]
        height = CLIENT[1] + outer[3] - outer[1] - inner[3]
        # SWP_NOZORDER | SWP_NOACTIVATE
        if not user32.SetWindowPos(handle, None, 0, 0, width, height, 0x0004 | 0x0010):
            raise SystemExit("[FAIL] cannot position the checks window")
        time.sleep(0.1)
        if user32.GetClientRect(handle, inner) and (inner[2], inner[3]) == CLIENT:
            return
    raise SystemExit(f"[FAIL] the window's inside is {inner[2]} x {inner[3]}, not {CLIENT}")


class App:
    """A tpdf with one document open, read and typed into over the debugging port."""

    def __init__(self, page: Any, pid: int) -> None:
        self.page = page
        self.window = window_of(pid)

    def scroll(self, pixels: int) -> None:
        self.page.mouse.move(300, 300)
        self.page.mouse.wheel(0, pixels)
        time.sleep(0.3)

    def settled(self, percent: int, wait: float = 20.0) -> dict[str, Any]:
        """What the page shows once three readings 0.3 s apart agree at `percent`."""
        fit(self.window)
        deadline = time.monotonic() + wait
        same, last = 0, None
        while time.monotonic() < deadline:
            now = self.page.evaluate(READ)
            ready = len(now["canvases"]) == 2 and abs(now["ratio"] * 100 - percent) < 0.1
            ready = ready and page_shown(now) != "no page number"
            same = same + 1 if ready and now == last else 0
            last = now
            if same >= 2:
                return now
            time.sleep(0.3)
        raise SystemExit(f"[FAIL] the page did not settle at {percent} %")

    def at_the_top(self, percent: int) -> list[dict[str, Any]]:
        """The canvases with the document scrolled to its start.

        A window that changed its size in CSS pixels keeps the middle of the page where
        it was, not the top, and both a followed change and a fresh start resize it.
        """
        self.settled(percent)
        self.scroll(-100_000)
        return self.settled(percent)["canvases"]


def differences(now: dict[str, Any], wanted: dict[str, Any]) -> str:
    return ", ".join(
        f"{key} {now[key]} not {wanted[key]}" for key in now if now[key] != wanted[key]
    )


def connect(play: Any, port: int, process: subprocess.Popen[bytes]) -> Any:
    """The application's page, once it exists: the port answers before it does."""
    from playwright.sync_api import Error  # pyright: ignore[reportMissingImports]

    deadline = time.monotonic() + 30
    problem: object = "no page"
    while process.poll() is None and time.monotonic() < deadline:
        try:
            browser = play.chromium.connect_over_cdp(f"http://127.0.0.1:{port}")
            pages = browser.contexts[0].pages if browser.contexts else []
            # The port also shows the empty page WebView2 starts on.
            if pages and "tauri.localhost" in pages[0].url:
                pages[0].wait_for_load_state("load")
                return pages[0]
            browser.close()
        except Error as refused:
            problem = refused
        time.sleep(0.3)
    raise SystemExit(f"[FAIL] tpdf's page was not reached over the port: {problem}")


@contextlib.contextmanager
def running(play: Any, binary: Path, pdf: Path, percent: int, word: str) -> Iterator[App]:
    """tpdf with `pdf` open at the scale the monitor has now, and `word` searched for."""
    port = free_port()
    with tempfile.TemporaryDirectory(prefix="tpdf-scale-", ignore_cleanup_errors=True) as room:
        env = dict(
            os.environ,
            TPDF_SESSION_FILE=str(Path(room) / "session.json"),
            WEBVIEW2_USER_DATA_FOLDER=str(Path(room) / "webview"),
            WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=(
                # Reading a canvas back moves it from the GPU to software drawing, which
                # smooths edges differently; one way of drawing for every picture.
                f"--remote-debugging-port={port} --disable-accelerated-2d-canvas"
                " --disable-background-timer-throttling --disable-renderer-backgrounding"
                " --disable-backgrounding-occluded-windows"
            ),
        )
        process = subprocess.Popen(
            [str(binary), str(pdf)],
            env=env,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        try:
            page = connect(play, port, process)
            app = App(page, process.pid)
            app.settled(percent)
            page.keyboard.press("Control+f")
            page.keyboard.type(word)
            # Settled includes the count of matches, so every page has been searched.
            time.sleep(0.5)
            app.settled(percent)
            yield app
        finally:
            subprocess.run(
                ["taskkill", "/PID", str(process.pid), "/T", "/F"],
                capture_output=True,
                timeout=10,
                check=False,
            )
            process.wait(timeout=10)


def page_shown(seen: dict[str, Any]) -> str:
    """The toolbar's page number, such as `12 / 775`."""
    found = re.search(r"\d+ / \d+", seen["text"])
    return found.group() if found else "no page number"


def main() -> int:
    parser = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    parser.add_argument("binary", type=Path)
    parser.add_argument("pdf", type=Path)
    parser.add_argument("--word", default="tombstone", help="a word on the first page")
    parser.add_argument("--change-display-scale", action="store_true", required=True)
    args = parser.parse_args()
    if sys.platform != "win32":
        print("[BLOCKED] Windows only")
        return 2
    from playwright.sync_api import sync_playwright  # pyright: ignore[reportMissingImports]

    binary, pdf = args.binary.resolve(strict=True), args.pdf.resolve(strict=True)
    # Window sizes in device pixels, whatever the scale: per monitor aware, version 2.
    ctypes.WinDLL("user32").SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
    with display_scale() as display, sync_playwright() as play:
        offered = display.available()
        top = 200 if 200 in offered else 175
        scales = (100, 125, 150, top)
        if not set(scales) <= set(offered):
            print(f"[BLOCKED] the monitor offers only {offered}")
            return 2

        fresh = {}
        for percent in scales:
            display.set(percent)
            with running(play, binary, pdf, percent, args.word) as app:
                fresh[percent] = app.at_the_top(percent)
        check(
            "control: each scale draws the page differently",
            len({sheet["digest"] for sheet, _ in fresh.values()}) == len(scales),
        )
        check(
            "control: the page has ink and the overlay has matches",
            all(sheet["dark"] > 1000 and over["painted"] > 100 for sheet, over in fresh.values()),
            {percent: (one[0]["dark"], one[1]["painted"]) for percent, one in fresh.items()},
        )

        display.set(100)
        with running(play, binary, pdf, 100, args.word) as app:
            for percent in (100, 125, 150, top, 150, 125, 100, top, 100):
                display.set(percent)
                sheet, over = app.at_the_top(percent)
                wanted = [round(side * percent / 100) for side in sheet["css"]]
                check(
                    f"at {percent} % the page has the screen's pixels",
                    all(abs(a - b) <= 1 for a, b in zip(sheet["size"], wanted, strict=True)),
                    f"{sheet['size']} for {sheet['css']}",
                )
                check(
                    f"at {percent} % the page is drawn as by a tpdf started there",
                    sheet == fresh[percent][0],
                    differences(sheet, fresh[percent][0]),
                )
                check(
                    f"at {percent} % the matches are painted as by a tpdf started there",
                    over == fresh[percent][1],
                    differences(over, fresh[percent][1]),
                )

            app.scroll(9000)
            scrolled = app.settled(100)
            before = page_shown(scrolled)
            check("control: the document was scrolled", not before.startswith("1 /"), before)
            for percent in (top, 125, 100):
                display.set(percent)
                seen = app.settled(percent)
                now = page_shown(seen)
                check(f"scrolled down, at {percent} % the same page is shown", now == before, now)
                if percent == 100:
                    # The page number alone can hide a shift of several lines.
                    check(
                        "back at 100 % the same part of the page is visible",
                        seen["canvases"][0]["digest"] == scrolled["canvases"][0]["digest"],
                        differences(seen["canvases"][0], scrolled["canvases"][0]),
                    )
    print(f"[{'FAIL' if failures else 'PASS'}] {failures} failed")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
