#!/usr/bin/env bash
set -euo pipefail
dmg="$1"
version="$2"
work="$(mktemp -d target/install.XXXXXX)"
trap 'rm -rf "$work"' EXIT
(cd "$(dirname "$dmg")" && shasum -a 256 -c "$(basename "$dmg").sha256")
hdiutil verify -quiet "$dmg"
hdiutil attach -quiet -readonly -nobrowse -mountpoint "$PWD/$work/volume" "$dmg"
trap 'hdiutil detach -quiet "$work/volume" && rm -rf "$work"' EXIT
[[ "$(readlink "$work/volume/Applications")" == /Applications ]]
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
