"""The scale of the main monitor under Windows, read and changed as the Settings app does.

    with display_scale() as display:
        display.set(150)

`display_scale` puts the scale back on leaving, also after an error. The two requests
(-3 reads, -4 writes) are the ones the Settings app sends through
`DisplayConfigGetDeviceInfo`; Microsoft does not document them. They speak in steps
relative to the monitor's recommended scale, so the recommended step is worked out from
the reply's lower bound, which always stands for 100 %.
"""

from __future__ import annotations

import contextlib
import ctypes
import sys
from collections.abc import Iterator
from typing import Any

STEPS = (100, 125, 150, 175, 200, 225, 250, 300, 350, 400, 450, 500)
QDC_ONLY_ACTIVE_PATHS = 2


class _Luid(ctypes.Structure):
    _fields_ = [("low", ctypes.c_uint32), ("high", ctypes.c_int32)]


class _Source(ctypes.Structure):
    _fields_ = [
        ("adapter", _Luid),
        ("id", ctypes.c_uint32),
        ("mode", ctypes.c_uint32),
        ("status", ctypes.c_uint32),
    ]


class _Path(ctypes.Structure):
    # DISPLAYCONFIG_PATH_INFO: the source, 48 bytes about the target, the flags.
    _fields_ = [("source", _Source), ("target", ctypes.c_byte * 48), ("flags", ctypes.c_uint32)]


class _Header(ctypes.Structure):
    _fields_ = [
        ("type", ctypes.c_int32),
        ("size", ctypes.c_uint32),
        ("adapter", _Luid),
        ("id", ctypes.c_uint32),
    ]


class _Get(ctypes.Structure):
    _fields_ = [
        ("header", _Header),
        ("low", ctypes.c_int32),
        ("now", ctypes.c_int32),
        ("high", ctypes.c_int32),
    ]


class _Set(ctypes.Structure):
    _fields_ = [("header", _Header), ("step", ctypes.c_int32)]


class DisplayScale:
    """The first active monitor's scale in per cent."""

    _user32: Any
    _source: _Source

    def __init__(self) -> None:
        if sys.platform != "win32":
            raise OSError("Windows only")
        self._user32 = ctypes.WinDLL("user32")
        paths, modes = ctypes.c_uint32(), ctypes.c_uint32()
        self._call(
            self._user32.GetDisplayConfigBufferSizes(
                QDC_ONLY_ACTIVE_PATHS, ctypes.byref(paths), ctypes.byref(modes)
            )
        )
        path = (_Path * paths.value)()
        # DISPLAYCONFIG_MODE_INFO is 64 bytes; nothing here reads one.
        mode = (ctypes.c_byte * (64 * modes.value))()
        self._call(
            self._user32.QueryDisplayConfig(
                QDC_ONLY_ACTIVE_PATHS,
                ctypes.byref(paths),
                path,
                ctypes.byref(modes),
                mode,
                None,
            )
        )
        if not paths.value:
            raise OSError("no active monitor")
        self._source = path[0].source

    @staticmethod
    def _call(status: int) -> None:
        if status:
            raise OSError(f"display configuration call failed with status {status}")

    def _header(self, kind: int, size: int) -> _Header:
        return _Header(kind, size, self._source.adapter, self._source.id)

    def _read(self) -> _Get:
        reply = _Get(header=self._header(-3, ctypes.sizeof(_Get)))
        self._call(self._user32.DisplayConfigGetDeviceInfo(ctypes.byref(reply)))
        return reply

    def get(self) -> int:
        reply = self._read()
        return STEPS[reply.now - reply.low]

    def available(self) -> tuple[int, ...]:
        reply = self._read()
        return STEPS[: reply.high - reply.low + 1]

    def set(self, percent: int) -> None:
        if percent not in self.available():
            raise OSError(f"the monitor offers {self.available()}, not {percent}")
        request = _Set(
            header=self._header(-4, ctypes.sizeof(_Set)),
            step=STEPS.index(percent) + self._read().low,
        )
        self._call(self._user32.DisplayConfigSetDeviceInfo(ctypes.byref(request)))
        if self.get() != percent:
            raise OSError(f"asked for {percent}, the monitor is at {self.get()}")


@contextlib.contextmanager
def display_scale() -> Iterator[DisplayScale]:
    """The main monitor's scale, put back as it was on leaving."""
    display = DisplayScale()
    before = display.get()
    try:
        yield display
    finally:
        if display.get() != before:
            display.set(before)
