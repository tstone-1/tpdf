#!/usr/bin/env python3
"""Fills `src-tauri/fuzz/corpus/<target>/` from `testdata/`.

**The seeds are generated, never committed**, and that is the same rule the
fixtures follow: `testdata/*.pdf` is gitignored and written by
`scripts/ci_fixtures.py`, so a committed corpus derived from it would be a
second copy of generated content -- one that goes stale silently, because
nothing compares the two. `fuzz/corpus/` is gitignored for the same reason,
with the addition that libFuzzer *writes* into it: every input reaching new
coverage is saved there, so a tracked corpus would grow by thousands of
unreviewable files per run.

A coverage-guided fuzzer will eventually reach a PDF header on its own. It will
not do so within an hour: `%PDF-`, a cross-reference table and a page tree are
several hundred bytes of exact structure before any of the code under test runs
at all. Seeding is what makes the difference between fuzzing `lopdf`'s "is this
a PDF" check and fuzzing the walkers behind it.

Usage:
    src-tauri/fuzz/seed.py             # fill every target's corpus
    src-tauri/fuzz/seed.py --target ber_definite
    src-tauri/fuzz/seed.py --list      # what would be written, and from what

It is idempotent and additive: an existing corpus directory is added to, never
cleared, because the fuzzer's own accumulated inputs are worth more than the
seeds and a script that tidied them away would throw that out on every run.
"""

from __future__ import annotations

import argparse
import base64
import binascii
import re
import sys
import zlib
from pathlib import Path

FUZZ = Path(__file__).resolve().parent
ROOT = FUZZ.parent.parent
TESTDATA = ROOT / "testdata"
CORPUS = FUZZ / "corpus"

# A signature's `/Contents`, as every fixture here writes it: a hex string in
# the signature dictionary. Read out of the raw bytes rather than through a PDF
# library on purpose -- the seeds for a BER walk should be what the file holds,
# including the writer's zero padding, which is precisely the half
# `ber::to_definite_length` exists to get right.
CONTENTS = re.compile(rb"/Contents\s*<([0-9A-Fa-f\s]+)>")

# Largest seed worth writing.
#
# libFuzzer executes every corpus file whatever `-max_len` says -- that bound is
# on inputs it *generates* -- so a 337 MB scanned document really is executed,
# once, and really does contribute coverage. It also has to be held in memory
# for the run and read at every start, and `testdata/` has three fixtures past
# 300 MB. Keeping them cost 4.4 GB across nine corpora and put a third of a
# gigabyte into every target's resident set before the first mutation.
#
# It is also what stops three targets running out of memory, which is how the
# cap came to exist. Measured over the whole grown corpus, one input at a time:
# `incr-scan-40p.pdf` costs `links_scan` **1,019 MB** resident and
# `incr-scan-20p.pdf` **537 MB**, against **188 MB** for the heaviest of the
# other 3,243 entries. Process RSS is a high-water mark, so a run that meets
# those two looks exactly like a slow leak -- and libFuzzer without a sanitizer
# cannot say otherwise, since it blames whichever input was current when its
# sampler fired. One such report named `da39a3ee...`, the SHA-1 of the empty
# string.
#
# The trade is stated rather than hidden: what is lost is one execution of one
# very large document per target. What these walkers are fuzzed for is
# structural -- a cyclic page tree, a font dictionary that lies, a destination
# naming a page that is not there -- and none of that needs size.
MAX_SEED_BYTES = 8 * 1024 * 1024

# Text strings in the encodings a PDF may use for one, as `decode_text_string`
# reads them. Hand-written rather than extracted, because what stresses that
# function is the encoding boundary -- a truncated surrogate pair, a lone
# byte-order mark, a byte with no PDFDocEncoding meaning -- and no fixture in
# `testdata/` contains a broken one by construction.
TEXT_STRINGS = {
    "utf16-plain": b"\xfe\xff\x00H\x00e\x00l\x00l\x00o",
    "utf16-astral": b"\xfe\xff\xd8=\xde\x00",
    "utf16-lone-high-surrogate": b"\xfe\xff\xd8=",
    "utf16-odd-length": b"\xfe\xff\x00H\x00",
    "utf16-bom-only": b"\xfe\xff",
    "utf8-bom": b"\xef\xbb\xbfStra\xc3\x9fe",
    "pdfdoc": b"Stra\xe1e \x18 fi",
    "pdfdoc-controls": b"a\x00b\x07c\x1fd",
    "empty": b"",
}


def signature_blobs() -> list[tuple[str, bytes]]:
    """Every `/Contents` blob in `testdata/`, named after the file it came from."""
    found: list[tuple[str, bytes]] = []
    for pdf in sorted(TESTDATA.glob("*.pdf")):
        raw = pdf.read_bytes()
        for index, match in enumerate(CONTENTS.finditer(raw)):
            hexed = re.sub(rb"\s+", b"", match.group(1))
            if len(hexed) % 2:
                # A hex string with an odd digit count is legal PDF -- the last
                # digit is padded with a zero -- and the same rule applies here.
                hexed += b"0"
            try:
                found.append((f"{pdf.stem}-{index}", binascii.unhexlify(hexed)))
            except binascii.Error:
                continue
    return found


def metadata_bomb(payload: int) -> bytes:
    """A PDF whose catalog `/Metadata` declares `payload` bytes of nothing.

    Synthetic for the reason [`TEXT_STRINGS`] is: no fixture in `testdata/`
    puts a compression bomb behind the *catalog's* metadata, and that is the
    one place `docinfo::read_xmp` decompresses without a limit.
    `hostile-bomb.pdf` has the same shape behind an image XObject, which
    `docinfo` never looks at, so a corpus seeded only from `testdata/` cannot
    reach this at all.

    It is not expected to crash anything. What it does is make the allocation
    proportional to a number the file states, from a file of a couple of
    kilobytes -- so it belongs in the corpus as a shape to mutate from rather
    than as a regression case.
    """
    blob = zlib.compress(zlib.compress(b"\x00" * payload, 9), 9)
    objects = {
        1: b"<< /Type /Catalog /Pages 2 0 R /Metadata 4 0 R >>",
        2: b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        3: b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
        4: b"<< /Type /Metadata /Subtype /XML /Filter [/FlateDecode /FlateDecode] "
        b"/Length " + str(len(blob)).encode() + b" >>\nstream\n" + blob + b"\nendstream",
    }
    return pdf_objects(objects)


