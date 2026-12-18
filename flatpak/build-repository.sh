#!/usr/bin/env bash
# Builds the site of Shuriken's Flatpak repository from the bundles of the kept releases
# (specs/011-flatpak-repository.md, FR-1 to FR-5). The Repository workflow runs it in the Flathub
# build image, which has flatpak, ostree and gpg; run it there to try it locally.
#
# usage: flatpak/build-repository.sh <bundles> <site>
#
# <bundles> holds one io.github.marc0der.Shuriken-<version>.flatpak per kept release. <site> is
# made into what the site serves under /flatpak/: the signed repository, the file that adds it
# and the files that install the app on stable and on devel. SIGNING_KEY names the key that
# signs, from the keyring in GNUPGHOME.
set -euo pipefail

app_id=io.github.marc0der.Shuriken
ref="app/$app_id/x86_64/stable"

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

[ "$#" -eq 2 ] || fail "usage: $0 <bundles> <site>"
bundles="$1"
site="$2"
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

declare -A commits
for version in "${versions[@]}"; do
  # Without the ref, the new commit has no parent: each release's commit stands alone (FR-1).
  ostree refs --repo="$repo" --delete "$ref"
  flatpak build-import-bundle --no-update-summary "$repo" "$bundles/$app_id-$version.flatpak"
  mapfile -t imported < <(ostree refs --repo="$repo")
  [ "${#imported[@]}" -eq 1 ] && [[ "${imported[0]}" == "app/$app_id/x86_64/"* ]] ||
    fail "the bundle of $version holds ${imported[*]}, not one ref of app/$app_id/x86_64"
  bundled="$(ostree rev-parse --repo="$repo" "${imported[0]}")"
  ostree refs --repo="$repo" --delete "${imported[0]}"
  # A new commit of the bundle's files, bound to stable whatever branch the bundle was built on
  # (FR-2). It keeps the bundle's timestamp, subject, body and metadata, so a rebuild from the
  # same bundles gives the same commit (FR-1). From the bundle's commit inside this repository,
  # not from a second one, so the bundle's download size is kept rather than counted again.
  flatpak build-commit-from --no-update-summary "${sign[@]}" --src-ref="$bundled" "$repo" "$ref"
  # Only the commit on stable belongs in the repository.
  ostree prune --repo="$repo" --delete-commit="$bundled"
  commits["$version"]="$(ostree rev-parse --repo="$repo" "$ref")"
done

newest="${commits["${versions[-1]}"]}"

# The AppStream branches of the newest version, a delta from nothing to it, and the signed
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
