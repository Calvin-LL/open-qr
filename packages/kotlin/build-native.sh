#!/usr/bin/env bash
# Builds libopen_qr_ffi.so for Android into src/main/jniLibs and writes the
# generated Kotlin bindings to src/main/kotlin/sh/calvin/openqr/ffi. Needs
# cargo-ndk and the Android NDK, found through ANDROID_NDK_HOME or the SDK's
# ndk folder.
#
# Usage: build-native.sh [abi...]
#
# Without ABI names arm64-v8a, armeabi-v7a and x86_64 are built.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../.." && pwd)"
cd "$root"

# The library's minSdk.
platform=24

abis=("$@")
if [ ${#abis[@]} -eq 0 ]; then
    abis=(arm64-v8a armeabi-v7a x86_64)
fi

target_of() {
    case "$1" in
        arm64-v8a) echo "aarch64-linux-android" ;;
        armeabi-v7a) echo "armv7-linux-androideabi" ;;
        x86_64) echo "x86_64-linux-android" ;;
        x86) echo "i686-linux-android" ;;
        *)
            echo "Unknown ABI: $1" >&2
            exit 1
            ;;
    esac
}

ndk_targets=()
for abi in "${abis[@]}"; do
    rustup target add "$(target_of "$abi")"
    ndk_targets+=(--target "$abi")
done

# Devices with 16 KB memory pages only load libraries aligned to them.
rm -rf "$here/src/main/jniLibs"
RUSTFLAGS="${RUSTFLAGS:-} -C link-arg=-Wl,-z,max-page-size=16384" \
    cargo ndk "${ndk_targets[@]}" --platform "$platform" --output-dir "$here/src/main/jniLibs" \
    build -p open-qr-uniffi --lib --release

notices="$here/src/main/resources/META-INF/open-qr"
mkdir -p "$notices"
cp LICENSE NOTICE "$notices/"

# The bindings are the same for every ABI, so any one library will do.
generated="$(mktemp -d)"
trap 'rm -rf "$generated"' EXIT
cargo run -p open-qr-uniffi --features cli --bin uniffi-bindgen -- \
    generate "$here/src/main/jniLibs/${abis[0]}/libopen_qr_ffi.so" \
    --language kotlin --no-format --out-dir "$generated"

# Normalize punctuation and trim the spaces UniFFI leaves on native declarations.
perl -CSD -pi -e 's/ \x{2014} /, /g; s/[\x{2013}\x{2014}]/-/g; s/\h+$// if /^\h*external fun /' \
    "$generated/sh/calvin/openqr/ffi/open_qr_ffi.kt"

mkdir -p "$here/src/main/kotlin/sh/calvin/openqr/ffi"
cp "$generated/sh/calvin/openqr/ffi/open_qr_ffi.kt" "$here/src/main/kotlin/sh/calvin/openqr/ffi/OpenQrFfi.kt"
