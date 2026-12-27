#!/bin/sh
# Builds an iced example for Android and runs a Gradle task on the app,
# by default `installDebug` on the connected device or emulator:
# build.sh <example> [task]
set -eu

EXAMPLE="${1:?usage: build.sh <example> [task]}"
TASK="${2:-installDebug}"
HERE="$(cd "$(dirname "$0")" && pwd)"

cd "$HERE/../.."
cargo ndk -t arm64-v8a -t x86_64 --platform 26 -o "$HERE/app/src/main/jniLibs" \
    build -p iced_mobile_demo --lib --features "$EXAMPLE"

cd "$HERE"
if [ -x ./gradlew ]; then
    ./gradlew "$TASK"
else
    gradle "$TASK"
fi
