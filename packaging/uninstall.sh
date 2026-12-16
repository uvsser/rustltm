#!/bin/sh
set -eu
home=${HOME:?HOME must be set}
data=${XDG_DATA_HOME:-"$home/.local/share"}
bin=${CARGO_HOME:-"$home/.cargo"}/bin
rm -f "$bin/rustltm" "$data/applications/org.rustltm.RustLTM.desktop" \
  "$data/icons/hicolor/scalable/apps/org.rustltm.RustLTM.svg" \
  "$data/icons/hicolor/256x256/apps/org.rustltm.RustLTM.png"
rm -rf "$data/rustltm"
if command -v update-desktop-database >/dev/null 2>&1; then update-desktop-database "$data/applications"; fi
printf 'Removed the RustLTM command, application menu entry and user-installed files.\n'
