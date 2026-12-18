#!/usr/bin/env bash
# Adds a devel build's release entry to the top of the metainfo's <releases>
# (specs/014-devel-channel.md, FR-10). The Flatpak manifest runs it on the build's copy of the
# metainfo, before it installs that copy.
#
# usage: flatpak/devel-entry.sh <metainfo>
#
# Reads the devel version from SHURIKEN_DEVEL_VERSION and the commit's date from
# SHURIKEN_DEVEL_DATE, which the filled-in manifest sets for a devel build only. Without a devel
# version, as in a release build, it leaves the metainfo as it is.
set -euo pipefail

# An error annotation in GitHub Actions, a plain error elsewhere.
fail() {
  if [ -n "${GITHUB_ACTIONS:-}" ]; then
    echo "::error::$*" >&2
  else
    echo "error: $*" >&2
  fi
  exit 1
}

[ "$#" -eq 1 ] || fail "usage: $0 <metainfo>"
metainfo="$1"

version="${SHURIKEN_DEVEL_VERSION:-}"
[ -n "$version" ] || exit 0
date="${SHURIKEN_DEVEL_DATE:-}"
[ -n "$date" ] || fail "SHURIKEN_DEVEL_DATE is not set, so $metainfo cannot date the devel entry of $version"
[ -f "$metainfo" ] || fail "$metainfo is not a file"

releases_line='^([[:space:]]*)<releases>[[:space:]]*$'
mapfile -t lines < "$metainfo"
count=0
for line in "${lines[@]}"; do
  if [[ $line =~ $releases_line ]]; then
    count=$((count + 1))
  fi
done
[ "$count" -eq 1 ] || fail "$metainfo has $count <releases> lines, not one"

for line in "${lines[@]}"; do
  printf '%s\n' "$line"
  if [[ $line =~ $releases_line ]]; then
    printf '%s  <release version="%s" date="%s" type="development"/>\n' \
      "${BASH_REMATCH[1]}" "$version" "$date"
  fi
done > "$metainfo"
