#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
cargo build --locked --release -p ltm-gui -p ltm
home=${HOME:?HOME must be set}
data=${XDG_DATA_HOME:-"$home/.local/share"}
bin=${CARGO_HOME:-"$home/.cargo"}/bin
lib="$data/rustltm"
mkdir -p "$bin" "$lib"
install -m755 target/release/rustltm "$lib/rustltm"
install -m755 target/release/ltm-gui "$lib/ltm-gui"
ln -sfn "$lib/rustltm" "$bin/rustltm"
install -Dm644 assets/rustltm.svg "$data/icons/hicolor/scalable/apps/org.rustltm.RustLTM.svg"
install -Dm644 assets/rustltm.png "$data/icons/hicolor/256x256/apps/org.rustltm.RustLTM.png"
mkdir -p "$data/applications"
cat > "$data/applications/org.rustltm.RustLTM.desktop" <<ENTRY
[Desktop Entry]
Type=Application
Name=RustLTM
GenericName=System Monitor
Comment=View processes and system performance
Exec=$bin/rustltm
Icon=org.rustltm.RustLTM
StartupWMClass=org.rustltm.RustLTM
Terminal=false
Categories=System;Monitor;
Keywords=task manager;processes;CPU;memory;
ENTRY
if command -v update-desktop-database >/dev/null 2>&1; then update-desktop-database "$data/applications"; fi
printf 'Installed RustLTM. Run %s/rustltm or open RustLTM from the application menu.\n' "$bin"
case ":$PATH:" in *":$bin:"*) ;; *) printf 'Add %s to PATH to use the rustltm command.\n' "$bin";; esac
