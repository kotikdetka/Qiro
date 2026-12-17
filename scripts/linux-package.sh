#!/usr/bin/env bash
# Assemble the Linux package: a relocatable directory + tarball holding `qiro`
# and the native libraries Qiro loads at runtime, so it needs no env vars.
#
#   qiro-linux-<arch>/
#     qiro                      RUNPATH $ORIGIN/lib
#     qiro-webview              RUNPATH $ORIGIN/lib  (mini apps; needs the system's WebKitGTK 4.1)
#     lib/libtdjson.so           RUNPATH $ORIGIN
#     lib/libqiro_calls.so      RUNPATH $ORIGIN  (calls: tgcalls behind Qiro's C API, LGPL-3.0)
#     lib/libqirovideo.so       RUNPATH $ORIGIN  (in-process video, native/qirovideo)
#     lib/libav{codec,format,util,filter,device}.so.N, libsw{scale,resample}.so.N   FFmpeg, LGPL-2.1+
#     ffmpeg, ffprobe            RUNPATH $ORIGIN/lib  (same FFmpeg build, no libx264; video send/edit, photos, camera)
#     licenses/ffmpeg/           FFmpeg license texts + exact source and configure line
#     licenses/qiro-calls/      libqiro_calls' source pins and its parts' notices
#     lib/libssl.so.3, libcrypto.so.3   (bundled OpenSSL, see decision doc)
#     share/applications/org.kotikdetka.qiro.desktop, share/icons/hicolor/<size>/apps/qiro.png
#     install.sh, README.txt, LICENSE, THIRD_PARTY.md, THIRD_PARTY_LICENSES.md
#     licenses/                  native-library license texts (scripts/stage-licenses.sh)
#
# Inputs (env, all optional):
#   QIRO_BIN            release binary            (default target/release/qiro)
#   QIRO_WEBVIEW_BIN    mini-app helper           (default target/release/qiro-webview)
#   QIRO_TDJSON_PATH    libtdjson.so              (default native/prefix/lib/libtdjson.so)
#   QIRO_CALLS_DIR      scripts/build-tgcalls.sh  (default vendor/qiro-calls)
#   QIRO_FFMPEG_PREFIX  scripts/build-ffmpeg.sh   (default vendor/ffmpeg/prefix)
#   OUT                  output directory          (default dist/linux)
# Requires patchelf, readelf, ldd, tar.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
[[ "$(uname -s)" == Linux ]] || { echo "error: linux-package.sh must run on Linux" >&2; exit 2; }
for tool in patchelf readelf ldd tar; do
  command -v "$tool" >/dev/null || { echo "error: missing required tool: $tool" >&2; exit 2; }
done

BIN="${QIRO_BIN:-target/release/qiro}"
WEBVIEW_BIN="${QIRO_WEBVIEW_BIN:-target/release/qiro-webview}"
TDJSON="${QIRO_TDJSON_PATH:-native/prefix/lib/libtdjson.so}"
CALLS="${QIRO_CALLS_DIR:-vendor/qiro-calls}"
FFMPEG="${QIRO_FFMPEG_PREFIX:-vendor/ffmpeg/prefix}"
QIROVIDEO="$FFMPEG/lib/libqirovideo.so"
OUT="${OUT:-dist/linux}"
for f in "$BIN" "$WEBVIEW_BIN" "$TDJSON" "$CALLS/lib/libqiro_calls.so" "$CALLS/share/SOURCES.txt" "$QIROVIDEO" "$FFMPEG/bin/ffmpeg" "$FFMPEG/bin/ffprobe"; do
  [[ -f "$f" ]] || { echo "error: missing input $f" >&2; exit 2; }
done

NAME="$("$BIN" --release-asset-name)"
[[ "$NAME" =~ ^qiro-linux-(x86_64|aarch64)$ ]] || { echo "error: unexpected asset name $NAME" >&2; exit 2; }
PKG="$OUT/$NAME"
TARBALL="$OUT/$NAME-bundle.tar.gz"

rm -rf "$PKG" "$TARBALL" "$TARBALL.sha256"
mkdir -p "$PKG/lib" "$PKG/share/applications" "$PKG/share/icons/hicolor"

