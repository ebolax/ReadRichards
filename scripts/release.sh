#!/usr/bin/env bash
# Publish a stable ReadRichards release from a clean main checkout.
# --dry-run builds local packages without Git or GitHub operations.
# RC_REPACK=1 rebuilds the tagged commit and replaces only its DMG and ZIP.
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

# Keep temporary files and directory changes scoped to this build.
build_package() (
    target=aarch64-apple-darwin
    cache="$PWD/target"
    mkdir -p "$cache"
    stage=$(mktemp -d "$cache/readrichards-release.XXXXXXXX")
    trap 'rm -rf "$stage"' EXIT

    if [[ "$dry_run" == 1 && "$current" != "$version" ]]; then
        # Compile a versioned copy while reusing the project Cargo cache.
        mkdir "$stage/source"
        cp -R Cargo.toml Cargo.lock rust-toolchain.toml .cargo src locales assets scripts LICENSE "$stage/source/"
        cd "$stage/source"
        scripts/set-version.sh "$version"
    fi
    scripts/set-version.sh "$version" --check
    cargo build --locked --bin readrichards --release --target "$target" --target-dir "$cache"

    app="$stage/image/ReadRichards.app"
    contents="$app/Contents"
    mkdir -p "$contents/MacOS" "$contents/Resources"
    install -m 755 "$cache/$target/release/readrichards" "$contents/MacOS/ReadRichards"
    cp LICENSE "$contents/Resources/LICENSE"
    cp assets/DjVu-LICENSE.txt assets/Font-Notices.txt "$contents/Resources/"
    for family in Manrope Inter PlusJakartaSans DMSans Outfit; do
      cp "assets/$family/OFL.txt" "$contents/Resources/$family-OFL.txt"
    done
    iconset="$stage/ReadRichards.iconset"
    mkdir "$iconset"
    for size in 16 32 128 256 512; do
      for scale in 1 2; do
        suffix=""
        if [[ $scale == 2 ]]; then suffix="@2x"; fi
        sips -Z "$((size * scale))" assets/ReadRichards.png \
          --out "$iconset/icon_${size}x${size}${suffix}.png" >/dev/null
      done
    done
    iconutil -c icns "$iconset" -o "$contents/Resources/ReadRichards.icns"

    cat > "$contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "https://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key><string>app.readrichards.reader.appkit</string>
  <key>CFBundleName</key><string>ReadRichards</string>
  <key>CFBundleExecutable</key><string>ReadRichards</string>
  <key>CFBundleIconFile</key><string>ReadRichards.icns</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>${version%%-*}</string>
  <key>LSMinimumSystemVersion</key><string>14.0</string>
  <key>NSPrincipalClass</key><string>NSApplication</string>
  <key>CFBundleDocumentTypes</key>
  <array>
    <dict>
      <key>CFBundleTypeName</key><string>PDF document</string>
      <key>CFBundleTypeRole</key><string>Viewer</string>
      <key>LSHandlerRank</key><string>Alternate</string>
      <key>LSItemContentTypes</key><array><string>com.adobe.pdf</string></array>
    </dict>
    <dict>
      <key>CFBundleTypeName</key><string>DjVu document</string>
      <key>CFBundleTypeRole</key><string>Viewer</string>
      <key>LSHandlerRank</key><string>Alternate</string>
      <key>LSItemContentTypes</key><array><string>org.ebolax.readrichards.djvu</string></array>
    </dict>
    <dict>
      <key>CFBundleTypeName</key><string>Microsoft Word document</string>
      <key>CFBundleTypeRole</key><string>Viewer</string>
      <key>LSHandlerRank</key><string>Alternate</string>
      <key>LSItemContentTypes</key>
      <array>
        <string>com.microsoft.word.doc</string>
        <string>org.openxmlformats.wordprocessingml.document</string>
      </array>
    </dict>
    <dict>
      <key>CFBundleTypeName</key><string>Comic book archive</string>
      <key>CFBundleTypeRole</key><string>Viewer</string>
      <key>LSHandlerRank</key><string>Alternate</string>
      <key>LSItemContentTypes</key>
      <array>
        <string>org.ebolax.readrichards.cbz</string>
        <string>org.ebolax.readrichards.cbr</string>
        <string>org.ebolax.readrichards.cb7</string>
      </array>
    </dict>
    <dict>
      <key>CFBundleTypeName</key><string>Text document</string>
      <key>CFBundleTypeRole</key><string>Viewer</string>
      <key>LSHandlerRank</key><string>Alternate</string>
      <key>LSItemContentTypes</key>
      <array>
        <string>org.oasis-open.opendocument.text</string>
        <string>org.idpf.epub-container</string>
        <string>com.mobipocket.mobi</string>
        <string>org.ebolax.readrichards.azw3</string>
        <string>org.ebolax.readrichards.fb2</string>
        <string>public.rtf</string>
        <string>public.plain-text</string>
      </array>
    </dict>
  </array>
  <key>UTImportedTypeDeclarations</key>
  <array>
    <dict>
      <key>UTTypeIdentifier</key><string>org.ebolax.readrichards.djvu</string>
      <key>UTTypeDescription</key><string>DjVu document</string>
      <key>UTTypeConformsTo</key><array><string>public.data</string></array>
      <key>UTTypeTagSpecification</key>
      <dict>
        <key>public.filename-extension</key><array><string>djvu</string></array>
        <key>public.mime-type</key><string>image/vnd.djvu</string>
      </dict>
    </dict>
    <dict>
      <key>UTTypeIdentifier</key><string>org.ebolax.readrichards.fb2</string>
      <key>UTTypeDescription</key><string>FictionBook 2 ebook</string>
      <key>UTTypeConformsTo</key><array><string>public.xml</string></array>
      <key>UTTypeTagSpecification</key>
      <dict><key>public.filename-extension</key><array><string>fb2</string></array></dict>
    </dict>
    <dict>
      <key>UTTypeIdentifier</key><string>org.ebolax.readrichards.azw3</string>
      <key>UTTypeDescription</key><string>Kindle Format 8 ebook</string>
      <key>UTTypeConformsTo</key><array><string>public.data</string></array>
      <key>UTTypeTagSpecification</key>
      <dict><key>public.filename-extension</key><array><string>azw3</string></array></dict>
    </dict>
    <dict>
      <key>UTTypeIdentifier</key><string>com.mobipocket.mobi</string>
      <key>UTTypeDescription</key><string>Mobipocket ebook</string>
      <key>UTTypeConformsTo</key><array><string>public.data</string></array>
      <key>UTTypeTagSpecification</key>
      <dict>
        <key>public.filename-extension</key><array><string>mobi</string></array>
        <key>public.mime-type</key><string>application/x-mobipocket-ebook</string>
      </dict>
    </dict>
    <dict>
      <key>UTTypeIdentifier</key><string>org.ebolax.readrichards.cbz</string>
      <key>UTTypeDescription</key><string>CBZ comic book</string>
      <key>UTTypeConformsTo</key><array><string>public.data</string><string>public.archive</string></array>
      <key>UTTypeTagSpecification</key>
      <dict><key>public.filename-extension</key><array><string>cbz</string></array></dict>
    </dict>
    <dict>
      <key>UTTypeIdentifier</key><string>org.ebolax.readrichards.cbr</string>
      <key>UTTypeDescription</key><string>CBR comic book</string>
      <key>UTTypeConformsTo</key><array><string>public.data</string><string>public.archive</string></array>
      <key>UTTypeTagSpecification</key>
      <dict><key>public.filename-extension</key><array><string>cbr</string></array></dict>
    </dict>
    <dict>
      <key>UTTypeIdentifier</key><string>org.ebolax.readrichards.cb7</string>
      <key>UTTypeDescription</key><string>CB7 comic book</string>
      <key>UTTypeConformsTo</key><array><string>public.data</string><string>public.archive</string></array>
      <key>UTTypeTagSpecification</key>
      <dict><key>public.filename-extension</key><array><string>cb7</string></array></dict>
    </dict>
  </array>
</dict>
</plist>
PLIST

    plutil -lint "$contents/Info.plist"
    codesign --force --sign - "$app"
    codesign --verify --strict "$app"
    if [[ $(lipo -archs "$contents/MacOS/ReadRichards") != arm64 ]]; then
      echo "Expected an Apple Silicon executable." >&2
      exit 1
    fi

    # Both archives contain the same signed app. Only the DMG needs an install link.
    ditto -c -k --sequesterRsrc --keepParent "$app" "$stage/$name.zip"
    unzip -tq "$stage/$name.zip"
    ln -s /Applications "$stage/image/Applications"
    hdiutil create -quiet -volname "ReadRichards" -srcfolder "$stage/image" \
      -fs HFS+ -format UDZO "$stage/$name.dmg"
    hdiutil verify -quiet "$stage/$name.dmg"

    # Leave other versions and unrelated files alone when rebuilding a release.
    mkdir -p "$output"
    if [[ -e "$output/ReadRichards.app" ]]; then
      mv "$output/ReadRichards.app" "$stage/previous.app"
    fi
    mv "$app" "$output/"
    mv -f "$stage/$name.dmg" "$stage/$name.zip" "$output/"
    printf 'Local release ready in %s\n' "$output"
)

