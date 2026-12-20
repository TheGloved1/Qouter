# Qouter Rust

This branch is the Rust/WASM implementation of Qouter. It keeps the quote controls in Sunbird plugin settings and adds a **Quote** message action.

Unlike the JavaScript prototype, this version uses the Rust SDK's binary HTTP request body to upload actual PNG bytes to Discord. It no longer sends SVG source as a text attachment. The renderer uses bundled TrueType fonts and decodes the author's Discord avatar when its hash is present in the message JSON, with a generated fallback panel otherwise. The fallback initial is only drawn when no avatar can be decoded.

The font is selected from the plugin's settings dropdown. Qouter bundles Noto Sans, Noto Serif, and Fira Code in regular and bold variants. Sunbird can report installed font family names on desktop, but its WASM API does not expose arbitrary host font files to plugins, so the bundled choices render consistently on every device and are labeled as installed when Sunbird reports the matching family.

## Releases and installation

Push a `v*` tag to build the Sunbird WebAssembly component and attach it to a GitHub Release. The workflow also supports manually creating a release from the Actions tab.

Install the latest release in Sunbird with:

```text
https://github.com/TheGloved1/Qouter/releases/latest/download/qouter-rust.wasm
```

The generated `.wasm` is intentionally kept as a GitHub Release asset rather than committed to this repository.

Image clipboard copying is still not exposed by Sunbird's typed SDK; the Rust version focuses on producing and sending a real PNG attachment.
