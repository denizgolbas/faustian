#!/usr/bin/env bash
# Build the Rust side of the Expo module.
#   build-native.sh ios      -> ios/FaustianNetFFI.xcframework (device + simulator)
#   build-native.sh android  -> android/src/main/jniLibs/arm64-v8a/libfaustian_net.so
# Needs: rustup targets aarch64-apple-ios, aarch64-apple-ios-sim,
#        aarch64-linux-android; ANDROID_NDK_HOME (or the newest NDK in the SDK).
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
CRATE=$(cd "$HERE/../../../crates/faustian-net" && pwd)
PROFILE=${PROFILE:-release}
command -v cargo >/dev/null || . "$HOME/.cargo/env"
cd "$CRATE"

case "${1:-}" in
ios)
  for t in aarch64-apple-ios aarch64-apple-ios-sim; do
    cargo build --lib --profile "$PROFILE" --target "$t"
  done
  rm -rf "$HERE/ios/FaustianNetFFI.xcframework"
  xcodebuild -create-xcframework \
    -library "target/aarch64-apple-ios/$PROFILE/libfaustian_net.a" -headers include \
    -library "target/aarch64-apple-ios-sim/$PROFILE/libfaustian_net.a" -headers include \
    -output "$HERE/ios/FaustianNetFFI.xcframework"
  ;;
android)
  NDK=${ANDROID_NDK_HOME:-$(ls -d "$HOME"/Library/Android/sdk/ndk/* | sort -V | tail -1)}
  TC="$NDK/toolchains/llvm/prebuilt/darwin-x86_64/bin"
  export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$TC/aarch64-linux-android26-clang"
  export CC_aarch64_linux_android="$TC/aarch64-linux-android26-clang"
  export AR_aarch64_linux_android="$TC/llvm-ar"
  cargo rustc --lib --profile "$PROFILE" --target aarch64-linux-android --crate-type cdylib
  mkdir -p "$HERE/android/src/main/jniLibs/arm64-v8a"
  cp "target/aarch64-linux-android/$PROFILE/libfaustian_net.so" "$HERE/android/src/main/jniLibs/arm64-v8a/"
  ;;
*)
  echo "usage: $0 ios|android" >&2
  exit 2
  ;;
esac
