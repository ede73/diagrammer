#!/usr/bin/env bash
set -euo pipefail

# Cross-compile crates/diagrammer-ffi for Android arm64-v8a & x86_64 and bundle into kmp/androidApp/src/main/jniLibs/
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SDK_DIR="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}"

if [[ -z "${ANDROID_NDK_HOME:-}" ]]; then
  ANDROID_NDK_HOME="$(ls -d "$SDK_DIR"/ndk/* 2>/dev/null | sort -V | tail -n 1 || true)"
fi

if [[ -z "$ANDROID_NDK_HOME" || ! -d "$ANDROID_NDK_HOME" ]]; then
  echo "Error: Android NDK not found. Set ANDROID_NDK_HOME or install NDK via Android SDK Manager." >&2
  exit 1
fi

HOST_TAG="darwin-x86_64"
if [[ "$(uname -s)" == "Linux" ]]; then
  HOST_TAG="linux-x86_64"
fi
NDK_BIN="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/$HOST_TAG/bin"
API_LEVEL="${ANDROID_API_LEVEL:-24}"

echo "Using NDK: $ANDROID_NDK_HOME (API $API_LEVEL)"
cd "$ROOT_DIR"

rustup target add aarch64-linux-android x86_64-linux-android >/dev/null 2>&1 || true

CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$NDK_BIN/aarch64-linux-android${API_LEVEL}-clang" \
CC_aarch64_linux_android="$NDK_BIN/aarch64-linux-android${API_LEVEL}-clang" \
AR_aarch64_linux_android="$NDK_BIN/llvm-ar" \
cargo build --release -p diagrammer-ffi --target aarch64-linux-android

CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER="$NDK_BIN/x86_64-linux-android${API_LEVEL}-clang" \
CC_x86_64_linux_android="$NDK_BIN/x86_64-linux-android${API_LEVEL}-clang" \
AR_x86_64_linux_android="$NDK_BIN/llvm-ar" \
cargo build --release -p diagrammer-ffi --target x86_64-linux-android

mkdir -p kmp/androidApp/src/main/jniLibs/arm64-v8a kmp/androidApp/src/main/jniLibs/x86_64
cp target/aarch64-linux-android/release/libdiagrammer_ffi.so kmp/androidApp/src/main/jniLibs/arm64-v8a/
cp target/x86_64-linux-android/release/libdiagrammer_ffi.so kmp/androidApp/src/main/jniLibs/x86_64/

ls -lh kmp/androidApp/src/main/jniLibs/*/libdiagrammer_ffi.so