install -m 755 "$BIN" "$PKG/qiro"
install -m 755 "$WEBVIEW_BIN" "$PKG/qiro-webview"
# cp -L: tdjson installs may be symlink chains; ship the real file under the name the loader opens.
install -m 755 "$(readlink -f "$TDJSON")" "$PKG/lib/libtdjson.so"
# qiro-calls-sys looks for the call library in lib/ beside the executable.
install -m 755 "$(readlink -f "$CALLS/lib/libqiro_calls.so")" "$PKG/lib/libqiro_calls.so"
# In-process video: the shim plus FFmpeg's shared libraries under their
# sonames (dynamic linking keeps FFmpeg replaceable, as the LGPL asks).
install -m 755 "$(readlink -f "$QIROVIDEO")" "$PKG/lib/libqirovideo.so"
ffmpeg_libs=0
for lib in "$FFMPEG"/lib/lib{avcodec,avformat,avutil,avfilter,avdevice,swscale,swresample}.so.*; do
  base="$(basename "$lib")"
  [[ "$base" =~ ^lib[a-z]+\.so\.[0-9]+$ ]] || continue
  install -m 755 "$(readlink -f "$lib")" "$PKG/lib/$base"
  ffmpeg_libs=$((ffmpeg_libs + 1))
done
(( ffmpeg_libs == 7 )) || { echo "error: expected 7 FFmpeg libraries in $FFMPEG/lib, found $ffmpeg_libs" >&2; exit 2; }
# The command-line tools Qiro runs (src/media_tools.rs finds them next to `qiro`).
install -m 755 "$FFMPEG/bin/ffmpeg" "$PKG/ffmpeg"
install -m 755 "$FFMPEG/bin/ffprobe" "$PKG/ffprobe"
mkdir -p "$PKG/licenses/ffmpeg"
install -m 644 "$FFMPEG"/share/qirovideo/* "$PKG/licenses/ffmpeg/"
mkdir -p "$PKG/licenses/qiro-calls"
install -m 644 "$CALLS/share/SOURCES.txt" "$PKG/licenses/qiro-calls/SOURCES.txt"
cp -R "$CALLS/share/licenses" "$PKG/licenses/qiro-calls/licenses"
chmod -R u=rwX,go=rX "$PKG/licenses/qiro-calls"

# Bundle OpenSSL: libssl.so.3 / libcrypto.so.3 as resolved for the shipped
# libraries (libtdjson needs them; libssl in turn needs libcrypto).
vendor_openssl() {
  local changed=1 lib dep path
  while (( changed )); do
    changed=0
    for lib in "$PKG"/lib/*.so*; do
      while read -r dep path; do
        case "$dep" in
          libssl.so.*|libcrypto.so.*)
            if [[ ! -e "$PKG/lib/$dep" ]]; then
              [[ -n "$path" && -f "$path" ]] || { echo "error: cannot resolve $dep for $lib" >&2; exit 1; }
              install -m 755 "$(readlink -f "$path")" "$PKG/lib/$dep"
              changed=1
            fi ;;
        esac
      done < <(env -u LD_LIBRARY_PATH ldd "$lib" | awk '$2 == "=>" {print $1, $3}')
    done
  done
}
vendor_openssl

# Only drop symbols from libraries we built ourselves; the distro OpenSSL is
# left as shipped.
strip --strip-unneeded "$PKG/lib/libtdjson.so" "$PKG/lib/libqiro_calls.so" \
  "$PKG"/lib/libqirovideo.so "$PKG"/lib/libav*.so.* "$PKG"/lib/libsw*.so.* \
  "$PKG/ffmpeg" "$PKG/ffprobe" || true

patchelf --set-rpath '$ORIGIN/lib' "$PKG/qiro"
patchelf --set-rpath '$ORIGIN/lib' "$PKG/qiro-webview"
patchelf --set-rpath '$ORIGIN/lib' "$PKG/ffmpeg"
patchelf --set-rpath '$ORIGIN/lib' "$PKG/ffprobe"
for lib in "$PKG"/lib/*.so*; do
  patchelf --set-rpath '$ORIGIN' "$lib"
done

install -m 644 assets/org.kotikdetka.qiro.desktop "$PKG/share/applications/org.kotikdetka.qiro.desktop"
for icon in assets/icons/hicolor/*/apps/qiro.png; do
  size="$(basename "$(dirname "$(dirname "$icon")")")"
  install -D -m 644 "$icon" "$PKG/share/icons/hicolor/$size/apps/qiro.png"
done
install -m 755 scripts/linux-install.sh "$PKG/install.sh"
install -m 644 scripts/linux-package-README.txt "$PKG/README.txt"
bash scripts/stage-licenses.sh "$PKG"

bash scripts/check-bundle-elf.sh "$PKG"

tar -C "$OUT" --owner=0 --group=0 --numeric-owner -czf "$TARBALL" "$NAME"
(cd "$OUT" && sha256sum "$(basename "$TARBALL")" > "$(basename "$TARBALL").sha256")
echo "Packaged $TARBALL ($(du -h "$TARBALL" | cut -f1))"
