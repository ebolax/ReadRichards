#!/bin/bash
# Package the native AppKit release locally. No Git or publishing operations.
set -euo pipefail
cd "$(dirname "$0")/.."

target=aarch64-apple-darwin
./scripts/set-version.sh --check
version=$(./scripts/set-version.sh)
cargo build --locked --release --target "$target" --target-dir target
name="readrichards-$version-macos-aarch64"
output="$PWD/artifacts/$name"
stage=$(mktemp -d "$PWD/target/appkit-release.XXXXXXXX")
trap 'rm -rf "$stage"' EXIT
app="$stage/image/ReadRichards.app"
contents="$app/Contents"
mkdir -p "$contents/MacOS" "$contents/Resources"
install -m 755 "target/$target/release/readrichards" "$contents/MacOS/ReadRichards"
cp LICENSE "$contents/Resources/LICENSE"
cp assets/Font-Notices.txt "$contents/Resources/"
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
