#!/usr/bin/env bash
set -euo pipefail

if [[ $# -ne 2 ]]; then
    echo "Usage: bash ios/build.sh device|simulator /path/to/llama.cpp" >&2
    exit 2
fi
case "$1" in
    device) sdk=iphoneos; triple=aarch64-apple-ios ;;
    simulator) sdk=iphonesimulator; triple=aarch64-apple-ios-sim ;;
    *) echo "Choose device or simulator" >&2; exit 2 ;;
esac
repo="$(cd "$(dirname "$0")/.." && pwd)"
llama="$(cd "$2" && pwd)"
build="$repo/target/ios/$1"
export SDKROOT="$(xcrun --sdk "$sdk" --show-sdk-path)"
export IPHONEOS_DEPLOYMENT_TARGET=17.0
cd "$repo"
# ponytail: keep the mio and libc pins until webrtc-util updates nix for iOS.
cargo rustc --locked -p mocon --lib --no-default-features --features foreground-worker,webrtc \
    --target "$triple" --target-dir "$build/rust" --release --crate-type staticlib

sign=(-DCMAKE_XCODE_ATTRIBUTE_CODE_SIGNING_ALLOWED=NO)
if [[ -n "${MOCON_DEVELOPMENT_TEAM:-}" ]]; then
    sign=(-DCMAKE_XCODE_ATTRIBUTE_DEVELOPMENT_TEAM="$MOCON_DEVELOPMENT_TEAM")
fi
cmake -G Xcode -S ios -B "$build" -DCMAKE_SYSTEM_NAME=iOS -DCMAKE_OSX_SYSROOT="$sdk" \
    -DCMAKE_OSX_ARCHITECTURES=arm64 -DCMAKE_OSX_DEPLOYMENT_TARGET="$IPHONEOS_DEPLOYMENT_TARGET" \
    -DLLAMA_SOURCE="$llama" -DMOCON_RUST_LIBRARY="$build/rust/$triple/release/libmocon.a" \
    -DMOCON_FILENS_SDK="${MOCON_FILENS_SDK:-}" -DMOCON_APNS_ENVIRONMENT="${MOCON_APNS_ENVIRONMENT:-}" "${sign[@]}"
cmake --build "$build" --config Release --target Mocon
