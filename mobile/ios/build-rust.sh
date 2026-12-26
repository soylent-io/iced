#!/bin/bash
# Builds the iced example `$ICED_EXAMPLE` with cargo and installs it as the
# app's executable. Run by the Xcode build phase from `project.yml`.
set -euo pipefail

EXAMPLE="$ICED_EXAMPLE"
ROOT="$(cd "$SRCROOT/../.." && pwd)"

export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_TARGET_DIR="$ROOT/target"

# Xcode points SDKROOT at the iOS SDK, which breaks host build scripts.
unset SDKROOT

case "$CONFIGURATION" in
    Release) PROFILE=release; PROFILE_FLAG=--release ;;
    *) PROFILE=debug; PROFILE_FLAG= ;;
esac

TRIPLES=()

case "$PLATFORM_NAME" in
    iphoneos)
        TRIPLES+=(aarch64-apple-ios)
        ;;
    iphonesimulator)
        for arch in $ARCHS; do
            case "$arch" in
                arm64) TRIPLES+=(aarch64-apple-ios-sim) ;;
                x86_64) TRIPLES+=(x86_64-apple-ios) ;;
                *) echo "error: unsupported simulator arch $arch" >&2; exit 1 ;;
            esac
        done
        ;;
    *)
        echo "error: unsupported platform $PLATFORM_NAME" >&2
        exit 1
        ;;
esac

BINARIES=()

for triple in "${TRIPLES[@]}"; do
    cargo build --manifest-path "$ROOT/Cargo.toml" \
        -p iced_mobile_demo --bin "demo-$EXAMPLE" --features "$EXAMPLE" \
        --target "$triple" $PROFILE_FLAG

    BINARIES+=("$ROOT/target/$triple/$PROFILE/demo-$EXAMPLE")
done

OUTPUT="$TARGET_BUILD_DIR/$EXECUTABLE_PATH"
mkdir -p "$(dirname "$OUTPUT")"

lipo -create "${BINARIES[@]}" -output "$OUTPUT"
