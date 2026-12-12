#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
output=target/macos-native-tests
mkdir -p "$output"

run_native_test() {
  local name="$1"
  shift
  printf 'Running tests/macos/%s.m\n' "$name"
  clang -fobjc-arc -fblocks -mmacosx-version-min=15.0 -Wall -Wextra -Werror \
    "tests/macos/$name.m" -framework AppKit "$@" -o "$output/$name"
  "$output/$name"
}

run_native_test ui -Wno-unused-parameter -framework QuartzCore
run_native_test clipboard -framework Foundation
run_native_test recording -framework AVFoundation -framework AVFAudio -framework CoreGraphics \
  -framework CoreMedia -framework CoreVideo -framework AudioToolbox -framework ScreenCaptureKit
printf 'All macOS native tests passed.\n'
