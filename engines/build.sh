#!/usr/bin/env bash
# Builds the engines: `listen`, `llama-server` and `ffmpeg`.
#
#   engines/build.sh windows   on Linux, with llvm-mingw, for a graphics card through Vulkan
#   engines/build.sh macos     on a Mac with Apple silicon, for its graphics through Metal
#   engines/build.sh linux     for the tests, on the processor
#
# The result is in engines/out/<system>. JOBS says how much of the computer it may use.
set -euo pipefail
cd "$(dirname "$0")"
source versions.sh
system=${1:?windows, macos or linux}
jobs=${JOBS:-6}
here=$PWD
build=$here/build/$system
out=$here/out/$system

get() { # get <folder> <repository> <tag>
  [ -e "src/$1/.tag-$3" ] && return
  rm -rf "src/$1"
  git -c advice.detachedHead=false clone -q --depth 1 -b "$3" "https://github.com/$2" "src/$1"
  touch "src/$1/.tag-$3"
}
mkdir -p src "$build"
export CMAKE_BUILD_PARALLEL_LEVEL=$jobs
get whisper.cpp ggml-org/whisper.cpp "$WHISPER"
get llama.cpp ggml-org/llama.cpp "$LLAMA"
if [ ! -e "src/ffmpeg/.tag-$FFMPEG" ]; then
  rm -rf src/ffmpeg && mkdir -p src/ffmpeg
  curl -fsSL "https://ffmpeg.org/releases/ffmpeg-$FFMPEG.tar.xz" | tar xJ -C src/ffmpeg --strip-components 1
  touch "src/ffmpeg/.tag-$FFMPEG"
fi

# Finds where somebody speaks. It's small enough to be part of the app.
if [ ! -e src/silero.bin ]; then
  curl -fsSL -o src/silero.part "https://huggingface.co/ggml-org/whisper-vad/resolve/$SILERO/ggml-silero-v6.2.0.bin"
  if command -v sha256sum >/dev/null; then sum=(sha256sum); else sum=(shasum -a 256); fi
  echo "$SILERO_SHA256  src/silero.part" | "${sum[@]}" -c - >/dev/null
  mv src/silero.part src/silero.bin
fi

# Any processor since 2013 has these. Leaving them out would make everything several times slower.
x64=(-DGGML_SSE42=ON -DGGML_AVX=ON -DGGML_AVX2=ON -DGGML_BMI2=ON -DGGML_FMA=ON -DGGML_F16C=ON)
common=(-G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_POLICY_VERSION_MINIMUM=3.10)

case $system in
  windows)
    : "${LLVM_MINGW:?the folder of llvm-mingw}"
    export PATH=$LLVM_MINGW/bin:$PATH
    get Vulkan-Headers KhronosGroup/Vulkan-Headers "$VULKAN"
    get Vulkan-Loader KhronosGroup/Vulkan-Loader "$VULKAN"
    get SPIRV-Headers KhronosGroup/SPIRV-Headers "$VULKAN"
    cmake -S src/SPIRV-Headers -B "$build/spirv" -G Ninja -DCMAKE_INSTALL_PREFIX="$build/sdk" >/dev/null
    cmake --install "$build/spirv" >/dev/null
    # Vulkan itself comes with the driver of the graphics card. This only says what is in it.
    llvm-dlltool -m i386:x86-64 -D vulkan-1.dll -d src/Vulkan-Loader/loader/vulkan-1.def -l "$build/libvulkan-1.a"
    # The parts for the graphics card are files of their own, so that a computer without Vulkan
    # still starts the rest.
    cmake -S . -B "$build/engines" "${common[@]}" "${x64[@]}" \
      -DCMAKE_SYSTEM_NAME=Windows -DCMAKE_SYSTEM_PROCESSOR=x86_64 \
      -DCMAKE_C_COMPILER=x86_64-w64-mingw32-clang -DCMAKE_CXX_COMPILER=x86_64-w64-mingw32-clang++ \
      -DCMAKE_RC_COMPILER=x86_64-w64-mingw32-windres \
      -DCMAKE_C_FLAGS=-D_WIN32_WINNT=0x0A00 -DCMAKE_CXX_FLAGS=-D_WIN32_WINNT=0x0A00 \
      -DCMAKE_FIND_ROOT_PATH="$LLVM_MINGW/x86_64-w64-mingw32;$build/sdk" -DCMAKE_PREFIX_PATH="$build/sdk" \
      -DCMAKE_FIND_ROOT_PATH_MODE_PROGRAM=NEVER \
      -DBUILD_SHARED_LIBS=ON -DGGML_BACKEND_DL=ON -DGGML_VULKAN=ON \
      -DVulkan_INCLUDE_DIR="$here/src/Vulkan-Headers/include" -DVulkan_LIBRARY="$build/libvulkan-1.a" \
      -DVulkan_GLSLC_EXECUTABLE="$(command -v glslc)" \
      -DCMAKE_EXE_LINKER_FLAGS="-static-libstdc++ -static" -DCMAKE_SHARED_LINKER_FLAGS="-static-libstdc++ -static" \
      -DCMAKE_MODULE_LINKER_FLAGS="-static-libstdc++ -static"
    ff=(--target-os=mingw32 --arch=x86_64 --enable-cross-compile --cross-prefix=x86_64-w64-mingw32-
        --cc=x86_64-w64-mingw32-clang --extra-ldflags=-static)
    dot=.exe
    ;;
  macos)
    # The programs for the graphics are compiled here. Otherwise every start would do it, which
    # takes seconds, and half a minute on a slow Mac.
    cmake -S . -B "$build/engines" "${common[@]}" -DBUILD_SHARED_LIBS=OFF \
      -DCMAKE_OSX_ARCHITECTURES=arm64 -DCMAKE_OSX_DEPLOYMENT_TARGET=13.0 \
      -DGGML_METAL=ON -DGGML_METAL_EMBED_LIBRARY=OFF -DGGML_METAL_MACOSX_VERSION_MIN=13.0
    ff=(--arch=arm64 --extra-cflags=-mmacosx-version-min=13.0 --extra-ldflags=-mmacosx-version-min=13.0)
    dot=
    ;;
  linux)
    cmake -S . -B "$build/engines" "${common[@]}" "${x64[@]}" -DBUILD_SHARED_LIBS=OFF
    ff=()
    dot=
    ;;
  *) echo "windows, macos or linux" >&2; exit 1 ;;
