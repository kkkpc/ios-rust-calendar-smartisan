#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
STAGE=$(mktemp -d "${TMPDIR:-/tmp}/sml-verify.XXXXXX")
trap 'rm -rf "$STAGE"' EXIT
APP="$STAGE/VerifyApp.app"
mkdir -p "$APP" "$PWD/build/Payload"
cp Info.plist "$APP/Info.plist"
SDK=$(xcrun --sdk iphoneos --show-sdk-path)
xcrun --sdk iphoneos clang -arch arm64 -isysroot "$SDK" -miphoneos-version-min=15.0 -fobjc-arc -O2 -I ../OnDeviceTest/Build/Debug-iphoneos/include main.m ../lib/arm64-ios/libsml_objc.a -framework UIKit -framework Foundation -framework Security -lc++ -o "$APP/VerifyApp"
xattr -cr "$APP"
codesign --force --sign 'iPhone Distribution: Ahmad Omeirat (DV57RD2796)' --timestamp=none "$APP"
codesign --verify --strict --verbose=2 "$APP"
rm -rf "$PWD/build/VerifyApp.app" "$PWD/build/Payload/VerifyApp.app"
ditto --noextattr "$APP" "$PWD/build/VerifyApp.app"
codesign --verify --strict --verbose=2 "$PWD/build/VerifyApp.app"
cp -R "$APP" "$PWD/build/Payload/VerifyApp.app"
rm -f "$PWD/build/VerifyApp.tipa"
(cd build && /usr/bin/zip -qry VerifyApp.tipa Payload/VerifyApp.app)
echo 'BUILD SUCCEEDED'
