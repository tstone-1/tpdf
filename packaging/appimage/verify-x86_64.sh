#!/usr/bin/env bash
# Exercise the distributable bytes, outside the checkout, on the release build's Ubuntu version.
set -euo pipefail
if [[ $# != 1 ]]; then echo 'Expected one x86-64 AppImage.' >&2; exit 2; fi
image=$(realpath "$1")
repo=$(cd "$(dirname "$0")/../.." && pwd)
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
cd "$work"
"$image" --appimage-extract > /dev/null
app=$work/squashfs-root
lib=$app/usr/lib/libtesseract.so.5
test -s "$lib"
test -s "$app/usr/share/doc/tesseract-ocr/LICENSE"
test -s "$app/usr/share/doc/leptonica/LICENSE"
test -s "$app/usr/share/metainfo/com.timostein.tpdf.appdata.xml"
appstreamcli validate-tree "$app"
desktop-file-validate "$app/tpdf.desktop"
dependencies=$(patchelf --print-needed "$lib")
if grep -q 'lept' <<< "$dependencies"; then
    echo 'The bundled OCR engine still needs the system Leptonica library.' >&2
    exit 1
fi
python3 "$repo/scripts/check_glibc_floor.py" --appimage-x64 \
    "$app/usr/bin/tpdf" "$app/usr/bin/tpdf-cli" "$app/usr/lib/libwebkit2gtk-4.1.so.0"

check_ocr() {
    local scan=$1 language=$2 invoice=$3 loaded
    pdftotext "$scan" before.txt
    if grep -Fq "$invoice" before.txt; then
        echo "The $language invoice already contains searchable text." >&2
        return 1
    fi
    LD_DEBUG=libs LD_DEBUG_OUTPUT="$work/loader-$language" "$app/usr/bin/tpdf-cli" \
        ocr "$scan" --language "$language" -o "$work/$language.pdf" --json > "$language.json" 2> ocr.log || {
        cat ocr.log >&2
        return 1
    }
    if grep -q '^Error in ' ocr.log; then cat ocr.log >&2; return 1; fi
    # A preinstalled Tesseract can mask a broken bundle on a build machine.
    loaded=$(sed -n 's/^.*calling init: \(.*\/libtesseract\.so[^ ]*\)$/\1/p' "$work/loader-$language".* | sort -u)
    if [[ ! "$loaded" -ef "$lib" ]]; then
        echo "Expected the bundled OCR library, loaded: $loaded" >&2
        return 1
    fi
    pdftotext "$language.pdf" after.txt
    grep -Fq "$invoice" after.txt
}
check_ocr "$repo/site/sample-scan.pdf" en INV-2026-0417
check_ocr "$repo/site/de/beispiel-scan.pdf" de RE-2026-0417

# A process can open a blank WebKit window and still exit cleanly. Read the actual first screen.
export WEBKIT_DISABLE_DMABUF_RENDERER=1 WEBKIT_DISABLE_COMPOSITING_MODE=1
export XDG_CONFIG_HOME="$work/config" XDG_DATA_HOME="$work/data" XDG_CACHE_HOME="$work/cache"
mkdir -p "$XDG_CONFIG_HOME" "$XDG_DATA_HOME" "$XDG_CACHE_HOME"
LC_ALL=C timeout 60 xvfb-run -a -s '-screen 0 1280x900x24' dbus-run-session -- bash -eu -c '
    "$1" --appimage-extract-and-run >launch.log 2>&1 &
    viewer=$!
    trap "kill $viewer 2>/dev/null || true" EXIT
    for ((i=0; i<25; i++)); do
        sleep 1
        kill -0 "$viewer" || break
        scrot -o window.png
        tesseract window.png window --psm 11 2>/dev/null
        if grep -iq "Open a PDF" window.txt; then exit 0; fi
    done
    cat launch.log >&2
    exit 1
' bash "$image"
echo '[OK] AppImage viewer opened and its OCR made both invoice numbers searchable.'
