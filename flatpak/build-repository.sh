#!/usr/bin/env bash
# Builds the site of Shuriken's Flatpak repository from the bundles of the kept releases
# (specs/011-flatpak-repository.md, FR-1 to FR-5), and of the devel prerelease when one is given
# (specs/014-devel-channel.md, FR-1). The Repository workflow runs it in the Flathub build image,
# which has flatpak, ostree and gpg; run it there to try it locally.
#
# usage: flatpak/build-repository.sh <bundles> <site> [<devel bundle>]
#
# <bundles> holds one io.github.marc0der.Shuriken-<version>.flatpak per kept release, published on
# stable. <devel bundle>, when given, is published on devel. <site> is
# made into what the site serves under /flatpak/: the signed repository, the file that adds it
# and the files that install the app on stable and on devel. SIGNING_KEY names the key that
# signs, from the keyring in GNUPGHOME.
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

[ "$#" -eq 2 ] || [ "$#" -eq 3 ] || fail "usage: $0 <bundles> <site> [<devel bundle>]"
bundles="$1"
site="$2"
devel_bundle="${3:-}"
[ -z "$devel_bundle" ] || [ -f "$devel_bundle" ] ||
  fail "the devel bundle $devel_bundle does not exist"
[ -n "${SIGNING_KEY:-}" ] || fail "SIGNING_KEY must name the key that signs the repository"
[ -n "${GNUPGHOME:-}" ] || fail "GNUPGHOME must hold the signing key"
[ ! -e "$site" ] || fail "$site exists already; the repository is always built anew"
sign=(--gpg-sign="$SIGNING_KEY" --gpg-homedir="$GNUPGHOME")
repo="$site/flatpak/repo"

# Oldest first, so the ref ends on the highest version (FR-1).
mapfile -t versions < <(
  find "$bundles" -maxdepth 1 -name "$app_id-*.flatpak" -printf '%f\n' |
    sed -e "s/^$app_id-//" -e 's/\.flatpak$//' | sort -V
)
[ "${#versions[@]}" -gt 0 ] || fail "$bundles holds no $app_id-<version>.flatpak bundle"

mkdir -p "$site/flatpak"
ostree init --repo="$repo" --mode=archive

# Publishes the files of <bundle> as a new commit on <target ref>, and sets published to it.
publish_bundle() {
  local bundle="$1" target="$2" before imported bundled
  # Without the ref, the new commit has no parent: each commit stands alone (FR-1).
  ostree refs --repo="$repo" --delete "$target"
  before="$(ostree refs --repo="$repo" | sort)"
  flatpak build-import-bundle --no-update-summary "$repo" "$bundle"
  mapfile -t imported < <(comm -13 <(echo "$before") <(ostree refs --repo="$repo" | sort))
  [ "${#imported[@]}" -eq 1 ] && [[ "${imported[0]}" == "app/$app_id/x86_64/"* ]] ||
    fail "$bundle adds the refs '${imported[*]}', not one new ref of app/$app_id/x86_64"
  bundled="$(ostree rev-parse --repo="$repo" "${imported[0]}")"
  ostree refs --repo="$repo" --delete "${imported[0]}"
  # A new commit of the bundle's files, bound to the target whatever branch the bundle was built
  # on (FR-2). It keeps the bundle's timestamp, subject, body and metadata, so a rebuild from the
  # same bundle gives the same commit (FR-1). From the bundle's commit inside this repository,
  # not from a second one, so the bundle's download size is kept rather than counted again.
  flatpak build-commit-from --no-update-summary "${sign[@]}" --src-ref="$bundled" "$repo" "$target"
  # Only the commit on the target belongs in the repository.
  ostree prune --repo="$repo" --delete-commit="$bundled"
  published="$(ostree rev-parse --repo="$repo" "$target")"
}

declare -A commits
for version in "${versions[@]}"; do
  publish_bundle "$bundles/$app_id-$version.flatpak" "$ref"
  commits["$version"]="$published"
done

if [ -n "$devel_bundle" ]; then
  publish_bundle "$devel_bundle" "$devel_ref"
fi

newest="${commits["${versions[-1]}"]}"

# The AppStream branches, a delta from nothing to the newest version and to devel, and the signed
# summary. This drops every delta it did not make itself, so it runs before the deltas below.
flatpak build-update-repo --generate-static-deltas "${sign[@]}" "$repo"

# An update from any kept release downloads only what changed (FR-1).
for version in "${versions[@]:0:${#versions[@]}-1}"; do
  ostree static-delta generate --repo="$repo" --from="${commits["$version"]}" --to="$newest"
done

# The summary again, now listing those deltas, signed (FR-3).
flatpak build-update-repo --no-update-appstream "${sign[@]}" "$repo"

# The files that add the repository and install the app are served as they are committed.
folder="$(dirname "${BASH_SOURCE[0]}")"
cp "$folder/shuriken.flatpakrepo" "$folder/$app_id.flatpakref" "$folder/$app_id-devel.flatpakref" \
  "$site/flatpak/"
