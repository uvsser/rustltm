# RustLTM

RustLTM is a native Linux system monitor. Search and sort running processes,
inspect their resource use, and follow CPU, memory, disk and network activity
in live charts. GPU readings depend on driver support. Monitoring is read-only
and works offline without root privileges.

## Install on Ubuntu, Linux Mint and Pop!_OS

Use a Wayland or X11 desktop with OpenGL. Install the build dependencies
through your package manager.

```sh
sudo apt install build-essential pkg-config libwayland-dev libxkbcommon-dev \
  libx11-dev libegl-dev libgl-dev git
```

Install [stable Rust and Cargo](https://rustup.rs/) if needed. Then run
the installer as your regular user.

```sh
git clone https://github.com/uvsser/rustltm.git
cd rustltm
./packaging/install.sh
```

## Run

Open **RustLTM** from the applications menu or run `rustltm` in a terminal.
If the command is missing from your PATH, run `~/.cargo/bin/rustltm`.

To run directly from the checkout without installing, use
`cargo run --locked --release -p ltm-gui`.
