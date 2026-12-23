#!/usr/bin/env bash
# Publish site/ from main to https://qirogram.com, with the newest verified
# release's data. Run on the web server by qirogram-site.timer; see README.md.
# The old site stays up unless every step works.
set -euo pipefail
umask 022

STATE="${STATE_DIRECTORY:?run by qirogram-site.service}"
src="$STATE/src"
if [[ ! -d "$src/.git" ]]; then
  rm -rf "$src"
  git clone --quiet --depth 1 --branch main https://github.com/kotikdetka/Qiro.git "$src"
else
  git -C "$src" fetch --quiet --depth 1 origin main
  git -C "$src" reset --quiet --hard FETCH_HEAD
fi

# This folder's gh stands in for the GitHub CLI, which refuses to run without a login.
export PATH="$(dirname "$(realpath "$0")"):$PATH" PYTHONDONTWRITEBYTECODE=1
new="$STATE/builds/$(date -u +%Y%m%d%H%M%S)"
mkdir -p "$STATE/builds"
trap 'rm -rf "$new"' ERR
cp -r "$src/site" "$new"
(cd "$src" && python3 scripts/site-release-data.py "$new/data/release.json")
[[ -s "$new/data/release-tag.txt" ]] || { echo "no verified release; keeping the old site" >&2; false; }
# The install scripts need this file; one failed download can leave it out.
tag="$(cat "$new/data/release-tag.txt")"
[[ -s "$new/data/sums/$tag.txt" ]] || { echo "no checksums for $tag; keeping the old site" >&2; false; }

ln -sfn "$new" "$STATE/www.new"
mv -T "$STATE/www.new" "$STATE/www"
# Keep this build and the one before it.
find "$STATE/builds" -mindepth 1 -maxdepth 1 -type d | sort | head -n -2 | xargs -r rm -rf
echo "published $(git -C "$src" rev-parse --short HEAD), $tag"