esac
nice cmake --build "$build/engines" --target engines -j "$jobs"

# Reads every common film and sound, and writes only what Parrotfish needs. No GPL parts, and no
# network: it can't send a film anywhere.
mkdir -p "$build/ffmpeg"
if [ ! -e "$build/ffmpeg/ffmpeg$dot" ]; then
  options=(${ff[@]+"${ff[@]}"} --disable-autodetect --disable-network --disable-doc --disable-debug --disable-ffplay \
    --disable-avdevice --disable-encoders --disable-muxers --disable-indevs --disable-outdevs \
    --disable-protocols --enable-protocol=file,pipe,fd \
    --enable-encoder=pcm_s16le,mjpeg,subrip,wrapped_avframe \
    --enable-muxer=pcm_s16le,wav,image2,image2pipe,mjpeg,srt,matroska,null)
  echo "${options[*]}" >"$build/ffmpeg/configure.line"
  (cd "$build/ffmpeg" && "$here/src/ffmpeg/configure" "${options[@]}" >configure.log &&
    nice make -j "$jobs" >make.log 2>&1) || { tail -30 "$build/ffmpeg/"*.log; exit 1; }
fi

rm -rf "$out" && mkdir -p "$out"
if [ "$system" = windows ]; then strip=llvm-strip; cp "$build/engines/bin/"*.dll "$out"; else strip=strip; fi
cp "$build/engines/bin/listen$dot" "$build/engines/bin/llama-server$dot" \
   "$build/ffmpeg/ffmpeg$dot" "$build/ffmpeg/ffprobe$dot" "$out"
$strip "$out"/*
# Without its symbols a program has another signature, and a Mac doesn't start one with a wrong one.
if [ "$system" = macos ]; then
  codesign --force --sign - "$out"/*
  cp "$build/engines/bin/"*.metallib "$out"
fi
cp src/silero.bin "$out"

# What the licenses of these programs ask for: their text, and for ffmpeg how it was built.
licenses=$out/licenses
mkdir -p "$licenses"
cp src/whisper.cpp/LICENSE "$licenses/whisper.cpp.txt"
cp src/llama.cpp/LICENSE "$licenses/llama.cpp.txt"
for file in src/llama.cpp/licenses/*; do cp "$file" "$licenses/$(basename "$file").txt"; done
cp src/ffmpeg/COPYING.LGPLv2.1 "$licenses/ffmpeg.txt"
{
  echo "ffmpeg $FFMPEG is a program of its own, under the LGPL 2.1 or later. Its source is at"
  echo "https://ffmpeg.org/releases/ffmpeg-$FFMPEG.tar.xz, unchanged, and it was configured with:"
  head -1 "$build/ffmpeg/configure.line"
} >"$licenses/ffmpeg-source.txt"
du -sh "$out"
