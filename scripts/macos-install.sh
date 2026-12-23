#!/bin/bash
# Install or update Qiro on macOS from the latest GitHub release:
#   curl -fsSL https://raw.githubusercontent.com/kotikdetka/Qiro/main/scripts/macos-install.sh | bash
#
# Qiro has no Apple Developer ID, so the app is only ad-hoc signed and not
# notarized. Gatekeeper checks only files that carry the com.apple.quarantine
# attribute, which browsers add to downloads and curl does not. Downloading
# here with curl, and clearing the attribute in case something added it, lets
# Qiro open without the "move to Bin" warning. The archive is checked against
# the release's SHA-256 and its code signature is verified before install.
#
# Environment:
#   QIRO_INSTALL_DIR  folder to install into (default /Applications, else ~/Applications)
#   QIRO_VERSION      release tag such as v2026.1017.2948 (default: the newest verified release)
#   QIRO_ZIP_URL      archive URL (curl syntax, file:// works); skips the checksum
#                      unless QIRO_SHA256 is set
#   QIRO_NO_OPEN=1    don't open Qiro when done
set -euo pipefail

# Braces: piped into bash, nothing runs until the whole script has arrived.
{
REPO=kotikdetka/Qiro
ASSET=qiro-macos-aarch64.zip

say() { printf '%s\n' "$*"; }
die() { printf 'qiro install: %s\n' "$*" >&2; exit 1; }

[ "$(uname -s)" = Darwin ] || die "this installer is for macOS"
[ "$(uname -m)" = arm64 ] || die "Qiro needs a Mac with Apple Silicon"
major="$(sw_vers -productVersion | cut -d. -f1)"
[ "$major" -ge 14 ] || die "Qiro needs macOS 14 or later (this Mac has $(sw_vers -productVersion))"

if [ -n "${QIRO_INSTALL_DIR:-}" ]; then
  dest_dir="$QIRO_INSTALL_DIR"
elif [ -w /Applications ]; then
  dest_dir=/Applications
else
  dest_dir="$HOME/Applications"
fi
mkdir -p "$dest_dir"
# Resolved, so /var and /private/var name the same app when matching processes.
dest_dir="$(cd "$dest_dir" && pwd -P)"
app="$dest_dir/Qiro.app"

if [ -n "${QIRO_ZIP_URL:-}" ]; then
  zip_url="$QIRO_ZIP_URL"
  sums_url=""
else
  # The tag and its checksums come from the website, which only main can
  # deploy and which lists only releases whose signatures verify; GitHub's
  # "latest" release is not trusted (docs/decisions/release-secrets.md).
  site="https://qirogram.com/data"
  tag="${QIRO_VERSION:-}"
  if [ -z "$tag" ]; then
    # A release can go out without a Mac build; this file names the newest with one.
    tag="$(curl -fsSL "$site/release-tag-macos.txt" 2>/dev/null || curl -fsSL "$site/release-tag.txt")" || die "couldn't fetch the current release"
    tag="$(printf '%s' "$tag" | tr -d '[:space:]')"
  fi
  case "$tag" in v[0-9]*.[0-9]*.[0-9]*) ;; *) die "not a release tag: $tag" ;; esac
  base="https://github.com/$REPO/releases/download/$tag"
  zip_url="$base/$ASSET"
  sums_url="$site/sums/$tag.txt"
fi

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

say "Downloading $zip_url"
curl -fL --progress-bar -o "$work/$ASSET" "$zip_url" || die "download failed"

want="${QIRO_SHA256:-}"
if [ -z "$want" ] && [ -n "$sums_url" ]; then
  sums="$(curl -fsSL "$sums_url")" || die "couldn't fetch the release checksums"
  want="$(printf '%s\n' "$sums" | awk -v f="$ASSET" '$2 == f {print $1}')"
  [ -n "$want" ] || die "the release checksums don't list $ASSET"
fi
if [ -n "$want" ]; then
  got="$(shasum -a 256 "$work/$ASSET" | awk '{print $1}')"
  [ "$got" = "$want" ] || die "checksum mismatch (expected $want, got $got)"
  say "Checksum OK"
fi

ditto -x -k "$work/$ASSET" "$work/unpacked"
new="$work/unpacked/Qiro.app"
[ -d "$new" ] || die "the archive has no Qiro.app"
codesign --verify --deep --strict "$new" || die "Qiro.app's code signature is invalid"
xattr -dr com.apple.quarantine "$new" 2>/dev/null || true

# Replace a running copy only after it has quit, so its files aren't swapped
# out from under it. Only the copy being replaced: Qiro runs one instance, so
# when this one runs, `--quit` reaches it; any other copy is left alone.
exe="$app/Contents/MacOS/qiro"
# Fixed-string match on the command line: the path may hold regex characters.
running() { ps -axo command= | awk -v e="$exe" '$0 == e || index($0, e " ") == 1 { found = 1 } END { exit !found }'; }
if running; then
  say "Quitting Qiro to update it"
  "$exe" --quit </dev/null >/dev/null 2>&1 || true
  for _ in $(seq 1 20); do running || break; sleep 0.5; done
  ! running || die "Qiro is still running; quit it and run this again"
fi

# Stage next to the destination, then swap with renames on one volume so an
# interrupted install never leaves a half-deleted Qiro.app.
staged="$dest_dir/.Qiro.app.installing"
old="$dest_dir/.Qiro.app.old"
rm -rf "$staged" "$old"
ditto "$new" "$staged"
if [ -e "$app" ]; then mv "$app" "$old"; fi
mv "$staged" "$app"
rm -rf "$old"
xattr -dr com.apple.quarantine "$app" 2>/dev/null || true

version="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$app/Contents/Info.plist" 2>/dev/null || echo unknown)"
say "Installed Qiro $version to $app"
if [ "${QIRO_NO_OPEN:-}" != 1 ]; then
  open "$app"
fi
exit 0
}
