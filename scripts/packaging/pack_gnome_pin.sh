#!/usr/bin/env bash
set -euo pipefail

root=$(cd -- "$(dirname -- "$0")/../.." && pwd)
source_dir="$root/assets/gnome-shell/mark-shot-pin@jswysnemc"
output_dir="$root/target/gnome-extension"
if (( $# )); then
    output_dir="$1"
fi
mkdir -p -- "$output_dir"
output_dir=$(cd -- "$output_dir" && pwd)
stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
install -m 644 -- "$source_dir"/*.js "$source_dir/metadata.json" "$root/LICENSE-MIT" "$stage/"
# 1. 【GNOME扩展】【分发包】入口、模块与许可证都位于归档根目录
(cd -- "$stage" && zip -q "$stage/mark-shot-pin@jswysnemc.shell-extension.zip" ./*.js metadata.json LICENSE-MIT)
install -m 644 -- "$stage/mark-shot-pin@jswysnemc.shell-extension.zip" "$output_dir/"
echo "$output_dir/mark-shot-pin@jswysnemc.shell-extension.zip"
