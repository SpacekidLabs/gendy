#!/usr/bin/env bash
# Makes the AU (Audio Unit) bundle from the CLAP bundle: the same library, which also exports
# GetPluginFactoryAUV2 (clap-wrapper, see src/lib.rs), in a .component with an AudioComponents plist.
#
#   scripts/make-component.sh SRC.clap DEST.component
set -euo pipefail
cd "$(dirname "$0")/.."
src="$1"; dest="$2"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
IFS=. read -r major minor patch <<< "$VERSION"
AUVERSION=$(( major * 65536 + minor * 256 + patch ))
exe="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' "$src/Contents/Info.plist")"
nm -gU "$src/Contents/MacOS/$exe" | grep -q ' _GetPluginFactoryAUV2$' || { echo "error: $src has no AU entry point" >&2; exit 1; }
rm -rf "$dest"
mkdir -p "$dest/Contents/MacOS" "$dest/Contents/Resources"
cp "$src/Contents/MacOS/$exe" "$dest/Contents/MacOS/GENDY-1"
[ -d "$src/Contents/Resources" ] && cp -R "$src/Contents/Resources/." "$dest/Contents/Resources/"
sed -e "s/@VERSION@/$VERSION/g" -e "s/@AUVERSION@/$AUVERSION/g" scripts/pkg/Info.component.plist > "$dest/Contents/Info.plist"
printf 'BNDL????' > "$dest/Contents/PkgInfo"
plutil -lint "$dest/Contents/Info.plist" >/dev/null
xattr -cr "$dest"
codesign --force --sign - "$dest"
