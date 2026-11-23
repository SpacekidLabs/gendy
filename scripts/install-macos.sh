#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
if [ "$(uname -s)" != Darwin ]; then echo 'This installer is for macOS.' >&2; exit 1; fi
replace=false
case "${1:-}" in '') ;; --replace) replace=true ;; *) echo 'Usage: scripts/install-macos.sh [--replace]' >&2; exit 1 ;; esac
for name in GENDY.vst3 GENDY.clap GENDY.app; do
  test -d "target/bundled/$name" || { echo "Missing target/bundled/$name. Build first." >&2; exit 1; }
done
for path in "$HOME/Library/Audio/Plug-Ins/VST3/GENDY.vst3" "$HOME/Library/Audio/Plug-Ins/CLAP/GENDY.clap" "$HOME/Applications/GENDY.app"; do
  if [ -e "$path" ] && [ "$replace" != true ]; then echo "Already installed: $path. Use --replace to update." >&2; exit 1; fi
done
mkdir -p "$HOME/Library/Audio/Plug-Ins/VST3" "$HOME/Library/Audio/Plug-Ins/CLAP" "$HOME/Applications"
ditto target/bundled/GENDY.vst3 "$HOME/Library/Audio/Plug-Ins/VST3/GENDY.vst3"
ditto target/bundled/GENDY.clap "$HOME/Library/Audio/Plug-Ins/CLAP/GENDY.clap"
ditto target/bundled/GENDY.app "$HOME/Applications/GENDY.app"
echo 'Installed GENDY. Rescan your DAW and load it on an instrument track.'
