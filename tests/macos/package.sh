#!/usr/bin/env bash
set -euo pipefail
dmg="$1"
version="$2"
work="$(mktemp -d target/install.XXXXXX)"
trap 'rm -rf "$work"' EXIT
(cd "$(dirname "$dmg")" && shasum -a 256 -c "$(basename "$dmg").sha256")
hdiutil verify -quiet "$dmg"
[[ "$(hdiutil imageinfo -plist "$dmg" | plutil -extract Format raw -)" == UDZO ]]
hdiutil attach -quiet -readonly -nobrowse -mountpoint "$PWD/$work/volume" "$dmg"
trap 'hdiutil detach -quiet "$work/volume" && rm -rf "$work"' EXIT
[[ "$(readlink "$work/volume/Applications")" == /Applications ]]
[[ "$(diskutil info -plist "$PWD/$work/volume" | plutil -extract FilesystemType raw -)" == apfs ]]
uvx --python 3.12 --from dmgbuild==2.0.0 python - "$work/volume/.DS_Store" <<'PYTHON'
import sys
from ds_store import DSStore
from mac_alias import Alias

with DSStore.open(sys.argv[1], "r") as store:
    assert store["."]["bwsp"]["WindowBounds"] == "{{200, 160}, {500, 280}}"
    assert store["Mark Shot.app"]["Iloc"] == (135, 88)
    assert store["Applications"]["Iloc"] == (365, 88)
    view = store["."]["icvp"]
    assert view["iconSize"] == 88 and view["textSize"] == 13
    assert view["backgroundType"] == 2
    assert Alias.from_bytes(view["backgroundImageAlias"]).target.filename == ".background.tiff"
PYTHON
tiffutil -extract 1 "$work/volume/.background.tiff" -out "$work/retina.tiff"
app="$work/Mark Shot.app"
ditto "$work/volume/Mark Shot.app" "$app"
hdiutil detach -quiet "$work/volume"
trap 'rm -rf "$work"' EXIT

codesign --verify --deep --strict --verbose "$app"
(
  cd "$app/Contents"
  plutil -lint Info.plist
  field() { plutil -extract "$1" raw Info.plist; }
  [[ "$(field CFBundleIdentifier)" == io.github.jswysnemc.MarkShot ]]
  [[ "$(field CFBundlePackageType)" == APPL && "$(field CFBundleExecutable)" == mark-shot ]]
  [[ "$(field LSMinimumSystemVersion)" == 15.0 ]]
  [[ "$(field CFBundleVersion)" == "${version%%[-+]*}" ]]
  [[ "$(field CFBundleShortVersionString)" == "$(field CFBundleVersion)" ]]
  [[ -n "$(field NSMicrophoneUsageDescription)" && -n "$(field NSAudioCaptureUsageDescription)" ]]
  [[ -s "Resources/$(field CFBundleIconFile)" ]]
  (cd Resources/media && shasum -a 256 -c SHA256SUMS)
  actual="$(MacOS/mark-shot --version)"
  [[ "$actual" == "mark-shot $version" ]]
)