repack=${RC_REPACK:-0}
[[ "$repack" == 0 || "$repack" == 1 ]] || fail "RC_REPACK must be 0 or 1."
dry_run=0
if [[ ${1:-} == --dry-run ]]; then dry_run=1; shift; fi
number='(0|[1-9][0-9]*)'
if [[ $# != 1 || ! ${1:-} =~ ^$number\.$number\.$number$ ]]; then
    echo "usage: [RC_REPACK=1] scripts/release.sh [--dry-run] X.Y.Z" >&2
    exit 2
fi
version="$1"
tag="v$version"
name="readrichards-$version-macos-aarch64"
output="$PWD/artifacts/$name"
[[ $(uname -s) == Darwin && $(uname -m) == arm64 ]] || fail "Packaging requires macOS on Apple Silicon."
scripts/set-version.sh --check
current="$(scripts/set-version.sh)"
if [[ "$repack" == 1 && "$current" != "$version" ]]; then
    fail "Repack requires the checked-out version $current."
fi
if [[ "$dry_run" == 0 && "$(printf '%s\n' "${current%%-*}" "$version" | sort -V | tail -1)" != "$version" ]]; then
    fail "Version $version is older than $current."
fi

# ReadRichards keeps CHANGELOG.md empty until 1.0.0.
notes_args=(--generate-notes)
if [[ "$version" == 0.* ]]; then
    [[ -f CHANGELOG.md && ! -s CHANGELOG.md ]] || fail "Keep CHANGELOG.md empty until 1.0.0."
elif [[ "$repack" == 0 ]]; then
    notes="$(awk -v version="$version" '
        $1 == "##" {
            selected = ($2 == version || $2 == "[" version "]")
            if (selected) count++
            next
        }
        selected && (started || /[^[:space:]]/) { print; started = 1 }
        END { if (count != 1 || !started) exit 1 }
    ' CHANGELOG.md)" || fail "Expected one non-empty section for ## $version in CHANGELOG.md."
    notes_args=(--notes "$notes")
fi

if [[ "$dry_run" == 1 ]]; then
    build_package
    echo "Local build only. No GitHub upload."
    exit 0
fi

clean_main
git rev-parse --verify HEAD >/dev/null || fail "Commit the project first."
# Use the push destination even when gh has a different default repository.
url="$(git remote get-url --push --all origin)"
case "$url" in
    git@github.com:*) repo="${url#git@github.com:}" ;;
    https://github.com/*) repo="${url#https://github.com/}" ;;
    ssh://git@github.com/*) repo="${url#ssh://git@github.com/}" ;;
    *) fail "Expected a GitHub SSH or HTTPS URL for origin." ;;
