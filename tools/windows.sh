#!/usr/bin/env bash
# Builds the installer for Windows, on Linux: dist/Parrotfish-windows.exe
# LLVM_MINGW is the folder of llvm-mingw. The engines have to be built already.
set -euo pipefail
cd "$(dirname "$0")/.."
target=x86_64-pc-windows-gnullvm
export PATH=${LLVM_MINGW:?the folder of llvm-mingw}/bin:$PATH
export CC_x86_64_pc_windows_gnullvm=x86_64-w64-mingw32-clang AR_x86_64_pc_windows_gnullvm=llvm-ar

# The window needs this file next to the program, and the bundler only knows that for other compilers.
crate=$(cargo metadata --format-version 1 --locked --filter-platform $target |
  node -p 'JSON.parse(require("fs").readFileSync(0)).packages.find((p) => p.name === "webview2-com-sys").manifest_path')
mkdir -p dist
cp "$(dirname "$crate")/x64/WebView2Loader.dll" dist/WebView2Loader.dll

nice corepack yarn tauri build --target $target --bundles nsis -- --locked -j "${JOBS:-6}"
installer=$(ls -t target/$target/release/bundle/nsis/*-setup.exe | head -1)
grep -q 'oname=WebView2Loader.dll' target/$target/release/nsis/x64/installer.nsi
cp "$installer" dist/Parrotfish-windows.exe
ls -lh dist/Parrotfish-windows.exe
