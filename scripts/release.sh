#!/usr/bin/env bash
# Publish a stable ReadRichards release from a clean main checkout.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

fail() {
    echo "!! $*" >&2
    exit 1
}

clean_main() {
    local status
    [[ "$(git symbolic-ref --short -q HEAD)" == main ]] || fail "Check out main first."
    status="$(git status --porcelain --untracked-files=normal)"
    [[ -z "$status" ]] || fail "Commit or stash pending changes first."
}

number='(0|[1-9][0-9]*)'
if [[ $# != 1 || ! ${1:-} =~ ^$number\.$number\.$number$ ]]; then
    echo "usage: [RC_REPACK=1] scripts/release.sh X.Y.Z" >&2
    exit 2
fi
version="$1"
tag="v$version"
repack="${RC_REPACK:-0}"
[[ "$repack" == 0 || "$repack" == 1 ]] || fail "RC_REPACK must be 0 or 1."
clean_main
current="$(scripts/set-version.sh)"
if [[ "$repack" == 1 && "$version" != "$current" ]]; then
    fail "Repacking requires the current package version ($current)."
fi
if [[ "$(printf '%s\n' "${current%%-*}" "$version" | sort -V | tail -1)" != "$version" ]]; then
    fail "Version $version is older than $current."
fi

# ReadRichards keeps CHANGELOG.md empty until 1.0.0.
notes_args=(--generate-notes)
if [[ "$repack" == 0 && "$version" != 0.* ]]; then
    notes="$(awk -v version="$version" '
        $1 == "##" {
            selected = ($2 == version)
            if (selected) count++
            next
        }
        selected && (started || /[^[:space:]]/) { print; started = 1 }
        END { if (count != 1 || !started) exit 1 }
    ' CHANGELOG.md)" || fail "Expected one non-empty section for ## $version in CHANGELOG.md."
    notes_args=(--notes "$notes")
fi

# Use the push destination even when gh has a different default repository.
url="$(git remote get-url --push --all origin)"
case "$url" in
    git@github.com:*) repo="${url#git@github.com:}" ;;
    https://github.com/*) repo="${url#https://github.com/}" ;;
    ssh://git@github.com/*) repo="${url#ssh://git@github.com/}" ;;
    *) fail "Expected a GitHub SSH or HTTPS URL for origin." ;;
esac
repo="github.com/${repo%.git}"
[[ "$repo" == github.com/ebolax/ReadRichards ]] || fail "Expected origin to point to ebolax/ReadRichards."
gh auth status --hostname github.com
check_remote_release() {
    local remote_tag
    remote_tag="$(git ls-remote --refs "$url" "refs/tags/$tag")"
    if [[ -z "$remote_tag" ]]; then
        [[ "$repack" == 0 ]] || fail "Missing remote tag $tag."
        return
    fi
    [[ "$current" == "$version" && "${remote_tag%%[[:space:]]*}" == "$(git rev-parse HEAD)" ]] ||
        fail "Remote tag $tag already exists at another revision."
    if [[ "$repack" == 1 ]]; then
        gh release view "$tag" --repo "$repo" >/dev/null || fail "Cannot verify existing release $tag."
    elif gh release view "$tag" --repo "$repo" >/dev/null; then
        fail "Release $tag already exists."
    fi
}
check_remote_release
if git show-ref --verify --quiet "refs/tags/$tag"; then
    [[ "$current" == "$version" && "$(git rev-parse "refs/tags/$tag")" == "$(git rev-parse HEAD)" ]] ||
        fail "Local tag $tag already exists at another revision."
fi

# Build from the revision that will be tagged.
if [[ "$current" != "$version" ]]; then
    scripts/set-version.sh "$version"
    scripts/set-version.sh "$version" --check
    git add -- Cargo.toml Cargo.lock
    git diff --cached Cargo.toml
    git commit --only -m "Update to $version" -- Cargo.toml Cargo.lock
fi
clean_main
commit="$(git rev-parse HEAD)"
scripts/build.sh
name="readrichards-$version-macos-aarch64"
stage="artifacts/$name"
[[ -s "$stage/$name.dmg" && -s "$stage/$name.zip" ]] || fail "Missing DMG or ZIP."
clean_main
[[ "$(git rev-parse HEAD)" == "$commit" ]] || fail "HEAD changed during packaging."

if [[ "$repack" == 1 ]]; then
    check_remote_release
    exec gh release upload "$tag" "$stage/$name.dmg" "$stage/$name.zip" --repo "$repo" --clobber
fi

# A retry after a failed push or upload can reuse the same lightweight tag.
if ! git show-ref --verify --quiet "refs/tags/$tag"; then
    git tag "$tag" "$commit"
fi
[[ "$(git rev-parse "refs/tags/$tag")" == "$commit" ]] || fail "Tag $tag changed."
git push --atomic origin "$commit:refs/heads/main" "$commit:refs/tags/$tag"
gh release create "$tag" "$stage/$name.dmg" "$stage/$name.zip" \
    --repo "$repo" --verify-tag --title "ReadRichards $tag" "${notes_args[@]}" --latest
