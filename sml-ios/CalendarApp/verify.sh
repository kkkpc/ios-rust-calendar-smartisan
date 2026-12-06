#!/usr/bin/env bash
set -euo pipefail
package="${1:?package path}"
mkdir -p "$(dirname "$0")/build"
stage="$(mktemp -d "$(dirname "$0")/build/verify.XXXXXX")"
trap 'rm -rf "$stage"' EXIT
snapshot="$stage/package.zip"
cp "$package" "$snapshot"
python3 - "$snapshot" <<'PYZIP'
import sys, zipfile
with zipfile.ZipFile(sys.argv[1]) as archive:
    names = archive.namelist()
    if not names or len(names) != len(set(names)):
        raise SystemExit("empty ZIP or duplicate members")
    for info in archive.infolist():
        name = info.filename
        parts = name.split('/')
        if (name.startswith('/') or '\\' in name or parts[0] != 'Payload'
                or any(part in ('.', '..') for part in parts)
                or any(not part for part in parts[:-1])
                or (len(parts) == 1 and name != 'Payload/')):
            raise SystemExit(f"unsafe ZIP member: {name!r}")
        # Symlinks could redirect extraction outside Payload.
        if (info.external_attr >> 16) & 0o170000 == 0o120000:
            raise SystemExit(f"ZIP symlink rejected: {name!r}")
PYZIP
unzip -t "$snapshot"
unzip -q "$snapshot" -d "$stage"
[[ -d "$stage/Payload/CalendarApp.app" ]]
[[ "$(find "$stage/Payload" -mindepth 1 -maxdepth 1 -print | wc -l | tr -d ' ')" == 1 ]]
[[ "$(find "$stage/Payload" -type d -name '*.app' | wc -l | tr -d ' ')" == 1 ]]
app="$stage/Payload/CalendarApp.app"
codesign --verify --strict --verbose=2 "$app"
signature="$(codesign -dvv "$app" 2>&1)"
printf '%s\n' "$signature"
printf '%s\n' "$signature" | grep -Eq '^Signature=adhoc$'
plist="$app/Info.plist"
python3 - "$plist" <<'PYPLIST'
import plistlib, sys
with open(sys.argv[1], 'rb') as f:
    plist = plistlib.load(f)
expected = {'CFBundleExecutable': 'CalendarApp', 'CFBundleIdentifier': 'org.smartisan.calendar.rust',
            'CFBundleName': 'CalendarApp', 'CFBundleShortVersionString': '1.0',
            'CFBundleVersion': '1', 'MinimumOSVersion': '15.0'}
for key, value in expected.items():
    if plist.get(key) != value:
        raise SystemExit(f'{key} mismatch: {plist.get(key)!r}')
platforms = plist.get('CFBundleSupportedPlatforms')
if type(platforms) is not list or platforms != ['iPhoneOS']:
    raise SystemExit(f'Invalid CFBundleSupportedPlatforms: {platforms!r}')
PYPLIST
value() { /usr/libexec/PlistBuddy -c "Print :$1" "$plist"; }
binary="$app/$(value CFBundleExecutable)"
[[ "$(lipo -archs "$binary")" == arm64 ]]
build_info="$(xcrun vtool -show-build "$binary")"
printf '%s\n' "$build_info"
printf '%s\n' "$build_info" | grep -Eq '^[[:space:]]*platform[[:space:]]+(IOS|2)[[:space:]]*$'
minos="$(printf '%s\n' "$build_info" | awk '$1 == "minos" {print $2; exit}')"
[[ "$minos" == "$(value MinimumOSVersion)" ]]
printf 'Package verification passed: %s\n' "$package"