esac
repo="github.com/$(printf '%s' "${repo%.git}" | tr '[:upper:]' '[:lower:]')"
[[ "$repo" == github.com/ebolax/readrichards ]] || fail "Expected origin to point to ebolax/ReadRichards."
gh auth status --hostname github.com
remote_commit() {
    if [[ "$repack" == 0 ]]; then
        git ls-remote --refs "$url" "refs/tags/$tag" | awk '{print $1}'
        return
    fi
    # Prefer the commit behind an annotated tag, or the lightweight tag itself.
    git ls-remote "$url" "refs/tags/$tag" "refs/tags/$tag^{}" |
        awk '/\^\{\}$/ {peeled=$1; next} {ref=$1} END {print (peeled ? peeled : ref)}'
}
remote_tag="$(remote_commit)"
if [[ "$repack" == 1 ]]; then
    [[ "$remote_tag" == "$(git rev-parse HEAD)" ]] || fail "Remote tag $tag must exist and point to HEAD."
    gh release view "$tag" --repo "$repo" >/dev/null || fail "Cannot access existing release $tag."
elif [[ -n "$remote_tag" ]]; then
    [[ "$current" == "$version" && "$(git rev-parse HEAD)" == "$remote_tag" ]] ||
        fail "Remote tag $tag already exists at another revision."
    if gh release view "$tag" --repo "$repo" >/dev/null; then
        fail "Release $tag already exists."
    fi
fi
if git show-ref --verify --quiet "refs/tags/$tag"; then
    local_ref="refs/tags/$tag"
    if [[ "$repack" == 1 ]]; then local_ref+="^{}"; fi
    [[ "$current" == "$version" && "$(git rev-parse "$local_ref")" == "$(git rev-parse HEAD)" ]] ||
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
build_package
[[ -s "$output/$name.dmg" && -s "$output/$name.zip" ]] || fail "Missing DMG or ZIP."
clean_main
[[ "$(git rev-parse HEAD)" == "$commit" ]] || fail "HEAD changed during packaging."

if [[ "$repack" == 1 ]]; then
    [[ "$(remote_commit)" == "$commit" ]] || fail "Remote tag $tag changed during packaging."
    # Replace one at a time so a failed upload leaves the other format available.
    for ext in dmg zip; do
        gh release upload "$tag" "$output/$name.$ext" --repo "$repo" --clobber
    done
    exit 0
fi

# A retry after a failed push or upload can reuse the same lightweight tag.
if ! git show-ref --verify --quiet "refs/tags/$tag"; then
    git tag "$tag" "$commit"
fi
[[ "$(git rev-parse "refs/tags/$tag")" == "$commit" ]] || fail "Tag $tag changed."
git push --atomic origin "$commit:refs/heads/main" "$commit:refs/tags/$tag"
gh release create "$tag" "$output/$name.dmg" "$output/$name.zip" \
    --repo "$repo" --verify-tag --title "ReadRichards $tag" "${notes_args[@]}" --latest
