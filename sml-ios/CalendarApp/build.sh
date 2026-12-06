#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd -P)"
appdir="$root/sml-ios/CalendarApp"
out="$appdir/build"
mkdir -p "$out"
lock="$out/.calendar-build.lock"
if ! mkdir "$lock" 2>/dev/null; then
    echo "CalendarApp build already locked: $lock" >&2
    exit 1
fi
stage=""
cleanup() { [[ -z "$stage" ]] || rm -rf "$stage"; rmdir "$lock"; }
trap cleanup EXIT
mkdir -p "$out/Frameworks" "$out/releases"
stage="$(mktemp -d "$out/releases/.stage.XXXXXX")"
export CARGO_TARGET_DIR="$out/CargoTarget"
"${CARGO:-cargo}" rustc -p sml-objc --release --target aarch64-apple-ios --crate-type staticlib -- -C link-arg=-lc++
archive="$CARGO_TARGET_DIR/aarch64-apple-ios/release/libsml_objc.a"
[[ "$(lipo -archs "$archive")" == arm64 ]]
[[ "$(file -b "$archive")" == *"ar archive"* ]]
mkdir "$stage/Headers"
cp "$root/sml-ios/include/sml_kit.h" "$stage/Headers/"
sed 's|../include/sml_kit.h|sml_kit.h|' "$root/sml-ios/SmlKit/module.modulemap" > "$stage/Headers/module.modulemap"
xcodebuild -create-xcframework -library "$archive" -headers "$stage/Headers" -output "$stage/SmlKit.xcframework"
rm -rf "$out/Frameworks/SmlKit.xcframework"
mv "$stage/SmlKit.xcframework" "$out/Frameworks/SmlKit.xcframework"
(cd "$appdir" && xcodegen generate --project "$appdir")
sdk_version="$(xcrun --sdk iphoneos --show-sdk-version)"
xcodebuild -project "$appdir/CalendarApp.xcodeproj" -target CalendarApp -configuration Release -sdk "iphoneos${sdk_version}" -arch arm64 SYMROOT="$out/TargetBuild/Products" OBJROOT="$out/TargetBuild/Intermediates" CODE_SIGNING_ALLOWED=NO build
app="$out/TargetBuild/Products/Release-iphoneos/CalendarApp.app"
xattr -cr "$app"
codesign --force --sign - "$app"
mkdir -p "$stage/package/Payload" "$stage/release"
ditto "$app" "$stage/package/Payload/CalendarApp.app"
(cd "$stage/package" && zip -qry "$stage/release/CalendarApp.tipa" Payload)
cp "$stage/release/CalendarApp.tipa" "$stage/release/CalendarApp.ipa"
"$appdir/verify.sh" "$stage/release/CalendarApp.tipa"
"$appdir/verify.sh" "$stage/release/CalendarApp.ipa"
hash_ipa="$(shasum -a 256 "$stage/release/CalendarApp.ipa" | awk '{print $1}')"
hash_tipa="$(shasum -a 256 "$stage/release/CalendarApp.tipa" | awk '{print $1}')"
[[ "$hash_ipa" == "$hash_tipa" ]]
cmp -s "$stage/release/CalendarApp.ipa" "$stage/release/CalendarApp.tipa"
release="$out/releases/$hash_ipa"
if [[ -e "$release" || -L "$release" ]]; then
    [[ -d "$release" && ! -L "$release" ]]
    cmp -s "$stage/release/CalendarApp.ipa" "$release/CalendarApp.ipa"
    cmp -s "$stage/release/CalendarApp.tipa" "$release/CalendarApp.tipa"
else
    mv "$stage/release" "$release"
fi
printf 'Published release: %s\nSHA256: %s\n' "$release" "$hash_ipa"
