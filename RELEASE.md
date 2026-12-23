# Releasing

Installers are built by GitHub Actions ([release.yml](.github/workflows/release.yml)),
each on its own operating system. Nothing is cross-compiled between systems.

## What is produced

- macOS: one universal `.dmg` (Apple silicon and Intel)
- Windows x64: `.msi` and a setup `.exe`
- Linux x64: `.deb`, `.rpm`, `.AppImage` (built on Ubuntu 22.04)
- `SHA256SUMS.txt` for all of the above

## Steps

1. Make sure CI is green on `main`.
2. Set the same version in `app/src-tauri/tauri.conf.json`,
   `app/src-tauri/Cargo.toml`, `app/package.json` and the two crates, run
   `cargo check` to update `Cargo.lock`, and commit.
3. Tag and push:

```bash
git tag v0.1.0
git push origin v0.1.0
```

4. The workflow builds the three platforms and creates a **draft** release.
5. Install each package on a real machine and check: create a tournament, pair
   a round, enter results, open the big screen, export TRF.
6. Publish the draft on the GitHub releases page.

To try a build without releasing, start the workflow by hand; the installers
are kept as artifacts of that run.

```bash
gh workflow run release.yml
```

## Building one platform by hand

See [BUILD.md](BUILD.md). On macOS, the universal package is:

```bash
rustup target add aarch64-apple-darwin x86_64-apple-darwin
```

```bash
cd app && bun run tauri build --target universal-apple-darwin
```

## Signing

The packages are **not code-signed** yet.

- macOS: Gatekeeper blocks the first start. Allow it in System Settings →
  Privacy & Security → Open Anyway. Signing and notarisation need an Apple
  Developer ID certificate.
- Windows: SmartScreen shows a warning ("More info" → "Run anyway"). Signing
  needs a code-signing certificate.

Signing keys belong in GitHub Actions secrets, never in the repository.
