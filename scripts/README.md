# Soundel website

The site lives at [soundel.web.app](https://soundel.web.app/). Only Firebase Hosting serves the prebuilt Mac archive. The Git repository contains the source and the build scripts.

To install just the CLI from source with Cargo, run

```sh
cargo install --locked --git https://github.com/josancamon19/soundel --root ~/.local
```

## Build on a Mac

Use Xcode Command Line Tools, Python 3, and Rust with both Mac targets and the WebAssembly standard library. The first build used Rust 1.86.0. From the repository root, run

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin wasm32-unknown-unknown
./scripts/build-site.sh
python3 -m http.server 8080 --bind 127.0.0.1 --directory target/hosting
```

Open [the preview](http://127.0.0.1:8080/). The installation command always targets the public site. The script creates a fresh `target/hosting` tree, including these files.

- `soundel-mac.tar.gz` contains both CPU architectures in one ad hoc signed executable, the MIT license and third-party notices. The binary is built from the locked dependencies and has no Apple notarization.
- `install.sh` includes the SHA-256 of that archive. The script verifies the download before extracting it, checks the local signature and installs without modifying shell startup files. The checksum guards against a mismatched download. The installer and archive share a host.
- `stage.wasm` uses [Claudia's sprite](../src/dancer.rs) and [the terminal backgrounds](../src/visuals.rs) with sample timing data. It draws pixels only. Changing the animation controls affects the preview. The session command depends on the sound and duration selectors.

Most notices come from the packages in Cargo's local registry. The two workspace license files are from [objc2](https://github.com/madsmtm/objc2/blob/d7d2fa23ceaa5e6096c923b081040e5d81b3b9df/LICENSE.md) and [dasp_sample](https://github.com/RustAudio/sample/blob/97c3bb9b2363c0b46ac1633858bf1054fd02a980/LICENSE-MIT).

## Publish

`firebase deploy --project rusty-apps --only hosting:soundel` runs the build automatically before uploading this site. Keep the installer and archive in the same deployment.
