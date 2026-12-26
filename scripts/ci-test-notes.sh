#!/usr/bin/env bash
# Runs a test command and, when it fails, repeats the failed tests and their
# panics as notes on the workflow run, so the reason shows without the log.
#
# Usage: scripts/ci-test-notes.sh cargo test ...
set -uo pipefail
log=$(mktemp)
trap 'rm -f "$log"' EXIT
"$@" 2>&1 | tee "$log"
code=${PIPESTATUS[0]}
if [ "$code" -ne 0 ]; then
  note() {
    # One note holds about 4 KB; %0A is a line break in a workflow command.
    head -c 3500 | sed 's/%/%25/g' | awk -v title="$1" \
      '{ text = text (NR > 1 ? "%0A" : "") $0 } END { if (NR) print "::error title=" title "::" text }'
  }
  # `-A1` keeps the ` --> file:line` a compiler error is followed by.
  grep -aE -A1 '^test .* FAILED$|^error(\[|:)' "$log" | awk '!seen[$0]++' | note "failures"
  grep -aA4 -E "^thread '.*' .*panicked at" "$log" | tail -n 60 | note "panics"
fi
exit "$code"