def pdf_objects(objects: dict[int, bytes]) -> bytes:
    """Serialize contiguous synthetic objects with exact cross-reference offsets."""
    out = bytearray(b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n")
    offsets: dict[int, int] = {}
    for number in sorted(objects):
        offsets[number] = len(out)
        out += str(number).encode() + b" 0 obj\n" + objects[number] + b"\nendobj\n"
    start = len(out)
    out += b"xref\n0 " + str(len(objects) + 1).encode() + b"\n0000000000 65535 f \n"
    for number in sorted(objects):
        out += f"{offsets[number]:010d} 00000 n \n".encode()
    out += (
        b"trailer\n<< /Size " + str(len(objects) + 1).encode() + b" /Root 1 0 R >>\n"
        b"startxref\n" + str(start).encode() + b"\n%%EOF\n"
    )
    return bytes(out)


def documents() -> list[tuple[str, bytes]]:
    """Every generated fixture, plus anything under the private corpus.

    `testdata/private/` is where real customer documents live when there are
    any. It is gitignored, usually absent, and worth far more than the
    synthetic fixtures when it is not -- a generated PDF is written by one
    writer and exercises the shapes that writer produces.
    """
    found = [(pdf.stem, pdf.read_bytes()) for pdf in sorted(TESTDATA.glob("*.pdf"))]
    private = TESTDATA / "private"
    if private.is_dir():
        found += [
            (f"private-{pdf.stem}", pdf.read_bytes()) for pdf in sorted(private.rglob("*.pdf"))
        ]
    return found


def planned(document: bytes) -> bytes:
    """A document wrapped in the layout `save_rewrite_update` reads.

    Four bytes of length, the document, then the bytes the plan is built from.
    The tail is a short fixed pattern rather than zeros: `arbitrary` reads
    collection lengths from the *end* of the buffer, so an all-zero tail makes
    every list empty and every seed the identity plan -- which is one input, not
    a corpus.
    """
    tail = bytes(range(1, 33))
    return len(document).to_bytes(4, "little") + document + tail


def editable_text(
    multiline: bool = False,
    encoding: str = "plain",
    latin1: bool = False,
    empty: bool = False,
    saved_state: bool = False,
    translated: bool = False,
    scaled: bool = False,
    defaults: bool = False,
    kerning: bool = False,
    rectangles: bool = False,
    strokes: bool = False,
    default_encoding: bool = False,
    spacing: float = 0.0,
    word_spacing: float = 0.0,
    image: bool = False,
    curves: bool = False,
    print_state: bool = False,
    stroke_styles: bool = False,
    rotation: int = 0,
    continued: bool = False,
    inline: bool = False,
    jpeg: str | None = None,
    leading: bool = False,
) -> bytes:
    """A supported seed reaches the text writer instead of only refusal paths."""
    content = b"BT /F1 12 Tf 40 180 Td (ACME SYNTHETIC TEXT) Tj ET"
    if inline:
        content = b"BT /F1 12 Tf 40 180 Td (ACME SYNTHETIC TEXT) Tj /Span << /ActualText <FEFF0009> >> BDC ( ) Tj EMC (SECOND) Tj ET"
    if continued:
        content = b"BT /F1 12 Tf 30 TL 40 180 Td (ACME SYNTHETIC TEXT) Tj [( SECOND) -125] TJ ( THIRD) Tj T* (NEXT LINE) Tj ET"
    if leading:
        content = b"BT /F1 12 Tf 13 TL 20 220 Td 20 -40 TD (ACME SYNTHETIC TEXT) Tj ( SECOND) Tj 0 -40 TD (NEXT LINE) Tj T* (FINAL LINE) Tj ET"
    if rotation:
        matrix = {90: b"0 1 -1 0 140 40", 180: b"-1 0 0 -1 240 160", 270: b"0 -1 1 0 100 200"}[
            rotation
        ]
        content = (
            b"BT /F1 12 Tf 20 TL " + matrix + b" Tm (ACME SYNTHETIC TEXT) Tj T* (SECOND LINE) Tj ET"
        )
    if kerning:
        content = b"BT /F1 12 Tf 40 180 Td [(ACME) 20 ( SYNTHETIC) -10 ( TEXT)] TJ ET"
    if multiline:
        content = b"1 0 0 1 0 0 cm BT /F1 12 Tf 40 TL ET BT 1 0 0 1 40 180 Tm (ACME SYNTHETIC TEXT) Tj T* (SECOND LINE) Tj T* ET"
    if latin1:
        content = content.replace(b"ACME SYNTHETIC TEXT", b"ACME \xc4\xd6\xdc \xdf")
    if empty:
        content = content.replace(b"ACME SYNTHETIC TEXT", b"")
    if saved_state:
        content = b"BT /F1 12 Tf 40 TL ET q BT /F1 8 Tf 10 TL ET Q " + content
        content += b" BT 40 140 Td (SECOND LINE) Tj T* (THIRD LINE) Tj ET"
    if translated:
        content = b"q 1 0 0 1 30 200 cm q 1 0 0 1 10 -20 cm " + content + b" Q Q"
    if scaled:
        content = b"q 1.25 0 0 .75 0 0 cm q 1 0 0 1 -8 60 cm " + content + b" Q Q"
    if defaults:
        content = b"0 Tc 0 Tw 100 Tz 0 Ts 0 Tr " + content
    if rectangles:
        content = b"n q .8 g 35 175 220 20 re f Q " + content
        content += b" q 2 w .2 .3 .4 RG 20 30 200 25 re S 20 70 200 25 re B* Q"
    if strokes:
        content = b"q 2 w .2 .3 .4 RG 30 160 m 260 160 l S Q " + content
        content += b" 30 30 m 80 50 l 130 30 l h S 30 75 m 80 95 l 130 75 l S"
    if stroke_styles:
        content = b"1 J 1 j 4 M [0 2.972] 0 d " + content
        content += (
            b" q 2 J 2 j [3 2 1] 2.5 d 30 30 m 80 100 l 130 30 l S Q 30 120 m 260 120 l S [] 0 d"
        )
    if curves:
        content += b" q .2 .3 .4 rg 30 30 m 40 60 60 60 70 30 c 80 10 90 30 v 100 50 110 30 y h 120 30 m 140 30 l 130 50 l f Q"
    if default_encoding:
        content = content.replace(b"ACME SYNTHETIC TEXT", b"ACME \xa9 \xc1 \xa3 \xfb")
    if word_spacing:
        content = b"q " + str(word_spacing).encode() + b" Tw " + content + b" Q"
    if spacing:
        content = b"q " + str(spacing).encode() + b" Tc " + content + b" Q"
    if image or jpeg:
        content = b"/Perceptual ri q 40 0 0 20 40 40 cm /Im Do Q " + content
    if print_state:
        content = b"q /Print gs " + content + b" Q"
    filters = b""
    if encoding != "plain":
        assert encoding in ("ascii85", "ascii85-flate")
        if encoding == "ascii85-flate":
            content = zlib.compress(content)
        content = base64.a85encode(content) + b"~>"
        filters = (
            b" /Filter [/ASCII85Decode"
            + (b" /FlateDecode" if encoding == "ascii85-flate" else b"")
            + b"]"
        )
    objects = {
        1: b"<< /Type /Catalog /Pages 2 0 R >>",
        2: b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        3: b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 240] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>",
        4: b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica"
        + (b"" if default_encoding else b" /Encoding /WinAnsiEncoding")
        + b" >>",
        5: b"<< /Length "
        + str(len(content)).encode()
        + filters
        + b" >>\nstream\n"
        + content
        + b"\nendstream",
    }
    if image or jpeg:
        objects[3] = objects[3].replace(b"/Resources <<", b"/Resources << /XObject << /Im 6 0 R >>")
        data = zlib.compress(bytes(range(48)))
        objects[6] = (
            b"<< /Subtype /Image /Width 4 /Height 4 /BitsPerComponent 8 /ColorSpace /DeviceRGB /Filter /FlateDecode /Length "
            + str(len(data)).encode()
            + b" >>\nstream\n"
            + data
            + b"\nendstream"
        )
        if jpeg:
            data = (ROOT / f"src-tauri/src/textedit/images/synthetic-{jpeg}.jpg").read_bytes()
            space = b"DeviceGray" if jpeg == "gray" else b"DeviceRGB"
            objects[6] = (
                b"<< /Subtype /Image /Width 8 /Height 8 /BitsPerComponent 8 /ColorSpace /"
                + space
                + b" /Filter /DCTDecode /Length "
                + str(len(data)).encode()
                + b" >>\nstream\n"
                + data
                + b"\nendstream"
            )
    if print_state:
        objects[3] = objects[3].replace(
            b"/Resources <<",
            b"/Resources << /ExtGState << /Print << /Type /ExtGState /BM /Normal /CA 1 /ca 1 /OP true /op false /OPM 1 /SA true /SMask /None /AIS false >> >>",
        )
    return pdf_objects(objects)


