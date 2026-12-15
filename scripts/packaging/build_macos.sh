#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
arch="$(uname -m)"
version="$(awk -F '"' '/^version = / {print $2; exit}' Cargo.toml)"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+([-+][0-9A-Za-z.+-]+)?$ ]]
dmg="mark-shot-${version//+/.}-macos-$arch.dmg"
media=target/media-macos
library=libmarkshot-media.dylib
(cd "$media" && shasum -a 256 "$library" MEDIA-SOURCES.tar.xz | diff - SHA256SUMS)

for file in target/release/mark-shot "$media/$library"; do
  [[ "$(lipo -archs "$file")" == "$arch" ]] || { echo "Wrong architecture: $file" >&2; exit 1; }
  vtool -show-build "$file" | grep -E 'minos 15\.0$' >/dev/null || {
    echo "Expected macOS deployment target 15.0: $file" >&2
    exit 1
  }
  otool -L "$file" | awk -v name="${file##*/}" '
    NR == 1 || $1 ~ /^\/(usr\/lib|System\/Library)\// { next }
    NR == 2 && name == "libmarkshot-media.dylib" && $1 == "@rpath/" name { next }
    { print "Unexpected dependency: " $0; exit 1 }
  '
done

out=target/macos
mkdir -p "$out"
work="$(mktemp -d "$out/build.XXXXXX")"
trap 'rm -rf "$work"' EXIT
app="$work/Mark Shot.app"
contents="$app/Contents"
resources="$contents/Resources"
plist="$contents/Info.plist"
mkdir -p "$contents/MacOS/media" "$resources/media/licenses" "$resources/licenses"
install -m 755 target/release/mark-shot "$contents/MacOS/"
install -m 755 "$media/$library" "$contents/MacOS/media/"
cp "$media"/{MEDIA-SOURCES.tar.xz,FFMPEG-CONFIG.h,FFMPEG-CONFIG.mak,NOTICES.txt} "$resources/media/"
cp "$media"/licenses/{FFMPEG,OPENH264}.txt "$resources/media/licenses/"
cp LICENSE-APACHE LICENSE-MIT assets/fonts/LICENSE-*.txt "$resources/licenses/"
cp assets/icons/mark-shot/LICENSE "$resources/licenses/LICENSE-ICONS.txt"

cp src/backend/macos/Info.plist "$plist"
plutil -insert CFBundlePackageType -string APPL "$plist"
plutil -insert CFBundleVersion -string "${version%%[-+]*}" "$plist"
plutil -insert CFBundleShortVersionString -string "${version%%[-+]*}" "$plist"
plutil -insert CFBundleIconFile -string MarkShot.icns "$plist"
plutil -insert LSUIElement -bool true "$plist"

icons="$work/MarkShot.iconset"
mkdir "$icons"
sips -s format png -z 1024 1024 assets/hicolor/scalable/apps/mark-shot.svg --out "$work/icon.png" >/dev/null
for size in 16 32 128 256 512; do
  sips -Z "$size" "$work/icon.png" --out "$icons/icon_${size}x$size.png" >/dev/null
  sips -Z "$((size * 2))" "$work/icon.png" --out "$icons/icon_${size}x$size@2x.png" >/dev/null
done
iconutil -c icns "$icons" -o "$resources/MarkShot.icns"

codesign --force --sign - "$contents/MacOS/media/$library"
(cd "$resources/media" && shasum -a 256 "../../MacOS/media/$library" MEDIA-SOURCES.tar.xz > SHA256SUMS)
codesign --force --sign - "$app"

sips -s format png -Z 500 packaging/macos/installer.svg --out "$work/installer.png" >/dev/null
sips -s format png packaging/macos/installer.svg --out "$work/installer@2x.png" >/dev/null
settings="$PWD/packaging/macos/installer.json"
(cd "$work" && uvx --python 3.12 dmgbuild@2.0.0 -s "$settings" "Mark Shot" "$dmg")
(cd "$work" && shasum -a 256 "$dmg" > "$dmg.sha256")
bash tests/macos/package.sh "$work/$dmg" "$version"
rm -rf "$out/Mark Shot.app"
mv "$app" "$work/$dmg" "$work/$dmg.sha256" "$out/"
