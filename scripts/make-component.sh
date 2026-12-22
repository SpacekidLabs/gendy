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
# The VST3 and CLAP are this same library, so they carry the AU's window class too. macOS keeps one class
# of each name per app: with the VST3 loaded first, the host found that one, not ours, and the AU had no
# window. So the AU's copy gets a name of its own, of the same length.
/usr/bin/python3 - "$dest/Contents/MacOS/GENDY-1" <<'PY'
import pathlib, sys
binary = pathlib.Path(sys.argv[1])
code = binary.read_bytes()
shared, own = b'wrapAsAUV2_cocoaUI_', b'wrapInAUV2_cocoaUI_'
assert len(shared) == len(own) and code.count(shared), 'the AU window class is not where it was: see vendor/clap-wrapper/build.rs'
binary.write_bytes(code.replace(shared, own))
PY
[ -d "$src/Contents/Resources" ] && cp -R "$src/Contents/Resources/." "$dest/Contents/Resources/"
sed -e "s/@VERSION@/$VERSION/g" -e "s/@AUVERSION@/$AUVERSION/g" scripts/pkg/Info.component.plist > "$dest/Contents/Info.plist"
printf 'BNDL????' > "$dest/Contents/PkgInfo"
plutil -lint "$dest/Contents/Info.plist" >/dev/null
xattr -cr "$dest"
codesign --force --sign - "$dest"