def editable_embedded(
    mac_roman: bool = False, cff: str | None = None, cff_mapping: bool = False
) -> bytes:
    """A built-in font seed: no fontTools install or generated corpus required."""
    font = (ROOT / "src-tauri/src/textedit/synthetic.ttf").read_bytes()
    if cff:
        font = (ROOT / "src-tauri/src/textedit/fonts/cff/fixtures" / f"{cff}.cff").read_bytes()
    if mac_roman:
        font = bytearray(font)
        font[:4] = b"true"
        for start in range(12, 12 + int.from_bytes(font[4:6], "big") * 16, 16):
            if font[start : start + 4] == b"OS/2":
                font[start : start + 4] = b"NONE"
            if font[start : start + 4] == b"cmap":
                offset = int.from_bytes(font[start + 8 : start + 12], "big")
                font[offset + 4 : offset + 8] = b"\x00\x01\x00\x00"
        font = bytes(font)
    content = b"BT /F1 12 Tf 40 180 Td (AB) Tj ET"
    if cff == "unicode":
        content = b"1 Tw BT /F1 12 Tf 40 180 Td <1a1b4142> Tj ET"
    if cff == "ligatures":
        content = b"q /DeviceRGB CS .2 .4 .6 SCN 10 30 15 -20 re 35 10 -10 20 re B Q 1 Tc 1 Tw BT /F1 12 Tf 40 180 Td <1c1d1e1f4142> Tj ET"
    objects = {
        1: b"<< /Type /Catalog /Pages 2 0 R >>",
        2: b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        3: b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 240] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>",
        4: b"<< /Type /Font /Subtype /TrueType /BaseFont /TPDFSynthetic /Encoding /WinAnsiEncoding /FirstChar 32 /LastChar 89 /Widths ["
        + b"600 " * 58
        + b"] /FontDescriptor 6 0 R >>",
        5: b"<< /Length "
        + str(len(content)).encode()
        + b" >>\nstream\n"
        + content
        + b"\nendstream",
        6: b"<< /Type /FontDescriptor /FontName /TPDFSynthetic /Flags 32 /FontBBox [0 0 400 700] /ItalicAngle 0 /Ascent 800 /Descent -200 /CapHeight 700 /StemV 100 /FontFile2 7 0 R >>",
        7: b"<< /Length " + str(len(font)).encode() + b" >>\nstream\n" + font + b"\nendstream",
    }

    if cff:
        objects[4] = (
            objects[4]
            .replace(b"/TrueType", b"/Type1")
            .replace(b"/LastChar 89", b"/LastChar 126")
            .replace(b"600 " * 58, b"600 " * 95)
        )
        objects[6] = objects[6].replace(b"/FontFile2", b"/FontFile3")
        objects[7] = objects[7].replace(b"<< /Length", b"<< /Subtype /Type1C /Length", 1)
    if cff_mapping:
        assert cff
        objects[4] = objects[4].replace(
            b"/Encoding /WinAnsiEncoding",
            b"/Encoding << /BaseEncoding /WinAnsiEncoding /Differences [65 /B /A] >> /ToUnicode 8 0 R",
        )
        mapping = b"/CIDInit /ProcSet findresource begin 12 dict begin begincmap /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def /CMapName /Adobe-Identity-UCS def /CMapType 2 def 1 begincodespacerange <00> <FF> endcodespacerange 2 beginbfchar <41> <0042> <42> <0041> endbfchar endcmap CMapName currentdict /CMap defineresource pop end end"
        if cff == "unicode":
            objects[4] = (
                objects[4]
                .replace(b"/FirstChar 32 /LastChar 126", b"/FirstChar 26 /LastChar 163")
                .replace(b"600 " * 95, b"600 " * 138)
                .replace(b"[65 /B /A]", b"[26 /minus /uni00A0]")
            )
            mapping = mapping.replace(
                b"2 beginbfchar <41> <0042> <42> <0041>",
                b"4 beginbfchar <1a> <2212> <1b> <00a0> <41> <0041> <42> <0042>",
            )
        if cff == "ligatures":
            objects[4] = (
                objects[4]
                .replace(b"/FirstChar 32 /LastChar 126", b"/FirstChar 28 /LastChar 126")
                .replace(b"600 " * 95, b"600 " * 99)
                .replace(b"[65 /B /A]", b"[28 /f_l /f_f /f_i /f_f_i]")
            )
            mapping = mapping.replace(b"<00> <FF>", b"<0000> <FFFF>").replace(
                b"2 beginbfchar <41> <0042> <42> <0041>",
                b"6 beginbfchar <1c> <0066006c> <1d> <00660066> <1e> <00660069> <1f> <006600660069> <41> <0041> <42> <0042>",
            )
        objects[8] = (
            b"<< /Length "
            + str(len(mapping)).encode()
            + b" >>\nstream\n"
            + mapping
            + b"\nendstream"
        )
    if mac_roman:
        objects[3] = objects[3].replace(
            b"/Resources <<", b"/Resources << /ColorSpace << /C [/ICCBased 8 0 R] >>"
        )
        objects[4] = objects[4].replace(b"WinAnsiEncoding", b"MacRomanEncoding")
        content = b"/DeviceRGB cs q /C cs 0 sc Q 1 0 0 sc " + content
        objects[5] = (
            b"<< /Length "
            + str(len(content)).encode()
            + b" >>\nstream\n"
            + content
            + b"\nendstream"
        )
        profile = bytearray(132)
        profile[:4] = len(profile).to_bytes(4, "big")
        profile[16:20] = b"GRAY"
        profile[36:40] = b"acsp"
        # Header-only envelope for structural fuzzing, not a rendered ICC profile.
        objects[8] = b"<< /N 1 /Length 132 >>\nstream\n" + bytes(profile) + b"\nendstream"
    return pdf_objects(objects)


