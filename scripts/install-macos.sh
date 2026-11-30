#!/bin/sh
set -eu
# Not GENDY.vst3, GENDY.clap or GENDY.app: those are 0.5.1, which old sessions need.
cd "$(dirname "$0")/.."
if [ "$(uname -s)" != Darwin ]; then echo 'This installer is for macOS.' >&2; exit 1; fi
replace=false
case "${1:-}" in '') ;; --replace) replace=true ;; *) echo 'Usage: scripts/install-macos.sh [--replace]' >&2; exit 1 ;; esac
for name in GENDY-1.vst3 GENDY-1.clap GENDY-1.app; do
  test -d "target/bundled/$name" || { echo "Missing target/bundled/$name. Build first." >&2; exit 1; }
done
for path in "$HOME/Library/Audio/Plug-Ins/VST3/GENDY-1.vst3" "$HOME/Library/Audio/Plug-Ins/CLAP/GENDY-1.clap" "$HOME/Applications/GENDY-1.app"; do
  if [ -e "$path" ] && [ "$replace" != true ]; then echo "Already installed: $path. Use --replace to update." >&2; exit 1; fi
done
mkdir -p "$HOME/Library/Audio/Plug-Ins/VST3" "$HOME/Library/Audio/Plug-Ins/CLAP" "$HOME/Applications"
ditto target/bundled/GENDY-1.vst3 "$HOME/Library/Audio/Plug-Ins/VST3/GENDY-1.vst3"
ditto target/bundled/GENDY-1.clap "$HOME/Library/Audio/Plug-Ins/CLAP/GENDY-1.clap"
ditto target/bundled/GENDY-1.app "$HOME/Applications/GENDY-1.app"
echo 'Installed GENDY. Rescan your DAW and load it on an instrument track.'
