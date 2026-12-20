# Qouter Rust

This branch is the Rust/WASM implementation of Qouter. It keeps the quote controls in Sunbird plugin settings and adds a **Quote** message action.

Unlike the JavaScript prototype, this version uses the Rust SDK's binary HTTP request body to upload actual PNG bytes to Discord. It no longer sends SVG source as a text attachment. The renderer uses bundled TrueType fonts and decodes the author's Discord avatar when its hash is present in the message JSON, with a generated fallback panel otherwise. The fallback initial is only drawn when no avatar can be decoded.

The font is selected from the plugin's settings dropdown. Qouter bundles Noto Sans, Noto Serif, and Fira Code in regular and bold variants. Sunbird can report installed font family names on desktop, but its WASM API does not expose arbitrary host font files to plugins, so the bundled choices render consistently on every device and are labeled as installed when Sunbird reports the matching family.

## Build

This is a standalone Sunbird plugin crate. Build it for Sunbird's WASI target:

```sh
cargo build --release --target wasm32-wasip1
```

The resulting component file is:

```text
packed/qouter-rust.wasm
```

Install that `.wasm` file from a URL or local file in Sunbird. The checked-in component can be installed directly from:

```text
https://raw.githubusercontent.com/TheGloved1/Qouter/rust-port/packed/qouter-rust.wasm
```

Image clipboard copying is still not exposed by Sunbird's typed SDK; the Rust version focuses on producing and sending a real PNG attachment.
