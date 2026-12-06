#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
root="$PWD"
target="aarch64-apple-ios"
destination="$root/sml-ios/lib/arm64-ios"
export CARGO_TARGET_DIR="$root/target"

"${CARGO:-cargo}" rustc -p sml-objc --release --target "$target" --crate-type staticlib -- -C link-arg=-lc++

archive="$CARGO_TARGET_DIR/$target/release/libsml_objc.a"
archs="$(lipo -archs "$archive")"
if [[ "$archs" != arm64 ]]; then
    printf 'Expected arm64, got %s\n' "$archs" >&2
    exit 1
fi

kind="$(file -b "$archive")"
if [[ "$kind" != *"ar archive"* ]]; then
    printf 'Expected a static archive, got %s\n' "$kind" >&2
    exit 1
fi

mkdir -p "$destination"
installed="$destination/libsml_objc.a"
cp "$archive" "$installed"
lipo -info "$installed"
printf '%s: %s\n' "$installed" "$kind"
printf 'Verified arm64 iOS static library at %s\n' "$installed"

if [[ "${1:-}" == "--xcframework" ]]; then
    if ! command -v xcodebuild >/dev/null 2>&1; then
        printf 'Skipping XCFramework because xcodebuild is unavailable.\n'
        exit 0
    fi

    staging="$(mktemp -d)"
    trap 'rm -rf "$staging"' EXIT
    mkdir "$staging/Headers"
    cp "$root/sml-ios/include/sml_kit.h" "$staging/Headers/"
    sed 's|../include/sml_kit.h|sml_kit.h|' "$root/sml-ios/SmlKit/module.modulemap" \
        > "$staging/Headers/module.modulemap"
    xcodebuild -create-xcframework -library "$installed" -headers "$staging/Headers" \
        -output "$staging/SmlKit.xcframework"

    bundle="$root/sml-ios/lib/SmlKit.xcframework"
    rm -rf "$bundle"
    mv "$staging/SmlKit.xcframework" "$bundle"
    printf 'Created %s\n' "$bundle"
fi
