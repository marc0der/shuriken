#!/usr/bin/env bash
# Prints the devel version of the checked-out commit and the commit's date, for the workflows
# that build and publish devel bundles (specs/014-devel-channel.md, Terms, 'Devel version', and
# FR-10). `cargo xtask flatpak` builds the same two values in Rust; an xtask test keeps them equal.
#
# usage: flatpak/devel-version.sh
#
# Prints one line: "<version>+devel.<first seven characters of the commit> <YYYY-MM-DD>", where
# <version> is the version of the [package] table of the commit's Cargo.toml and the date is the
# commit's committer date in UTC.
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

[ "$#" -eq 0 ] || fail "usage: $0"

commit="$(git rev-parse HEAD)"
version="$(
  git show HEAD:Cargo.toml |
    sed -n -E '/^\[package\][[:space:]]*$/,/^\[/s/^version[[:space:]]*=[[:space:]]*"([^"]+)"[[:space:]]*$/\1/p' |
    sed -n 1p
)"
[ -n "$version" ] || fail "the Cargo.toml of $commit has no quoted version in its [package] table"
date="$(TZ=UTC git show --no-patch --format=%cd --date=format-local:%Y-%m-%d HEAD)"

echo "$version+devel.${commit:0:7} $date"
