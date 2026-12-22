#!/usr/bin/env bash
# Install this Qiro package for the current user (no root needed).
#   ./install.sh [prefix]     default prefix: ~/.local
# Copies the package to <prefix>/opt/qiro, links <prefix>/bin/qiro, and
# installs the desktop entry and icon. Remove with: ./install.sh --uninstall [prefix]
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
MODE=install
if [[ "${1:-}" == --uninstall ]]; then MODE=uninstall; shift; fi
PREFIX="${1:-$HOME/.local}"
DEST="$PREFIX/opt/qiro"
APPS="$PREFIX/share/applications"
ICONS="$PREFIX/share/icons/hicolor"

if [[ "$MODE" == uninstall ]]; then
  rm -rf "$DEST"
  rm -f "$PREFIX/bin/qiro" "$APPS/qiro.desktop" "$APPS/org.kotikdetka.qiro.desktop" "$ICONS"/*/apps/qiro.png
  echo "Removed Qiro from $PREFIX (account data under ~/.local/share is untouched)."
  exit 0
fi

mkdir -p "$PREFIX/opt" "$PREFIX/bin" "$APPS" "$ICONS"
rm -rf "$DEST.new"
cp -a "$HERE" "$DEST.new"
rm -rf "$DEST"
mv "$DEST.new" "$DEST"
ln -sf "$DEST/qiro" "$PREFIX/bin/qiro"
# The entry's own Exec takes links; its "Quit Qiro" action passes --quit.
sed -e "s|^Exec=qiro --quit$|Exec=$DEST/qiro --quit|" -e "s|^Exec=qiro %u$|Exec=$DEST/qiro %u|" \
  "$HERE/share/applications/org.kotikdetka.qiro.desktop" > "$APPS/org.kotikdetka.qiro.desktop"
# Older installs (and a tg:// default chosen with them) used qiro.desktop. The
# window app_id is org.kotikdetka.qiro, so the new name is the real entry; keep
# the old name as a hidden alias only where it already existed.
if [ -f "$APPS/qiro.desktop" ]; then
  { cat "$APPS/org.kotikdetka.qiro.desktop"; echo "NoDisplay=true"; } > "$APPS/qiro.desktop.new"
  mv "$APPS/qiro.desktop.new" "$APPS/qiro.desktop"
fi
for icon in "$HERE"/share/icons/hicolor/*/apps/qiro.png; do
  size="$(basename "$(dirname "$(dirname "$icon")")")"
  mkdir -p "$ICONS/$size/apps"
  cp "$icon" "$ICONS/$size/apps/qiro.png"
done
command -v update-desktop-database >/dev/null && update-desktop-database "$APPS" || true
# The tg:// scheme handler is NOT claimed here: Qiro never becomes the default
# on its own. Users opt in from Settings (or pick it in their desktop settings);
# the .desktop file still advertises x-scheme-handler/tg so it stays selectable.
command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -q -t "$PREFIX/share/icons/hicolor" || true
echo "Installed Qiro to $DEST (command: $PREFIX/bin/qiro)."
