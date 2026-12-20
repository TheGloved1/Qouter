# Qouter Rust

This branch is the Rust/WASM implementation of Qouter. It keeps the quote controls in Sunbird plugin settings and adds a **Quote** message action.

Unlike the JavaScript prototype, this version uses the Rust SDK's binary HTTP request body to upload actual PNG bytes to Discord. It no longer sends SVG source as a text attachment. The renderer uses bundled TrueType fonts and decodes the author's Discord avatar when its hash is present in the message JSON, with a generated fallback panel otherwise. The fallback initial is only drawn when no avatar can be decoded.

The font is selected from the plugin's settings dropdown. Qouter bundles Noto Sans, Noto Serif, and Fira Code in regular and bold variants. Sunbird can report installed font family names on desktop, but its WASM API does not expose arbitrary host font files to plugins, so the bundled choices render consistently on every device and are labeled as installed when Sunbird reports the matching family.

## Build and installation

This is a standalone Sunbird plugin crate. Build it for Sunbird's WASI target:

```sh
cargo build --release --target wasm32-wasip1
```

The checked-in component can be installed directly from:

```text
https://raw.githubusercontent.com/TheGloved1/Qouter/92b45d0a873e5894c3ca4cf19f46ff68fc6ffdba/packed/qouter-rust.wasm
```

The packed component is committed so Sunbird's `Install from URL` can download it as a direct raw file.

Selecting **Quote** now opens a preview dialog before anything is posted. The dialog shows the generated PNG and provides three choices:

- **Send to channel** posts the PNG immediately.
- **Copy PNG data** copies a `data:image/png;base64,…` text value. Paste it into a Discord message and press Send; Qouter intercepts the value—or Discord's resulting `message.txt` upload—drops the text, and posts the decoded PNG as a real attachment.
- **Cancel** closes the preview.

This keeps the plugin self-contained while working with Sunbird's text-only system clipboard API.
