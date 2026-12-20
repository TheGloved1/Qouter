# Qouter

Qouter is a Sunbird port of Equicord's [Quoter](https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/quoter). It adds a **Quote** action to message long-press/context menus, creates an inspirational quote image from the selected message, and can send that image back to the current channel.

## Install from URL

In Sunbird, open **Settings → Sunbird → Plugins → Install from URL** and paste:

```text
https://raw.githubusercontent.com/TheGloved1/Qouter/851ab82da0944f748ed29ab1359a14a9dc85c14b/qouter.js
```

The plugin is one JavaScript file, so the same URL works on Android, iOS, Windows, Linux, and macOS. After installation, enable Qouter if Sunbird leaves newly installed plugins disabled.

## Use

1. Long-press or open the context menu for a message containing text.
2. Choose **Quote**.
3. Press **Send to channel**.

The plugin settings control the quote font, grayscale, and optional watermark. **Copy SVG** is also available if you want to save or edit the generated image yourself.

## Port notes

Equicord runs inside Discord's browser renderer and can use Canvas to export PNG/GIF files. Sunbird custom JavaScript runs in QuickJS and does not expose browser Canvas or a local file-save API, so Qouter renders an SVG and uploads it through Discord's authenticated attachment API. The avatar is referenced from Discord's CDN, while the quote text and layout are included in the SVG. The output remains an image attachment and scales cleanly on every device; GIF export and the Equicord modal preview are not available in this runtime.

Qouter requests `discord` to prepare/send the attachment and `http` to upload the generated SVG to Discord's attachment host. No third-party service is used.

## License and attribution

This project is distributed under the GNU General Public License v3.0 or later. It is a Sunbird adaptation of the Quoter feature from Equicord/Vencord, whose upstream source is GPL-3.0-or-later.
