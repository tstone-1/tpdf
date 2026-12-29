# tpdf

A fast, lightweight PDF viewer and editor for macOS, Windows and Linux.

As quick to open as SumatraPDF, with the editing an office needs: redaction that is verified,
signatures, forms and comments, and a UI where you never hunt for a tool.

[![CI status on main](https://img.shields.io/github/actions/workflow/status/tstone-1/tpdf/ci.yml?branch=main&style=flat&label=CI)](https://github.com/tstone-1/tpdf/actions/workflows/ci.yml?query=branch%3Amain)
[![Latest release](https://img.shields.io/github/v/release/tstone-1/tpdf?style=flat&color=356a96&label=release)](https://github.com/tstone-1/tpdf/releases/latest)
[![Supported platforms: Windows, macOS, Linux](https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux-59636e?style=flat)](#download)
[![MIT license](https://img.shields.io/badge/license-MIT-59636e?style=flat)](LICENSE)

![tpdf finding a command, marking up a page, marking text for redaction and showing two signatures](docs/img/demo.gif)

Free, MIT-licensed, no account, no telemetry; your documents are not uploaded anywhere.

## Download

**If you used 26.11.14 or earlier to redact a name in a document with QR codes,
or to mark all search results, check whether you need to redo that redaction.**
An earlier copy can still contain information you meant to remove.
[See the affected cases and recovery steps.](SECURITY.md#redactions-made-with-261114-or-earlier)

**If you used tpdf 26.11.11 or earlier to redact a document, redo the redaction
from the original with 26.11.15 or later.** An older copy can still contain the
redacted information even if the check reported *verified*. Updating the app
only changes future checks. If you already shared an older copy, treat its
redacted information as potentially disclosed. See the notices for
[26.11.11](SECURITY.md#redactions-made-with-261111),
[26.11.10](SECURITY.md#redactions-made-with-261110-or-earlier),
[26.11.9](SECURITY.md#redactions-made-with-26119-or-earlier) and
[26.11.5 and earlier](SECURITY.md#redactions-made-with-26115-or-earlier).

On Ubuntu for x86-64 or ARM64, install tpdf from the
[Snap Store](https://snapcraft.io/tpdf) with `sudo snap install tpdf`.
Open tpdf from the applications menu or run `tpdf.cli` for the command-line tools.

On Windows, install tpdf from the
[Microsoft Store](https://apps.microsoft.com/detail/XP89LWZPF8W69V). The Store installs
the signed `tpdf_<version>_store-x64-setup.exe` from the table below.

For a standalone installer, take the file for your computer from the
[latest release](https://github.com/tstone-1/tpdf/releases/latest):

| Computer | File | Notes |
|---|---|---|
| Mac with Apple silicon, macOS 13 or later | `tpdf_<version>_aarch64.dmg` | Signed and notarized. Or `brew install --cask tstone-1/tpdf/tpdf` |
| Windows, 64-bit | `tpdf_<version>_x64-setup.exe` | Installs for your user account, no administrator rights. Code-signed, see below. Or `winget install tstone-1.tpdf` |
| Windows, 64-bit, without internet access | `tpdf_<version>_store-x64-setup.exe` | Available from 26.11.18. Larger, because it includes Microsoft's WebView2, which the regular installer downloads if it is missing. |
| Linux: Ubuntu 24.04 or newer, Debian 13 or newer, and their relatives (including Linux Mint 22.3) | `_amd64.deb` (Intel/AMD) or `_arm64.deb` (ARM64) | Install the downloaded file with APT to include Tesseract for text recognition. [Ubuntu installation guide](#install-tpdf-on-ubuntu-26) |
| Linux desktop, Intel/AMD | `_amd64.AppImage` | Make executable with `chmod +x` and run. Through 26.11.16 this requires glibc 2.39. From 26.11.17 it runs on Ubuntu 22.04 with glibc 2.35. <!-- appimage-x64-glibc-floor: 2.35 --> |
| Linux desktop, ARM64 with glibc 2.39 or newer | `_aarch64.AppImage` | Available from 26.11.17. Make executable and run. |

The `.sig`, `.tar.gz` and `latest.json` files beside them belong to the built-in updater;
you do not need them. There is no native build for Intel Macs or Windows on ARM. On
Windows on ARM the 64-bit Windows installer works under Windows' own emulation: it was
installed, opened a document and updated itself on an ARM64 Windows 11 machine.

**On Linux, four things differ from the other two.**

<!-- linux-differences: each item names the code it describes, and `scripts/check_platform_arms.py` holds the two equal -->
- **Updates.** Snap installations update through snapd. For AppImages newer than 26.11.17,
  open your x86-64 or ARM64 AppImage in AppImageUpdate to download changed blocks.
  With 26.11.17 or earlier, download a newer AppImage once to enable future delta updates.
  For a downloaded deb, install the new package yourself. <!-- linux-difference: updates -->
- **Text recognition uses Tesseract 5.** From 26.11.17 the x86-64 AppImage includes the OCR
  library. The Debian packages install it with APT. For the ARM64 AppImage and older x86-64
  AppImages, install your distribution's library (`libtesseract5` on Debian and Ubuntu,
  `tesseract-libs` on Fedora). All packages carry English and German language data.
  Without the engine, OCR is unavailable and redaction checks report *not verified*. <!-- linux-difference: tesseract -->
- **Signing** uses a smart card or token through PKCS#11 (p11-kit), where the key stays on the
  card, or a certificate file with an ECDSA key, which tpdf decrypts with the password you give
  it for each signature. A certificate file with an RSA key is refused. <!-- linux-difference: signing -->
- **A drawn signature is not kept** between sessions; draw or import it each time. <!-- linux-difference: drawn-signature -->
<!-- /linux-differences -->

**On Windows only:**

<!-- windows-only-list: each item names the code it describes, and `scripts/check_platform_arms.py` holds the two equal -->
- **Copy page for PowerPoint**, because the copy is an enhanced metafile, which PowerPoint for
  Windows turns into shapes and text boxes. <!-- windows-only: page-copy -->
<!-- /windows-only-list -->

The Debian packages and the ARM64 AppImage require glibc 2.39 or newer. <!-- glibc-floor: 2.39 -->
AppImages use the desktop graphics libraries and FUSE for direct launch. On Ubuntu 22.04
install `libfuse2` if the x86-64 AppImage reports a missing FUSE library.
On Ubuntu 26.04.1 LTS and 26.10, both the published 26.11.16 amd64 package and
a prerelease ARM64 build installed with APT and displayed a PDF in the desktop viewer.
Prerelease packages also passed desktop tests on Debian 13.8 and Fedora 45 on both
architectures, and on Linux Mint 22.3 Cinnamon and Arch Linux on x86_64. The tests opened
a PDF, saved and reopened a comment, and made a scanned invoice searchable. For direct
AppImage launch and OCR, the Fedora guests used `fuse`, `fuse-libs` and `tesseract-libs`.
On Arch the corresponding packages are `fuse2` and `tesseract`. Linux releases through
26.11.16 contain x86_64 packages only. [Linux desktop verification](docs/VERIFICATION.md#linux-distribution-desktop-checks-2026-11-28)

**The Windows installer is code-signed since 26.10.11**: the publisher reads *Open Source
Developer Timo Stein*. The certificate is new, so Windows can still show "Windows protected
your PC" the first time you run it: choose **More info**, check the publisher, then **Run
anyway**. Whether a computer with Smart App Control switched on accepts it has not been
tested. There is no `.msi` any more: if you installed tpdf from one, uninstall it once and
install the `-setup.exe`. The installer is built and signed from this repository by the
public [release workflow](.github/workflows/release.yml);
[Code signing policy](#code-signing-policy) has who signs and what.

### Install tpdf on Ubuntu 26

These steps are for Ubuntu 26.04 LTS and 26.10 on 64-bit Intel, AMD or ARM computers.

1. **Check your computer.** Press **Ctrl+Alt+T** to open Terminal and run
   `dpkg --print-architecture`. Use the result to choose your download.
2. **Download the installer.** Open the [latest tpdf release](https://github.com/tstone-1/tpdf/releases/latest).
   Under **Assets**, choose the tpdf file ending in `_amd64.deb` for `amd64`
   or `_arm64.deb` for `arm64`. Releases through 26.11.16 only include the `amd64` package.
3. **Install it.** In **Files**, open the folder containing the download. Right-click
   an empty space and choose **Open in Terminal**. Run `sudo apt update`. Then type
   `sudo apt install ./tpdf_` and press **Tab** to complete the filename. If you
   have several versions, finish typing the name of the file you just downloaded.
   Press **Enter** and confirm the installation when prompted.
4. **Open a PDF.** Press the **Super** key (usually the Windows key), search for
   **tpdf**, and open it. Choose **Open a PDF…** to select your document.

To update tpdf later, download the new `.deb` and repeat the install step.

## Who makes it, and what leaves your computer

One developer ([@tstone-1](https://github.com/tstone-1)) writes and maintains tpdf and uses
it daily. It is free because it is open source under the MIT licence: there is no paid
version, no trial, no advertising and nothing to sign in to.

tpdf contacts the network in three cases, and in no other:

- **The update check**, once per launch, reads one file from this repository's releases on
  github.com. It can be switched off.
- **A timestamp on a signature** sends a hash of the signature to a timestamp authority
  when you sign. The signing dialog names the authority before anything is sent (Sectigo
  until you choose another), and with *No timestamp* nothing is sent. The document is
  never sent.
- **Long-term validation data**, when you ask for it while signing or for a document that
  is already signed, is fetched from the revocation hosts that the certificates themselves
  name, and sealed with a timestamp from the authority you chose.

A web link in a document opens in your browser, and only after you confirm the site.
Everything else happens on your computer: there is no cloud service, no AI assistant and no
usage statistics. [Privacy](#privacy) has the detail of each request.

## What it does

**Fast to open, with the pages beside the text.** From launch to the first page painted
is 276 ms, measured warm on an Apple silicon Mac.

![tpdf showing a report, with its pages in the sidebar](docs/img/reading.png)

**Every tool is in the command palette.** Type part of its name and press Enter; nothing
is buried in a menu. While it asks for a value, such as the pages to extract, the document
behind it still scrolls, and Page Up and Page Down turn its pages, so you can look before
you type.

![The command palette, filtered to the redaction commands](docs/img/palette.png)

**Annotate and edit.** Highlight, underline, draw, add boxes, text boxes, stamps and
comments; turn, move, delete, crop, extract and insert pages; fill forms; change existing
text within the limits listed further down.

![A highlighted line, a boxed table row and a comment, listed in the sidebar](docs/img/annotate.png)

**Redact for real.** A redaction removes the words from the file; it does not draw a black
box over them. You mark regions, review them in a list, and tpdf reads the result back and
tells you whether the removal is verified.

From 26.11.10 on, that check reads the QR, Aztec, Data Matrix and PDF417 codes on every
page of the file: a payment code still holding the name you removed is reported, and the
result is not verified until the code is redacted too. 26.11.9 and earlier read no code.
The check finds a code it can read, and a verified result says how many it read. A code
that is damaged, very small or partly covered is not among them, and a barcode made of
lines is not read: if a page shows more codes than the result counts, check those
yourself before you send the file.

**A picture is not read, so a document that holds one is not verified.** A figure, a logo
or a scanned page can show the removed words as pixels, and the check does not look inside
pictures. From 26.11.10 on that holds for every picture, however it is stored; 26.11.9 and
earlier said it only for JPEG and fax-coded pictures and passed the others. The result
names each picture as a reason, wherever in the document it is. Look at those pictures
yourself, or make the image-only copy and check what it shows.

From 26.11.11 on, a result that is not verified groups its reasons under three headings,
with guidance for each: *Still in the file* (the check found content marked for removal,
possibly outside any page), *Pictures and drawings to review*, and *Could not be checked* (a part of
the file the check cannot read; the marked regions were still removed).

![Two regions marked for removal and listed for review](docs/img/redact.png)

For a document somebody else redacted, *Find text the pages do not show* and
`tpdf hidden released.pdf` list the words that are still in the file under a black box,
under an annotation, in the background's colour or outside the page.

![A letter with four black boxes, and beside it the list of the words under them](docs/img/hidden.png)

The letter in the picture is [a made-up sample](site/sample-redacted.pdf) for trying this.

**Search a scanned page.** When a search finds nothing on a scan, *Recognize this page* in
the find bar reads the page with the system's text recognition, and the search finds the
words. Recognition is local and temporary: the PDF stays unchanged. Try it on
[a made-up scanned invoice](site/sample-scan.pdf) by searching for `INV-2026-0417`.

**Sign and check signatures.** Sign with a certificate from the macOS keychain or the
Windows certificate store: your signature image is drawn on the page, a timestamp
authority confirms the time, and you choose whether anyone else still needs to sign.
If yours is the final signature, you can lock the document. Add long-term validation data if you
want it, or add that data later to a document somebody has already signed. For a signed document, tpdf says whether each signature is intact, whether your
computer trusts the signer, and what was added after signing.

![Document properties, one card for each of two signatures](docs/img/signatures.png)

**And the rest of the daily work.** Each of these is described further down.

- Merge documents, split one, extract pages, and make a PDF from pictures.
- Make a scanned document searchable with a text layer from the system's text recognition.
- Save a smaller copy, with a preview of what the compression does to the pages.
- Set a password on a document or remove one.
- Create form fields: text, multi-line, checkbox, dropdown, radio button and signature.
- Draw or import a signature image once and place it on any page.
- Tabs that come back after a restart, a reload when the file changes on disk, and inverted
  page colours for a dark screen.
- Print the document or a page range.

## How it compares

Checked on 2026-10-07 against each project's own pages. Prices are the vendors' list prices.

| | tpdf | SumatraPDF | Adobe Acrobat | PDFgear | Stirling-PDF desktop |
|---|---|---|---|---|---|
| Price | Free | Free | Free reader; Standard USD 179.88 a year, Pro USD 239.88 a year | Free | Free core, paid plans |
| Source code | MIT | GPL-3.0 | Closed | Not published | MIT core with proprietary parts |
| macOS | Apple silicon | No | Yes | Yes | Yes |
| Windows | Yes | Yes | Yes | Yes | Yes |
| Edits documents | Yes | Annotations only: highlights, notes, ink, shapes and stamps | In the paid versions | Yes | Yes |

Acrobat sells redaction, text recognition and document comparison only in Pro. tpdf has all
three; its comparison is of the words, where Acrobat's also compares pictures and formatting. SumatraPDF's installer is 10.6 MB and tpdf's Windows
installer is 40 MB, so SumatraPDF remains the smaller program; Stirling-PDF's desktop
installers are 310 to 458 MB.

## Script it

Everything above is also a command-line tool with JSON output, and a Python client on top
of it. The tool runs the same code as the window, in the same sandboxed worker processes.

```
tpdf info report.pdf
tpdf text report.pdf --pages 1-3,7 -o report.txt
tpdf search *.pdf --text "North Pier"
tpdf merge cover.pdf report.pdf appendix.pdf -o combined.pdf --json
tpdf fill application.pdf -o filled.pdf --values answers.json
tpdf sign contract.pdf -o contract-signed.pdf --identity "Jane Doe" --timestamp digicert
tpdf verify --strict --json *.pdf
tpdf hidden released.pdf
```

```python
from tpdf_client import Tpdf

pdf = Tpdf()
report = pdf.redact("letter.pdf", "letter-redacted.pdf", texts=["Jane Doe"])
assert report["written"] and report["verified"]
assert pdf.verify("contract-signed.pdf")["files"][0]["signatures"][0]["integrity"]["verdict"] == "intact"
```

[Command-line tool](#command-line-tool) has every command, how to install the tool, and the
Python client.

## Status

**Status: released for macOS, Windows and Linux, with annotations, page editing, redaction, form filling, visual and certificate signatures, bounded text editing and a command-line tool.**
The feasibility spikes are done and every load-bearing assumption has a measured verdict;
on top of that evidence there is a viewer you can read a PDF in, on macOS arm64, Windows
and Linux, including documents behind a password. **It edits**: pages can be turned, moved,
deleted, cropped and extracted, a blank one inserted at the size you name, and the pages of another file inserted; text can be highlighted, underlined, struck out or
squiggled; and you can draw on a page, put a box, an ellipse, a line, an arrow, a polygon, a
text box, a stamp, a picture, a link or a comment on it, move what you put there, erase any of it, rewrite, answer or delete a comment
somebody else left, and save — over the open file or to a copy. **It redacts**: mark regions, review them in a list, and remove the words from
the page's own instructions — over the open file or to a copy — with the result read
back and reported either way. What is *not* built is the list further down, and
general text editing is the one that matters. The editor supports a bounded set of
text layouts and fonts, with adjustable text boxes, wrapping, and new characters set in an
installed copy of the document's font or in bundled Noto. A line the producer wrote as many
small pieces, as Word does, is edited as one.
Make a form: place text fields, checkboxes, dropdowns and radio buttons, set their
properties, arrange them, and change the fields a document already has.
Fill text fields, checkboxes, radio groups,
dropdowns and lists, or draw and import a visual signature to place on a page. Sign a
document with a certificate from your macOS keychain or Windows certificate store, or on
Linux from a smart card or a certificate file, see
whether each signature in a document is intact and whether your computer trusts its signer,
and sign, verify, extract, fill and redact from scripts with the `tpdf` command-line tool.
Installers are on the [Releases](https://github.com/tstone-1/tpdf/releases) page:
macOS is signed with a Developer ID identity and notarized, Windows is signed with a
Certum Open Source certificate and SmartScreen can still warn on first launch while that
certificate is new. See [`docs/PLAN.md`](docs/PLAN.md) for the
architecture and roadmap, [`docs/THREAT-MODEL.md`](docs/THREAT-MODEL.md) for the security
position, [`BUILD.md`](BUILD.md) to build it yourself, and [`AGENTS.md`](AGENTS.md) for
project conventions.

## What the viewer does today

- Every document is parsed and rendered in **sandboxed worker processes** with no
  filesystem or network authority on macOS, and none to *write* on Windows, where the
  boundary stops neither reading what the user can read nor opening a socket — a pool per
  document, and a worker that dies is replaced and its request retried. Saving over a document is prepared and written
  there too, and so is a redaction applied to it — and since 2026-09-01 so are Save a copy,
  Redact to a copy, Extract, Split, Merge, and printing — whether you print the document you
  are looking at or a page range you type. **No `lopdf` parse of a document happens in the app
  process at all on either shipped platform** — the redaction verification was the last one
  and moved into a worker on 2026-09-01; [`docs/THREAT-MODEL.md`](docs/THREAT-MODEL.md) has
  the account, including why a path that only *reads* was missed by a section, a risk and a
  gate that are all keyed on writing.
- Tiled rendering behind a virtual scroller; zoom — in, out, actual size, fit-width,
  fit-page, fit-height, fit-content, or a figure you type; view rotation; and page inversion for reading on a dark
  screen. **Hold the middle mouse button and the pages follow the pointer**, sideways as
  well as down. Past fit-width, a sideways swipe on a trackpad, Shift with the wheel, and
  the left and right arrows also reach the right-hand side of a page. Space, the arrows,
  Page Up and Page Down, Home and End scroll, and so do `j` and `k`, a line at a time.
  **Fit content** leaves out the blank margins: the printed part of the page fills the
  window, measured on the rendered page, so it works on a scan too.
  <!-- built: view.zoomIn view.zoomOut view.zoomTo view.actualSize view.fitWidth view.fitPage view.fitHeight view.fitContent view.rotateClockwise view.rotateCounterClockwise view.invertPages -->
- **Facing pages and book view.** *Pages: facing* puts two pages side by side, and *Pages:
  book, with the cover alone* puts the first page alone on the right and pairs the rest, as in
  a printed book. *Pages: one to a row* goes back. *Facing pages: read right to left* turns
  each row round, for a document read from the right. Fit width and fit page fit the row of
  two, and each document remembers its layout. *Pages: one page or pair at a time* shows one
  page, or one pair, and nothing else: the wheel, Space and the arrows scroll inside it and
  go on to the next at its end. Choose *Scroll wheel turns pages* in the View menu
  to jump straight to the next or previous page or pair. Changing the zoom or choosing
  a different fit turns this option off, so the wheel scrolls within the page again.
  *Pages: scroll continuously* goes back.
  <!-- built: view.singlePage view.facing view.book view.rightToLeft view.continuous view.pageAtATime view.wheelPages -->
- **Full screen and presentation.** *Full screen* (F11) shows the document and nothing else.
  *Present one page at a time* shows one page at a time on black, fitted to the screen; a
  click, Space or an arrow goes on, and `b` or `w` blacks or whites out the screen until the
  next key. Esc leaves either, and a presentation puts back the layout and zoom you had.
  <!-- built: view.fullScreen view.presentation -->
- Text selection and copy; find-in-document, with case, whole-word, regular-expression and
  within-the-selection options, and replacing what it finds; a sidebar carrying the outline, a page-thumbnail strip and
  your own marks; and a text layer for screen readers.
  *Open every entry of the outline*, *Close every entry of the outline* and *Show this
  page's entry in the outline* arrange the outline in one step.
  <!-- built: edit.selectAll edit.copy find.open find.next find.previous find.matchCase find.wholeWord find.regex find.inSelection view.toggleSidebar view.showOutline view.showThumbnails view.showMarks view.outlineExpandAll view.outlineCollapseAll view.outlineToCurrent -->
- **Copy a region as a picture** and **Save a region as a picture**: drag across part of a
  page, and that part goes to the clipboard, or to a PNG file you name, as sharp as it is on
  screen and never under 144 pixels an inch. It is the page as the file draws it, under the
  crop and turn you see: marks you have not saved yet are not in it.
  <!-- built: edit.copyRegionAsPicture file.saveRegionAsPicture -->
- **Copy a graphic** and **Save a graphic...**: drag around a logo, a figure or a photo, and
  the pictures and drawings lying wholly inside the drag come out on their own, without the
  page behind them. Copy produces a PNG on a transparent background. A single bitmap keeps
  its source pixel dimensions up to a limit of 3.5 million pixels. Drawings are rasterized at
  600 dpi up to the same limit, about 63 cm² (9.7 square inches) at that resolution.
  Save as SVG to keep vector paths scalable. When the selection uses optional layers or their visibility cannot be resolved, save as PNG to preserve what is shown. Each bitmap embedded in the SVG is capped at
  3.5 million pixels. You can also save as PNG or, for an eligible JPEG photo, save the
  original JPEG bytes. Drawings with text, patterns, gradients, unsupported transparency or mitered stroke joins
  can be saved as PNG when SVG cannot preserve their appearance. A click on a picture or drawing selects it, and Ctrl+C or either command
  then takes that one without a drag.
  <!-- built: edit.copyGraphic file.saveGraphic -->
- **Copy page for PowerPoint** (Windows): the page in view goes to the clipboard as a picture
  that PowerPoint's *Ungroup* turns into shapes and text boxes, so its boxes, lines and words
  can be edited on a slide. Save any changes before copying the page. Text the page draws with a font tpdf cannot read as characters
  stays a drawing rather than becoming wrong words. Words the page hides are not in the copy:
  a word under a box, a mark or a clip is left out, because *Ungroup* makes the cover a shape
  that can be moved off it and would show a clipped word whole, and the notice says how many
  pieces of text were left out. This includes words crossing the page crop and text on optional
  layers, even visible ones, because tpdf cannot verify their visibility for the slide.
  On pages with nested artwork, the remaining graphics are copied as one bitmap.
  Horizontally scaled or skewed words keep their drawn appearance.
  Invisible and fully transparent text is left out too, and a
  translucent word stays a drawing. On a small Windows display, drawings near the bottom
  or right of a large page can be missing from the pasted slide.
  <!-- built: edit.copyPageForPowerPoint -->
- **Measure a distance**: drag along something on a page and the line shows its length, in
  points at first; hold Shift for a straight line. **Set the scale** takes the real length of
  the last line, such as `195 cm`, and every line on that page then reads in that unit.
  A scale belongs to one page, because the sheets of a drawing set differ. When they do not,
  **Use this page's scale on all pages** gives the scale of the page in view to every other
  page that has none of its own, and says how many took it and how many kept theirs. A line
  read in another page's scale names that page: `82.4 cm (scale: p. 3)`. Correct the scale on
  page 3 and those lines follow; set a scale on their own page and it replaces the shared
  one there. A page inserted afterwards starts in points again. Measurements are
  on screen only: they are not saved, printed or copied, and they change nothing in the file.
  They stay while you switch tabs and go when the document is closed, saved or reloaded,
  all of which read the file afresh. **Clear measurements** removes them and every scale,
  shared or not.
  <!-- built: view.measure view.measureScale view.measureScaleAll view.measureClear -->
- **Save an attachment** saves a file the document carries to a place you choose; with
  several, the command palette asks which, by number or by part of its name. The properties
  dialog lists them with the kind of file each name claims to be. tpdf never opens one, and
  says so when a name claims a program.
  <!-- built: file.saveAttachment file.saveAttachment.choice -->
- **Open at a page and a zoom** from a terminal, a script or an editor: start the
  application with `--page 12` and `--zoom fit-width` after the file (`fit-page`,
  `fit-height`, `fit-content`, or a percentage such as `150`). With tpdf already running,
  the document opens in that window, at that place, rather than in a second one. The
  program is `tpdf.exe` on Windows, `tpdf` on Linux, and on macOS the one inside the
  bundle: `/Applications/tpdf.app/Contents/MacOS/tpdf report.pdf --page 12`. A page or a
  zoom tpdf cannot show is said in the window, and the document still opens.
- **LaTeX forward search**: an editor starts tpdf with `--forward-search chapter.tex:42`
  after the PDF, and tpdf shows the page that line is on and marks it in blue, until Esc.
  It reads the `.synctex.gz` file a TeX engine writes beside the PDF when you compile with
  `-synctex=1`, and finds the source by its path, or by its name when the project was
  compiled somewhere else. A line that made nothing on the page, such as an `\input`, is
  answered with the nearest line that did, and tpdf says which. tpdf never starts your
  editor: the other direction, from the page to the source, is not built.
- **Links are followable**, and say where they go when the pointer is over them: the page,
  or the web address. So is the way back: Back and Forward walk the jumps you have
  made, and Next link / Previous link reach one without the pointer. Back and Forward grey out
  when there is nowhere to go.
  <!-- built: nav.back nav.forward nav.nextLink nav.previousLink -->
- **Favourites.** *Add this page to favourites…* marks the page you are reading, with a name
  or its number; each favourite is then in the command palette as *Go to favourite*, and
  opens its document at that page from any other. *Next favourite in this document* and
  *Previous favourite in this document* step between them, and *Remove this page from
  favourites* unmarks one. Favourites follow the original page through unsaved edits.
  Save a newly inserted page before marking it. The list is kept between launches.
  <!-- built: nav.addFavourite nav.removeFavourite nav.nextFavourite nav.previousFavourite -->
- **Web links open in your browser, after you confirm the site.** `http` and `https` only —
  everything else a `/URI` can name is still declined — and the confirmation shows the host
  in the form that cannot lie: an internationalised name is shown as its punycode, never as
  the lookalike it renders to. Every link is asked about every time; there is no "always allow
  this site", because a permission granted from a document a stranger sent is one you would
  never be asked about again.
- **Document tabs** keep several PDFs open with separate edits, reading positions,
  searches and sidebar choices. Ctrl+Tab / Ctrl+Shift+Tab switch tabs; Ctrl+W
  (Cmd+W on macOS) closes one, checking for unsaved changes, and so does a middle-click
  on the tab. Right-click a tab to show its file in Explorer or Finder, copy its path,
  close it, or close all tabs, which asks once if any of them has unsaved changes.
  The tab labels' size is adjustable: Larger, Smaller and Default tab labels, in the
  View menu and the command palette; the choice is remembered.
  *Close other tabs*, *Close tabs to the left* and *Close tabs to the right* close several
  at once, from the tab in front or from a tab's right-click menu, and ask once about
  unsaved changes. *Reopen closed tab* (Ctrl+Shift+T, ⌘⇧T on macOS) opens the document
  closed last, where you left it. *Open the next PDF in this folder* and *Open the previous
  PDF in this folder* step through a folder in the order the file manager shows it; the tab
  moves on unless it has unsaved changes.
  <!-- built: file.nextInFolder file.previousInFolder file.close file.closeAll view.nextTab view.previousTab view.tabLabelsLarger view.tabLabelsSmaller view.tabLabelsDefault file.closeOtherTabs file.closeTabsLeft file.closeTabsRight file.reopenClosedTab -->
- Two documents side by side. *Show side by side with...* asks for the other open
  document by name; a tab's right-click menu moves that tab to the right or left side,
  or to the start or end of its row, and a tab dragged over the pages is dropped on the
  half it is over. Each side has its own row of tabs, and the toolbar,
  the sidebar and the find field follow the side you click into. Drag the divider to
  resize the two sides, double-click it for equal halves. *Switch sides* exchanges them,
  and closing or moving away a side's last tab ends the split. The button on the divider,
  or *Scroll both sides together*, locks the two documents at the places they are in: one
  stays as many pages ahead of the other as it was, at any zoom, and a zoom step on one
  side is made on the other. Hold Alt while scrolling to move one side alone and keep the
  new distance. With *At launch: reopen all tabs* chosen, the two sides come back with
  their tabs and the divider where it was. *Show this document on both sides* puts a
  second view of one document beside the first, for a text and its figures or notes: both
  views can be edited, a change made in one is drawn in the other at once, and closing
  one of them leaves the document open in the other.
  <!-- built: view.sideBySide view.moveToOtherSide view.bothSides view.switchSides view.focusOtherSide view.syncScrolling -->
- **Compare with…** puts another open document beside the one you are in and lists what
  changed in the words from this one to that one, in a sidebar tab on both sides. Words
  the other document no longer has are washed red on this side, words it added are washed
  green on its side, and choosing a change in the list, or *Next change* and *Previous
  change*, moves both documents to it. Only the words are compared: pictures, drawings,
  colours, fonts and where a line sits are not, and the tab says so under every result.
  Text that only moved to another line or page is therefore no change, and a change of
  case is one. Each document is compared as the window shows it, with your unsaved
  changes and your page order; after an edit to either, the tab says the comparison is
  out of date and the colours go. A scanned page with no text is named rather than
  passed over, and while one is unread the tab never says the two have the same words:
  it says the comparison is incomplete. Words that stand where the other document has a
  page with no text are not listed as removed or added: the tab says how many were not
  compared, since the change may be on that page. A document with no text on any page is
  not compared at all, and the window says why. If a page's character encoding leaves
  its words uncertain, comparison stops and identifies the page. In the window,
  recognized text from OCR can supply its words. The CLI uses the same comparison rules.
  <!-- built: file.compareWith nav.nextChange nav.previousChange -->
- Notices when another program rewrites the open file. By default it says so and offers
  a reload; *When the file changes on disk: reload automatically* reloads at once, keeping
  your page and zoom, which suits a document a build regenerates. *…: do nothing* turns the
  check off. Unsaved edits are never discarded without asking. The choice is remembered.
  <!-- built: file.onDiskChange.ask file.onDiskChange.reload file.onDiskChange.ignore -->
- Session restore: the most recent document, page, zoom and rotation you left on.
  *At launch: reopen all tabs* remembers the first 32 distinct documents in tab order,
  with the active document in front if it is among them; it is off until you choose it, and tpdf then
  remembers it. The other tabs open behind the first one, after its first page is on
  screen. *Reopen the tabs from last time* does the same once, whatever
  the setting. A tab that cannot be opened, such as one whose file is gone, is named in a
  message and kept, so the next launch tries it again until you close it; one behind a
  password is not asked for at launch, and *Reopen the tabs from last time* asks. Unsaved
  edits are not restored.
  <!-- built: file.reopenLastTabs file.reopenTabsAtLaunch file.reopenLastDocumentAtLaunch -->
- **The documents you read lately are on the blank window.** With no document open, the
  window lists the eight most recent ones under an *Open a PDF…* button: the file name,
  its folder, and the page you left it on. Click one, or press Down and Enter, and it
  opens where you left it. The same eight are in the command palette as *Open* followed
  by the name. The × on a row, or Delete on a focused row, takes that document off the
  list; *Clear recent documents* takes them all off, and leaves your open tabs and your
  settings alone. The document on screen stays on the list. tpdf does not look for the
  files until you open one, so a document that has been moved or deleted is still listed;
  when it will not open, its row says so.
  <!-- built: file.clearRecents -->
- **A document behind a password opens**: tpdf asks for one and retries, and holds it for
  as long as the document is open, because every worker that renders it meets the same
  encryption.
- **What a document says about itself**: its title and producer, whether it is encrypted
  and what that permits, what conformance it claims, and who signed it — the signer's
  certificate, its issuer and its validity, read out of the signature itself. Two things
  are checked rather than read: whether each signature still covers the bytes it was made
  over, and whether your computer's own trust store vouches for the signer's certificate
  (without going online). Revocation is judged only from the data the document itself
  carries, for the signer's certificate and every one above it; a document carrying none
  says it was not checked.
  <!-- built: file.properties -->
- **Make tpdf the default PDF app** when you want it, from the command palette or the
  application menu. tpdf never asks: nothing checks at start whether it is the default. On
  macOS the command sets it and says so; Windows lets only you choose, so there it opens
  Settings at Default apps.
  <!-- built: app.makeDefaultPdfApp -->
- **The window speaks English, German or Turkish**, following the system language. German
  comes in two forms of address: **Language: Deutsch (Du)**, which a German system gets, and
  **Language: Deutsch (Sie)**. Those two, **Language: Türkçe**, **Language: English (US)**,
  **Language: English (UK)** and **Language: follow the system** choose one, from the next
  start. The command-line tool and its JSON reports stay English.
  <!-- built: app.language.system app.language.en-US app.language.en-GB app.language.de-DE app.language.de-DE-formal app.language.tr-TR -->
- **Show PDFs in Explorer with tpdf**, on Windows: Explorer shows the first page of each PDF
  as its thumbnail, and the preview pane shows the document a page at a time (Page Down,
  Page Up and the mouse wheel turn pages). Off until you turn it on; the installer registers
  nothing. The handler Explorer loads parses nothing itself: it hands the document to the
  same sandboxed renderer the window uses, with a time limit, and shows Explorer's own icon
  when that fails. If another program already shows PDF thumbnails or previews, tpdf asks
  before replacing it, and *Stop showing PDFs in Explorer with tpdf* puts it back. Search
  is not tpdf's: Windows already indexes the text of PDFs with its own reader.
  <!-- built: app.enableExplorerIntegration app.disableExplorerIntegration -->
- Printing through the system print panel, on all three platforms, and every print job is
  read back before the panel opens. On macOS and Windows the operating system's own PDF
  parser reads it, which is independent of the one that wrote the job and the one that drew
  what you saw. Linux has no system PDF parser that fits tpdf's licence, so there the job is
  read back by PDFium in a sandboxed worker: the same engine that drew the page, so the
  check proves the job is readable but is not an independent second reading. macOS and
  Linux print vectors (Linux hands the PDF to CUPS); Windows has no in-box "print this PDF"
  API at any layer, so it rasterises at 300 dpi like every other Windows PDF viewer does.
  That can take minutes a page for a dense drawing, so on Windows the toolbar says which
  page is being printed, a failure is shown in a message, and a print queue that takes no
  page for a minute is reported as possibly stuck.
  <!-- built: file.print -->
- A compact toolbar exposes the editing tools, with grouped menus and contextual
  colour and width controls. Every command is also reachable from the command palette,
  which renders each shortcut from the
  same table the key handler matches against, so a label cannot advertise a chord that
  does nothing. The frequent edits have a letter of their own: `h` highlights the
  selection, `c` adds a comment, `t` a text box, and `e` edits existing text.

All of that has run on macOS arm64 and on Windows. Every *measurement* quoted in this
repository is macOS arm64 unless it says otherwise: the two platforms differ enough that
carrying a number across is a guess rather than an estimate, and where both have been
measured the Windows render constants come out 1.5–1.8x worse.

## What it edits today

- **Fill PDF forms** with text, checkboxes, radio buttons, dropdowns and selection lists. Tab moves between fields;
  **Fill form** in the command palette focuses the first field. Answers support undo
  and save with explicit appearances, including shared fields. Text entry
  supports plain text with Western European characters; unsupported controls and
  read-only fields remain unchanged. JavaScript and XFA are not supported.
  <!-- built: edit.fillForm -->

- **Place a picture of your signature, without a certificate** with **Place a signature
  picture, without a certificate…** in the Edit menu or the command palette. Draw it or
  import a PNG/JPEG, then drag to place it on the page.
  Move it, resize it with Smaller/Larger, or remove it; every edit supports undo.
  Saving embeds its appearance as a PDF stamp. **It identifies nobody and locks nothing**:
  anybody can move it, remove it or copy it, and the document can be changed afterwards
  with no trace. To sign so that a change is noticed, use **Sign** below.
  Remembering it is optional and uses macOS Keychain or Windows user-scoped DPAPI.
  Imported PNG/JPEG dimensions are bounded before image decoding.
  <!-- built: edit.addSignature -->

- **Sign a document with a certificate you already have** — **Sign** in the toolbar, or
  **Sign document…** in the File menu or the command palette. By default the signature is **visible**, drawn
  where you drag a rectangle, and tpdf asks Sectigo for a **timestamp**. Choose whether
  anyone else still needs to sign. If yours is the final signature, you can **lock the document**.
  Pick a signing certificate from your macOS keychain or Windows certificate store and
  choose where to save the signed copy. The dialog suggests the folder containing the original. The private key never
  leaves the operating system: macOS or Windows makes the signature, and any PIN or access
  prompt you see is theirs. The signature is PAdES baseline B-B (a CAdES detached
  signature over SHA-256, RSA or ECDSA P-256/P-384), added as an incremental revision so
  signatures already in the document stay intact, and the written file is read back and
  its signatures checked before you are told it worked. It is drawn on
  the page where you place it — your saved signature image, the signer's name, the date,
  and a reason and location if you give them — or it can be invisible. Without a timestamp its time is the one your
  computer's clock said; **with one**, a timestamp authority — Sectigo, DigiCert,
  GlobalSign or another address — confirms when it existed (PAdES B-T). Sectigo is selected
  until you choose another or none, and tpdf remembers your choice. It sends the authority a hash of the new
  signature and nothing of the document, checks the answer before anything is written, and
  writes nothing if no timestamp that checks out comes back: you can try again or sign
  without one, and neither asks for your key again. With a timestamp you can also tick
  **Keep it verifiable after the certificates expire** (PAdES B-LT): tpdf then asks the
  certificate authorities whether your certificate, the timestamp authority's and the ones
  above them are revoked — OCSP first, the revocation list if there is no answer — checks each
  answer, and adds the answers and the certificates to the document, then asks the same
  timestamp authority for an archive timestamp over the whole (PAdES B-LTA) — so the signature
  can be checked after the certificates expire and the authorities stop answering, including the
  timestamp authority's own. It is unticked
  until you tick it, and remembered. A certificate from a certificate authority that publishes
  no revocation data — a self-made one, say — cannot have it, and the message says so; the
  timestamp alone still works. If the data cannot be had or does not check out, nothing is
  written, and you can try again or sign without it, which keeps the timestamp; a certificate
  its authority says is revoked is refused outright. A timestamp already on a signature you
  open is checked, in the document's properties.
  The dialog asks **whether anyone else still needs to sign**, with no answer selected, and
  signs nothing until you answer. *No, I am the last to sign* locks the document: the
  signature then states that nothing may change after it: every form field is locked and no change to
  the pages or their comments is permitted. Nothing stops another program from writing
  to the file. What the lock does is put that statement inside the signature, where a
  program that checks signatures reads it and reports a later change as one the signer did
  not permit; pyHanko was measured doing so on tpdf's output. tpdf's own properties and
  `tpdf verify` show the lock and what was appended after the signature. Long-term
  validation data and archive timestamps can still be added, because they are not changes
  in that sense. A locked document takes no further
  signature, which is why the question is about the people: *Yes* leaves it open for
  them. The answer is asked again for every document. The written copy is read
  back for the lock as it is for the signature, and a copy whose lock does not read back
  is reported as one not to rely on. A certified document is not locked: its
  certification already says what may change.
  Documents with unsaved edits, encrypted documents,
  documents certified against any change and documents a signature has locked are refused. The same signing and checking is
  available from a terminal: see [Command-line tool](#command-line-tool).
  A document that has an empty signature field shows a *Sign* button over it: press it, or
  run *Sign in the signature field…*, which takes the first empty one, and the signature
  goes into that field. A visible signature is then drawn in the field's rectangle, so
  nothing is dragged. *Add a form field: signature* makes such a field. A field that asks
  its signer to lock fields of the form is signed with that lock, which the signature
  states so a validator reports a later change to a locked field; a field that sets
  requirements its signature has to meet is not signed: tpdf does not check them, and says so.
  On Linux the certificates are those on a smart card or token, read through p11-kit, and
  those in certificate files you added with *Add a certificate file for signing…*, which
  asks the file's password once and remembers the file but not the password or the key.
  A certificate file must contain one ECDSA private key (P-256 or P-384). The signature
  includes the signer and its available issuers. tpdf asks a smart card's PIN or a file's password in a dialog of its own, which
  the document view cannot reach. `tpdf identities --add` adds a file from a terminal.
  <!-- built: file.signDocument file.signField file.addCertificateFile -->

- **Long-term validation data for a document that is already signed.** *Add long-term
  validation data…* takes a document somebody has signed — with tpdf or anything else — and
  writes a copy that stays checkable after the certificates expire: it asks the certificate
  authorities whether each signature's certificate, each timestamp authority's and the ones
  above them are revoked, adds the answers and the certificates to the document, and asks a
  timestamp authority you choose for an archive timestamp over the whole (PAdES B-LTA). No
  key is used and no signature is made. The original is not changed: the copy is the
  original with two revisions after it, and tpdf writes it only if every signature reads
  afterwards as it did before. Run on a document that already has an archive timestamp, it
  adds the data for that timestamp's authority and a further archive timestamp, which is
  what keeps a document checkable past that authority's own certificate. **It works only
  while every certificate involved is still valid**: a further archive timestamp has to be
  added before the earlier authority's certificate expires, and a run after that day is
  refused, because nothing vouches for an expired certificate now. What the document already
  carries is not written a second time.
  **Every signature in the document is covered, or nothing is written.** It refuses, and
  says which signature and why: a document with no signature; an encrypted document; a
  document with unsaved edits; a signature or a signature's timestamp that does not verify;
  a signature that certifies the document with no changes permitted; a signer or a
  timestamp authority whose certificate does not chain to a root this computer trusts,
  before anything is fetched for it, because the addresses asked come from the certificates
  and a document can carry any certificate; a certificate that is self-made, has expired,
  names nowhere its revocation data is published, or that its authority says is revoked —
  also when the signature's timestamp shows it was made before the revocation; an authority
  that does not answer or whose answer does not check out; a timestamp authority for the
  archive timestamp that this computer does not trust; a document that already carries as
  much validation data as tpdf reads (32 certificates, 32 OCSP responses or 8 revocation
  lists), since what would be added could not be read back; and signatures that together
  cover more data than tpdf checks at once (1 GiB for one document). "Every signature" means
  every signature field of the document's form: a usage-rights signature that is not a field
  is not looked at. `tpdf long-term` does the same from a terminal.
  <!-- built: file.addValidationData -->

- **Saving signed or certified documents requires confirmation.** The current writer
  may invalidate their cryptographic signatures, including when filling permitted
  form fields. This warning does not verify the signatures.


- **Turn a page in the document**, not only in the view — with undo and redo, and a
  history that survives any number of turns because it is replayed rather than reversed.
  <!-- built: edit.rotatePageClockwise edit.rotatePageCounterClockwise edit.undo edit.redo -->
- **Delete a page**, from the command palette. Undo puts it back where it was, with its own
  rotation. It has no keyboard shortcut on purpose: it is the one command that removes
  something you can see.
  <!-- built: edit.deletePage -->
- **Move a page** by dragging its thumbnail in the page strip, or one slot at a time from
  the palette. A moved page takes its size, its crop and its rotation with it even where the
  file states none of them on the page itself — a PDF lets a page inherit those from the
  group it sits in, and that is where moving one silently changes it.
  <!-- built: edit.movePageUp edit.movePageDown -->
- **Reverse the page order** in one step, for a stack that went through the scanner the
  wrong way round and came out last page first. Each page keeps its own rotation, crop
  and marks, and one undo puts the old order back. `tpdf reverse` does the same from
  the command line.
  <!-- built: edit.reversePages -->
- **Insert a blank page** after the one you are reading — the size of the page you are
  looking at, or A3, A4, A5, US Letter or US Legal by name. It turns, moves, deletes and
  takes marks like any other page. You cannot crop one or redact it: a crop box is
  measured against a page of the file and a redaction removes content, and a page tpdf
  made has neither — so both are refused when you try rather than lost when you save.
  <!-- built: edit.insertBlankPage edit.insertPage.a4 edit.insertPage.a3 edit.insertPage.a5 edit.insertPage.letter edit.insertPage.legal -->
- **Insert the pages of another file** after the one you are reading — every page of it, or
  a range you type such as `2-5,9`, in its own order, as one step that one undo takes back
  out. The other file is opened the way a document is, in a sandboxed process of its own,
  so its pages are drawn, searched, selected, marked, turned and cropped like the
  document's own, and saving writes them into the file. Their text edits like the document's
  own text, with the same discovery, the same box and the same refusals. A web link on one
  opens in your browser after the same confirmation as a link on the document's own page.
  You can mark regions for removal on the document's own pages while they are there; what
  waits for the save is redacting one of the inserted pages, and making an image-only copy,
  both of which are refused where you ask for them and say which page they mean. An
  encrypted file is refused. Inserting the same page of the same file twice is
  allowed, and editing the text of a page that is in the document twice is not — an edit
  reaches the file it came from, so it would appear in both.
  <!-- built: edit.insertPages edit.insertPages.range -->
- **Print what you edited.** A print job carries the pages that are left, the order they
  are in and the way each one is turned, read from the document model rather than from the
  file on disk.
- **Mark a selection** — highlight, underline, strike out or squiggle — as a real PDF
  annotation, not a rectangle drawn over the page, so Acrobat and Preview show it as what
  it is. Each mark takes a note, and **Next mark** / **Previous mark** walk them from the
  keyboard: the pointer is not the only way to reach one.
  <!-- built: edit.highlightSelection edit.underlineSelection edit.strikeoutSelection edit.squigglySelection nav.nextMark nav.previousMark -->
- **Draw on a page** — freehand ink, a box, an ellipse, a line, an arrow, a polygon,
  connected lines, a text box, or a comment placed where you press. A line or an arrow is
  one drag; a polygon or connected lines take a corner per click, and Enter or a second
  click on the last corner finishes them. Each is a real annotation of its own kind rather than ink pretending to
  be one, so another reader gets a comment they can open and a shape they can select. What
  you have drawn can be dragged to somewhere else on its page afterwards, and a box, an
  ellipse or a text box can be resized by its lower right corner. Right-click a mark for *Copy mark* or *Cut mark*.
  A reply stays with its parent comment and cannot be cut or copied. Right-click the page for
  *Paste mark*, in this document or another tab. A group must fit on the destination page. *Add a link* is dragged like a box, and
  where it goes is typed in the box that opens on it: a page number or a web address.
  *Add a picture from a file* takes a PNG or JPEG, turns a photograph upright, and places it
  by a drag at its own proportions; it can be moved, resized and copied like a mark. *Paste a
  picture from the clipboard*, or ⌘V on the page, does the same with the picture there. The words of a text box
  are typed in the box beside it and appear on the page as you type them. They are saved in
  Helvetica, or in the Noto Sans fonts tpdf carries where Helvetica lacks a letter, as in
  Turkish, Greek or Chinese; Arabic, Hebrew, Hindi and Thai are refused.
  <!-- built: edit.draw edit.drawBox edit.drawEllipse edit.drawLine edit.drawArrow edit.drawPolygon edit.drawPolyline edit.addLink edit.addPicture edit.pastePicture edit.addTextBox edit.addComment edit.copyMark edit.cutMark edit.pasteMark -->
- **Everything about a form is in the *Form* menu**, and under the *Form* button in the
  tool row: filling one in, adding fields, changing the fields a document already has,
  their properties and their tab order. The command palette has the same commands.
- **Add form fields** — *Add a form field: text*, *text on several lines*, *checkbox*,
  *dropdown*, *radio buttons* or *signature*, then drag the rectangle where it goes. A dropdown asks
  for its choices first, typed on one line with a semicolon between them. Radio buttons
  ask for the name of their group; each drag then places one more button of it, until
  Escape, and the buttons that share the name are one question of which one answer is
  chosen. A button's value, `Choice 1` to begin with, is set in its properties. Running
  the command again with the same name adds buttons to that group, also to one the
  document already has. The field shows as a dashed frame with its name,
  `Text 1` or `Checkbox 1` to begin with; press it to pick it, press it twice to rename
  it, drag it to move it, drag its lower right corner to resize it, and remove it with
  Delete or undo it like any other mark. Saving
  writes it into the document as a real form field that tpdf, Acrobat and Preview can
  fill. A document with no form gets one. A text field is drawn with a thin black line
  round it, so that an empty one can be found on the page; *Form fields: no line round
  new text fields* turns that off for the fields placed next, which suits a page that
  already prints its own lines, and tpdf remembers the choice. Filling a field keeps its
  line. A field placed on a page the document turns, or one you have turned, reads
  upright as the page is displayed. A signature field is an empty place for a signature
  made with a certificate, at least 24 points a side; it holds nothing until somebody
  signs it. Not yet: list boxes. `tpdf form` adds fields from a list on the command
  line.
  <!-- built: edit.addTextField edit.addMultilineField edit.addCheckbox edit.addDropdown edit.addRadio edit.addSignatureField edit.fieldBorderOn edit.fieldBorderOff -->
- **Change the fields a document already has.** *Form fields: change the document's own
  fields* shows every field of the open form as a named rectangle. Drag one to move it,
  drag its lower right corner to resize it, press it twice to rename it, or pick it and
  press Delete to remove it; pick several with Shift and the bar that appears beside them,
  or the *Arrange* commands, line them up. Each change
  is undone like any other and is written when you save. While this is on, the fields
  cannot be filled; *Form fields: finish changing the document's fields* turns it off. A
  text field that is resized is drawn again at its new size with the answer it holds. A
  signature field is left alone. A field on a page the document turns is moved and
  resized where you see it. The page shows each change at once, as the save will write
  it.
  <!-- built: edit.formEditOn edit.formEditOff -->
- **Set a field's properties.** Press a field you have placed, or one of the document's
  own while those are being changed, and choose *Form fields: properties of the picked
  field...* from the Form menu or the palette. The panel sets its tooltip, whether it is required and whether it is
  read-only; for a text field also the most characters it takes and whether its text is
  at the left, the centre or the right; for a dropdown or a list its alignment and its
  choices. It also sets the text size of a text field or a dropdown, in points or left
  to follow the field's height, and for a text field a default value: what the field
  holds after a reader resets the form, and what it holds now if it holds nothing. A
  default value that the field cannot show is refused in the panel.
  An answer too long for its field at the size set is drawn smaller. A text or choice
  field whose alignment, text size or choices change is drawn again with the answer it
  holds. A choice that stays keeps the value it exports, and an answer
  whose choice is taken away is cleared. A limit shorter than the answer a field holds
  is refused by the save, which says so. New choices can be picked once the document is
  saved.
  <!-- built: edit.fieldProperties -->
- **Arrange what you have placed.** Press a form field, a box, an ellipse or a text box
  to pick it, and press others with Shift held to pick several on the same page; each
  picked one gets a line round it, solid on the first. A second press soon after the
  first opens its name box, or for a text box its words, and while it is the only one
  picked and the page has another, that box says *Shift-click another to arrange them
  together*. With two or more picked, a small bar appears above them, or below or beside
  them where there is no room above, with a button for each alignment, for spacing
  across and down, and for same width and same height. Each button is the command of
  the same name; one that cannot be used yet is greyed and says what is missing when the
  pointer rests on it, as in *Distribute horizontally needs three picked*. The bar goes
  while a name box is open on one of the picked. The *Arrange* menu, and the same
  commands in the palette, align their left, right, top or bottom edges or their
  centres, space them evenly across or down, give them one width, height or size, or
  centre them on the page as a block. The first one picked is the one the others follow:
  *Arrange: align left* moves every left edge to where the first one's is, and *same
  width* gives every one the first one's width. Spacing needs three; the two outer ones
  stay and the rest are placed with equal gaps. One undo puts the whole arrangement back.
  <!-- built: edit.alignLeft edit.alignCenter edit.alignRight edit.alignTop edit.alignMiddle edit.alignBottom edit.distributeAcross edit.distributeDown edit.sameWidth edit.sameHeight edit.sameSize edit.centerOnPage edit.middleOnPage -->
- **Tab order.** Saving a form you made lists each page's fields in reading order, rows
  from the top and each row from the left, so the Tab key moves through them the way
  they are read, in tpdf and in other readers. A form from elsewhere keeps the order
  its author gave it, also when you add a field to it. *Form fields: tab through them
  in reading order* puts every page of the open document in that order at the next
  save, which is what a form needs after its fields were moved about.
  <!-- built: edit.tabOrder -->
- **Move several at once, nudge and duplicate.** Drag one of several picked rectangles
  and the others come with it, each keeping its place against the rest; the one nearest
  the page's edge stops them all. With one or more picked, the arrow keys move them a
  point at a time and ten points with Shift, and Delete or Backspace removes them.
  *Arrange: duplicate* (⌘D, Ctrl+D on Windows) makes a copy of each
  picked form field, box or ellipse a step down and to the right and picks the copies,
  so the next drag places them. A copied field has the size and properties of the
  original and the next free name of its kind; a copied radio button stays in its group
  with the next free value. A field already in the document is copied as a new field.
  Each of the three is one step of undo.
  <!-- built: edit.duplicate -->
- **Choose a colour** for a mark — seven of them, the default among them. Chosen with a
  note open it recolours that mark; chosen with none open it sets what the next one will
  be, which is the commoner of the two and is why it is offered either way.
  <!-- built: edit.color.default edit.color.yellow edit.color.green edit.color.blue edit.color.pink edit.color.orange edit.color.red -->
- **Choose a nib** — fine, medium, broad or marker — and every drawing after it is that
  thick, in the file as well as on screen. The preview under your hand is drawn at the
  weight you picked, so what you watch is what you get. Unlike a colour it applies to the
  next drawing rather than to one already made.
  <!-- built: edit.nib.fine edit.nib.medium edit.nib.broad edit.nib.marker -->
- **Stamp a document** APPROVED, CONFIDENTIAL, DRAFT or FINAL, dragged out like a box. The
  word is set to fill the rectangle you dragged, and it is written as a real `/Stamp`
  annotation carrying the standard name as well as the picture — so another reader gets a
  stamp rather than a drawing that looks like one.
  <!-- built: edit.stamp.approved edit.stamp.confidential edit.stamp.draft edit.stamp.final -->
- **Erase what you marked** by dragging across it. The nib takes strokes out of a drawing
  and leaves the rest of it; every other kind has no parts to lose, so it goes whole —
  which is the only way to take a highlight off without opening its note first. It reaches
  your own marks and nothing else: a comment the file arrived with is never touched. A
  mark whose note you have opened can be removed from the note box instead, which is how
  you take off the one you have named rather than the ones you cross.
  <!-- built: edit.erase edit.removeMark -->
- **Format comment text.** Choose Bold, Italic or Underline as you type in a comment or reply, or select words to format them. Cmd+B/I/U on macOS and Ctrl+B/I/U on Windows and Linux apply those three styles. Open **More formatting** (…) for strikethrough, subscript, or superscript.
- **Edit a comment somebody else wrote.** Open it and press Edit — or ask for it by name
  from the palette — and the note becomes a box you can type in. What you write replaces
  the comment's text and its date, so the next reader is not shown your words over
  somebody else's timestamp. It is journalled like every other edit, so undo takes it back,
  and it is written by adding to the file rather than rewriting it: the revision the
  comment came in is still there, byte for byte. A comment the file wrote directly into a
  page rather than as an object of its own cannot be edited — there is nothing to
  override — and those offer no Edit button rather than one that fails. Several notes can
  be open at once, each with a line to its text; Edit, Reply and Delete from the palette
  act on the one you opened or clicked last.
  <!-- built: edit.editForeignMark -->
- **Reply to a comment somebody else left.** The answer is a comment of your own, written
  into the file's own thread rather than beside it: it carries `/IRT`, which is the key
  every PDF reader uses to nest a reply under the note it answers, so Acrobat and Preview
  show it in the thread and not as a stray second note. It goes on the parent's own
  rectangle, so the two halves of a thread sit together on the page. Like an edit, it is
  journalled and undoable, and it is written by adding to the file rather than rewriting
  it. A blank reply is not sent — opening the box and changing your mind adds nothing.
  <!-- built: edit.replyToComment -->
- **Delete a comment somebody else left.** The comment goes off the page and its bytes go
  out of the file — the words are not left behind unreachable, which is what removing a
  reference alone would do. It is journalled and undoable like every other edit. Two things
  follow from what a deletion is: unlike an edit or a reply it cannot be written by adding
  to the file, so saving after one rewrites the document rather than appending to it; and a
  comment one of your own replies answers is refused until you delete the reply, because a
  reply points at its parent by object number and a thread with no parent is a file no
  reader can show correctly.
  <!-- built: edit.deleteComment -->
- **Crop a page**, either to what is on it or to a rectangle you drag out. Cropping to
  content measures where the ink actually is rather than reading the page's objects, so it
  works on a scan — where every object union is the whole sheet — as well as on a page of
  type. Save pending page edits before measuring. Apply or remove pending redactions first.
  Dragging is for the cases a measurement cannot answer: a figure out of a plate, one
  column of two, a scan with a hand in the corner. While you drag, what falls outside the
  rectangle is darkened, so what stays bright is what the page becomes. The crop is part of the document: undoable, carried when the page moves,
  and written into a saved copy as a real `/CropBox`, so another reader opens the file
  cropped the way you left it.
  <!-- built: edit.cropToDrag edit.cropToContent edit.resetCrop -->
- **Mark a region for redaction** — and nothing more than mark it. Drag out a region and
  it joins a list, drawn in red over the page with the words still readable underneath,
  because a region you cannot see through is one you cannot check. Undo takes it back off.
  **Marking removes nothing and writes no file.** Removal is a separate command, three
  bullets down, and keeping the two apart is the point: what you mark is what you get to
  look at before anything happens to it. A region that has only been marked must not look
  like one that has been removed, so a pending region is never black, never saved, and never
  written into a copy. In-place Save asks you to apply or remove pending regions first. See the two entries under *What Phase 0 established* for why this
  is the hardest thing here to get right. A page inserted from another file cannot be
  marked, and says so when you try: tpdf can only remove content from the pages of the file
  you opened — both working out what to take and taking it are addressed to that document —
  and a removal reaches the file the page came from, so it would strike every place that
  page appears.
  <!-- built: edit.redactRegion -->
- **Review what you marked**, in a sidebar tab that lists every pending region down the
  document with the words under it, so you can check six regions across forty pages
  without scrolling to each one. A region covering no text says so, which is worth
  knowing: it means a removal would take nothing out of that rectangle. The panel is
  where a region comes off again — undo is chronological, and the second of six you
  drew is not reachable that way. It says what every row here has in common: nothing has
  been removed yet.
  <!-- built: view.showRedactions -->
- **Redact and save as** writes a new file with the marked regions' text removed from the
  page's instructions and then reads that file back and
  tells you what it found. It says *verified*, or it says it could not prove the file is
  clean and why. It never says nothing. **When a word you removed is still somewhere in the
  file it says which page**, and whether that page is one you marked: a word left on a page
  you marked is a removal that did not take, and the same word on a page nobody marked is
  another copy the removal was never asked about. Where it cannot place one — a block more
  than one page draws, or bytes no page reaches — it says it could not, rather than naming a
  page it cannot stand behind. Either way the file is still not called clean while a word you
  removed is anywhere in it. **That reading is visual as well as textual**: the
  area you removed is rendered and put through the system's own text recogniser, which is
  the only way to catch words that were never text — a scan, or a heading turned into
  outlines. Nothing is called clean on that evidence unless the recogniser was first shown
  to be working on the same image — Vision on macOS, the system's own engine on Windows,
  where one honest caveat applies: that engine corrects what it reads and cannot be told not
  to, so a *clean* there rests on a control it could in principle have reconstructed rather
  than read, and [`docs/THREAT-MODEL.md`](docs/THREAT-MODEL.md) says so in full. The document you have open is untouched, so if you
  do not like the result you still have your marks. A region covering a **picture** removes
  the picture, whole and bytes included — removing part of one would mean re-encoding it,
  so the panel says how many a region takes before you commit. A picture the document
  draws in other places too, such as a logo on every page, is taken off the page you
  marked and stays in the file and on the other pages; the panel and the report say so.
  Mark it on every page that draws it and its bytes leave the file. A **drawing** that lies wholly inside a region — a signature, a
  logo, a small chart, text set as outlines — is removed, its outline included, and the panel
  says so before you commit. A **straight line or a rectangle** that runs on past the region,
  such as a rule under a line, a table border or a shaded cell, is cut at the region's edge:
  the part inside goes and the part outside is drawn as it was, and the panel says "Cuts a
  line at its edge". Any other drawing that reaches beyond the region — a curve, a dashed or
  hairline rule, a line the region covers only part of the thickness of — is left where it is
  and reported, in the panel and in the report: taking it would strip it from parts of the
  page you did not mark, and a file with the words gone and a picture of the words still in
  it must not be called clean. Text, pictures and drawings a page draws through a
  reusable block — a letterhead, a table, a stamp — are removed or cut like any other,
  unless the document draws that block more than once, in which case it
  is left and reported as unverified. Of a line you marked part of, it takes that part: the
  marked characters are cut out of the instruction that drew the line, and a gap as wide as
  they were is left, so the rest of the line stays where it was. Where tpdf cannot prove
  which characters an instruction draws — text written right to left or down the page, a
  font whose codes it cannot count, a letter the engine gives no outline for — the whole
  instruction goes, which is often the whole line, and the panel shows that before anything
  is written. When an instruction goes whole, the text after it on the line stays where it
  was. Where its width cannot be measured and more text follows it directly, it is left
  and the panel says so. Text inside a reusable block also still goes by the whole
  instruction, and there text that follows directly on the same line can move left by the
  width of what went. On a
  document tagged for accessibility it takes the second copy
  of those words that the tag keeps beside them — both where it sits beside the words and
  where the document files it separately under the accessibility structure — and where that
  copy is shared between pages it refuses rather than change the others. It also takes any
  comment sitting on the words — with its replies — and leaves the ones elsewhere on the
  page alone, and it takes the document's own title, author and other properties, because a
  title that paraphrases what you removed matches no search for it. And it takes the bookmarks
  that name what went, with whatever hangs under them, leaving the rest of your table of
  contents where it is — a bookmark's title is the heading it points at, so redacting the
  heading and keeping the bookmark puts the words back on screen in tpdf's own sidebar.
  It takes the **form answers** that went with it, because a field keeps its answer in the
  document rather than on the page — a field whose widgets have all gone, or whose answer
  is text that went, wherever the widget for it sits; a field naming somebody else's answer
  stays. An **XFA form is refused rather than half redacted**: those keep a complete second
  copy of every answer in a separate packet, so removing the fields would leave everything
  recoverable while telling you it had gone.
  <!-- built: file.redactCopy -->
- Applied regions receive an **opaque fill after verification**: black, or white or red if
  you choose one of them under the list in the Redactions panel. A white box cannot be seen
  on white paper, and the panel says so while white is chosen. Remaining text
  stays selectable. A saved copy can be opened from the result message; the original
  remains on screen with its pending marks until you open another file.
- **Redact to image-only copy** handles scans and drawings by rendering every page
  at 300 dpi, painting the marked pixels in the colour chosen for the boxes, and writing a fresh PDF without the
  original text layers, annotations, links or metadata. It preserves encryption and
  keeps the original file. Text in the copy is no longer selectable. The output is
  checked structurally and rendered back before it is saved, and the QR and other 2D codes
  on its pages are read as they are for the other copies: a code that still holds a removed
  text makes the result *not verified*, with the reason. A second copy of the removed words
  on a page you did not mark becomes pixels like the rest of that page; from 26.11.11 on,
  the original's text on every such page is searched first, and a removed word found there
  makes the result *not verified* and names the page. A copy that is itself a picture on
  such a page is still not read. It is the one removal a
  document holding pages from another file cannot have, because every page of the copy is
  drawn through the engine that holds the document you opened.
  <!-- built: file.redactRasterCopy -->
- **Redact selection** marks the words you selected rather than a rectangle you aimed,
  one region per line, and the review list and the removal are the same ones the drag
  feeds. Nothing is destroyed by marking it either way.
  <!-- built: edit.redactSelection -->
- **Redact every search result** marks every match of whatever is in the find field —
  an email address, an order number, a reference — so that a name on two hundred pages
  is one command rather than two hundred. You have already seen the results before you
  mark them, and the review list is still what you read before anything is removed. Above
  five hundred matches it refuses and asks you to narrow the search, rather than marking
  some of them and telling you it was done.
  <!-- built: edit.redactMatches -->
- **Remove this redaction** takes one marked region back off, by right-clicking the region
  itself. The review list has always had a remove control per row, and undo has always
  worked; neither reaches the second of six regions without either opening a panel or
  undoing the four after it. Right-clicking the region is the gesture that says *this one*.
  <!-- built: edit.removeRedaction -->
- **Redact and save** does all of that to the file you opened, rather than to a new one.
  It warns first and offers to save you a copy, because there is no undo across it and no
  original left afterwards: the document is closed by the write, reopened from disk, and
  the marks go with it. The report is the same one, and it arrives after the file is
  already the redacted one — which is the reason for the warning rather than an argument
  against it. Reach for *Redact and save as* while you are still deciding.
  <!-- built: file.redactDocument -->
- **Recognise text and save as** makes a scanned document searchable. Each page that
  has no text is read by the operating system's own text recogniser, and the words go
  into a copy as an invisible layer, so the pages look as they did and can be searched,
  selected and copied from. The copy is read back before it gets its name, and then
  opened. A line in the toolbar shows which page is being read and has a Stop button.
  A scan with some typed text on it, such as a fax line, a stamp or a page number, is
  read too, and the typed words are not written a second time. A scan that another
  program already gave a text layer is left as it is, even where that program read a
  word differently. Other pages that already have text are left as they are, and so is a
  page the recogniser refuses, which the closing line names. A document with unsaved changes is
  asked to be saved first. The engine and its limits are under *Text recognition* below.
  <!-- built: file.recogniseText -->
  <!-- built: file.recognisePage -->
  **Recognise this page for search** reads the current saved page even when its
  existing text is unusable. It is available in Find, the File menu and the
  command palette. Recognition is local and temporary: the PDF stays unchanged,
  and editing or leaving the view discards it. Search highlights whole recognised
  words, including when only part of a word matches.
- **Find text the pages do not show** is the check for a document redacted somewhere
  else. It compares the text in the saved file with what each page looks like and lists,
  in a sidebar tab, every passage the page does not show: words under a black box, under
  an annotation, in the colour of the background, or outside the page. Choosing a passage
  goes to its page and rings where the words are. A line in the toolbar shows which page
  is being compared and has a Stop button. The result is one-sided, and the tab says so
  above the list: which pages have no text and were not compared, how many characters
  could not be judged, and that comments, form values, attachments, metadata and earlier
  versions kept in the file are not looked at. When nothing is listed, nothing was
  *found*. Unsaved changes are not part of the check, and the tab says when there were
  any. It is `tpdf hidden` in the window, with the same comparison and the same closing
  sentence; what that comparison can and cannot see is under *Text a page does not show*
  below. It writes nothing.
  <!-- built: file.findHiddenText -->
- **Recognise text: language** sets the language the recogniser is told to expect. It
  lists the languages your computer offers; type a tag such as `de-DE`, a name such as
  `German`, or `automatic` to let the recogniser choose, which is how it starts. The
  choice is remembered, so it is set once. On macOS the list is fixed by the system. On
  Windows a language has to be installed first, in Settings under *Time & language*,
  then *Language & region*; a stock install has English only. If a remembered language
  is no longer there, the text is recognised with the recogniser's own choice and the
  line that reports the copy says so.
  <!-- built: file.recogniseTextLanguage file.recogniseTextLanguage.choice -->
- **Save a copy with a password** writes a copy that cannot be opened without the
  password you type, encrypted with AES-256. You type it twice. The one password opens
  the copy and nothing in it is restricted. A document that already has a password gets
  the new one in the copy. **Save a copy without its password** writes a copy that opens
  for anybody, from a document you opened with its password. Both leave the open document
  and the file it came from as they were, and both include changes you have not saved
  yet. tpdf cannot recover a password that is lost. Preview on macOS does not open a
  document whose password has accented or non-Latin characters; the dialog says so when
  you type one. A document that opens without a password but restricts printing or
  copying keeps those restrictions: tpdf does not remove them.
  <!-- built: file.protect -->
  <!-- built: file.unprotect -->
- **Save a smaller copy** offers four ways to make the file smaller and shows what each
  comes to before you choose: *Keep every picture as it is*, which changes nothing you can
  see, and three that also scale pictures down, for printing (300 pixels an inch), for
  screen and office printing (150) and for reading on a screen (110). Each is listed with
  the size the copy would have. Select one that changes pictures and the dialog shows a
  part of a page as it is now beside the same part as the copy would draw it, at up to
  200% (3,000 pixels on the longer page side), so you see how soft the pictures become and not only a percentage. *Your own
  numbers* sets the resolution and the JPEG quality directly, and whether photographs may
  be stored as JPEG at all. A choice that would not make the file smaller cannot be saved.
  The open document and the file it came from keep every pixel; the copy includes changes
  you have not saved yet, and the dialog compares the file size on disk with a copy that includes those edits. Text and line drawings are never made coarser: only pictures are.
  <!-- built: file.compress -->
- **Save a copy with page numbers** writes a copy with a number on every page, *Page 1 of
  3* at the bottom center unless you change it. The dialog takes the text, with `{page}`
  for each page's number and `{pages}` for the final number printed, so words around them
  make a header or a footer; one of nine positions; the size; the first number; and which
  pages, so a cover can be left out and is then not counted. **Save a copy with a
  watermark** writes a line of text across every page, grey, turned 45 degrees and a third
  opaque, over what is on the page. Text in English, German, French and the like is set
  in Helvetica, which every PDF reader has; Greek, Cyrillic, Chinese, Japanese and Korean
  are set in the Noto Sans fonts tpdf carries, of which only the letters used are embedded.
  Scripts whose letters join or change order, such as Arabic, Hebrew, Hindi and Thai, are
  refused rather than drawn wrong. A page shown turned gets
  its text upright as you see it. tpdf reads the copy back and keeps it only when every
  page holds its line. The open document and its file are left as they were, and the copy
  includes changes you have not saved yet.
  <!-- built: file.addPageNumbers file.addWatermark -->
- **New document from pictures** makes a PDF from PNG and JPEG files, one page for each,
  in the order the panel returns them, and opens it. A page is the picture's own size at
  the resolution its file states, or one point a pixel when it states none. A photograph
  is turned the way its camera recorded it, and a JPEG goes in as the bytes it is, so
  nothing is compressed a second time. It needs no document to be open. The pictures are
  decoded in the same sandboxed worker a document is. The command-line tool can also put
  each picture on A4 or Letter.
  <!-- built: file.fromPictures -->
- **Extract pages to a second file**, naming a range the way you would say it out loud.
  It reads the document and writes elsewhere, so there is nothing to undo and the open
  file is untouched. It refuses a reversed range rather than quietly correcting it. The
  numbers are positions in the file; where the document states the numbers printed on its
  pages, the preview names those too ("printed as i–ii, 1–3"), as do Split document, Go
  to page and the page counter. Digits select file positions. For example, entering 1 selects the first page even
  if its printed label is i. An unambiguous label that the command cannot accept
  directly can suggest a position ("Printed as ii: type 2"). When the file is written
  it says how many pages went into which file. The
  pages left out are left out of the file: their content goes, and so do the pictures and
  fonts that only they used, also when the document keeps every page's in one shared list.
  <!-- built: file.extractPages -->
- **Split a document into several files**, naming the pages to cut after: `3,7` on a
  ten-page document writes three files of 3, 4 and 3 pages. You choose one name and get
  numbered siblings — `report-1.pdf`, `report-2.pdf` — and the name you chose is not
  one of them. It refuses before writing anything if a file it would write is already
  there, because those are names you never saw a dialog for.
  <!-- built: file.splitDocument -->
- **Merge documents**: pick any number of PDFs and get one file holding this document
  followed by all of them. The open document goes in as you have it — edited, marked up,
  with deleted pages gone — and the others go in as they are on disk. Each incoming page
  takes its own size, box and rotation with it even where the file states those on the
  group the page sits in rather than on the page, which is where a naive merge silently
  resizes half a document. Links to specific incoming page objects keep working.
  Links to named destinations are disabled. Incoming bookmarks, name tables and form fields
  are omitted. Layered source PDFs are refused because their visibility settings belong
  to the source document. Like extract, it
  writes elsewhere and changes nothing about what you have open.
  <!-- built: file.mergeDocuments -->
- **Save**, over the open file or to a copy. A save is refused outright if the file changed
  on disk since you opened it — length, modification time and a digest of every byte,
  taken at open and checked again before anything is written. Deleting a page removes the
  bookmarks that led to it and keeps the others; a bookmark under a removed one that leads
  to a page still in the file moves up a level, so no title of a deleted page is left in
  the list. The same holds for the pages you extract. An outline tpdf cannot vouch for —
  one that loops, or that names its pages by number — is still dropped whole. Moving a
  page keeps every bookmark, because a bookmark names a page rather than a position.
  <!-- built: file.save file.saveCopy -->

  A save that only *adds* marks is written as a PDF incremental update: the previous
  revision is left exactly where it is and a few hundred bytes go on the end. Everything
  else — a deletion, a move, a turn, a crop — rebuilds the file beside itself and renames
  it into place, so an interrupted save leaves the original rather than half of a new one.
  The append has no such instant and does not claim one: it writes the body, waits for it
  to reach the disk, then writes the trailer that makes it the current revision, and cuts
  the file back to what it was if anything goes wrong.

  **An encrypted document keeps its encryption, whichever of the two it gets.** Marks are
  appended, and each appended object is encrypted with the key the document was opened
  under. A rewrite — a deletion, a move, a turn, a crop — puts the file's own encryption
  back before writing: the same algorithm, the same permission bits, both passwords, taken
  from the file rather than rebuilt. So the same password opens the result either way, and
  nothing comes out in the clear.

  Two things are still refused, and both say why. A document nobody has unlocked cannot be
  rewritten at all, because there is no key to put back. For **printing**, tpdf refuses to rewrite an encrypted PDF as a page subset. A file that opens without a password can go to the print system whole and unchanged. The Windows print preview can select pages from that job without creating a decrypted intermediate PDF.
  tpdf cannot print a file that requires a password to open.

By default, double-clicking text selects a word. Choose **Double-click text to edit**
in the command palette to open the editor on the text you double-click. A triple-click
still selects a line, and dragging still extends the selection. tpdf remembers the
choice. Choose **Double-click text to select a word** to switch back.

Use **Edit text** or **Edit existing text** in the command palette to choose an
outlined text run on the current page. Adjust the box width and height, font size,
font and wrapping while a live preview shows the actual PDF rendering. Apply keeps
the edit in the document; save writes it. Until you size the box yourself, longer text
grows into the room after the line and moves the rest of the line along. Text that
reaches the page edge wraps onto a new line of its own paragraph, taking the rest of its
line along, and the paragraphs below move down while each keeps its blank line of
separation; on a page full to its foot, each break may give up half of it instead. A link over a line that moves goes with it, and so does an
underline drawn under it; any other annotation or drawing over those lines keeps the edit
from wrapping. Another column of the page ends a line as
the page edge does: its text is never moved along, and a line may use at most half the
space between the columns. On a page without tags, tpdf reads the paragraphs off the lines
themselves and is more careful: a line on its own does not wrap, and an edit that would
move a line away from text set beside it, other than another column, is refused. The editor supports the Latin standard fonts
(Helvetica, Times, Courier), fonts a document names without embedding them, and validated
embedded TrueType, Type 1, CFF (including the CID-keyed CFF that XeLaTeX, LuaTeX and Typst
embed) and uncolored Type 3 vector fonts, including supported ligatures, bounded spacing, quarter-turn text,
colours, page transforms and rectangular clips. Supported tagged paragraphs,
headings, lists and tables, including merged cells and paragraph cells, retain
their structure and page ownership. Matching single-fragment ActualText spans
update their logical text with the visible edit. Unsupported skewed, mirrored
or pattern-filled text can remain read-only beside editable text, and so can letters
outside Latin, such as Cyrillic, that a font's encoding names.
A centred line with no other text on it, such as a slide title, is edited about its
centre and stays centred; right-aligned and justified text stays read-only.
In a numbered or bulleted list from LibreOffice the items' text is edited, while the
bullets, and the hyphens LibreOffice adds at line ends, stay read-only.
Read-only text of that kind still moves down with the paragraphs around it when a line
above it wraps; a header, a footer and a table that states its own size do not.
Supported images and vector artwork remain unchanged. Unchanged Word, LibreOffice, Edge,
Acrobat, PowerPoint, pdfTeX, XeLaTeX, LuaTeX and Typst exports are included in the verified
examples; this does not mean every export from those applications is editable. Where a
producer repeats a span's words as its accessible text, as PowerPoint does, an edit
rewrites that text with the words. Text in
math symbols, in slide background layers and in page stamps stays read-only.
Auto font selection uses the original font when possible. When new characters are
missing from the document's embedded copy of its font, it uses the same font installed on
this computer, if its widths match the document's copy and its licence permits editing,
and embeds only the glyphs the edit needs; otherwise bundled Noto Sans. It also uses Noto
when the document's font does not permit editing. The preview names the font it used, and
says why an installed copy was not. On a computer without the font, the same edit uses Noto.
Text the edit leaves in a font that does not permit editing keeps that font. Regular and bold Noto Sans CJK SC also cover Chinese,
Japanese and Korean characters, using Simplified Chinese glyph forms. CJK edits
embed only the glyphs they use. Replacements must fit the chosen box without crossing
clips or neighbouring content. Automatic table resizing, flow across pages and
complex-script shaping are not supported. Unsupported pages or glyphs are refused.
**Replace** in the find bar changes the match shown and goes to the next, and **Replace all**
changes every match the search found, within the selection if it was confined to one. Each
line is changed as its editor in automatic mode would change it, and one undo takes a
*Replace all* back. Nothing is written until you save. Matches that stay as they were are
counted, with the reason: text that cannot be edited, a match over two lines, a replacement
the line has no room for, or part of a letter, such as the i in İ. Up to 128 changed lines
can wait to be saved. Replacing is off for regular expressions.
Text edits support undo and redo and must be
saved before marking redactions. A page inserted from another file edits the same
way: the edit is checked against the file that page came from, and a save writes it
into that page. A page the document shows twice --- the same page of the same file,
inserted twice --- is refused, because the edit reaches the file and would appear in
both.
<!-- built: edit.editText edit.doubleClickEdit edit.doubleClickSelect -->

## Command-line tool

`tpdf sign`, `tpdf verify`, `tpdf identities`, `tpdf info`, `tpdf text`, `tpdf search`, `tpdf compare`, `tpdf fields`,
`tpdf fill`, `tpdf redact`, `tpdf long-term`, `tpdf timestamp`, `tpdf merge`, `tpdf extract`, `tpdf split`, `tpdf rotate`,
`tpdf reverse`, `tpdf crop`, `tpdf edit`, `tpdf comments`, `tpdf text-runs`, `tpdf render`, `tpdf ocr`,
`tpdf protect`, `tpdf unprotect`, `tpdf page-numbers`, `tpdf watermark`, `tpdf compress`, `tpdf form`, `tpdf images` and
`tpdf hidden` expose document workflows to scripts; `tpdf path` puts the tool on your `PATH` on Windows,
`tpdf explorer` turns tpdf's Explorer thumbnails and preview pane on or off there,
and `tpdf completions` prints a completion script for your shell. The commands do what **Sign document…**, **Document
properties**, the viewer's own text, its form filling, page operations and **Redact and save as…** do in the
window, with the same code: the document is read only by the same sandboxed worker processes,
and every signed, filled or redacted file is
read back and checked before success is reported. Nothing is uploaded, and nothing goes online
except the request `sign --timestamp` makes to the timestamp authority you name and, with
`sign --long-term`, up to 16 revocation requests to the certificate authorities and a second
request to the same timestamp authority for the archive timestamp; `long-term` makes those
revocation requests and that one request to the timestamp authority you name; `timestamp`
makes one request to the timestamp authority you name and, with `--long-term`, what
`long-term` makes after it.

**Installing it.** On macOS the tool is inside the application. Choose **Install
command-line tool…** in the tpdf menu (or the command palette): it links
`/usr/local/bin/tpdf` and `/usr/local/bin/tpdf-cli` to the tool inside `tpdf.app`, and macOS
asks for an administrator password if that folder needs one. **Uninstall command-line
tool…** removes both links. A file already at either path that tpdf did not put there is
left alone. Each of the two commands is greyed, and left out of the command palette, while
it has nothing to do: **Install** once both links run this copy's tool, **Uninstall** when
neither path holds anything. Because it is a link, the
tool updates with the application. On Windows the installer puts `tpdf-cli.exe` beside
`tpdf.exe`, in the folder tpdf is installed in. It installs
for you alone and needs no administrator, and also adds that folder to your `PATH`, so a
terminal opened afterwards runs `tpdf-cli` by name; uninstalling takes it out again. Where
the folder is not on your `PATH`, as after the `.msi` of 26.10.10 and earlier, choose
**Install command-line tool…** once, or run
`tpdf-cli path --add` by its full path: both add the folder to your own `PATH`, not the
computer's. **Uninstall command-line tool…** and `tpdf-cli path --remove` take it out, and
`tpdf-cli path` says whether it is there, and of the two commands the one with nothing to do
is greyed here too. Every other entry of your `PATH` is kept as it
was written. The examples below say `tpdf`; on Windows it is `tpdf-cli`. `tpdf-cli` is
the name that works on both: a script meant for both platforms should use it. (A macOS
installation made before 26.10.2 has only `tpdf`; choose **Install command-line tool…**
once more to add the second name.)
<!-- built: app.installCommandLineTool app.uninstallCommandLineTool -->

```
tpdf help --json
tpdf help redact
tpdf redact --help
tpdf render report.pdf --page 2 --dpi 144 -o page.png --json
tpdf hidden released.pdf --pages 1-20 --json
tpdf ocr scan.pdf -o searchable.pdf --language de-DE --json  # macOS or Windows
tpdf ocr scan.pdf -o searchable.pdf --language de --json     # Linux
NEW=... tpdf protect report.pdf -o locked.pdf --new-password-env NEW --json
KEY=... tpdf unprotect locked.pdf -o open.pdf --password-env KEY --json
tpdf images front.jpg back.jpg plan.png -o album.pdf --paper a4 --json
tpdf compress scan.pdf --dry-run --pictures balanced --preview preview.png --json
tpdf compress scan.pdf -o smaller.pdf --pictures balanced --json
tpdf form letter.pdf -o "letter form.pdf" --fields fields.json --json
tpdf merge cover.pdf report.pdf appendix.pdf -o combined.pdf --json
tpdf extract combined.pdf --pages 1-3,7 -o selected.pdf --json
tpdf split combined.pdf --every 10 -o part.pdf --json
tpdf rotate report.pdf --degrees 90 --pages 2-4 -o rotated.pdf --json
tpdf reverse scan.pdf -o scan-in-order.pdf --json
tpdf crop report.pdf --rect 36,36,500,700 -o cropped.pdf --json
tpdf identities
tpdf sign contract.pdf -o contract-signed.pdf --identity "Jane Doe"
tpdf sign contract.pdf -o contract-signed.pdf --identity 2a144cdb…c74 \
    --visible --page 2 --rect 72,600,220,70 --reason "Approved" --location "Hamburg"
tpdf sign contract.pdf -o contract-signed.pdf --identity "Jane Doe" --visible \
    --rect 72,640,220,60 --text "Digitally signed\n{date}" --date-format "DD.MM.YYYY"
tpdf sign contract.pdf -o contract-signed.pdf --identity "Jane Doe" --visible \
    --anchor "Signature:" --offset 70,-20 --size 180,50 --contact "jane@example.com"
tpdf sign contract.pdf -o contract-signed.pdf --identity "Jane Doe" --timestamp digicert
tpdf sign contract.pdf -o contract-signed.pdf --identity "Jane Doe" --timestamp sectigo --long-term
tpdf long-term received-signed.pdf -o received-kept.pdf --timestamp digicert --json
tpdf timestamp invoice.pdf -o invoice-stamped.pdf --timestamp digicert --long-term
tpdf verify contract-signed.pdf other.pdf
tpdf verify --strict --json *.pdf
tpdf verify --strict --accept-timestamps invoice-stamped.pdf
tpdf info report.pdf
tpdf info --json *.pdf
PDF_PASSWORD=… tpdf info --password-env PDF_PASSWORD locked.pdf
tpdf text report.pdf --pages 1-3,7 -o report.txt
tpdf text --json report.pdf
tpdf search report.pdf --text "North Pier"
tpdf search *.pdf --pattern '\d+\.\d\d m' --whole-word --json
tpdf compare contract-v1.pdf contract-v2.pdf
tpdf page-numbers report.pdf -o numbered.pdf --pages 2-12
tpdf watermark report.pdf -o draft.pdf --text DRAFT
tpdf fields --json application.pdf
tpdf fill application.pdf -o filled.pdf --values answers.json
some-script | tpdf fill application.pdf -o filled.pdf --values - --json
tpdf fill application.pdf -o filled.pdf --values answers.json && \
    tpdf sign filled.pdf -o signed.pdf --identity "Jane Doe"
tpdf redact statement.pdf -o statement-redacted.pdf --text "Jane Doe" --text "4711-0815"
tpdf redact letter.pdf -o letter-redacted.pdf \
    --pattern '[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}'
tpdf redact invoice.pdf -o invoice-redacted.pdf --case-sensitive \
    --pattern '\b[A-Z]{2}[0-9]{2}(?: ?[A-Z0-9]{4}){3,7}(?: ?[A-Z0-9]{1,3})?\b'
tpdf redact scan.pdf -o scan-redacted.pdf --regions boxes.json --dry-run --json
```

`tpdf search` prints every match with the words around it, one line per match, as
`page: text` — or `file:page: text` when several documents are given. It finds what the
window's find bar finds and what `redact` would remove, and takes the same `--text`,
`--pattern`, `--case-sensitive` and `--pages`, so a line can be tried with `search` and then
run with `redact`; `--whole-word` is the find bar's whole-word switch. A phrase that runs
over a page break is found and listed on the page it starts on. A page with no text at all —
a scan — is named on stderr, because nothing can match there and silence would read as
"not in the document". Search also names pages where the extractor guessed characters or could not
check every font mapping. A visible word on those pages may be missed. It exits 1 when nothing matched, so `tpdf search … && …` works in a
shell, and stops with a refusal past 10,000 matches in one document.

`tpdf compare <old.pdf> <new.pdf>` prints what changed in the words from the first document
to the second, one line per change, in `wdiff`'s notation: the page each side is on, a few
words both share, then the first document's words in `[-…-]` and the second's in `{+…+}`:

```
1 -> 1: Payment is due within [-30-]{+45+} days of the invoice
2 -> 2: carries interest at the [-statutory-] rate.
```

It compares what the window's **Compare with** compares and lists the same changes. Only the
words are compared — pictures, drawings, colours, fonts and the position of a line are not,
and stderr says so on every run — so text that only moved to another line or page is no
change, and a change of case is one. A page with no text is named on stderr. It exits 1 when
the words differ, as `diff` does, and 0 when they are the same. A document with no text on
any page, such as a scan, has no words to compare, and is refused with exit 3 rather than
reported as the same. Where only some pages are scans, the words that stand where the other
document has such a page are not compared, since the page may hold them: stderr says how many,
`--json` gives `words_not_compared` for each document, and the run exits 1, because the change
may be on that page. Past 10,000 changes the list is cut and stderr says how many there were.

`tpdf page-numbers <in.pdf> -o <out.pdf>` writes a copy with *Page 1 of 3* at the bottom
center of every page, and `tpdf watermark <in.pdf> -o <out.pdf> --text DRAFT` one with the
text across every page, grey, at 45 degrees and a third opaque. They are the window's two
*Save a copy with...* commands and the same writer, with different starting values; every
option changes either. `--text` takes `{page}` and `{pages}`, so `--text "Confidential -
{page}" --position top-right` is a header. `--position` is one of `top-left`, `top-center`,
`top-right`, `middle-left`, `center`, `middle-right`, `bottom-left`, `bottom-center` and
`bottom-right`; `--size` is in points, `--margin` the distance from the edges in points,
`--color` red, green and blue from 0 to 1; `page-numbers` takes `--start`, the first
number, and `watermark` takes `--angle` in degrees and `--opacity` from 0 to 1. `--pages`
chooses the pages, and numbering advances only on those pages. With two selected pages and
`--start 7`, `{page} of {pages}` prints "7 of 8" and "8 of 8". Latin-1 text is set in
Helvetica; Greek, Cyrillic, Chinese, Japanese and Korean in subsets of the bundled Noto Sans
fonts. Arabic, Hebrew, the Indic scripts, Thai and the like are refused with nothing written.
Each page written to is
read back from the staged copy and must hold its line, or nothing is published.

**Marking what a search finds.** `--annotate highlight` (or `underline`, `strikeout`,
`squiggly`) prints an edit plan with one mark per match in place of the list, and `edit`
applies it, so highlighting every occurrence of a phrase is one line:

```
tpdf search report.pdf --text "North Pier" --annotate highlight --color 1,0.9,0.2 \
  | tpdf edit report.pdf --plan - -o marked.pdf
```

`--color` is red, green and blue from 0 to 1; without it the marks take `edit`'s default.
The plan holds at most 1,000 marks and includes the SHA-256 of the searched document.
If the input bytes change before `edit`, it refuses the plan and leaves the output untouched. Nothing is printed when
nothing matched. Matches must have usable positions entirely within the displayed page.
Use a highlight for turned text. Underline, strikeout and squiggly require text that is
upright on the displayed page. With `--annotate --json`, a successful search prints the same
plan. An input-file failure prints a search report with a per-file error. A mark the planner
cannot create returns a top-level error with `kind` set to `annotation`.

**Reading from a pipe.** `info`, `verify`, `text`, `search`, `compare` and `fields` take `-` for the
document and read it from standard input: `curl -s https://example.org/a.pdf | tpdf text -`.
`render` also accepts a PDF on standard input and can write its PNG to a named file
or to standard output.

**Completion.** `tpdf completions bash`, `zsh`, `fish` or `powershell` prints a completion
script for the commands, each command's options and file names, under both names of the
tool. Load it from your shell's start-up file:

```
source <(tpdf completions bash)                                   # ~/.bashrc
source <(tpdf completions zsh)                                    # ~/.zshrc, after compinit
tpdf completions fish | source                                    # ~/.config/fish/config.fish
tpdf-cli completions powershell | Out-String | Invoke-Expression  # $PROFILE
```

`tpdf help <command>`, or `--help` alone after a command, prints that command's summary and
options alone. Beside other words `--help` is refused with exit code 2 and nothing runs, since
it may be a file of that name from a shell's `*`; put `--` before file names to read it as one. A mistyped command is answered with the nearest one.

An answers file for `fill` is one JSON object of full field names and answers:

```json
{
  "applicant.name": "Jane Doe",
  "applicant.consent": true,
  "delivery": "Express",
  "extras": ["Insurance", "Tracking"]
}
```

`redact --regions -` reads a regions array from stdin (at most once per command).
Use `./-` for a file literally named `-`. Put options before `--` to pass an input
filename that begins with a dash.

A regions file for `redact` is one JSON array of rectangles, each on a page counted from 1,
measured as `sign --rect` measures one — `[x, y, w, h]` in points from the top-left corner of
the page as it is displayed:

```json
[
  { "page": 1, "rect": [72, 96, 220, 14] },
  { "page": 3, "rect": [300, 540, 120, 40] }
]
```

- **`identities`** lists the certificates in your keychain (macOS), your personal
  certificate store (Windows), or on Linux on a smart card or token through PKCS#11 and in the
  certificate files added with `identities --add`, that have a private key: the ones that can sign a document, and
  the ones that cannot with the reason — expired, not yet valid, a key tpdf does not sign
  with, or issued for something else, such as code signing or a web server. The rules are
  the application's. Under each certificate it prints the SHA-256 and the SHA-1 of the
  certificate; the SHA-1 is the thumbprint that `certmgr` and `Get-ChildItem Cert:` show
  on Windows.
- **`sign <in.pdf> -o <out.pdf> --identity <subject | SHA-256 | SHA-1>`** signs with one of them.
  `--identity` takes the certificate's subject exactly as `identities` prints it (its
  common name, when it has one), its SHA-256 in hex, or its SHA-1 thumbprint in hex,
  capitals or not. A subject that two certificates able to sign share is refused, and both
  are listed with their SHA-256, because tpdf does not choose a key for you. The original is
  never changed; `-o` must name a new file unless `--force` is given. `--visible` draws the
  signature on a page: `--rect x,y,w,h` in points from the top-left corner of the page as it
  is displayed, `--page N` counted from 1 (1 by default). `--anchor TEXT --size w,h` places
  it beside text on that page instead of at a rectangle you measured: the signature's
  top-left corner is the top-left corner of the text, moved right and down by
  `--offset dx,dy` (either may be negative), and `--size` is its width and height. The text
  is found as the viewer's search finds it, so case is ignored. Text that is on the page
  more than once is refused with the count, because tpdf does not choose a place for you;
  `--anchor-match N` chooses one, counted from 1 in reading order. A line of six
  underscores holds `___` twice, so a label such as `Signature:` is a steadier anchor than
  underscores, and a line that is drawn rather than typed is not text and cannot be found.
  Text that is not on the page ends the command with exit code 3 before any certificate or
  key is asked for. `--rect` together with `--anchor` is refused. Your saved signature image is drawn
  beside the words unless `--no-image` is given, `--lines label,name,date` chooses which of
  the three lines appear, and `--reason` and `--location` are drawn and written into the
  signature. Without `--visible` they are written and nothing is drawn. `--contact` writes
  how to reach the signer into the signature (`/ContactInfo`) and is never drawn. `--field NAME`
  signs an empty signature field the document already has, one `tpdf form` or another
  program made: the signature is written into that field and no field is added, and with
  `--visible` it is drawn in the field's rectangle, so `--rect`, `--page` and `--anchor`
  are left out. A field that asks its signer to lock fields is signed with that lock; one
  that sets requirements its signature has to meet is refused. `tpdf fields` lists the names. `--text` draws your own lines instead of the standard ones: `{name}`, `{date}`,
  `{reason}` and `{location}` are replaced by the certificate's name, the signing time, and
  the reason and location you gave, `{{` and `}}` are a brace each, the two characters `\n`
  start a new line, and `--text` may be given more than once, each adding lines. With
  `--text` a reason or location is drawn only where the text asks for it, and is written
  into the signature either way; `--text` with `--lines` or with `--hide` is refused, and so
  is a text that asks for a reason or location you did not give. The text is drawn in
  Helvetica, so it is limited to Latin-1 characters and to 16 lines. `--date-format` says
  how the date is written, in the standard date line or in `{date}`: `YYYY`, `MM`, `DD`,
  `HH`, `mm` and `ss` are replaced and every other character is kept, so `DD.MM.YYYY`
  writes `01.10.2026`. The time is UTC, and the default is `YYYY-MM-DD HH:mm:ss UTC`. `--image <file>` draws a PNG or JPEG file instead of the saved image, for this
  signature only: the saved image is neither read nor changed, so a script's result does not
  depend on what a computer has saved. The file is held to the limits of an image imported
  in the application (10 MB, 8 megapixels, no animation), trimmed of its transparent margins
  and scaled down to at most 512 by 256 pixels. A file that is missing or is not such an
  image ends the command with exit code 3 before any certificate or key is asked for, and
  `--image` together with `--no-image` is refused. `--hide reason,location` writes the ones
  it names into the signature without drawing them, which keeps an appearance that is an
  image alone (`--lines ""`) free of text; nothing is hidden unless `--hide` names it.
  Those options need `--visible`, and are refused without it rather than dropped. `--timestamp` adds an RFC 3161 timestamp from `digicert`, `sectigo`,
  `globalsign` or an `http://` or `https://` address you give: tpdf sends that authority a
  hash of the new signature and a random number, nothing of the document, and writes the
  signed copy only if a timestamp comes back whose own signature checks out, covers this
  signature and answers this request. Otherwise nothing is written and the exit code is 3;
  run it again without `--timestamp` to sign without one. Without `--timestamp` nothing is
  sent anywhere. Nothing is written either if the authority's certificate does not chain to a
  root this computer trusts for timestamping, since over plain `http://` somebody on the network
  could substitute a timestamp from an authority of their own; `--allow-untrusted-timestamp`
  keeps such a timestamp, for a private authority, and it then reads as not trusted. On Windows,
  which fetches most roots only when they are needed, tpdf first lets the system fetch a root on
  Microsoft's list for that authority, so a new computer can sign with any of the three. `--long-term`, which needs `--timestamp`, also fetches the revocation
  data for the signer's certificate, the timestamp authority's and the certificates above them
  from their certificate authorities, checks it, and adds it with those certificates to the
  document (PAdES B-LT), then asks the same timestamp authority for an archive timestamp over
  the whole (PAdES B-LTA), so the signature stays checkable after the certificates expire, the
  timestamp authority's included; the signature's `revocation` reads `good` afterwards, for the
  signer and for the authority, and the archive timestamp is the file's last signature field.
  Nothing is fetched unless the timestamp authority's certificate chains to a root this
  computer trusts for timestamping, since the addresses asked come from its certificates. If
  it does not, a certificate names nowhere its data is published, an authority does not
  answer, or an answer does not check out, nothing is written, the exit code is 3, and the
  message says to run it again without `--long-term`; a certificate its authority says is
  revoked is exit 3 too, and no advice to sign without the data. If tpdf's own worker fails
  while adding the data, nothing is written and the exit code is 4. `--lock` writes into the
  signature that nothing may change after it, so a reader that checks signatures reports a
  later change as one the signer did not permit; nothing stops a program from writing to the
  file. Validation data and document timestamps can still be added, so `--long-term` and
  `long-term` work on a locked document; a further signature is refused with exit code 3,
  by `sign` as by other signing tools. The summary says the document is locked, and
  `verify` reports the signature with `lock` 1. A certified document already says which
  changes are permitted, so `--lock` is refused on one with exit code 3: sign it without
  `--lock`.
- **`long-term <signed.pdf> -o <out.pdf> --timestamp <authority>`** adds long-term
  validation data, and an archive timestamp, to a document that is already signed — by
  anybody; no `--identity` and no key. It asks the certificate authorities about the
  certificate of every signature and of every timestamp in the document, and the ones above
  them, adds the answers and the certificates (the `/DSS`), and asks the authority
  `--timestamp` names for a document timestamp over the whole (PAdES B-LTA). `--timestamp` is
  required and takes what `sign --timestamp` takes; nobody is asked that the line does not
  name or the document's certificates do not. The copy is the input with two revisions
  appended, written only when tpdf's reading of it says every signature the input held is
  still intact, with no page changed after it, and every certificate asked about reads `good`
  from the document's own data; the written file is then read back and held to the same.
  **All of the document's signatures are covered or nothing is written**, and each refusal
  names the signature and the reason: no signature at all, an encrypted document, a
  signature or timestamp that does not verify, a certification with no changes permitted, a
  signer or timestamp authority this computer does not trust (nothing is fetched for it), a
  certificate that publishes no revocation data, has expired or is revoked, an authority that
  does not answer, or more than 8 certificates to ask about. Certificates are judged now: one
  revoked since the signature was made is refused, also where the signature's timestamp is
  earlier. Run on its own result, it adds a further archive timestamp and the data for the
  previous one's authority, and writes nothing the document already holds --- **while the
  certificates involved are still valid**: once a signer's or an authority's certificate has
  expired the run is refused, so the next archive timestamp has to be added before that day.
  A document that needs a password is refused as encrypted, and one whose validation data
  already holds as much as tpdf reads is refused before anything is fetched. Whether this
  computer trusts a signer is not changed by any of this, and `verify` still says it.
- **`timestamp <in.pdf> -o <out.pdf> --timestamp <authority> [--long-term]`** adds a
  document timestamp (RFC 3161, `ETSI.RFC3161`) over the whole of a document that holds no
  signature and no timestamp yet: it attests that the document existed as it is at that
  moment, and names no signer. No `--identity` and no key. `--timestamp` is required and takes
  what `sign --timestamp` takes; the authority's answer is checked as `sign --timestamp` checks
  it, and an authority this computer does not trust for timestamps is refused, since its
  timestamp would attest nothing here. The copy is the input with one revision appended, read
  back after writing: the timestamp intact over the whole file, and nothing else signed in it.
  A document that already holds a signature or a timestamp is refused with exit code 3, and
  `long-term` is what adds to it; so are an encrypted document and one certified with no
  changes permitted. **`--long-term`** goes on, in the same run and with one file written, to
  what `long-term` adds: validation data for the timestamp's authority and an archive
  timestamp over the whole (PAdES B-LTA), held to every rule `long-term` holds a document to.
- **`verify <file.pdf>...`** says, for every signature, whether it is intact and whether this
  computer trusts its signer, in the words of the application's properties dialog — and, for
  a signature carrying an RFC 3161 timestamp or a document timestamp, whether the timestamp
  checks out and covers it, and whether this computer trusts the authority that made it —
  and what the revocation data the document itself carries says about each certificate, and
  about every certificate above the signer's and the authority's.
  For a CAdES signature that holds it also names the **PAdES level** it has the parts of —
  `B-B`, `B-T`, `B-LT` or `B-LTA` — as the properties dialog does under Format. The level is
  read from the answers above and is never rounded up: an archive timestamp over a signature
  whose revocation data does not answer for every certificate is `B-T`. Validation data first
  added after the archive timestamp can establish `B-LT`. A timestamp over that data is required
  for `B-LTA`. Each answer states that full conformance is untested.
  Nothing is fetched to check a signature, so a document carrying no revocation data is
  reported as not checked for it. When a signature carries an intact timestamp from an
  authority this computer trusts, its signer is judged at the time that timestamp attests
  rather than now. `--strict` makes the exit code 1 unless every document has at least one
  signature and every signature is intact, trusted (now or at an attested time), and neither
  its certificate nor any above it is shown revoked by the document's own data before that
  time. A document carrying no revocation data still passes, as nearly every signed document
  would otherwise fail. A timestamp whose authority's certificate has since expired still counts
  when an archive timestamp later in the document, from an authority this computer trusts,
  attests it existed while that certificate was in force. A document with a document timestamp
  and no signature fails `--strict`: a timestamp names nobody. **`--accept-timestamps`**,
  given with `--strict`, lets such a document pass when every document timestamp in it passes
  as a signature would (intact, trusted now or at an attested time, not shown revoked) and
  nothing after the **first** of them touches a page other than by listing a timestamp with
  nothing to draw: what `timestamp --long-term` writes passes. The first and not the last,
  because anybody can get a timestamp for any bytes, so a later one does not answer for a page
  rewritten before it; without `--json`, `verify` then prints a line beginning *After the first
  timestamp:* under a document that fails for it. A document with neither a signature nor a
  timestamp still fails, and a document with a signature is judged as without the flag.
  `--strict` also fails a document
  when something appended after its last intact signature could not be read, or touches a page
  other than by listing, among that page's annotations, a signature in the document's form made
  over that append, or a document timestamp whose field has nothing to draw. A signature field
  nobody signed is such a change, since its appearance can paint over the page, and a timestamp
  does not answer for a page rewritten before it, since anybody can get one for any bytes.
  `--strict` fails a document whose signature fields could not all be read, too: past tpdf's
  bound on signature fields, or with a form field it could not read, the list may be missing
  the one signature that is not intact. `verify` says so under the document and on stderr.
  A change to the document's optional-content configuration, to `/NeedAppearances`, to what it
  does on opening (`/OpenAction`, `/AA`) or to the scripts or files in `/Names` touches every page. Validation data and an archive timestamp are not such a change.
  **`--strict` is not proof that a signed page looks as it did.** It compares how `lopdf` reads
  the file before and after the append, and PDFium, which draws the page, can read a crafted
  file differently. Treat a pass as a check for honest appends and ordinary mistakes. For a document
  that matters, read what the signature covers: keep the file's first bytes up to its size less the
  signature's `appended_bytes`, and read that copy. To see whether the current file shows
  the same, `render` each page of both and compare the images; `compare` alone will not do, because it
  compares only the words, so a changed picture or moved text reads as no difference. Different images
  are expected where a later signature draws on the page. Without
  `--json`, `verify` prints a line beginning *After the last signature:* under such a
  document. Under every signature that something was appended after, it prints the properties
  dialog's *Appended* row: what arrived, and what it did to pages. `--json` carries the same
  as each signature's `appendix`.
  On Windows, which fetches most roots only when they are needed, a sound signature can read as not
  trusted on a new computer, because `verify` goes online for nothing. `--fetch-roots` lets Windows
  fetch the roots this document's signatures and timestamps need, from Microsoft, and then reads the
  document again. Nothing of the document is sent, a certificate somebody issued to themselves
  stays not trusted, and the root stays on that computer. Without it, `verify` says on stderr that the flag exists
  whenever a root may be missing, and `--strict` fails. It does nothing on macOS and Linux. The
  properties dialog offers the same as a button.
- **`info <file.pdf>...`** describes each document as the properties dialog does: its pages
  and their sizes, PDF version, the metadata in its `/Info` dictionary, encryption and what it
  permits, whether it is tagged, the conformance its XMP metadata claims (PDF/A, PDF/UA, PDF/X
  — claimed, never checked), attachments, its form, and its signatures exactly as `verify`
  reports them. A document that needs a password it was not given is reported as locked, and
  `info` still exits 0.
- **`text <file.pdf>`** prints the document's text in the order it is read — the text the
  viewer's search, selection and screen-reader layer are built on, in the viewer's order: the
  document's own tags where they cover every visible character on the page, and otherwise the
  order the viewer recovers from the layout, which reads a two-column page one column after
  the other. One line per line of the page; each page ends with a form feed, as `pdftotext`
  ends them. `--pages 1-3,7` reads only those pages, counted from 1 (a range may not run
  backwards, and a page past the end is refused); `-o <out.txt>` writes to a file instead of
  the terminal, which must not exist unless `--force` is given. The text of annotations —
  a signature's visible appearance, a comment — is not the page's and is not included.
- **`fields <file.pdf>`** lists the document's form fields, as the window's form filling reads
  them: each one's full name (its ancestors' names and its own, joined by periods — the name
  `fill` takes), its kind, its current value in the form `fill` takes an answer, the options of
  a radio group or a choice, and whether it can be filled and, when not, why: read-only, a
  password, file-select, comb or rich-text field (one holding formatted text), hidden, or a kind tpdf does not fill, such as
  a signature field. Two distinct fields with the same full name are listed as uneditable
  because `fill` addresses them by name. A document with an XFA form is refused: tpdf neither reads nor fills one.
- **`fill <in.pdf> -o <out.pdf> --values <answers.json>`** fills the form and writes the result
  as a new file; `--values -` reads the answers from standard input. An answer is a string for
  a text field, `true` or `false` for a checkbox, an option's **export value** for a radio group
  or a single choice (or `null` to clear it), and an array of export values for a list that
  takes several; a dropdown that takes text of its own also takes any string. **All or
  nothing**: every answer is checked first, and a name no field has, a name two fields share,
  a field that cannot be filled, a wrong type, an export value no option has or two options
  share, a character the form's font cannot draw (answers are drawn in Helvetica, which covers
  Western European text), an answer longer than the field allows, a line break in a one-line
  field, or an answer that does not fit visibly are all reported at once — and one of them
  means nothing is written. The copy is written by the application's own save, with an
  appearance for every answer so any reader shows it, and read back: if any answered field
  does not say what was asked, or any other field changed, nothing is given the output's name
  and the exit code is 4; a file `--force` would have replaced is left as it was. **A signed document is refused**, because filling rewrites the document and would
  invalidate its signatures; fill the unsigned form, then sign the filled copy with `sign`.
  `-o` must name a new file unless `--force` is given.
- **`redact <in.pdf> -o <out.pdf>`** removes text and pictures from the document and writes
  the result as a new file, with the window's redaction: the same removal, the same checks of
  the written file, and the same verdict, in the same words. `--text` finds what the viewer's
  **Find** finds — case ignored, a line break or a run of spaces matching one space, a soft
  hyphen ignored — and `--pattern` is a regular expression (Rust's `regex` syntax) run over that
  same text: one space for each run of whitespace, so `\n` never occurs and `^` and `$` are the
  page's start and end, not a line's; case is ignored unless `--case-sensitive`, which applies
  to both. Each may be given as often as needed, with `--regions <file.json>` for what a search
  cannot find, such as a signature drawn as a picture. A match is marked as the window's **Mark
  all matches for redaction** marks it, one rectangle for each line it runs over, and more than
  500 matches in one run are refused rather than marked partly. `--pages 1-3,7` limits the
  search, not the regions file. A text or pattern search refuses a selected page with extracted
  characters whose mapping is guessed or could not be checked (exit 3). The error identifies the
  page. A regions-only request works independently of character mapping. **What goes is the characters in a rectangle, where tpdf can prove which those are**, and
  the rest of the line stays in place. Where it cannot, it removes the whole run of text the
  document drew in one piece, which is often the whole line, and what is drawn after that run
  stays where it was; the report says what each page's removal takes. The copy is
  then read back: searched for every removed string, searched again for every `--text` and
  `--pattern`, and each removed area rendered and read by the system's text recogniser to prove
  nothing legible is left, before the boxes are drawn. **Exit code 0 with a copy written
  means every check proved it clean; 1 means the copy was written and could not be proved clean**, with
  every reason — a line the removal could not take, a copy still found elsewhere, an area the
  recogniser could not read back. The file is kept either way; treat a copy that exits 1 as
  unredacted until you have checked it. `--dry-run` writes nothing (and needs no `-o`) and
  reports what would be marked and taken. `--fill black|white|red` is the colour of the boxes
  drawn over what went; black unless you name another, and a white box cannot be seen on
  white paper, so a reader of that copy does not see that anything was removed. A query that matches nothing is not an error: the
  report says so, nothing is written and the exit code is 0, so read `written` (or the plain
  output's *Nothing matched*) before taking the file under `-o` for this run's. With `--force`
  over a file already under that name, the run is refused instead (exit 3): the file is left
  as it was and stderr says it is not this run's copy, so `redact ... --force && send` cannot
  send an earlier run's file.
  A match only some of whose characters have a position on the page is marked where it can be
  and withholds the verdict, as one with no position at all does. **A signed document is refused**, because redacting
  rewrites the document and invalidates every signature; `--invalidate-signatures` redacts it
  anyway and says how many signatures the copy no longer carries intact. A document with an XFA
  form is refused, as the window refuses it. `-o` must name a new file unless `--force` is
  given.

**Page operations.** `merge` takes two or more inputs and preserves argument order.
A tagged PDF can be the first input. Merging or inserting pages from another
tagged PDF stops before publication because the incoming accessibility structure
cannot yet be carried across. When the first PDF has a form, its fields stay editable. Fields on appended pages
keep their saved appearance as static annotations. If an incoming widget lacks a
usable appearance, the merge stops and preserves any existing output.
`extract --pages` selects pages in document order, each once: `3,1,1` means pages 1
and 3. `split --every N` writes groups of N consecutive pages (default 1); the last
may be shorter. `-o part.pdf` produces `part-1.pdf`, `part-2.pdf`, and so on, never
`part.pdf` itself. At most 10,000 split files are allowed per command.
`rotate --degrees 90|180|270` adds a clockwise turn to the selected pages' existing
rotation. `crop --rect x,y,w,h` uses points from the top-left corner of each page as
currently displayed; the rectangle must fit every selected page. Crop hides content;
it does not remove it and must not be used for redaction. Rotation and crop apply to
all pages unless `--pages` selects some. Page selections are limited to 100,000 pages.

These commands require `-o` and preserve their inputs, including when an output is a link
to an input. They refuse signed documents, or documents whose signatures could not
be fully enumerated, unless `--invalidate-signatures` explicitly permits rewriting
them. A merge checks every input for signatures. `--password-env` supplies the first
input's password; its encryption is preserved in the output. Additional merge inputs
must be unencrypted, since one output cannot preserve different encryption settings.

Page outputs are staged beside their destinations, then opened in fresh sandboxed
workers to check page counts, displayed sizes and encryption before publication.
An existing output is refused unless `--force` is given; symbolic links and directories
are refused even with `--force`. Without `--force`, a file appearing during
processing is preserved. On filesystems without exclusive rename or hard links,
tpdf exclusively creates the destination and copies into it. A failed copy can
leave a partial output. Split stages and checks all parts before publishing any.
If a later part fails to publish,
earlier parts remain and the report lists exactly those files. It has `complete: false`
and a non-null `error`; scripts must check both the exit code and report. Staging
failures publish nothing and leave any existing outputs intact.

**JSON edit plans.** `tpdf edit input.pdf --plan edits.json -o output.pdf --json`
applies an ordered plan through the GUI's editing model and sandboxed writer. Use
`--plan -` to read JSON from stdin. The request is bounded to 1 MiB and 1,000
operations. Unknown fields, unknown operations and unsupported schema versions
are refused. An invalid operation publishes nothing, including with `--force`.
`--dry-run` validates the plan without writing; it does not promise that a later
write will succeed. Output protection, signature consent and encryption preservation
follow the page commands above. Saved page sizes and encryption are read back
before publication; this is not a redaction-verification claim.

```json
{
  "schema": 1,
  "operations": [
    {"op": "move_page", "page": 3, "to": 1},
    {"op": "delete_page", "page": 2},
    {"op": "insert_blank", "after": 1, "width": 595, "height": 842},
    {"op": "annotate", "page": 2, "kind": "note",
     "rect": [30, 40, 20, 20], "text": "Review this page", "author": "Reviewer"}
  ]
}
```

Pages are **one-based positions immediately before each operation**. `move_page`
uses the final destination position; `insert_blank` uses `after: 0` for the front.
Blank dimensions are positive points, at most 14,400 each. `rotate` takes `page`
and `degrees` (90, 180, 270 or their negatives), added to existing rotation.
`undo` and `redo` operate within this plan and refuse when there is nothing to undo
or redo. No intermediate PDF is published.

`annotate` supports `highlight`, `underline`, `strikeout`, `squiggly`, `note`,
`square`, `ellipse`, `textbox`, `stamp`, `ink`, `line`, `arrow`, `polygon`, `polyline` and `link`. Its `rect` is
`[x,y,width,height]` in points from the current displayed page's top-left corner.
Ink takes `strokes`, an array of flat `[x,y,x,y,...]` arrays. Lines and arrows take a
single stroke with two points. A polyline needs at least two points and a polygon needs
at least three, each in one stroke. A link takes a rectangle and a destination in
`text`, such as `"2"` for the current second page or an HTTPS URL. An internal link
keeps its destination when pages move. Saving a link whose target was removed or
excluded from an extraction is refused. `stamp`
requires a `stamp` value of `approved`, `confidential`, `draft` or `final`.
Optional `color` is RGB in 0..1 (default red), `width` is the stroke width in
points (0.25 to 24, default 2.5), `text` is the note or text-box body, and `author` names its author.
The text is limited to 4,000 characters and author to 120. Geometry must fit the
page. Signature images and replies are not supported by this edit schema.

`tpdf comments input.pdf --json` lists existing annotations, including their
`object` identities. `rewrite_comment` takes `page`, `object` and `text`;
`delete_comment` takes `page` and `object`. Read identities again after saving:
a rewrite may renumber PDF objects. A null object cannot be edited this way.
A comment scan with limits returns a detailed report and exit 1, never a complete
empty list. Annotation readback can therefore serve as an assertion in a test.

`tpdf text-runs input.pdf --page 1 --json` lists supported original text runs.
A `replace_text` operation takes `page`, `operator`, `revision`, `original` and
`replacement`: return the inspected run's operator and text and the report's
32-byte revision. The worker rejects stale revisions, changed original text,
unsupported glyphs and replacements that do not fit the original space.

An optional `font` gives the replacement the box the editor opens on that run:
the run's own width and size, one line, free to grow into the room after it.
`"auto"` keeps the document's font and sets characters it lacks, or a font that
does not permit editing, in Noto Sans; `"original"` refuses instead. A plan
without `font` that is refused for either reason says so in its message. The other
values name the font outright: `noto_sans`, `noto_sans_bold`, `noto_sans_italic`,
`noto_sans_bold_italic`, `noto_sans_cjk_sc` and `noto_sans_cjk_sc_bold`. The
editor's automatic mode also tries an installed copy of the document's font;
the command line does so only for an operation with `"font":"auto"` and
`"installed":true`, so a plan without it gives the same result on every computer. The
report says which font each such operation was set in: `"auto"` on a font that
does not permit editing reports `Noto Sans (the document's font does not permit
editing)`, and on a font that has every character it reports that font's own
`/BaseFont` name. Width,
height, size and wrapping are not yet part of the edit schema. Use `tpdf text`
to inspect the saved result.

A `find_replace` operation takes `find` and `replace`, and optionally `match_case`,
`whole_word` and `installed` (as above, `false` by default). It replaces every match in the
text of the pages the plan has at that point, line by line, in the font `"font":"auto"`
gives. A match it has to leave is counted with its reason and does not fail the plan:

```json
{"op": "find_replace", "find": "draft", "replace": "final", "whole_word": true}
```

Text editing is not redaction; use `redact` for confidential content.

**Python API.** Install the client from [PyPI](https://pypi.org/project/tpdf-client/):

```
pip install tpdf-client
```

It starts the command-line tool, so the application has to be installed as well; on Linux
that is the `.deb`, which puts `tpdf-cli` on the `PATH` (the AppImage does not).
The examples using `compare()`, `page_numbers()`, `watermark()`, `reverse()`, `print()`
or `long_term()` require the checkout client. Run `uv pip install ./api/python` from the
repository and use the CLI built from that checkout.
The client has no runtime dependencies and requires Python 3.10 or newer.

```python
from tpdf_client import Tpdf

pdf = Tpdf()  # Or Tpdf("/path/to/tpdf-cli", timeout=60)
result = pdf.edit("input.pdf", "output.pdf", [
    {"op": "rotate", "page": 1, "degrees": 90},
    {"op": "annotate", "page": 1, "kind": "note",
     "rect": [30, 40, 20, 20], "text": "Automated review"},
])
assert result["written"]
assert pdf.comments("output.pdf")["comments"][0]["body"] == "Automated review"
```

For visual assertions, render a saved document without opening a window:

```python
image = pdf.render("output.pdf", "page.png", page=1, dpi=144)
assert image["width_px"] > 0 and image["height_px"] > 0
```

`help()`, `info()`, `text()`, `text_runs()`, `fields()`, `comments()`, `fill()`,
`edit()`, `render()`, `ocr()`, `images()`, `compress()`, `add_fields()`, `protect()`, `unprotect()`, `page_numbers()`, `watermark()`, `verify()`, `merge()`, `extract()`, `split()`, `reverse()`, `rotate()`,
`crop()`, `redact()`, `identities()` and `sign()` return parsed reports. `search()` and `mark_matches()` are described below. Page helpers accept `force=`, `password=` and
`invalidate_signatures=`; page ranges count from 1 and select pages once in document
order. Cropping hides content and is not redaction.

```python
pdf.merge(["first.pdf", "second.pdf"], "combined.pdf")
pdf.extract("combined.pdf", "selected.pdf", pages="1-3,7")
pdf.rotate("selected.pdf", "rotated.pdf", degrees=90, pages="2")
pdf.crop("rotated.pdf", "cropped.pdf", rect=[20, 30, 200, 300], pages="1")
parts = pdf.split("combined.pdf", "part.pdf", every=2)
assert parts["complete"]
for part in parts["outputs"]:
    assert pdf.info(part["path"])["files"][0]["document"]["pages"] == part["pages"]
```

`verify(..., strict=True)` raises `CommandError` when any input is unsigned or any
signature is not intact and trusted, or pages were rewritten after the last signature;
its report remains available on the exception.
A failed split can leave published parts: inspect `CommandError.report["outputs"]`
when that report contains an output list. An error does not imply rollback.

`search()` takes the same terms and returns where they are, without writing anything.
Finding nothing is an empty list, not an error:

```python
for file in pdf.search("a.pdf", "b.pdf", texts=["PRIVATE-731"])["files"]:
    print(file["path"], [(match["page"], match["hit"]) for match in file["matches"]])
```

`compare()` takes two documents, the older first, and returns what changed in their words.
The words are equal when there are zero changes and both sides report zero uncompared words.

```python
report = pdf.compare("contract-v1.pdf", "contract-v2.pdf")
if any(side.get("words_not_compared") != 0 for side in (report["old"], report["new"])):
    print("Comparison incomplete")
elif not report["changes"]:
    print("The words are equal")
for change in report["changes"]:
    print(change["old_page"], change["kind"], change["removed"], "->", change["added"])
```

The PyPI client 0.1.0 works with the released CLI. Its `mark_matches()` searches the
original path and can mark the available rectangles of a partially located match.
For snapshot checking and complete geometry, install the client and build the CLI
from the same checkout. Released CLIs through 26.11.11 lack the revision check.

The checkout version of `mark_matches()` searches a snapshot and writes a copy in which every match is marked.
If the source changes before the edit, the command refuses to publish the copy.
`kind=` is `"highlight"` (the default), `"underline"`, `"strikeout"` or `"squiggly"`, and
`color=` is red, green and blue from 0 to 1. It returns the edit report, or `None` when
nothing matched. A match with wholly or partly missing character positions raises
`ValueError` before writing. Turned text accepts highlights. Underline, strikeout and squiggly
marks require upright text, as they do in the CLI.

```python
marked = pdf.mark_matches("input.pdf", "marked.pdf", texts=["PRIVATE-731"], kind="underline")
assert marked is None or marked["written"]
```

Redaction accepts literal search terms, regular expressions, or rectangles directly:

```python
preview = pdf.redact("input.pdf", texts=["PRIVATE-731"], dry_run=True)
assert not preview["written"] and preview["verified"] is None
report = pdf.redact("input.pdf", "redacted.pdf", texts=["PRIVATE-731"])
assert report["written"] and report["verified"] is True

# Rectangles are sent through stdin; no intermediate JSON file is needed.
preview = pdf.redact("input.pdf", regions=[
    {"page": 1, "rect": [25, 275, 170, 35]},
], dry_run=True)
```

Use `patterns=[r"PRIVATE-[0-9]+"]` for regex matching; `case_sensitive=True` enables
case sensitivity. `pages="1-3"` limits searches, while rectangles name their own pages.
A written but unverified copy raises `CommandError` with exit code 1; the file remains,
and `exception.report["reasons"]` explains why. Use `check=False` to receive that report
directly. Always inspect `written` and `verified`: no matches and dry runs write nothing
and have `verified: null`, even though the command succeeds. `force=`, `password=` and
`invalidate_signatures=` have the same meaning as their CLI options.

Signing requires an explicitly selected certificate from the operating system:

```python
identities = pdf.identities()  # usable certificates and not_usable reasons
# Select an id from identities["usable"]; do not silently choose the first one.
selected_id = "<certificate SHA-256>"
signed = pdf.sign("input.pdf", "signed.pdf", identity=selected_id)
visible = pdf.sign("input.pdf", "visible.pdf", identity=selected_id,
                   rect=[40, 40, 220, 80], page=1, no_image=True,
                   lines=["label", "name"], reason="Approved", location="Office")
stamped = pdf.sign("input.pdf", "stamped.pdf", identity=selected_id,
                   rect=[40, 40, 220, 80], image="stamp.png", lines=[],
                   reason="Document approved", hide=["reason"])
assert pdf.verify("signed.pdf")["files"][0]["signatures"][0]["integrity"]["verdict"] == "intact"
```

`rect=` enables a visible signature; page, image, lines, reason and location options
require it. `lines=[]` hides the three standard lines. `timestamp="digicert"` (or another
CLI authority name or URL) requests a timestamp; `long_term=True` additionally requests
revocation evidence and requires a timestamp. Both network features are off by default.
On macOS and Windows the system holds the key and may prompt for access. On Linux,
use an interactive terminal for a token PIN or registered certificate-file password. Allow time to answer. Encrypted inputs are refused. An intact signature is not necessarily trusted;
`verify(..., strict=True)` checks both and raises on a negative verdict.

`run(command, *arguments)` runs CLI commands that produce JSON. Shell completions produce plain text and are available directly from the CLI.
It returns a `Result` carrying
`report`, `exit_code` and `stderr`. `Result.typed` is the same report; the client's methods
return it under the shape `tpdf_client.reports` names, and nothing checks that shape at run time. Nonzero exits raise `CommandError`, which retains
those results; use `check=False` on `run` to inspect a negative verification verdict
or partial split directly. For `search --annotate`, a match returns the edit plan in
`result.report`. With `check=False`, no match returns exit 1 and an empty dictionary. Malformed or incompatible reports raise `ProtocolError`.
`password=` passes a password in the child's environment, without changing the
caller's environment or placing the password in the command line.

On Windows the Python client requires the native CLI executable (.exe). Calls use literal argument arrays without a shell and a 120-second default timeout.
`CommandTimeout` means completion is unknown: outputs may already have been published.
The client attempts to terminate the owned process tree; cleanup is bounded even
if the operating system refuses it. Each call starts its own CLI process. This
API edits files; it does not control an open GUI, start an HTTP server or bypass
OS permission prompts for signing keys.

**Text a page does not show.** `tpdf hidden released.pdf` lists text that is in the
document and not visible on its pages. It is the check for a document redacted somewhere
else: the commonest wrong redaction draws a black rectangle over the words and leaves the
words in the file, where select, copy and paste still reach them. For each page tpdf asks
its sandboxed worker where every character is and what the page looks like, and reports a
passage when the place of its characters on the rendered page shows no trace of them. A
rectangle drawn over the words, an annotation lying over them, words in the colour of the
background and words in a text mode that paints nothing all come out the same way, because
the question is what a reader of the page can see. Words outside the page, which cropping
a page leaves behind, are listed as *outside the page*. `--pages 1-3,7` limits the check.

The answer is one-sided, and it is worded that way. A listed passage is in the file. When
nothing is listed, nothing was *found*, and the last two lines say what was not looked at: a
page without text has nothing to compare, so a scan with black bars is not checked at all;
characters too small to judge at 144 DPI, and rows of underscores, hyphens and dots, are
counted and not decided. The check does not see words under a photograph or a patterned
cover reliably, a single hidden character between visible ones, or anything that is not
page text: comments, form values, attachments, metadata and earlier versions kept in the
file. It reads the document and writes nothing. `tpdf redact` remains the way to remove
what it finds.

`--json` reports `pages` (in the document), `found` (each with `page`, `text`, `rect` as
left, top, right, bottom in points from the top-left corner of the displayed page,
`characters` judged hidden, and `off_page`), `compared` (characters decided), `unjudged`
(characters not decided), `without_text` and `not_compared` (pages not checked, the second
because the page is too large to render at a size text can be judged at). The exit code is
1 when anything is found, so a script can refuse to publish.

**Rendering.** `tpdf render input.pdf -o page.png --page 1 --dpi 144 --json`
writes one PNG, using the viewer's contained PDFium renderer, including saved
annotations, form appearances, crops and rotations. Page numbers start at 1;
page 1 and 144 DPI are the defaults. `--dpi` accepts integers from 1 to 600.
Positive dimensions round to the nearest whole pixel, with a minimum of one pixel per
side. Outputs above 8192 pixels on either side,
or above 16,777,216 pixels total are refused; adjust the DPI explicitly. Existing
outputs require `--force`; the input is never replaced. Failure before
publication leaves the destination unchanged. Rendering creates no signature
or redaction-verification claim and does not alter the PDF.

`--fit WxH` replaces `--dpi`: the page is made as large as fits in a box of W by H
pixels, each side from 1 to 4096, so `--fit 256x256` makes a thumbnail. `-` as the
input reads the document from standard input, and `-o -` writes the PNG to standard
output with nothing else beside it, which cannot be combined with `--json`. That is
how the Explorer thumbnails are made: `tpdf render - -o - --fit 256x256`.

The JSON report carries `schema`, `command`, `input`, `output`, `page`, `dpi`,
`width_px` and `height_px`. PNG bytes go to the named file; stdout holds the
report. Identical input and settings are repeatable on the same renderer and
platform. For portable visual tests compare decoded pixels with a tolerance:
font fallback and rasterization can differ across OS or PDFium versions.

**Printing.** `tpdf print report.pdf --printer Office --pages 1-3` prints to the
printer named, with no dialog. Without `--pages` the file goes to the printer as it is;
with it, a sandboxed worker writes pages in the order requested, including repetitions.
For example, `--pages 4,2,4` prints three pages, as *Print* with that page range
does in the window. The job is read back and its pages counted before anything is sent:
by the operating system's own PDF reader on macOS and Windows, and by the sandboxed
renderer on Linux. macOS and Linux hand the PDF to CUPS; Windows draws each page on the
printer, as the window's Print does there. A printer name nothing knows is refused (exit
code 3), naming the printers there are on macOS and Linux; on Windows `Get-Printer` lists
them. On Windows, file-prompt queues such as Microsoft Print to PDF are refused by
the unattended command. Use the window to choose an output file. A document with a password to open it is not printed.

The JSON report carries `schema`, `command`, `input`, `printer`, `pages` (the pages the
job holds) and `job`, the print system's number for the job: CUPS gives one, Windows
`null`.

**Text recognition.** `tpdf ocr scan.pdf -o searchable.pdf` writes a copy of a scanned
document that can be searched, selected and copied from. Each page that has no text is
rendered by the sandboxed worker and read by the operating system's own text recogniser,
Vision on macOS, Windows OCR on Windows and Tesseract on Linux, in a separate process with no
network access.
The words go into the copy as an invisible layer over the picture, one box per word, so
the page looks exactly as it did. Nothing is uploaded and no recogniser is bundled.

A page is read when it has no text, or when pictures cover at least half of it, which is
what a scan is: a scan with a typed fax line, a stamp or a page number is read whole, and a
recognised word that the page already has in the same place is not written again. A scan
on which at least half of the recognised words are already there is one another program
already gave a text layer, and it gets nothing more, even where that program read a word
differently. Any other page with text is left as it is, so running the command on a mixed
document reads only its scanned pages. `--pages 1-3,7` limits which pages are considered.
`--language de-DE` names the language to expect, as a BCP-47 tag, and may be repeated with
the most likely first. The bundled Linux models use `de` for German and `en` for English.
On Windows the first of them that is installed in Settings is
used, and with none installed the recogniser reads with its own. A page is read at up to 300 DPI and no finer than a
16 MB image allows, which is about 210 DPI for A4; a page too large to read at 100 DPI is
refused by number. The recogniser can misread, and tpdf does not check its words against
anything: the layer is for finding and copying text, not a statement of what the page says.

The recogniser does not read every script, and it does not always say so. Measured on
macOS 26 with no language named: languages in Latin letters, Cyrillic, Japanese, Chinese,
Korean and Thai are read. A Greek or Armenian page comes back as Latin letters of a similar
shape, in a copy that is written all the same, and nothing in the report marks it; check
such a copy by searching it for a word you can see on the page. A Hebrew or Georgian page
comes back empty and is listed as not recognised. An Arabic, Persian, Hindi, Bengali or
Tamil page is refused by the recogniser, and so, now and then, is a very poor scan in any
script. A refused page is named in the report and left as it is, and the other pages still
get their layer. Windows OCR reads the languages installed in Settings; other scripts were
not measured there.

The copy is staged and read back before it is published: its pages and encryption must
match the source, and every page given a layer must read back with the characters that
were recognised. If no selected page gets a layer, nothing is written and the command
exits 3; its message names the pages the recogniser refused, when there were any. A
recogniser that stops working or does not answer ends the command with exit 4 and no
copy. A signed document needs `--invalidate-signatures`, because adding the layer
rewrites it. An existing output needs `--force`; the input is never replaced.

The window's *Recognise text and save as* does the same for the open document, with every
page considered and one language or the recogniser's own choice, set by *Recognise text:
language*. It skips a page too large
to read where the command refuses it, and says which pages it skipped. A page the
recogniser refused is named in the same closing line.

The JSON report carries `schema`, `command`, `input`, `output`, the `engine` that read the
pages, `pages` (each with `page` and the number of `words` written), `already_text` (pages
left alone because they had text, including scans on which at least half of the recognised
words were already there), `nothing_read` (selected pages on which OCR recognised no words),
`refused` (selected pages whose image the recogniser would not read),
`signatures_invalidated` and `signatures_unknown`.

**A document from pictures.** `tpdf images front.jpg plan.png -o album.pdf` writes a
document with one page for each PNG or JPEG file, in the order given. A page is the
picture's own size: the resolution the file states decides how large a pixel is, and a
file that states none is taken at one point a pixel. `--dpi 300` uses one resolution for
every picture in place of that. `--paper a4` or `--paper letter` puts each picture on that
page instead, turned to suit the picture, scaled down to fit and centred, and never
enlarged.

A JPEG goes into the document as the bytes it is, so it is not compressed a second time
and loses nothing; that also means whatever its file carries goes with it, a camera's
position included. A photograph is turned the way its EXIF orientation says. A PNG is
decoded and stored with lossless compression and transparency. Sixteen-bit PNG samples, including alpha, are reduced to eight bits per channel. A picture may
have up to 40 megapixels and 30,000 pixels a side, and a document up to 500 pictures. A
CMYK JPEG is refused; save it as RGB first. Any other file is refused by name and nothing
is written.

The document is opened again before it is published and must have one page for each
picture. An existing output needs `--force`. The JSON report carries `schema`, `command`,
`output` and `pages`, each with its `page` number, the `source` picture and the page's
`width_pt` and `height_pt`. The window's *New document from pictures* does the same with
each picture at its own size, and opens the result.

**Setting and removing a password.** `tpdf protect report.pdf -o locked.pdf
--new-password-env NEW` writes a copy that cannot be opened without the password held in
the environment variable `NEW`. The copy is encrypted with AES-256, the PDF 2.0 handler.
The one password opens it and nothing in it is restricted; tpdf does not offer permission
flags, because no reader is bound by them. A source that already has a password needs
`--password-env` as well, and its copy gets the new password instead of the old one.
`tpdf unprotect locked.pdf -o open.pdf --password-env KEY` writes a copy that opens for
anybody. It is refused for a document with no password, and for one that opens without a
password but restricts printing or copying: those restrictions were set by whoever made
the document, and tpdf leaves them in place.

A new password is at most 127 bytes of UTF-8, is not empty and holds no control
character. Preview on macOS does not open a document whose password has a character
outside ASCII, whichever program wrote it; other readers do. tpdf cannot recover a
password that is lost.

The copy is staged and opened again before it is published: a protected copy must refuse
to open without the password and open with it, an unprotected one must open with none,
and either must have the source's pages. A signed document needs
`--invalidate-signatures`, an existing output needs `--force`, and the input is never
replaced. The JSON report carries `schema`, `command`, `input`, `output`, `pages`,
whether the copy is `protected`, whether the source `was_protected`,
`signatures_invalidated` and `signatures_unknown`. The window's *Save a copy with a
password* and *Save a copy without its password* write the same copies from the open
document.

**A smaller copy.** `tpdf compress report.pdf -o smaller.pdf` writes a copy that is
smaller and looks exactly the same: streams stored loosely are compressed and the file is
normally written with object streams. Files declaring PDF/A-1 keep a classic cross-reference
table and their original PDF version. On ordinary documents compression saves a few percent, because
pictures are most of a PDF's size and this does not touch them.

`--pictures screen`, `balanced` or `print` targets 110, 150 or 300 pixels an inch.
An image dimension keeps its original pixels up to 20 percent above the target. Finer
dimensions scale down to the target. Photographs and scans use JPEG quality 60, 75 or 85. `--dpi N` (20 to 1200) and `--quality N` (1 to 100)
set those two numbers yourself, starting from `balanced` when no preset is named, and
`--no-jpeg` keeps a picture that is stored without loss stored without loss. Text and line
drawings are not pictures and stay sharp at any zoom.

Before you write anything, `--dry-run` reports the size the copy would have, and
`--preview preview.png` writes a picture of what changes: the part of a page that differs
most on a sampled page, before on the left and after on the right. Pages are rendered at up to 200%, capped at 3,000 pixels on the longer side.
Together they show how much space is saved and how soft the pictures get.
When writing both files, the PDF is published first. If no visible difference can be sampled, or publishing the preview fails afterward,
the command returns an error. Its JSON identifies the published `output` with `written: true`
and the requested preview with `preview_requested` and `preview_written: false`.

Left exactly as they are: a picture no page draws directly, a black-and-white scan (JBIG2,
CCITT) or a JPEG 2000 picture, one in an indexed, CMYK or other special colour space, one
with a colour-key mask, a JPEG that needs no scaling, and any picture whose new form would
not be at least a tenth smaller. A picture's transparency is scaled with it and never
stored as JPEG.

A copy that would not be smaller is refused and not written. The copy is staged and opened
again before it is published: it must have the source's pages and be protected exactly
when the source was. A document with a password keeps it, and is written without object
streams. A signed document needs `--invalidate-signatures`, an existing output needs
`--force`, and the input is never replaced. The JSON report carries `schema`, `command`,
`input`, `output` and `written` (`null` and `false` for a dry run), `pages`, `preset`
(`screen`, `balanced`, `print`, `custom`, or `null` when no picture was asked to change),
`dpi`, `quality`, `jpeg`, `bytes_before`, `bytes_after`, `saved_percent` (rounded down),
`pictures_total` and `pictures_changed` (counted only by a dry run or a preview, `null`
otherwise), `preview`, `signatures_invalidated` and `signatures_unknown`. For a protected document,
the dry run measures a temporary copy written with the same encryption as the output. The window's *Save a smaller copy* offers the same choices with
their sizes and the same before and after.

**Adding form fields.** `tpdf form letter.pdf -o form.pdf --fields fields.json` writes a
copy with form fields added, which `tpdf fill`, tpdf's window and any other reader can
then fill. A document that has no form gets one; a document that has one keeps every field
and answer it had. The list is a JSON array (`--fields -` reads it from standard input):

```json
[
  {"name": "Name", "kind": "text", "page": 1, "rect": [72, 100, 250, 20],
   "tooltip": "Your full name", "required": true, "max_length": 40},
  {"name": "Remarks", "kind": "multiline", "page": 1, "rect": [72, 140, 250, 80]},
  {"name": "Agree", "kind": "checkbox", "page": 1, "rect": [72, 240, 14, 14]}
]
```

`kind` is `text` (one line), `multiline`, `checkbox`, `dropdown`, `radio` or `signature`
(an empty place for a signature, at least 24 by 24 points, which `tpdf fields` lists as `other`). A dropdown
has `options`, the list of its choices. A radio button has one option, the value it gives
its group, and its `name` is the group's: the buttons of one name are one field, and a
button whose name is a group the document already has joins it. `page` counts from 1, and `rect`
is `[left, top, width, height]` in points from the top-left corner of the page as it is
displayed, the way `tpdf crop --rect` measures. `tooltip`, `required`, `max_length`,
`border`, `text_size` and `default_value` are optional; `"border": true` draws a thin black
line round a text field. `text_size` is the size in points a text field's or a dropdown's
text is drawn at where it fits, from 4 to 144, and without it the size follows the field's
height. `default_value` is what a text field holds when it is made and after a reader
resets the form; it has to fit the field. A text field is at least 8 by 8 points and a checkbox or a radio button 6 by 6. An empty text
field draws nothing on the page, as in most forms, so put it where the page already shows
a line or a box; a checkbox draws its own box.

Every field is checked before anything is written, and one problem means no file: a name
the form already has, a name used twice or containing a period, a rectangle outside the
page, a page the document does not have, a value a group's buttons already have. All of
them are named at once. On a page the document turns (`/Rotate`), `rect` is measured on
the page as it is displayed, like everywhere else, and the field's text reads upright
there. Preview draws the text of such a field small and on its side, where tpdf and
poppler draw it upright. Not supported yet: list boxes;
calculations and formatting, which are scripts in the document and tpdf runs
none; and an XFA form. The copy is staged and opened again before it is published: each
field must read back once, of the kind, on the page and at the place asked for, empty or
holding the default value it was given, and
fillable (a radio button as a button of its group with its value), and every field the
source had must still hold what it held. A signed document
needs `--invalidate-signatures`, an existing output needs `--force`, and the input is
never replaced. The JSON report carries `schema`, `command`, `input`, `output`, `pages`,
`added` (each field's `name`, `kind`, `multiline`, `page` and `rect` as read back from
the copy), `fields_before`, `fields_after`, `signatures_invalidated` and
`signatures_unknown`.

**Passwords.** `form`, `protect`, `unprotect`, `compress`, `ocr`, `render`, `hidden`, `info`, `text`, `search`, `compare`, `page-numbers`, `watermark`, `text-runs`, `comments`, `edit`, `fields`, `fill`, `redact` and the page operations (including `reverse`) read a password-protected document when given
`--password-env VAR`, the *name* of an environment variable holding the password. The
password itself is never an argument, because arguments are visible to every process on the
computer and are kept in the shell's history. It reaches the worker the way the window's
password prompt sends it, and appears in nothing tpdf prints. The workers inherit the
environment, so they can see the variable too; they already hold the document it opens.
`verify` does not take a password, and reports such a document as locked. A document `fill`
or `redact` opens with a password is written encrypted as it was, with the same passwords.

**The key, and unattended use.** macOS asks whether the tool may use the key the first time
it signs with it; choose *Always Allow* if a script is to sign without you — which also
lets anything else running as you sign with that key through `tpdf`, until you remove the
permission in Keychain Access. A visible
signature reads your saved signature image from the same protected store, and macOS may ask
about that too; `--no-image` and `--image <file>` do not read it at all. On macOS and Windows the system handles key access and PIN prompts.
On Linux, a token signs with its own key. tpdf asks for its PIN in the terminal when required,
or the token uses its PIN pad. For a registered ECDSA PKCS#12 file, tpdf prompts for the
password, decrypts the key in the signing process for one signature, then drops it.

**Exit codes** are stable:

| Code | Meaning |
|---|---|
| 0 | Done. For `verify`, every document was read, whatever the verdicts. |
| 1 | `verify --strict`: a document with no signature (a document timestamp is not one, unless `--accept-timestamps` is given and every timestamp passes), or a signature that is not both intact and trusted, or pages rewritten after the last signature. `redact`: the copy was written and could not be proved clean — it is kept, and every reason is reported. `search`: every document was read and nothing matched. `compare`: the words of the two documents differ, or words beside a page with no text on the other side were not compared. `comments`: some annotations could not be read in full. `hidden`: text was found that a page does not show. `sign`: the copy was written, and its new signature — intact when tpdf checked it before writing — was not checked again in the written file, because the document's signatures together cover more data than tpdf checks at once (1 GiB for one document); the summary says so. |
| 2 | The command line is malformed: a missing `-o` or `--values`, an output that names the input or the answers or regions file, a bad `--rect` or `--pages`, a `--timestamp` that is not a listed authority or an `http`/`https` address without a password in it, `--long-term` without `--timestamp`, `--allow-untrusted-timestamp` without `--timestamp` or with `--long-term`, `long-term` or `timestamp` without `--timestamp`, `--accept-timestamps` without `--strict`, nothing for `redact` to remove or `search` to find, a `--pattern` that does not compile or a query that can match nothing, an unknown option, or a `--password-env` naming a variable that is not set. |
| 3 | Refused: an identity that is unknown, ambiguous or cannot sign; a document that cannot be read or signed; for `text`, `search`, `fields` and `fill`, a locked document; for `search`, more than 10,000 matches in one document; for `text`, a page past its end; for `fields` and `fill`, an XFA form; for `fill`, a signed document or answers it cannot write, with nothing written; for `sign --timestamp`, an authority that could not be reached, did not answer in time, declined, answered with a timestamp that does not check out, or is not trusted by this computer without `--allow-untrusted-timestamp`, with nothing written; for `sign --long-term`, a timestamp authority this computer does not trust, or revocation data or an archive timestamp that could not be had, does not check out, or says a certificate is revoked, with nothing written; for `long-term`, a document with no signature, an encrypted or certified-against-change document, one that already carries as much validation data as tpdf reads, a signature that does not verify, a signer or timestamp authority this computer does not trust, or revocation data or an archive timestamp that could not be had, does not check out, or says a certificate is revoked, with nothing written; for `timestamp`, a document that already holds a signature or timestamp, an encrypted or certified-against-change document, or a timestamp that could not be had, does not check out or comes from an authority this computer does not trust, with nothing written, and with `--long-term` every refusal of `long-term` as well; for `redact`, a signed document without `--invalidate-signatures`, an XFA form, a regions file it cannot read, a page it cannot read, a text search with unreliable character mappings, more than 500 matches, matches it cannot mark, no match with `--force` over an output that is already there, or a document the removal cannot rewrite, with nothing written; an output that exists; a key the system would not use, or a prompt that was cancelled; a report that could not be written to standard output, such as on a full disk. A reader that stops reading early, as `| head` does, is not that: the run ends quietly with its own code, so a script that has to know its report was complete reads `--json`, which does not parse when it was cut. |
| 4 | tpdf failed: a worker died or did not answer, the certificate store could not be searched, or the written file did not read back as written — for `sign --long-term`, also the validation data tpdf built not reading back as it must, with nothing written; for `long-term` and `timestamp`, the same, and a written copy that does not read back as built, which is named and not to be relied on; for `fill`, the copy is then removed; for `redact`, a copy that could not be read back or finished is removed. |

Errors are one sentence each on stderr. With **`--json`**, commands also return
one JSON document on failure, including malformed arguments (2), refusals (3) and
internal failures (4). Existing detailed reports are preserved: `verify` and `info`
report per-file errors, and `fill` reports individual answer/readback problems.
When no detailed report exists, the result is `schema`, `command`, and `error`,
whose `kind` is `usage`, `refused`, `annotation` (a search mark cannot be placed) or `failed`, `exit_code` is the process status,
and `message` explains it. Branch on the code or kind, not the message text.
Two refusals come before the command line is read and so carry no JSON: an argument
that is not valid Unicode (2), and a tool that cannot work out where it is installed (4).
On success, `text --json -o out.json` writes its report to the named file instead
of stdout. The 64 MiB text-output limit includes JSON escapes, formatting and page separators;
use `--pages` to extract a smaller range. Other JSON reports go to stdout. `help --json` supports discovery;
`--version` remains plain text. Every document has `schema` (now `1`;
a key may be added without changing it, and one renamed or removed changes it) and
`command`. Enumerations use the same words as the application's own data. The JSON is plain
ASCII: any other character, an umlaut in a file name included, is written as a `\uXXXX`
escape, which every JSON reader turns back into the same text. That is what lets PowerShell's
`ConvertFrom-Json` read it on Windows, where a program's output is decoded through the
console's code page rather than as UTF-8. The plain-text output has no such escape, so read
it with `[Console]::OutputEncoding = [Text.Encoding]::UTF8` set if a name may carry one.

- `edit`: `input`, `output`, `written`, `operations` (validated operation count),
  `pages` (resulting `width_pt` and `height_pt` in order), `annotations` (new marks
  still present), `signatures_invalidated` (zero for a dry run),
  `signatures_unknown` and `fonts`. `written: false` is a successful dry run, not a
  saved file. `fonts` has one entry for each `replace_text` that named a `font`, in plan
  order: `operation` (its place in the plan, counted from one) and `font` (the font the
  replacement was set in, with the reason when that is not the document's own). It is
  empty when no operation named one. The plain-text output prints the same as
  `operation 2: set in Noto Sans` lines.
  `replacements` has one entry for each `find_replace`: `operation`, `replaced` (matches
  replaced) and `kept`, each with a `count` of matches left as they were and the `reason`.
- `comments`: `input`, `complete`, `comments` and `limits`. Each comment has `id`
  (scan-local), one-based `page`, `kind`, `author`, `body`, `subject`, `date`,
  `rect` (`[left,top,right,bottom]`, unlike an edit request's width/height),
  flattened `quads`, `reply_to` (another scan-local id or null), `hidden`, `color`
  and `object` (`[number,generation]` or null). An incomplete body has `body_clipped` set to true. Annotation locks appear as `locked` (deletion) and `contents_locked` (rewriting) when set. Limits report `crowded_pages`,
  `over_budget`, `bodies_clipped`, `unknown_kinds`, `unreadable`, `cycles` and
  `pages_missed`. `complete` is false when any limit applies.
- `text-runs`: `input`, one-based `page`, `revision` (32 byte values) and `runs`.
  Each run has `operator`, `text`, `font`, `size`, `matrix` (six values in original
  PDF user space), `advance`, `display_rect` (original displayed coordinates),
  and optional `minimum_height`. These addresses describe the inspected source.
- `help`: `version` is the application version, and `commands` lists every available
  command, each with `name`, `usage` and `summary` from the same registry as plain help.
- `merge`, `extract`, `split`, `reverse`, `rotate`, `crop`: `inputs` lists source paths in argument
  order, `complete` says every requested output was published, and `outputs` lists only
  published files, each with `path` and `pages`. `signatures_invalidated` counts source
  signatures affected by rewriting; `signatures_unknown` says an input's enumeration
  was incomplete. `error` is null on success or the error object described above on
  partial publication. A failure before publication uses the generic error report.
- `identities`: `usable` and `not_usable`, lists of certificates. Each has `id` (SHA-256 of
  the certificate, lowercase hex), `sha1` (its SHA-1, lowercase hex: the thumbprint Windows
  shows in capitals) and `subject` (its common name, or its whole name when it
  has none); a usable one also `issuer`, `expires` (`YYYY-MM-DD HH:MM:SS UTC`) and `method`
  (`RSA 3072`, `ECDSA P-256`), and one that is not usable `why`, a clause.
- `verify`: `strict_passed` (whether `--strict` would pass, present either way) and `files`,
  one per document in the order given, each with `path` as given, `error` — `null`, or an
  object with `kind` (`unreadable`, `refused`, `locked` for an encrypted document, `failed`)
  and `message` — `signatures`, and `signatures_complete` (`false` when not every signature
  field could be read, so the list may be missing one, and when the document was not read).
  Older schema-1 CLIs omit this field. Its absence leaves completeness unknown.
- `info`: `files`, one per document in the order given, each with `path`, `error` (as for
  `verify`; `locked` exits 0 here) and `document` — `null` exactly when `error` is not, and
  otherwise: `version` (`1.7`); `bytes`; `pages`; `page_sizes`, each distinct size as
  displayed with `width_pt` and `height_pt` (points, two decimals) and `count`, first seen
  first; `revisions` (one, plus one per incremental update); `metadata`, the `/Info` entries
  as objects with `name`, `value` and `standard` (whether PDF defines the key — those come
  first, in their order, and `Producer` and `Creator` are among them); `language` (`/Lang`,
  or empty); `encryption`, `null` or an object with `method` (`AES-256`), `revision`,
  `opened_without_password` and `permissions`, each with `what` and `allowed`; `tagged`
  (`null` when it could not be asked); `conformance`, `null` when the document carries no XMP
  metadata, else `claimed` (`PDF/A-3B`, sorted) and `unread` (the packet could not all be
  read); `attachments` (`null` when they could not be counted); `form` with `readable`,
  `fields` (fields with a widget on a page), `widgets`, `xfa` and `why` (why tpdf could not
  read it, else `null`); `signatures` (as for `verify`); `unsigned_signature_fields`; and
  `limits`, what could not be read: `locked` (encrypted, and no password opened its
  contents), `fields_dropped`, `values_clipped`, `timestamps_unread`, `signatures_dropped`,
  `unreadable`, `certificates_unread`, `revocation_unread` (revocation data present and
  not readable) and `revocation_dropped` (revocation data past a count bound).
- `search`: `queries`, every `--text` and then every `--pattern`, each with `kind` (`text`
  or `pattern`) and `query`; and `files`, one per document in argument order, each with
  `path`, `error` (null, or the error object `info` uses), `pages_searched`,
  `pages_without_text` (pages counted from 1 that hold no text to search),
  `pages_with_guessed_encoding` and `pages_with_unknown_encoding` (nonempty pages on which
  a font left the extractor guessing or its mapping could not be fully checked), and `matches`.
  Older schema-1 reports omit the two encoding lists.
  Each match has `page` (counted from 1), `end_page` (the page it ends on when it runs over
  a page break, else null), `query` (which of `queries` found it, counted from 0), and
  `before`, `hit` and `after`: the matched text as the page spells it and the words either
  side, whitespace collapsed; and `rects`, where it is: one `{page, rect}` per run of text
  on a line, `rect` being `[x, y, width, height]` in points from the page's top-left corner,
  the form `edit`'s `annotate` and `redact --regions` take. `rects` is empty for a match
  whose characters have no position. A match with some usable rectangles and incomplete
  character coverage has `partial_geometry` set to true. Matches are in page order, then in the order they
  start.
- `page-numbers` and `watermark`: `input`, `output`, `pages` (how many the copy has),
  `written` (the pages the text went on, counted from 1, each read back holding its line),
  `text` (as given, with its fields), `position`, `first` (the first page's line with its
  fields filled in), `signatures_invalidated` and `signatures_unknown`.
- `compare`: `old` and `new`, the two documents, each with `path`, `pages`,
  `pages_without_text` (counted from 1) and `words`; `removed_words` and `added_words`;
  `total_changes`, which is more than `changes` holds only past 10,000; `unaligned`, the
  number of compared stretches too large to align word by word. Each counts as one replacement,
  including any beyond the list limit. `changes` follows reading order. Each change has
  `kind` (`removed`, `added` or `replaced`), `old_page` and `new_page` (counted from 1: where
  the change is on each side, or where words added or removed would stand), `removed` and
  `added` (the words, joined by single spaces), `before` and `after` (up to four shared words
  either side, from `old`), and `old_rects` and `new_rects` in `search`'s `{page, rect}` form.
- `text`: `path` and `pages`, one per page read in document order, each with `page`
  (counted from 1), `order` — `tagged` (the document's own tags), `geometric` (recovered from
  the layout, as the viewer recovers it) or `none` (a page with no text) — `encoding` —
  `stated` (every font on the page says what its characters mean), `guessed` (one does not,
  so some of the text may be noise; the viewer's screen-reader layer withholds such a page)
  or `unknown` (the fonts could not all be examined) — and `text`, the page's lines joined by
  `\n`.
- `fields`: `path` and `fields`, one per field in the order its first widget appears (page by
  page), each with `name` (the full name `fill` takes), `kind` (`text`, `checkbox`, `radio`,
  `choice_combo` for a dropdown, `choice_list` for a list, or `other` — a signature field or a
  push button, never editable), `value` (its answer in the form `fill` takes one: a string, a
  boolean, an export value or `null`, an array of export values for a list with `multiple`, and
  `null` for `other`), `options` (a radio group's states or a choice's options, each with
  `export`, `label` and `selected` — two options may share an export value, and `selected` is
  what tells them apart; empty for the other kinds), `multiple` (a list that takes several),
  `custom_text` (a dropdown that also takes text of its own), `multiline`, `max_length`
  (characters, or `null`), `pages` (counted from 1), `widgets` (how many places it is shown),
  `editable`, `not_editable` — `null`, or `read_only`, `password`, `file_select`, `comb`,
  `rich_text`, `hidden`, `unsupported` or `other` — and `why`, the reason in words
  (`null` when editable). Fields sharing a full name use `other` and say how many share it.
- `fill`: `input`, `output`, `written` (whether the filled copy was written and kept),
  `problems` — empty when written, otherwise every answer refused or not read back, each with
  `field` (the name as the answers give it), `problem` (`unknown`, `ambiguous`,
  `not_editable`, `type`, `option`, `characters`, `length`, `line`, `layout`, or `read_back`
  for one that was written and does not read back) and `why`, the sentence stderr prints — and
  `fields`, each answered field as the written file says it, with `name`, `kind` and `value`
  as for `fields`.
- `redact`: `input`, `output` (`null` for a dry run given no `-o`), `dry_run`, `written`
  (whether the copy was written and kept — `false` for a dry run and when nothing matched),
  `verified` (`true` only when every check proved the copy clean, `false` when it could not be,
  `null` when nothing was written), `reasons` (each reason it could not be, one sentence each;
  for a dry run, what the removal will not be able to take), `notes` (what a `verified` of
  `true` covers less of than usual: a page whose marked areas held no text is checked at the
  size of the smallest print left on it, and the size is named), `summary` (the sentence the
  application shows after a redaction, word for word, or `null`), `regions` (rectangles
  marked), `removals` (runs of text and pictures they take), `signatures_invalidated`
  (known signatures affected by the write, or by the proposed write in a dry run),
  `signatures_unknown` (the signature inventory is incomplete),
  `searches` — one per `--text` and `--pattern`, text first, each with `kind` (`text` or
  `pattern`), `query` and `matches` — and `pages`, each page with a match or a region: `page`
  (counted from 1), `hits` (each match starting there, as the page spells it), `regions`,
  `text_removals`, `form_text_removals` (text inside a form the page draws),
  `image_removals`, `path_removals` (drawings the region holds all of), `path_cuts` (straight
  lines and rectangles cut at the region's edge), `taking` (what the removed runs draw, often more than the match) and `left`
  (what the removal cannot take there, one sentence each). **The report holds the words it
  removed**, in `hits` and `taking`: keep it where you would keep the original.
- `sign`: `input`, `output`, `field` (the new signature's field), `identity` (a usable
  certificate as above), `visible`, `appearance`, `signatures` (every signature in the
  written file, read back) and `summary` (the sentence the application shows after signing).
  `appearance` is `null` for an invisible signature and otherwise says where the signature
  was drawn: `page` (counted from 1), `rect`, `image` (`null` when no image was drawn),
  `font_size` in points and `lines`, top to bottom, each with its `text`, its `rect` (the
  box no ink of the line leaves) and its `baseline` (measured down from the top of the
  page). Every rectangle is `[x, y, w, h]` in points from the top-left corner of the page as
  displayed, the space `--rect` is given in, rounded to a thousandth of a point. With words
  and an image, the image has the left half of a wide rectangle or the top half of a tall
  one, and the words the other half; without words the image has the whole rectangle. The
  image keeps its proportions and is centred in its part.
- `long-term`: `input`, `output`, `covered` (the fields validation data was added for:
  every signature and timestamp the input held), `archive` (the field of the archive
  timestamp added over the whole), `signatures` (every signature in the written file, read
  back, the archive timestamp last) and `summary` (the sentence the application shows).
- `timestamp`: `input`, `output`, `timestamp` (the field of the document timestamp added),
  `archive` (with `--long-term`, the field of the archive timestamp added over the validation
  data; `null` without it), `signatures` (every signature in the written file, read back) and
  `summary` (what was added and what the read-back established).
- A signature: `field`; `document_timestamp` (`true` for an RFC 3161 document or archive
  timestamp, `false` for a document signature, including one with an attached timestamp); `signer_sha256` (the signing certificate's SHA-256 in lowercase hex, or null
  when its identity could not be established); `signer` and `issuer` (from the certificate identified by SignerInfo, empty when no certificate could
  be matched); `claimed_time` (the time the signer's computer gave; not checked);
  `covers_whole_file`; `appended_bytes` (bytes written after the signed range);
  `appendix`, `null` exactly when `appended_bytes` is 0, what those bytes changed, by the
  names the file uses and never as a verdict: `unread` (`true` when tpdf could not read it;
  the counts are then 0, the lists empty, and they say nothing), `added` and `replaced`
  (objects the signed revision did not have, and objects written again differently),
  `removed` (objects the signed revision had that a later cross-reference section marks
  free, or that the document no longer has), `kinds`
  (what the file calls the added and replaced objects, such as `Sig` and `Annot/Widget`),
  `catalog_gained`
  (keys new in the document catalog; `DSS` is validation data), `pages_touched` (pages whose
  object or anything they draw from was added, replaced or removed, or that are no longer
  where they were; a touched page can look the same; a signature put in an empty signature
  field the signed revision already had does not touch its page), `pages_listing` (the touched pages rewritten only
  to list a new signature or timestamp field among their annotations, each with its `page`,
  counted from 1, and `timestamp`, `true` when every field it gained is a document
  timestamp's) and `sentence`. This is what `--strict` reads: of the `intact` signature that
  is not a document timestamp with the fewest `appended_bytes`, it fails an `appendix` that is `unread` or has more
  `pages_touched` than entries in `pages_listing`;
  `lock`, what the signature says may change after it, as a number: 0 when it locks
  nothing, 1 no changes (what `sign --lock` writes), 2 form filling and signing, 3 those and
  comments. It is what the signature states and not a check: what did change after it is
  `appendix`. A certification is another statement and is not reported here;
  `integrity` with `verdict` (`intact`, `weak`, `altered`, `broken`, `unchecked`), `why`
  (for `unchecked`, else `null`), `digest`, `method` and `sentence`; and `trust`, `null`
  unless the verdict is `intact` or `weak` (for a document timestamp it is the timestamp
  authority's standing, and its `sentence` says so), with `standing` (`trusted`,
  `trusted_at_timestamp` — judged at the time an intact timestamp from an authority this
  computer trusts attests — `expired`, `not_yet_valid`, `untrusted`, `unchecked`), `why`
  (`not_in_force` among them: the certificate was not in force at that attested time),
  `store` (`mac`, `windows`, `linux`, or `null`), `attested_at` (that attested time, empty when the
  certificate was judged now) and `sentence`; `revocation`, `null` exactly when `trust` is,
  what the revocation data the document carries says about the signer's certificate (for a
  document timestamp, its authority's): `standing` (`good`, `revoked`, `unknown`, `none` —
  the document carries none, so nothing was checked — or `unchecked`), `why` (for
  `unchecked`: `unreadable`, `bound`, `issuer`, `signature`, `unauthorised`, `algorithm`,
  `unsupported`, `stale`, `expired`, `dates`, `budget`; else `null`), `source` (`ocsp`,
  `crl`, or `null`), `issued` and `next` (the answering data's `thisUpdate` and
  `nextUpdate`, or empty), `revoked` (when, for `revoked`), `reason` (as RFC 5280 names it,
  `key_compromise`, or `null`), `basis` (whose clock `moment` is: `attested`, `stated` — the
  time a timestamp states, for its own authority — `claimed`, the signer's own date, or
  `now`), `moment`, `after_moment` (revoked after an attested time, which does not undo the
  signature) and `sentence`; `pades_level` (`B-B`, `B-T`, `B-LT` or `B-LTA`: the PAdES level the signature has
  the parts of, or `null` for a document timestamp, a signature that is not CAdES and one
  that does not hold — read from the parts present, not a conformance test) and `pades`, that
  level as a sentence; `revocation_chain`, `null` exactly when `revocation` is, the same
  data's answer for every certificate from the signer's up to its root, judged at the same
  moment: `standing` (`revoked` when any certificate on it is revoked, `good` when every one
  is good, otherwise the most telling of `unknown`, `unchecked`, `none` and a revocation after
  the attested time), `after_moment`, `decided_by` (the index in `certificates` of the
  certificate that decides `standing`, or `null` when every one is good or the chain was too
  long to follow), `dropped` (certificates past the eight tpdf judges; any makes a chain that
  would read `good` or `none` read `unchecked`), `end` (`root`, `no_issuer` — the next
  certificate up is not in the document — or `loop`), `certificates` (the signer's first, then
  each above it but the root, each with `subject`, `serial` and `revocation` as above) and
  `sentence`; and `timestamp`, `null` for a signature with no timestamp, otherwise with
  `time` (the time the timestamp states, `YYYY-MM-DD HH:MM:SS UTC`), `authority` (who made
  it, from its certificate, empty when none could be read), `attested` (whether the time is
  vouched for: `true` exactly when the timestamp's own verdict is `intact` or `weak` — any
  other time is only what the timestamp states), `integrity` (as above, for the timestamp:
  its own signature, and whether it covers this signature or, for a document timestamp, the
  signed bytes; `why` may also be `binding`, a timestamp that does not name the certificate
  it was made with) and `trust` (as above, for the authority and for timestamping, `null`
  unless `attested`; `why` may also be `timestamping`, an authority whose certificate was
  not issued for it), `revocation` (as above, for the authority's certificate at the time
  the timestamp states, `null` unless `trust` is set) and `revocation_chain` (as above, for the
  authority's chain). Each `sentence` is the properties dialog's row, word for word.

Committed samples of each document are in
[`src-tauri/testdata/cli/`](src-tauri/testdata/cli/), and a test holds this description to
them key by key.

## Code signing policy

Windows releases after 26.10.10 are signed with a
[Certum](https://www.certum.eu/) Open Source Code Signing certificate issued to the
maintainer. Windows shows the publisher as *Open Source Developer Timo Stein*. 26.10.10
and the releases before it are unsigned. macOS releases use Apple Developer ID signing and
notarization.

The committer, reviewer and release approver is
[Timo Stein (tstone-1)](https://github.com/tstone-1). Nobody else can sign.

- **What is signed.** The installer, the uninstaller, `tpdf.exe`, `tpdf-cli.exe` and
  `pdfium.dll`. They are built from this repository; `pdfium.dll` is built from unpatched
  upstream PDFium source by the [engine workflow](.github/workflows/pdfium.yml). The
  installer also holds five small NSIS plugin libraries that come with Tauri's packaging
  tools, and the build signs them in the same step. Nothing else in a tpdf release is
  signed.
- **Where.** Only in the public [release workflow](.github/workflows/release.yml), on a
  GitHub-hosted runner, for a version tag the maintainer pushes. The workflow reads every
  signature back and fails if one is missing or not his.
- **Approval.** The workflow produces a draft. The maintainer checks it and publishes it
  by hand; nothing reaches a reader without that step.
- **The key.** It is held in Certum's signing service and cannot be exported. The login to
  that service is a secret of this repository that only the release workflow and its
  rehearsal can read, and a pull request cannot. The GitHub account uses two-factor
  authentication, and every login to the signing service needs a one-time code.

### Privacy

PDF contents, passwords, form answers and signature images are processed locally;
tpdf does not upload them or include analytics or telemetry. It automatically
checks GitHub for an update once per launch. This sends an ordinary HTTPS request,
including the connection's IP address and request metadata, to GitHub. Downloading
and installing an update requires a click, and finishing it is another: tpdf restarts only
when asked, and asks first if an open document has unsaved changes. GitHub's handling of those requests is
covered by its [privacy statement](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement).
The standalone `tpdf timestamp` command sends the chosen authority a hash of the document
and a random number. The authority sees your IP address. With `--long-term`, the command
also requests revocation data and an archive timestamp as described below.
When you sign with a timestamp, tpdf sends the timestamp authority you chose
a hash of the new signature and a random number — nothing of the document — along with the
connection's IP address; DigiCert and GlobalSign are asked over plain HTTP, because that is all
they offer, so anybody on the network path can see that you signed something at that moment.
The authority's own privacy policy applies to that request. When you also ask to keep the
signature verifiable after the certificates expire, tpdf asks the certificate authorities that
issued your certificate and the timestamp authority's whether those certificates are revoked:
each request carries a certificate's serial number, so its authority learns that the
certificate is being used now. Most of those services are plain HTTP as well. It asks them only
when the timestamp authority's certificate chains to a root this computer trusts. It then asks
the same timestamp authority a second time, for an archive timestamp over the signed document
with that data: again a hash and a random number, nothing of the document.
*Add long-term validation data…* makes the same two kinds of request for a document that is
already signed: the certificate authorities of every signature's and timestamp's certificates
are asked, each request carrying a certificate's serial number, and only for certificates
that chain to a root this computer trusts; the timestamp authority you choose is then sent a
hash of the document and a random number. The certificates in such a document are not yours,
so their authorities learn that somebody is checking them now, from your address.
Links in PDFs open in the browser only after confirmation, where the destination's
privacy policy applies. Use **Disable automatic update checks** in
the tpdf menu on macOS or command palette to remember an opt-out on this device. Manual
**Check for updates** remains available. A check already started may finish.
<!-- built: app.disableAutomaticUpdates app.enableAutomaticUpdates -->

## Not built yet

This list is checked rather than remembered: each bullet carries the command that would
exist if it were built, and `src/lib/readme.test.ts` refuses any of them the application
actually registers. It is here because the list went on naming drawing, shapes, text boxes
and squiggly for weeks after all four shipped.

**That direction alone was not enough, and the shortfall was countable.** It catches a
bullet whose command ships under the name the bullet guessed, and nothing else — so stamps
went on being listed here after shipping as `edit.stamp.approved` and three siblings,
because the bullet had guessed `edit.addStamp`. The check now runs the other way as well:
every command the application registers is either named in the two sections above or
excluded by name with a reason, so a capability cannot arrive unmentioned by being called
something nobody predicted. What is excluded is opening a file, checking for an update and
moving about a document; the reasons are in the test rather than here, one per command.

The ids come from the registry itself rather than from a scan of the source, and that is
not fastidiousness: the colour commands and the stamps are built in a loop, so their ids
are literals nowhere on disk. The scan this replaced was blind to all eleven of them —
including the four stamps the paragraph above is about, which it would have passed as
unbuilt while they shipped.

- A region over **part of a drawing that is not a straight line or a rectangle** is
  reported rather than removed: a curve cannot be split exactly, and neither can a dashed or
  hairline rule, a shape that is filled and outlined at once, or a line the region covers
  only part of the thickness of. A drawing that lies wholly inside the region is removed, and
  a straight line or a rectangle that crosses it is cut at its edge. Still reported and left: a drawing that also clips what is
  drawn after it, a shading, and a block drawn inside another block. A drawing inside a
  reusable block is removed or cut by the same rules as one on the page. A picture is removed, bytes included, whether the page
  draws it or a reusable block on the page does; one the document draws in other places too
  is taken off the marked page only, and the report says it is still in the file.
- Certification signatures: a signature that states which changes a document permits
  afterwards. tpdf reads a certification and says what it permits, signs a document that has
  one without a visible appearance, and does not make one.
  <!-- not-built: file.certifyDocument -->
- General text editing: arbitrary fonts and layouts, adding glyphs to a document's own
  embedded font (new characters come from an installed copy of that font or from Noto),
  paragraph reflow and unsupported complex content streams.

## What Phase 0 established

- Cold start to first page is **276 ms warm**, against a 300 ms target — but ~250 ms of
  that is Tauri and WebKit before any application code runs, so the budget that is
  actually ours is about 50 ms.
- PDFium charges roughly **1 second per render call** on a dense A0 page whatever size
  tile you ask for, so tiling helps by covering less area, never by asking smaller.
- A **worker process boundary is nearly free** — 6 µs of control latency, 0.11 ms to move
  a 4 MB tile — which is what makes sandboxing every parse affordable rather than a
  trade-off.
- **PDFium is not usable for redaction.** Its edit path regenerates whole content streams
  and discards marked content, and `set_text()` silently draws `.notdef` for glyphs
  outside a subsetted font. Surgical `lopdf` operator rewriting does neither.
- A **byte scan cannot verify a redaction** on its own on a document with a Type0 font,
  because the content stream carries glyph ids rather than text. Since 26.11.11 the check
  decodes each string through the `/ToUnicode` map of the font that shows it, and reports
  "not verified" wherever that map is missing, incomplete or maps to private-use
  characters. A verifier that cannot decode a carrier reports "not verified", never "clean".

Known limit carried into Phase 1: on an A0 vector sheet the scroller holds a flawless
60 fps over a screen that is 6--10% sharp while moving. Nothing goes blank — the
low-resolution page under it covers the rest, on the worst frame of every round measured
— but frame rate alone cannot distinguish a viewer that is keeping up from one that has
given up, which is why coverage is now measured beside it.

## Stack

Tauri 2, Svelte 5, Rust, PDFium (via `pdfium-render`), `lopdf`.

Every dependency is permissively licensed, and deliberately so: no AGPL or GPL, which
rules out MuPDF — the engine SumatraPDF uses and the obvious choice on the merits. That
decision is what makes this repository MIT rather than AGPL, and it was taken before the
first line was written, because it is not a decision you can revisit later.

## Build

```
npm install
scripts/fetch_pdfium.py     # pinned PDFium, verified by digest
scripts/gates.py            # all quality gates
```

[`BUILD.md`](BUILD.md) has the details, including why benchmarking through `tauri dev`
without `--release` produces inverted results.

## Security

tpdf parses hostile input by design, and [`docs/THREAT-MODEL.md`](docs/THREAT-MODEL.md) is
the worked-out position rather than a paragraph of reassurance: the trust boundaries, the
sandbox profile in full, and the residual risks in one list, with every claim either
measured and attributed to the spike that measured it, or marked untested.

A redaction made with 26.11.11 or earlier can still hold what it removed. `SECURITY.md` has
which documents, and what to redo, for
[26.11.11](SECURITY.md#redactions-made-with-261111), for
[26.11.10 and earlier](SECURITY.md#redactions-made-with-261110-or-earlier), for
[26.11.9 and earlier](SECURITY.md#redactions-made-with-26119-or-earlier) and for
[26.11.5 and earlier](SECURITY.md#redactions-made-with-26115-or-earlier).

To report a vulnerability, see [`SECURITY.md`](SECURITY.md). Please do not open a public
issue for one.

## A note on the documentation

[`docs/TRAPS.md`](docs/TRAPS.md) is a list of every mistake this project has made that was
expensive enough to be worth writing down — indexed by title in its own table of contents,
with a gate keeping the list and the entries the same list. How many there are is
`grep -c '^### ' docs/TRAPS.md` and is deliberately not written here: this paragraph said
"over two hundred" while the file held 425, which is the same drift the gate exists to
stop one level down. A good half
of the entries are not about PDFs at all but about measurement and about writing checks that
are capable of failing, which is the recurring subject: a test that cannot go red passes
exactly like one that can.

[`docs/RATIONALE.md`](docs/RATIONALE.md) is the other half of the same split: the worked-out
account behind each rule in [`AGENTS.md`](AGENTS.md) — what was measured, what the measurement
cost, and which earlier sentence it corrected. The rule stays in the file an agent loads on
every task; the evidence moved out of it.

It is kept for the next person working on this, and that has generally been me a fortnight
later. It is public on the theory that it is more useful than it is embarrassing.

## Licence

MIT — see [`LICENSE`](LICENSE).

The binaries additionally bundle PDFium and a Rust crate tree, whose licences require their
notices to be reproduced in binary distributions.
[`THIRD-PARTY-NOTICES.md`](THIRD-PARTY-NOTICES.md) is that file: the Rust crates linked
into the binary, the npm packages the bundler actually put in the frontend, and the C++
libraries compiled into PDFium. It is generated by `scripts/third_party_notices.py`, ships
inside both installers, and a gate fails if it goes stale or if a GPL-family licence ever
appears. It carries its own counts, which is why none are quoted here — the three that used
to be were 325, four and fourteen against a tree holding 382, and they had been wrong for
weeks.

That last population is the point of doing it this way: `cargo metadata` is structurally
blind to what is inside a compiled blob, so a sweep that is complete over cargo and silent
about everything else passes exactly like one that covered the whole product. The C++
libraries are enumerated from the licence files shipped beside the library instead, and a
new file appearing there is a finding rather than a footnote.