def editable_composite(
    reflected: bool = False,
    tight_clip: bool = False,
    browser_state: bool = False,
    latin1: bool = False,
    ligatures: bool = False,
    reversed_clip: bool = False,
) -> bytes:
    """Identity-H glyph IDs 2/3 are A/B in the original geometric test font."""
    font = (ROOT / "src-tauri/src/textedit/synthetic.ttf").read_bytes()
    content = b"BT /F1 12 Tf 40 180 Td <00020003> Tj ET"
    if tight_clip:
        content = b".25 0 0 -.25 0 240 cm q 0 200 1200 760 re W* n 4 0 0 4 0 0 cm BT /F1 12 Tf 1 0 0 -1 40 60 Tm <00020003> Tj ET Q"
    elif reflected:
        content = b".25 0 0 -.25 0 240 cm q 0 0 1200 960 re W* n 4 0 0 4 0 0 cm BT /F1 12 Tf 1 0 0 -1 40 60 Tm <00020003> Tj ET Q"
    if reversed_clip:
        content = b"0 240 300 -240 re W n " + content
    if browser_state:
        content = (
            b"% retain decimal tokens\n.99999999 0 0 .99999999 0 0 cm 0 0 0 RG /G3 gs " + content
        )
    graphics = b" /ExtGState << /G3 << /ca 1 /BM /Normal >> >>" if browser_state else b""
    cmap = (
        b"/CIDInit /ProcSet findresource begin 12 dict begin begincmap "
        b"/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def "
        b"/CMapName /Adobe-Identity-UCS def /CMapType 2 def "
        b"1 begincodespacerange <0000> <FFFF> endcodespacerange "
        b"1 beginbfrange <0002> <0003> <0041> endbfrange "
        b"endcmap CMapName currentdict /CMap defineresource pop end end"
    )
    if ligatures:
        cmap = cmap.replace(
            b"1 beginbfrange <0002> <0003> <0041> endbfrange",
            b"2 beginbfchar <0002> <006600660069> <0003> <0066> endbfchar",
        )
    if latin1:
        # Existing synthetic glyphs, with two distinct Latin-1 text mappings.
        cmap = cmap.replace(b"<0041>", b"<00e4>")

    def stream(data):
        return b"<< /Length " + str(len(data)).encode() + b" >>\nstream\n" + data + b"\nendstream"

    return pdf_objects(
        {
            1: b"<< /Type /Catalog /Pages 2 0 R >>",
            2: b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            3: b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 240] /Resources << /Font << /F1 4 0 R >>"
            + graphics
            + b" >> /Contents 5 0 R >>",
            4: b"<< /Type /Font /Subtype /Type0 /BaseFont /TPDFSynthetic /Encoding /Identity-H /DescendantFonts [8 0 R] /ToUnicode 9 0 R >>",
            5: stream(content),
            6: b"<< /Type /FontDescriptor /FontName /TPDFSynthetic /Flags 4 /FontBBox [0 0 400 700] /ItalicAngle 0 /Ascent 800 /Descent -200 /CapHeight 700 /StemV 100 /FontFile2 7 0 R >>",
            7: stream(font),
            8: b"<< /Type /Font /Subtype /CIDFontType2 /BaseFont /TPDFSynthetic /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor 6 0 R /CIDToGIDMap /Identity /DW 600 /W [2 3 600] >>",
            9: stream(cmap),
        }
    )


