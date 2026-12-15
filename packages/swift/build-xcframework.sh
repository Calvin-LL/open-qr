#!/usr/bin/env bash
# Builds the Rust library for Apple platforms, writes the generated Swift
# bindings to Sources/OqrBindings and assembles OqrFFI.xcframework next to
# this script.
#
# Usage: build-xcframework.sh [--debug] [--zip] [ios] [ios-sim] [macos]
#
#   --debug  build without optimizations, for a quick local check
#   --zip    also write OqrFFI.xcframework.zip and print its SwiftPM checksum
#
# Without platform names all three are built.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../.." && pwd)"
cd "$root"

profile=release
zip=false
platforms=()
for arg in "$@"; do
    case "$arg" in
        --debug) profile=debug ;;
        --zip) zip=true ;;
        ios | ios-sim | macos) platforms+=("$arg") ;;
        *)
            echo "Unknown argument: $arg" >&2
            exit 1
            ;;
    esac
done
if [ ${#platforms[@]} -eq 0 ]; then
    platforms=(ios ios-sim macos)
fi

# The oldest systems the Swift package supports.
export IPHONEOS_DEPLOYMENT_TARGET=13.0
export MACOSX_DEPLOYMENT_TARGET=11.0

targets_of() {
    case "$1" in
        ios) echo "aarch64-apple-ios" ;;
        ios-sim) echo "aarch64-apple-ios-sim x86_64-apple-ios" ;;
        macos) echo "aarch64-apple-darwin x86_64-apple-darwin" ;;
    esac
}

target_dir="$(cargo metadata --format-version 1 --no-deps | sed -n 's/.*"target_directory":"\([^"]*\)".*/\1/p')"
work="$target_dir/xcframework"
rm -rf "$work"
mkdir -p "$work"

cargo_flags=(-p oqr-uniffi --lib)
if [ "$profile" = release ]; then
    cargo_flags+=(--release)
fi

# One static library per platform, holding every architecture of it.
library_args=()
first_library=""
for platform in "${platforms[@]}"; do
    slices=()
    for target in $(targets_of "$platform"); do
        rustup target add "$target"
        cargo build "${cargo_flags[@]}" --target "$target"
        slices+=("$target_dir/$target/$profile/liboqr_ffi.a")
    done
    mkdir -p "$work/$platform"
    lipo -create "${slices[@]}" -output "$work/$platform/liboqr_ffi.a"
    library_args+=(-library "$work/$platform/liboqr_ffi.a" -headers "$work/headers")
    first_library="${first_library:-${slices[0]}}"
done

# The bindings are the same for every target, so any one library will do.
cargo run -p oqr-uniffi --features cli --bin uniffi-bindgen -- \
    generate "$first_library" --language swift --no-format --out-dir "$work/generated"

# UniFFI's templates use dashes this repository keeps out of its sources.
perl -CSD -pi -e 's/ \x{2014} /, /g; s/[\x{2013}\x{2014}]/-/g' \
    "$work/generated/OqrBindings.swift" "$work/generated/OqrFFI.h"

mkdir -p "$here/Sources/OqrBindings"
cp "$work/generated/OqrBindings.swift" "$here/Sources/OqrBindings/OqrBindings.swift"

# The header and module map sit in a folder named after the module, so they
# cannot collide with those of another XCFramework in the same app.
mkdir -p "$work/headers/OqrFFI"
cp "$work/generated/OqrFFI.h" "$work/headers/OqrFFI/OqrFFI.h"
cp "$work/generated/OqrFFI.modulemap" "$work/headers/OqrFFI/module.modulemap"

rm -rf "$here/OqrFFI.xcframework"
xcodebuild -create-xcframework "${library_args[@]}" -output "$here/OqrFFI.xcframework"

if [ "$zip" = true ]; then
    rm -f "$here/OqrFFI.xcframework.zip"
    (cd "$here" && ditto -c -k --sequesterRsrc --keepParent OqrFFI.xcframework OqrFFI.xcframework.zip)
    echo "checksum: $(swift package compute-checksum "$here/OqrFFI.xcframework.zip")"
fi
