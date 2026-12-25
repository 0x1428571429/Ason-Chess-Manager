# Building Ason Chess Manager

## What you need everywhere

- [Rust](https://rustup.rs) (stable)
- [Bun](https://bun.sh)

The pairing engine is a separate library,
[Ason-Chess-Engine](https://github.com/0x1428571429/Ason-Chess-Engine); Cargo fetches it.
No C++ compiler is needed.

```bash
git clone https://github.com/0x1428571429/Ason-Chess-Manager
```

## Fonts

Printed pages are set in the Noto fonts (OFL 1.1, `app/public/LICENSES/`), which
are too big for the repository. `bun run fonts` in `app/` fetches them once from
the pinned addresses in `app/fonts/sources.json`, checks every SHA-256, and makes
the CJK weights from the upstream variable fonts. `dev` and `build` run it; the
installers carry the fonts, so the desktop app prints without a network.

## Per platform

### macOS

```bash
xcode-select --install
```

### Windows

- Visual Studio Build Tools with "Desktop development with C++"
- WebView2 runtime (part of Windows 11 and current Windows 10)

### Linux (Debian, Ubuntu 22.04 or newer)

```bash
sudo apt-get install -y build-essential libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev libssl-dev patchelf rpm
```

## Run, test, package

Tests:

```bash
cargo test --release -p op-core
```

The desktop app in development:

```bash
cd app && bun install && bun run tauri dev
```

An installer for the system you are on:

```bash
cd app && bun install && bun run tauri build
```

Installers appear under `target/release/bundle/`.

The command line tools (pairings checker and random tournament generator):

```bash
cargo build --release -p op-core --bin open-pairing
```

Publishing installers for all three platforms is described in
[RELEASE.md](RELEASE.md).

## Web demo and scenario tests

Both run the Rust core as WebAssembly, which is built from source and not kept
in the repository. From `app/`:

```bash
rustup target add wasm32-unknown-unknown
```

```bash
cargo build --release -p op-web --target wasm32-unknown-unknown --manifest-path ../Cargo.toml && cp ../target/wasm32-unknown-unknown/release/op_web.wasm src/demo/
```

```bash
bun test pages tests
```