def editable_symbolic(
    clipped: bool = False,
    tagged: bool = False,
    multipage: bool = False,
    flowing: bool = False,
    indented: bool = False,
    nested: bool = False,
    metadata: bool = False,
    containers: bool = False,
    numbered_list: bool = False,
    nested_list: bool = False,
    ranges: bool = False,
    dash: bool = False,
    span: bool = False,
    inline_tags: bool = False,
    table: bool = False,
    header: bool = False,
    pptx: bool = False,
) -> bytes:
    """Remap two synthetic glyphs through PDF bytes 1/2 and a ToUnicode map.

    `pptx` draws the table cell the way PowerPoint exports one: TD > Textbox >
    P > Span with ActualText, under a page clip closed by the clip with corners
    off the axis, beside a turned clip, a sampled gradient and a matted mask.
    """
    table = table or header or pptx
    nested = nested or span
    flowing = flowing or indented
    multipage = multipage or flowing
    metadata = metadata or containers
    numbered_list = numbered_list or nested_list
    tagged = tagged or multipage or nested or metadata or numbered_list or inline_tags or table
    font = bytearray((ROOT / "src-tauri/src/textedit/synthetic.ttf").read_bytes())
    font[:4] = b"true"
    cmap = bytearray.fromhex("00000001000100000000000c000001060000") + bytearray(256)
    # make_textedit_embedded.py emits .notdef, space, A, B in this order.
    cmap[19:21] = bytes([2, 3])
    offset = len(font)
    for start in range(12, 12 + int.from_bytes(font[4:6], "big") * 16, 16):
        if font[start : start + 4] == b"OS/2":
            font[start : start + 4] = b"NONE"
        if font[start : start + 4] == b"cmap":
            font[start + 8 : start + 12] = offset.to_bytes(4, "big")
            font[start + 12 : start + 16] = len(cmap).to_bytes(4, "big")
    font.extend(cmap)
    content = b"BT /F1 12 Tf 40 180 Td [<01> 10 <02>] TJ ET"
    if clipped:
        content = b"0.1 w q 0 0 300 240 re W* n " + content + b" Q"
    if tagged:
        content = b"/P << /MCID 0 >> BDC " + content + b" EMC"
    if inline_tags:
        # Same complete structure graph, with MCID markers inside the text object.
        content = content.replace(b"BDC BT ", b"BDC ").replace(b" ET EMC", b" EMC ET")
        content = b"BT " + content
    mapping = b"/CIDInit/ProcSet findresource begin 12 dict begin begincmap /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def /CMapName /Adobe-Identity-UCS def /CMapType 2 def 1 begincodespacerange <00> <FF> endcodespacerange 2 beginbfchar <01> <0041> <02> <0042> endbfchar endcmap CMapName currentdict /CMap defineresource pop end end"
    if ranges:
        mapping = mapping.replace(
            b"2 beginbfchar <01> <0041> <02> <0042> endbfchar",
            b"1 beginbfrange\n<01> <02> <0041>\nendbfrange",
        )
    if dash:
        mapping = mapping.replace(b"<0042>", b"<2013>")

    def stream(data):
        return (
            b"<< /Length "
            + str(len(data)).encode()
            + b" >>\nstream\n"
            + bytes(data)
            + b"\nendstream"
        )

    objects = {
        1: b"<< /Type /Catalog /Pages 2 0 R >>",
        2: b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        3: b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 240] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>",
        4: b"<< /Type /Font /Subtype /TrueType /BaseFont /TPDFSynthetic /FirstChar 0 /LastChar 2 /Widths [0 600 600] /FontDescriptor 6 0 R /ToUnicode 8 0 R >>",
        5: stream(content),
        6: b"<< /Type /FontDescriptor /FontName /TPDFSynthetic /Flags 4 /FontBBox [0 0 400 700] /ItalicAngle 0 /Ascent 800 /Descent -200 /CapHeight 700 /StemV 100 /FontFile2 7 0 R >>",
        7: stream(font),
        8: stream(mapping),
    }
    if tagged:
        objects[1] = b"<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 9 0 R >>"
        objects[3] = objects[3][:-2] + b" /StructParents 0 >>"
        objects.update(
            {
                9: b"<< /Type /StructTreeRoot /K [10 0 R] /ParentTree 12 0 R >>",
                10: b"<< /Type /StructElem /S /Document /P 9 0 R /Pg 3 0 R /K [11 0 R] >>",
                11: b"<< /Type /StructElem /S /P /P 10 0 R /Pg 3 0 R /K [0] >>",
                12: b"<< /Nums [0 [11 0 R]] >>",
            }
        )
    if metadata:
        assert not multipage and not nested
        objects[9] = b"<< /Type /StructTreeRoot /K [10 0 R] /ParentTree 12 0 R /RoleMap 13 0 R >>"
        objects[10] = objects[10].replace(b"/Type /StructElem ", b"")
        objects[11] = (
            objects[11]
            .replace(b"/Type /StructElem ", b"/A 14 0 R ")
            .replace(b"/S /P ", b"/S /Standard ")
        )
        objects[5] = stream(content.replace(b"/P <<", b"/Standard <<"))
        objects[12] = b"<< /Nums 15 0 R >>"
        objects[13] = b"<< /Standard /P >>"
        objects[14] = b"<< /O /Layout /Placement /Block >>"
        objects[15] = b"[0 [11 0 R]]"
    if containers:
        objects[10] = objects[10].replace(b"/K [11 0 R]", b"/K 16 0 R")
        objects[11] = (
            objects[11]
            .replace(b"/P 10 0 R", b"/P 20 0 R")
            .replace(b"/S /Standard", b"/S /HeadingStyle")
        )
        objects[5] = stream(content.replace(b"/P <<", b"/HeadingStyle <<"))
        objects[13] = b"<< /HeadingStyle /H1 /Story /Sect >>"
        for number, tag in enumerate((b"Part", b"Art", b"Story", b"Div", b"NonStruct"), 16):
            parent = 10 if number == 16 else number - 1
            child = 11 if number == 20 else number + 1
            objects[number] = b"<< /S /" + tag + f" /P {parent} 0 R /K {child} 0 R >>".encode()
    if multipage:
        objects[2] = b"<< /Type /Pages /Kids [3 0 R 13 0 R] /Count 2 >>"
        objects[13] = objects[3].replace(b"/StructParents 0", b"/StructParents 7")
        objects[10] = objects[10].replace(b"/K [11 0 R]", b"/K [11 0 R 14 0 R]")
        objects[14] = objects[11].replace(b"/Pg 3 0 R", b"/Pg 13 0 R")
        objects[12] = b"<< /Nums [0 [11 0 R] 7 [14 0 R]] >>"
    if flowing:
        objects[10] = objects[10].replace(b"/K [11 0 R 14 0 R]", b"/K [11 0 R]")
        objects[11] = objects[11].replace(b"/K [0]", b"/K [0 << /Type /MCR /Pg 13 0 R /MCID 0 >>]")
        objects[12] = b"<< /Nums [0 [11 0 R] 7 [11 0 R]] >>"
    if indented:
        objects[11] = objects[11].replace(
            b"/Type /StructElem",
            b"/A << /O /Layout /Placement /Block /StartIndent 2 /EndIndent 1.6 /SpaceBefore 0.12 /SpaceAfter 4 /TextIndent -1.2 >> /Type /StructElem",
        )
    if nested:
        assert not multipage and not flowing
        objects[5] = stream(content.replace(b"/P <<", b"/NonStruct <<"))
        objects[9] = (
            b"<< /Type /StructTreeRoot /K 10 0 R /ParentTree 12 0 R /ParentTreeNextKey 1 >>"
        )
        objects[10] = b"<< /Type /StructElem /S /Document /P 9 0 R /Lang (en) /K 11 0 R >>"
        objects[11] = b"<< /Type /StructElem /S /P /P 10 0 R /K 13 0 R >>"
        objects[12] = b"<< /Type /ParentTree /Nums [0 14 0 R] >>"
        objects[13] = b"<< /Type /StructElem /S /NonStruct /P 11 0 R /Pg 3 0 R /K 0 >>"
        objects[14] = b"[13 0 R]"
        if span:
            objects[5] = stream(content.replace(b"/P <<", b"/Span <<"))
            objects[13] = objects[13].replace(b"/S /NonStruct", b"/S /Span /Lang (de-DE)")
    # The table's border; `header` and `pptx` imply `table` and draw it too.
    border = b"/Table <</MCID 1>> BDC 40 120 100 1 re f EMC "
    if table:
        objects[10] = b"<< /S /Document /P 9 0 R /K 13 0 R >>"
        objects[11] = (
            b"<< /S /TD /P 14 0 R /Pg 3 0 R /K 0 /A [<< /O /Table /Headers [] >> << /O /Table /RowSpan 1 >> << /O /Table /ColSpan 1 >>] >>"
        )
        objects[12] = b"<< /Nums [0 [11 0 R 13 0 R]] >>"
        objects[13] = b"<< /S /Table /P 10 0 R /Pg 3 0 R /K [1 14 0 R] >>"
        objects[14] = b"<< /S /TR /P 13 0 R /K 11 0 R >>"
        objects[5] = stream(border + content.replace(b"/P <<", b"/TD <<"))
    if pptx:
        objects[9] = (
            b"<< /Type /StructTreeRoot /K [10 0 R] /ParentTree 12 0 R /RoleMap << /Textbox /Sect >> >>"
        )
        objects[11] = objects[11].replace(b"/K 0 ", b"/K 15 0 R ")
        objects[12] = b"<< /Nums [0 [17 0 R 13 0 R]] >>"
        objects[15] = b"<< /S /Textbox /P 11 0 R /K [16 0 R] >>"
        objects[16] = b"<< /S /P /P 15 0 R /Pg 3 0 R /K [17 0 R] >>"
        objects[17] = b"<< /S /Span /P 16 0 R /Pg 3 0 R /K [0] /ActualText (AB) >>"
        objects[18] = stream(b"\x00\xff\x80\xff\x00\x80")
        objects[18] = objects[18].replace(
            b"<< /Length",
            b"<< /FunctionType 0 /Domain [0 1] /Range [0 1 0 1 0 1] /Size [2] /BitsPerSample 8 /Length",
        )
        objects[19] = (
            b"<< /Type /Pattern /PatternType 2 /Shading << /ShadingType 2 /ColorSpace /DeviceRGB /Coords [0 0 60 0] /Function 18 0 R >> >>"
        )
        objects[20] = stream(b"\x80\x40\x20").replace(
            b"<< /Length",
            b"<< /Type /XObject /Subtype /Image /Width 1 /Height 1 /BitsPerComponent 8 /ColorSpace /DeviceRGB /SMask 21 0 R /Length",
        )
        objects[21] = stream(b"\x80").replace(
            b"<< /Length",
            b"<< /Type /XObject /Subtype /Image /Width 1 /Height 1 /BitsPerComponent 8 /ColorSpace /DeviceGray /Matte [0 0 0] /Length",
        )
        objects[3] = objects[3].replace(
            b"/Resources << /Font << /F1 4 0 R >> >>",
            b"/Resources << /Font << /F1 4 0 R >> /Pattern << /P0 19 0 R >> /XObject << /Im0 20 0 R >> >>",
        )
        art = (
            b"q -0.00006 240 m 300 240 l 300 -0.00012 l -0.00006 -0.00006 l W* n "
            b"/Artifact BMC q /Pattern cs /P0 scn 200 20 60 30 re f Q "
            b"q 250 60 m 268 57 l 265 39 l 247 42 l 250 60 l h W* n 18 0 0 18 247 42 cm /Im0 Do Q EMC "
        )
        objects[5] = stream(art + border + content.replace(b"/P <<", b"/TD <<") + b" Q")
    if header:
        objects[9] = b"<< /Type /StructTreeRoot /K [10 0 R] /ParentTree 12 0 R /IDTree 17 0 R >>"
        objects[11] = (
            b"<< /S /TH /P 14 0 R /Pg 3 0 R /K 0 /ID (SYNTHETIC_HEADER) /A << /O /Table /Scope /Column >> >>"
        )
        objects[12] = b"<< /Nums [0 [11 0 R 13 0 R 16 0 R]] >>"
        objects[13] = b"<< /S /Table /P 10 0 R /Pg 3 0 R /K [1 14 0 R 15 0 R] >>"
        objects[15] = b"<< /S /TR /P 13 0 R /K 16 0 R >>"
        objects[16] = (
            b"<< /S /TD /P 15 0 R /Pg 3 0 R /K 2 /A << /O /Table /Headers [(SYNTHETIC_HEADER)] >> >>"
        )
        objects[17] = b"<< /Kids [18 0 R] >>"
        objects[18] = (
            b"<< /Names [(SYNTHETIC_HEADER) 11 0 R] /Limits [(SYNTHETIC_HEADER) (SYNTHETIC_HEADER)] >>"
        )
        first = content.replace(b"/P <<", b"/TH <<")
        second = (
            content.replace(b"/P <<", b"/TD <<")
            .replace(b"/MCID 0", b"/MCID 2")
            .replace(b"40 180", b"40 140")
        )
        objects[5] = stream(border + first + b"\n" + second)
    if numbered_list:
        assert not metadata and not nested and not multipage
        objects[5] = stream(content.replace(b"/P <<", b"/LBody <<"))
        objects[10] = b"<< /S /Document /P 9 0 R /K 13 0 R >>"
        objects[11] = b"<< /S /LBody /P 14 0 R /Pg 3 0 R /K 0 >>"
        objects[13] = b"<< /S /L /P 10 0 R /K 14 0 R /A [<< /O /List /ListNumbering /Decimal >>] >>"
        objects[14] = b"<< /S /LI /P 13 0 R /K 11 0 R >>"
        if nested_list:
            first = content.replace(b"/P <<", b"/LBody <<")
            second = first.replace(b"/MCID 0", b"/MCID 1").replace(b"40 180", b"40 140")
            objects[5] = stream(first + b"\n" + second)
            objects[12] = b"<< /Nums [0 [11 0 R 17 0 R]] >>"
            objects[14] = b"<< /S /LI /P 13 0 R /K [11 0 R 15 0 R] >>"
            objects[15] = b"<< /S /L /P 14 0 R /K 16 0 R >>"
            objects[16] = b"<< /S /LI /P 15 0 R /K 17 0 R >>"
            objects[17] = b"<< /S /LBody /P 16 0 R /Pg 3 0 R /K 1 >>"
    return pdf_objects(objects)


