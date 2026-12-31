#!/usr/bin/env bash
# Builds the app for Macs with Apple silicon, on a Mac: dist/Parrotfish-mac.dmg
# The engines have to be built already.
set -euo pipefail
cd "$(dirname "$0")/.."
corepack yarn tauri build --target aarch64-apple-darwin --bundles app,dmg -- --locked
bundle=target/aarch64-apple-darwin/release/bundle
app=$bundle/macos/Parrotfish.app
# Without an Apple account it is only signed for itself. That still has to be whole, or no Mac opens it.
codesign --verify --deep --strict "$app"
# The computer that builds has libraries that other Macs don't. Nothing may need them.
for program in "$app"/Contents/MacOS/* "$app"/Contents/Resources/engines/{listen,llama-server,ffmpeg,ffprobe}; do
  if otool -L "$program" | tail -n +2 | grep -vE '^[[:space:]]+(/usr/lib/|/System/)'; then
    echo "$program needs something that isn't on every Mac" >&2
    exit 1
  fi
done
"$app/Contents/Resources/engines/ffmpeg" -hide_banner -version | head -1
"$app/Contents/Resources/engines/listen" devices
mkdir -p dist
cp "$bundle"/dmg/*.dmg dist/Parrotfish-mac.dmg
ls -lh dist/Parrotfish-mac.dmg
