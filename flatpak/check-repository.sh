#!/usr/bin/env bash
# Checks the repository that build-repository.sh built, before the Repository workflow deploys it
# (specs/011-flatpak-repository.md, FR-9). The Repository workflow runs it in the Flathub build
# image, which has flatpak and ostree.
#
# usage: flatpak/check-repository.sh <bundles> <repo> <public key> [<devel version>]
#
# <bundles> holds the kept releases' bundles the repository was built from, and <public key> is
# the key every signature must verify with. <devel version>, when given and not empty, is the
# version the devel bundle's commit must hold (specs/014-devel-channel.md, FR-6); without it the
# repository must hold no devel commit. Prints one "<version> <commit>" line per kept
# release, newest first, for the run's summary (FR-1), then, when a devel version is given, one
# "devel <devel version> <commit>" line for the devel commit; everything else goes to stderr.
set -euo pipefail

app_id=io.github.marc0der.Shuriken
ref="app/$app_id/x86_64/stable"
devel_ref="app/$app_id/x86_64/devel"

# An error annotation in GitHub Actions. On stderr, apart from the output the workflow keeps,
# as GitHub reads its commands from both.
fail() {
  if [ -n "${GITHUB_ACTIONS:-}" ]; then
    echo "::error::$*" >&2
  else
    echo "error: $*" >&2
  fi
  exit 1
}

[ "$#" -eq 3 ] || [ "$#" -eq 4 ] || fail "usage: $0 <bundles> <repo> <public key> [<devel version>]"
bundles="$1"
repo="$2"
key="$3"
devel_version="${4:-}"

mapfile -t versions < <(
  find "$bundles" -maxdepth 1 -name "$app_id-*.flatpak" -printf '%f\n' |
    sed -e "s/^$app_id-//" -e 's/\.flatpak$//' | sort -V
)
[ "${#versions[@]}" -gt 0 ] || fail "$bundles holds no $app_id-<version>.flatpak bundle"
highest="${versions[-1]}"

expected_refs="$(printf '%s\n' "$ref" appstream/x86_64 appstream2/x86_64 | sort)"
if [ -n "$devel_version" ]; then
  expected_refs="$(printf '%s\n' "$expected_refs" "$devel_ref" | sort)"
fi
refs="$(ostree refs --repo="$repo" | sort)"
[ "$refs" = "$expected_refs" ] ||
  fail "the repository holds the refs ${refs//$'\n'/ }, not ${expected_refs//$'\n'/ }"

# The version of a commit: the newest release its metainfo lists.
version_of() {
  ostree cat --repo="$repo" "$1" "/files/share/metainfo/$app_id.metainfo.xml" |
    sed -n -E 's/.*<release [^>]*version="([^"]+)".*/\1/p' | sed -n 1p
}

mapfile -t all_commits < <(
  find "$repo/objects" -name '*.commit' | sed -E 's|.*/([0-9a-f]{2})/([0-9a-f]{62})\.commit$|\1\2|'
)
declare -A app_commits
devel_commit=""
for commit in "${all_commits[@]}"; do
  binding="$(ostree show --repo="$repo" --print-metadata-key=ostree.ref-binding "$commit" 2> /dev/null)" ||
    binding="nothing"
  case "$binding" in
    "['appstream/x86_64']" | "['appstream2/x86_64']") continue ;;
    "['$devel_ref']")
      [ -n "$devel_version" ] || fail "commit $commit is bound to $devel_ref, but no devel version was given"
      if ostree rev-parse --repo="$repo" "$commit^" > /dev/null 2>&1; then
        fail "commit $commit has a parent; the devel commit must stand alone (specs/014-devel-channel.md, FR-1)"
      fi
      version="$(version_of "$commit")" || fail "commit $commit has no metainfo to read its version from"
      [ "$version" = "$devel_version" ] ||
        fail "commit $commit on $devel_ref holds $version, not the devel version $devel_version"
      [ -z "$devel_commit" ] || fail "commits $devel_commit and $commit are both bound to $devel_ref"
      devel_commit="$commit"
      continue
      ;;
    "['$ref']") ;;
    *) fail "commit $commit is bound to $binding, not to $ref" ;;
  esac
  if ostree rev-parse --repo="$repo" "$commit^" > /dev/null 2>&1; then
    fail "commit $commit has a parent; each release's commit must stand alone (FR-1)"
  fi
  version="$(version_of "$commit")" || fail "commit $commit has no metainfo to read its version from"
  [[ " ${versions[*]} " == *" $version "* ]] ||
    fail "commit $commit holds $version, which is not a kept release (${versions[*]})"
  [ -z "${app_commits["$version"]:-}" ] ||
    fail "commits ${app_commits["$version"]} and $commit both hold $version"
  app_commits["$version"]="$commit"