def appends() -> list[tuple[str, bytes]]:
    """Each with its two bytes of signed length, the shapes a signer writes."""
    signed = b"%PDF-1.7\n7 0 obj\nnull\nendobj\n"
    entry = b"xref\n7 1\n0000000009 00000 n \n"
    trailer = b"trailer\n<</Size 8/Prev 9/Root 1 0 R>>\nstartxref\n30\n%%EOF\n"
    shapes = {
        "table": entry + trailer,
        "object": b"8 0 obj\n<</A 1 0 R/B[1 2.5 (a\\)) <0aF> /N true null]>>\nendobj\n"
        + entry
        + trailer,
        "stream": b"8 0 obj <</Length 4/Filter/FlateDecode/DecodeParms<</Columns 4>>>> stream\n"
        b"abcd\nendstream endobj\n" + entry + trailer,
        "indirect-length": b"8 0 obj <</Length 9 0 R>> stream\nabcd\nendstream endobj\n"
        + entry
        + trailer,
        "marker": b"8 0 obj null endobj\n%iText-5.5.3\nstartxref\n1\n%%EOF\n",
        "two-revisions": entry + trailer + entry + trailer,
    }
    header = len(signed).to_bytes(2, "big")
    return [(name, header + signed + shape) for name, shape in shapes.items()]


