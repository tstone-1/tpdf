#!/usr/bin/env bash
# Run from the repository with the pinned PDFium, language data and npm dependencies installed.
set -euo pipefail
cd "$(dirname "$0")/../.."
source /etc/os-release
if [[ $ID != ubuntu || $VERSION_ID != 22.04 || $(uname -m) != x86_64 ]]; then
    echo 'Build the x86-64 release AppImage on Ubuntu 22.04.' >&2
    exit 1
fi
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
jobs=${CMAKE_BUILD_PARALLEL_LEVEL:-$(nproc)}
download() {
    local url=$1 checksum=$2 file=$3
    curl --fail --silent --show-error --location --retry 3 "$url" -o "$file"
    echo "$checksum  $file" | sha256sum --check
}
fetch_source() {
    local name=$1 url=$2 checksum=$3
    download "$url" "$checksum" "$work/$name.tar.gz"
    mkdir "$work/$name"
    tar -xf "$work/$name.tar.gz" --strip-components=1 -C "$work/$name"
}
fetch_source leptonica https://github.com/DanBloomberg/leptonica/releases/download/1.87.0/leptonica-1.87.0.tar.gz \
    c73363397f96eb1295602bf44d708a994ad42046c791bf03ea0505d829bdb6a7
# Tesseract 5.5.5
fetch_source tesseract https://codeload.github.com/tesseract-ocr/tesseract/tar.gz/4292f6890aa86ef64eba32090358f40f69dd6d28 \
    39c4bf5a786227d60177b5d347621ca8ba9939adcfa748346bbcc87239fbb22a

# The OCR worker supplies pixels. Leptonica uses PNG internally. Its built-in bitmap font needs
# the TIFF reader, which Leptonica compiles only when JPEG is enabled too.
cmake -S "$work/leptonica" -B "$work/lept-build" -DCMAKE_BUILD_TYPE=Release \
    -DCMAKE_INSTALL_PREFIX="$work/prefix" -DCMAKE_INSTALL_LIBDIR=lib \
    -DBUILD_SHARED_LIBS=OFF -DCMAKE_POSITION_INDEPENDENT_CODE=ON -DSTRICT_CONF=ON \
    -DENABLE_GIF=OFF -DENABLE_JPEG=ON -DENABLE_TIFF=ON -DENABLE_WEBP=OFF -DENABLE_OPENJPEG=OFF
cmake --build "$work/lept-build" --parallel "$jobs"
cmake --install "$work/lept-build"
cmake -S "$work/tesseract" -B "$work/tess-build" -DCMAKE_BUILD_TYPE=Release \
    -DLeptonica_DIR="$work/prefix/lib/cmake/leptonica" -DBUILD_SHARED_LIBS=ON \
    -DCMAKE_SKIP_RPATH=ON -DENABLE_NATIVE=OFF -DBUILD_TRAINING_TOOLS=OFF \
    -DDISABLE_TIFF=ON -DDISABLE_CURL=ON -DDISABLE_ARCHIVE=ON -DGRAPHICS_DISABLED=ON
cmake --build "$work/tess-build" --target libtesseract --parallel "$jobs"

# Use the first SONAME the worker requests, including on distributions that ship Tesseract 5.
dest=scratch/appimage-ocr
mkdir -p "$dest"
install -m 755 "$work/tess-build/libtesseract.so" "$dest/libtesseract.so.5"
strip --strip-unneeded "$dest/libtesseract.so.5"
patchelf --set-soname libtesseract.so.5 "$dest/libtesseract.so.5"
install -m 644 "$work/tesseract/LICENSE" "$dest/tesseract-LICENSE"
install -m 644 "$work/leptonica/leptonica-license.txt" "$dest/leptonica-LICENSE"
# The Tauri CLI normally fetches the AppImage output plugin and its runtime from
# moving "continuous" releases. Give it a private cache with verified inputs.
export XDG_CACHE_HOME="$work/cache"
tools="$XDG_CACHE_HOME/tauri"
mkdir -p "$tools"
tauri=https://github.com/tauri-apps/binary-releases/releases/download
download "$tauri/apprun-old/AppRun-x86_64" \
    f30140a43a0a59e46db21bdefdf749b9e9f2c6946e92afabbacf98b8ae73fb4f "$tools/AppRun-x86_64"
download "$tauri/linuxdeploy-07333c6/linuxdeploy-x86_64.AppImage" \
    36a2d7e274d12e1050d0e9ecfe11d339ed54720b2bec464c286d53f8b07f5c62 "$tools/linuxdeploy-07333c6-x86_64.AppImage"
download https://github.com/linuxdeploy/linuxdeploy-plugin-appimage/releases/download/1-alpha-20250213-1/linuxdeploy-plugin-appimage-x86_64.AppImage \
    992d502a248e14ab185448ddf6f6e7d25558cb84d4623c354c3af350c25fccb3 "$tools/linuxdeploy-plugin-appimage.AppImage"
export LDAI_RUNTIME_FILE="$work/runtime-x86_64"
download https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64 \
    2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d "$LDAI_RUNTIME_FILE"
chmod +x "$tools/"* "$LDAI_RUNTIME_FILE"
export UPDATE_INFORMATION='gh-releases-zsync|tstone-1|tpdf|latest|tpdf_*_amd64.AppImage.zsync'
export APPIMAGE_EXTRACT_AND_RUN=1
npm run tauri -- build --bundles appimage --config src-tauri/tauri.appimage-x64.conf.json -- --locked