done
[ "${#app_commits[@]}" -eq "${#versions[@]}" ] ||
  fail "the repository holds ${#app_commits[@]} app commits (${!app_commits[*]}) for the ${#versions[@]} kept releases (${versions[*]})"

newest="${app_commits["$highest"]}"
head="$(ostree rev-parse --repo="$repo" "$ref")"
[ "$head" = "$newest" ] ||
  fail "$ref points at $head, not at $newest, the commit of the highest version $highest"
if [ -n "$devel_version" ]; then
  [ -n "$devel_commit" ] || fail "the repository holds no commit bound to $devel_ref"
  devel_head="$(ostree rev-parse --repo="$repo" "$devel_ref")" || fail "the repository has no $devel_ref"
  [ "$devel_head" = "$devel_commit" ] ||
    fail "$devel_ref points at $devel_head, not at $devel_commit, the commit bound to it"
fi

# Every signature must verify with the committed public key, as a user's Flatpak checks it.
client="$(mktemp -d)"
trap 'rm -rf "$client"' EXIT
location="file://$(realpath "$repo")"
ostree init --repo="$client/repo" --mode=archive
ostree remote add --repo="$client/repo" --set=gpg-verify=true --set=gpg-verify-summary=true \
  --gpg-import="$key" check "$location" >&2
ostree remote refs --repo="$client/repo" check > /dev/null ||
  fail "the summary's signature does not verify with $key; is FLATPAK_GPG_KEY its private half?"
for commit in "${all_commits[@]}"; do
  ostree pull --repo="$client/repo" --commit-metadata-only check "$commit" > /dev/null ||
    fail "the signature of commit $commit does not verify with $key; is FLATPAK_GPG_KEY its private half?"
done
FLATPAK_USER_DIR="$client/flatpak" flatpak remote-add --user --gpg-import="$key" check "$location" >&2
FLATPAK_USER_DIR="$client/flatpak" flatpak remote-info --user check "$ref" >&2 ||
  fail "Flatpak cannot read $ref from the repository with $key"
if [ -n "$devel_version" ]; then
  FLATPAK_USER_DIR="$client/flatpak" flatpak remote-info --user check "$devel_ref" >&2 ||
    fail "Flatpak cannot read $devel_ref from the repository with $key"
fi

deltas="$(ostree static-delta list --repo="$repo")"
for version in "${versions[@]}"; do
  if [ "$version" = "$highest" ]; then
    delta="$newest"
  else
    delta="${app_commits["$version"]}-$newest"
  fi
  grep -xF "$delta" <<< "$deltas" > /dev/null || fail "the repository has no static delta from $version to $highest"
done
if [ -n "$devel_version" ]; then
  grep -xF "$devel_commit" <<< "$deltas" > /dev/null ||
    fail "the repository has no static delta from nothing to the devel commit $devel_commit"
fi

for ((i = ${#versions[@]} - 1; i >= 0; i--)); do
  echo "${versions[i]} ${app_commits["${versions[i]}"]}"
done
if [ -n "$devel_version" ]; then
  echo "devel $devel_version $devel_commit"
fi
