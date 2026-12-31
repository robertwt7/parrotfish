#!/usr/bin/env bash
# Uses the app from a .dmg on a Mac: makes subtitles of a sentence that the Mac says itself, in two
# languages, and reads what the window shows. Downloads 2 GB of models. For GitHub's computers.
#
#   tools/mac-try.sh Parrotfish-mac.dmg
set -euo pipefail
dmg=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
cd "$(dirname "$0")/.."
work=$(mktemp -d)
mkdir -p dist "$work/disk"
# On GitHub this is shown on the page of the run.
tell() { echo "::notice title=$1::$(tr -s '\r\n' ' ' <<<"$2" | cut -c1-900)"; }
# What went wrong, on the page of the run as well.
exec 2> >(tee "$work/errors" >&2)
trap 'sleep 1; echo "::error title=Line $LINENO::$BASH_COMMAND: $(tail -c 700 "$work/errors" | tr "\n" " ")"' ERR

hdiutil attach -nobrowse -mountpoint "$work/disk" "$dmg"
# This folder is behind a link, as some people's Applications are.
cp -R "$work/disk/Parrotfish.app" "$work/"
hdiutil detach -quiet "$work/disk"
app=$work/Parrotfish.app
codesign --verify --deep --strict "$app"
engines=$app/Contents/Resources/engines
begun=$SECONDS
card=$(GGML_METAL_BF16_DISABLE=1 "$engines/listen" devices 2>/dev/null)
tell "Graphics after $((SECONDS - begun)) s" "$card"

say -o "$work/said.wav" --data-format=LEI16@22050 \
  "The train leaves at seven tomorrow morning. Please do not forget to bring the blue umbrella."
"$engines/ffmpeg" -v error -i "$work/said.wav" -c:a pcm_s16le "$work/A film.mkv"
mkdir "$work/data"
echo '{"speech":"whisper-turbo","translation":"hymt-1.8b","languages":["id"]}' >"$work/data/settings.json"
if ! cargo run -q -p parrotfish-core --example subtitles -- \
  "$work/data" "$engines" "$work/A film.mkv" id,ja --from en --download --pack >"$work/log" 2>&1; then
  cat "$work/log"
  echo "::error title=No subtitles::$(tail -c 900 "$work/log" | tr '\n' ' ')"
  exit 1
fi
cat "$work/log"
tell "Time" "$(grep -E '^ *[0-9.]+s|lines of' "$work/log")"
for language in en id ja; do tell "Subtitles: $language" "$(cat "$work/A film.$language.srt")"; done
grep -qi umbrella "$work/A film.en.srt"
grep -qi payung "$work/A film.id.srt"
test -s "$work/A film.with subtitles.mkv"

cat >"$work/read.swift" <<'SWIFT'
import AppKit
import Vision
let picture = NSImage(contentsOfFile: CommandLine.arguments[1])!.cgImage(forProposedRect: nil, context: nil, hints: nil)!
let request = VNRecognizeTextRequest()
try VNImageRequestHandler(cgImage: picture).perform([request])
print((request.results ?? []).compactMap { $0.topCandidates(1).first?.string }.joined(separator: " | "))
SWIFT
swiftc -o "$work/read" "$work/read.swift"

PARROTFISH_DATA=$work/data "$app/Contents/MacOS/parrotfish" &
pid=$!
begun=$SECONDS
shown=
until grep -q "A film" <<<"$shown" || [ $((SECONDS - begun)) -gt 90 ]; do
  sleep 1
  screencapture -x dist/mac-window.png
  shown=$("$work/read" dist/mac-window.png)
done
tell "Window after $((SECONDS - begun)) s" "$shown"
kill $pid # fails when it's gone already
grep -q "Settings" <<<"$shown"
grep -q "A film" <<<"$shown"
