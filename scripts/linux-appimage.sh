#!/usr/bin/env bash
# Make <package>.AppImage beside the package directory linux-package.sh built.
#   scripts/linux-appimage.sh dist/linux/qiro-linux-x86_64
# An AppImage is the type-2 runtime followed by a squashfs image. The runtime is
# static and pinned below. Requires curl, mksquashfs, sha256sum.
set -euo pipefail

PKG="${1:?usage: linux-appimage.sh <package directory>}"
PKG="$(cd "$PKG" && pwd)"
NAME="$(basename "$PKG")"
RUNTIME_TAG=20251108
case "$NAME" in
  qiro-linux-x86_64) ARCH=x86_64 SHA=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d ;;
  qiro-linux-aarch64) ARCH=aarch64 SHA=00cbdfcf917cc6c0ff6d3347d59e0ca1f7f45a6df1a428a0d6d8a78664d87444 ;;
  *) echo "error: unexpected package name $NAME" >&2; exit 2 ;;
esac

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
curl -fsSL --retry 5 --retry-all-errors -o "$work/runtime" \
  "https://github.com/AppImage/type2-runtime/releases/download/$RUNTIME_TAG/runtime-$ARCH"
echo "$SHA  $work/runtime" | sha256sum -c -

cp -a "$PKG" "$work/AppDir"
cd "$work/AppDir"
rm install.sh   # installs a directory, which an AppImage is not
# A link, so /proc/self/exe is still the binary next to lib/.
ln -s qiro AppRun
cp share/applications/org.kotikdetka.qiro.desktop .
cp share/icons/hicolor/256x256/apps/qiro.png qiro.png
ln -s qiro.png .DirIcon

mksquashfs "$work/AppDir" "$work/image" -root-owned -noappend -no-progress -quiet -comp zstd
OUT="$PKG.AppImage"
cat "$work/runtime" "$work/image" > "$OUT"
chmod 755 "$OUT"
(cd "$(dirname "$OUT")" && sha256sum "$NAME.AppImage" > "$NAME.AppImage.sha256")
echo "Packaged $OUT ($(du -h "$OUT" | cut -f1))"