def corpora() -> dict[str, list[tuple[str, bytes]]]:
    """What each target is seeded with, and from where."""
    blobs = signature_blobs()
    docs = documents()
    # Small on purpose: a corpus entry is executed on every run, and the point
    # of the shape is the ratio rather than the absolute figure.
    bombs = [("metadata-bomb-16mib", metadata_bomb(16 * 1024 * 1024))]
    return {
        "append_syntax": appends(),
        "ber_definite": blobs,
        "ber_certificate": blobs,
        "lopdf_load": docs + bombs,
        "annots_scan": docs,
        "forms_scan": docs,
        "textedit_scan": docs
        + [("editable-table-header", editable_symbolic(header=True))]
        + [("editable-table", editable_symbolic(table=True))]
        + [("editable-pptx", editable_symbolic(pptx=True))]
        + [("editable-nested-list", editable_symbolic(nested_list=True))]
        + [("editable-list", editable_symbolic(numbered_list=True))]
        + [("editable-tag-containers", editable_symbolic(containers=True))]
        + [("editable-tag-metadata", editable_symbolic(metadata=True))]
        + [
            ("editable-large-word-spacing", editable_text(word_spacing=12.112, continued=True)),
            ("editable-large-word-spacing-exact", editable_text(word_spacing=12.0, continued=True)),
        ]
        + [
            (f"editable-jpeg-{mode}", editable_text(jpeg=mode))
            for mode in ("rgb", "gray", "progressive")
        ]
        + [("editable-reversed-clip", editable_composite(reversed_clip=True))]
        + [("editable-cid-ligatures", editable_composite(ligatures=True))]
        + [("editable-inline", editable_text(inline=True))]
        + [("editable-continued", editable_text(continued=True))]
        + [(f"editable-rotation-{turn}", editable_text(rotation=turn)) for turn in (90, 180, 270)]
        + [
            ("editable-ligatures", editable_embedded(cff="ligatures", cff_mapping=True)),
            ("editable-stroke-styles", editable_text(strokes=True, stroke_styles=True)),
            ("editable-cff-unicode", editable_embedded(cff="unicode", cff_mapping=True)),
            ("editable-cff-mapping", editable_embedded(cff="normal", cff_mapping=True)),
            (
                "editable-print-state",
                editable_text(print_state=True, word_spacing=1.0, curves=True),
            ),
            ("editable-curves", editable_text(curves=True)),
            ("editable-dash", editable_symbolic(dash=True)),
            ("editable-image", editable_text(image=True)),
            ("editable-default-encoding", editable_text(default_encoding=True)),
            ("editable-strokes", editable_text(strokes=True)),
            ("editable-rectangles", editable_text(rectangles=True)),
            ("editable-composite-latin1", editable_composite(latin1=True)),
            ("editable-nested", editable_symbolic(nested=True)),
            ("editable-browser-state", editable_composite(tight_clip=True, browser_state=True)),
            ("editable-glyph-clip", editable_composite(tight_clip=True)),
            ("editable-reflected", editable_composite(reflected=True)),
            ("editable-composite", editable_composite()),
            ("editable-indented", editable_symbolic(indented=True)),
            ("editable-flowing", editable_symbolic(flowing=True)),
            ("editable-multipage", editable_symbolic(multipage=True)),
            ("editable-tagged", editable_symbolic(tagged=True)),
            ("editable-clipped", editable_symbolic(clipped=True)),
            ("editable-symbolic", editable_symbolic()),
            ("editable-single-ranges", editable_symbolic(ranges=True)),
            ("editable-macroman-colour", editable_embedded(mac_roman=True)),
            ("editable-span", editable_symbolic(span=True)),
            ("editable-inline-tags", editable_symbolic(span=True, inline_tags=True)),
            ("editable-leading", editable_text(leading=True)),
            ("editable-kerning", editable_text(kerning=True)),
            (
                "editable-positive-word-spacing",
                editable_text(kerning=True, spacing=1.0, word_spacing=1.0),
            ),
            (
                "editable-negative-word-spacing",
                editable_text(kerning=True, spacing=-1.0, word_spacing=-1.0),
            ),
            ("editable-positive-spacing", editable_text(kerning=True, spacing=1.0)),
            ("editable-negative-spacing", editable_text(kerning=True, spacing=-1.0)),
            ("editable-defaults", editable_text(defaults=True)),
            ("editable-scaled", editable_text(scaled=True)),
            ("editable-translated", editable_text(translated=True)),
            ("editable-saved-state", editable_text(saved_state=True)),
            ("editable-empty", editable_text(empty=True)),
            ("editable-cff", editable_embedded(cff="normal")),
            ("cff-restricted", editable_embedded(cff="preview-only")),
            ("cff-broken-space", editable_embedded(cff="broken-space")),
            ("editable-embedded", editable_embedded()),
            ("editable-text", editable_text()),
            ("editable-multiline", editable_text(multiline=True)),
            ("editable-ascii85", editable_text(encoding="ascii85")),
            ("editable-latin1", editable_text(latin1=True, encoding="ascii85-flate")),
            ("editable-ascii85-flate", editable_text(encoding="ascii85-flate")),
        ],
        "links_scan": docs,
        "docinfo_scan": docs + bombs,
        "encoding_scan": docs,
        "annots_text": sorted(TEXT_STRINGS.items()),
        "save_rewrite_update": [(name, planned(raw)) for name, raw in docs],
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--target", help="seed only this target")
    parser.add_argument(
        "--list",
        action="store_true",
        help="report what would be written without writing it",
    )
    args = parser.parse_args()

    if not TESTDATA.is_dir():
        print(f"[FAIL] no {TESTDATA}", file=sys.stderr)
        return 1

    plan = corpora()
    if args.target:
        if args.target not in plan:
            print(
                f"[FAIL] no target named {args.target}; known: {', '.join(sorted(plan))}",
                file=sys.stderr,
            )
            return 1
        plan = {args.target: plan[args.target]}

    # A target with nothing to seed is reported rather than skipped quietly.
    # `testdata/*.pdf` is generated, so an empty answer here usually means the
    # fixtures have not been built -- `scripts/ci_fixtures.py` is what builds
    # them -- and that reads exactly like a corpus that is simply small.
    empty = [name for name, seeds in plan.items() if not seeds]
    if empty:
        print(
            f"[WARN] nothing to seed for {', '.join(empty)}; has scripts/ci_fixtures.py been run?"
        )

    total = 0
    skipped = 0
    for name, seeds in sorted(plan.items()):
        directory = CORPUS / name
        if not args.list:
            directory.mkdir(parents=True, exist_ok=True)
        written = 0
        for seed, raw in seeds:
            if len(raw) > MAX_SEED_BYTES:
                skipped += 1
                continue
            path = directory / f"{seed}.bin"
            if args.list:
                print(f"  {path.relative_to(ROOT)}  {len(raw)} bytes")
                written += 1
                continue
            if path.exists() and path.read_bytes() == raw:
                continue
            path.write_bytes(raw)
            written += 1
        existing = 0 if args.list else len(list(directory.glob("*")))
        print(f"[OK] {name}: {written} seed(s) written, {existing} file(s) in corpus")
        total += written

    if skipped:
        print(
            f"[INFO] {skipped} seed(s) skipped as larger than "
            f"{MAX_SEED_BYTES // (1024 * 1024)} MiB; see MAX_SEED_BYTES"
        )
    print(f"[OK] {total} seed(s) written in total")
    return 0


if __name__ == "__main__":
    sys.exit(main())
