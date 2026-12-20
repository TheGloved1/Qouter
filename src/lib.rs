//! Qouter, a Rust/WASM Sunbird port of Equicord's Quoter plugin.
//!
//! Unlike the JavaScript prototype, this build has access to the Rust SDK's
//! binary HTTP body. It renders a real PNG, uploads the bytes to Discord, and
//! sends the resulting image attachment into the channel.

use std::cell::RefCell;
use std::io::Cursor;

use sunbird::plugin::{
    discord_write::{Write, WriteMethod, send},
    entities::Message,
    http::{Method as HttpMethod, Request as HttpRequest, fetch},
    types::Icon,
    ui::{Action, Choice, MessageAction, add_message_action, toast},
};

#[derive(sunbird_sdk::Settings)]
struct Options {
    #[setting(
        key = "grayscale",
        title = "Grayscale by default",
        description = "Render the avatar side of the quote in grayscale",
        default = true
    )]
    grayscale: bool,
    #[setting(
        key = "showWatermark",
        title = "Show watermark by default",
        description = "Add the watermark to generated quote images",
        default = false
    )]
    show_watermark: bool,
    #[setting(
        key = "watermark",
        title = "Watermark text",
        description = "Watermark text, limited to 32 characters",
        default = "Made with Qouter"
    )]
    watermark: String,
}

#[derive(sunbird_sdk::ToJson)]
struct PrepareFile {
    id: String,
    filename: String,
    file_size: u64,
    is_clip: bool,
}

#[derive(sunbird_sdk::ToJson)]
struct PrepareUpload {
    files: Vec<PrepareFile>,
}

#[derive(sunbird_sdk::FromJson)]
struct PreparedUpload {
    attachments: Vec<PreparedAttachment>,
}

#[derive(sunbird_sdk::FromJson)]
struct PreparedAttachment {
    upload_url: String,
    upload_filename: String,
}

#[derive(sunbird_sdk::ToJson)]
struct SendFile {
    id: String,
    filename: String,
    uploaded_filename: String,
}

#[derive(sunbird_sdk::ToJson)]
struct SendMessage {
    attachments: Vec<SendFile>,
}

/// A small dependency-free RGBA canvas. The bitmap font keeps the plugin
/// self-contained while still producing a valid, shareable PNG on every OS.
struct Canvas {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

struct Avatar {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

impl Canvas {
    fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            pixels: vec![0; width as usize * height as usize * 4],
        }
    }

    fn pixel_offset(&self, x: u32, y: u32) -> usize {
        ((y * self.width + x) * 4) as usize
    }

    fn set(&mut self, x: i32, y: i32, color: [u8; 4]) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return;
        }
        let at = self.pixel_offset(x as u32, y as u32);
        self.pixels[at..at + 4].copy_from_slice(&color);
    }

    fn blend(&mut self, x: i32, y: i32, color: [u8; 4]) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return;
        }
        let at = self.pixel_offset(x as u32, y as u32);
        let alpha = color[3] as u16;
        let inverse = 255 - alpha;
        for channel in 0..3 {
            self.pixels[at + channel] = ((color[channel] as u16 * alpha
                + self.pixels[at + channel] as u16 * inverse)
                / 255) as u8;
        }
        self.pixels[at + 3] = 255;
    }

    fn fill(&mut self, color: [u8; 4]) {
        for pixel in self.pixels.chunks_exact_mut(4) {
            pixel.copy_from_slice(&color);
        }
    }

    fn encode(self) -> Result<Vec<u8>, String> {
        let mut output = Vec::new();
        let mut encoder = png::Encoder::new(Cursor::new(&mut output), self.width, self.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|err| err.to_string())?;
        writer
            .write_image_data(&self.pixels)
            .map_err(|err| err.to_string())?;
        drop(writer);
        Ok(output)
    }
}

/// 5x7 glyphs, stored as five active bits in each row.
fn glyph(character: char) -> [u8; 7] {
    match character.to_ascii_uppercase() {
        'A' => [
            0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
        'B' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110,
        ],
        'C' => [
            0b01111, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b01111,
        ],
        'D' => [
            0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110,
        ],
        'E' => [
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111,
        ],
        'F' => [
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000,
        ],
        'G' => [
            0b01111, 0b10000, 0b10000, 0b10111, 0b10001, 0b10001, 0b01111,
        ],
        'H' => [
            0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
        'I' => [
            0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b11111,
        ],
        'J' => [
            0b00111, 0b00010, 0b00010, 0b00010, 0b00010, 0b10010, 0b01100,
        ],
        'K' => [
            0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001,
        ],
        'L' => [
            0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111,
        ],
        'M' => [
            0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001,
        ],
        'N' => [
            0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001,
        ],
        'O' => [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        'P' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000,
        ],
        'Q' => [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101,
        ],
        'R' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001,
        ],
        'S' => [
            0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110,
        ],
        'T' => [
            0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
        'U' => [
            0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        'V' => [
            0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100,
        ],
        'W' => [
            0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001,
        ],
        'X' => [
            0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001,
        ],
        'Y' => [
            0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
        'Z' => [
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111,
        ],
        '0' => [
            0b01110, 0b10011, 0b10101, 0b10101, 0b10101, 0b11001, 0b01110,
        ],
        '1' => [
            0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
        '2' => [
            0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111,
        ],
        '3' => [
            0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110,
        ],
        '4' => [
            0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010,
        ],
        '5' => [
            0b11111, 0b10000, 0b10000, 0b11110, 0b00001, 0b00001, 0b11110,
        ],
        '6' => [
            0b01110, 0b10000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110,
        ],
        '7' => [
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000,
        ],
        '8' => [
            0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110,
        ],
        '9' => [
            0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00001, 0b01110,
        ],
        '-' => [0, 0, 0, 0b11111, 0, 0, 0],
        '_' => [0, 0, 0, 0, 0, 0, 0b11111],
        '.' => [0, 0, 0, 0, 0, 0, 0b00100],
        ',' => [0, 0, 0, 0, 0, 0b00100, 0b01000],
        '!' => [0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0, 0b00100],
        '?' => [0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0, 0b00100],
        ':' => [0, 0b00100, 0, 0, 0b00100, 0, 0],
        '/' => [
            0b00001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10000,
        ],
        '\'' => [0b00100, 0b00100, 0, 0, 0, 0, 0],
        '"' => [0b01010, 0b01010, 0, 0, 0, 0, 0],
        _ => [
            0b11111, 0b10001, 0b10101, 0b10101, 0b10101, 0b10001, 0b11111,
        ],
    }
}

fn draw_glyph(canvas: &mut Canvas, character: char, x: i32, y: i32, scale: i32, color: [u8; 4]) {
    for (row, bits) in glyph(character).into_iter().enumerate() {
        for column in 0..5 {
            if bits & (1 << (4 - column)) == 0 {
                continue;
            }
            for dy in 0..scale {
                for dx in 0..scale {
                    canvas.blend(x + column * scale + dx, y + row as i32 * scale + dy, color);
                }
            }
        }
    }
}

fn text_width(text: &str, scale: i32) -> i32 {
    text.chars().count() as i32 * scale * 6 - scale
}

fn draw_centered(
    canvas: &mut Canvas,
    text: &str,
    center_x: i32,
    y: i32,
    scale: i32,
    color: [u8; 4],
) {
    let mut x = center_x - text_width(text, scale) / 2;
    for character in text.chars() {
        draw_glyph(canvas, character, x, y, scale, color);
        x += scale * 6;
    }
}

fn wrap(text: &str, max_chars: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        let candidate = if current.is_empty() {
            word.to_owned()
        } else {
            format!("{current} {word}")
        };
        if !current.is_empty() && candidate.chars().count() > max_chars {
            lines.push(current);
            current = word.to_owned();
        } else if current.is_empty() && word.chars().count() > max_chars {
            let mut chunk = String::new();
            for character in word.chars() {
                if chunk.chars().count() == max_chars {
                    lines.push(chunk);
                    chunk = String::new();
                }
                chunk.push(character);
            }
            current = chunk;
        } else {
            current = candidate;
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    if lines.is_empty() {
        lines.push(" ".to_owned());
    }
    lines
}

fn decode_avatar(bytes: &[u8]) -> Option<Avatar> {
    let decoder = png::Decoder::new(Cursor::new(bytes));
    let mut reader = decoder.read_info().ok()?;
    let mut buffer = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buffer).ok()?;
    let bytes = &buffer[..info.buffer_size()];
    let mut pixels = Vec::with_capacity(info.width as usize * info.height as usize * 4);
    match info.color_type {
        png::ColorType::Rgba => pixels.extend_from_slice(bytes),
        png::ColorType::Rgb => {
            for pixel in bytes.chunks_exact(3) {
                pixels.extend_from_slice(&[pixel[0], pixel[1], pixel[2], 255]);
            }
        }
        png::ColorType::Grayscale => {
            for &gray in bytes {
                pixels.extend_from_slice(&[gray, gray, gray, 255]);
            }
        }
        png::ColorType::GrayscaleAlpha => {
            for pixel in bytes.chunks_exact(2) {
                pixels.extend_from_slice(&[pixel[0], pixel[0], pixel[0], pixel[1]]);
            }
        }
        png::ColorType::Indexed => return None,
    }
    Some(Avatar {
        width: info.width,
        height: info.height,
        pixels,
    })
}

fn avatar_url(message: &Message) -> Option<String> {
    let author = message.json().get("author")?;
    let id = author.get("id")?.text()?;
    let avatar = author.get("avatar")?.text()?;
    (!avatar.is_empty())
        .then(|| format!("https://cdn.discordapp.com/avatars/{id}/{avatar}.png?size=512"))
}

fn draw_avatar(canvas: &mut Canvas, avatar: &Avatar, grayscale: bool) {
    let side = avatar.width.min(avatar.height).max(1);
    let offset_x = (avatar.width - side) / 2;
    let offset_y = (avatar.height - side) / 2;
    for y in 0..600_u32 {
        for x in 0..600_u32 {
            let source_x = offset_x + x * side / 600;
            let source_y = offset_y + y * side / 600;
            let at = ((source_y * avatar.width + source_x) * 4) as usize;
            let mut color = [
                avatar.pixels[at],
                avatar.pixels[at + 1],
                avatar.pixels[at + 2],
                avatar.pixels[at + 3],
            ];
            if grayscale {
                let gray = (0.299 * color[0] as f32
                    + 0.587 * color[1] as f32
                    + 0.114 * color[2] as f32) as u8;
                color[0] = gray;
                color[1] = gray;
                color[2] = gray;
            }
            canvas.set(x as i32, y as i32, color);
        }
    }
}

fn render_quote(
    content: &str,
    username: &str,
    avatar: Option<&Avatar>,
    options: &Options,
) -> Result<Vec<u8>, String> {
    let mut canvas = Canvas::new(1200, 600);
    canvas.fill([0, 0, 0, 255]);

    if let Some(avatar) = avatar {
        draw_avatar(&mut canvas, avatar, options.grayscale);
    } else {
        // Keep the image useful when Discord has not exposed an avatar hash.
        for y in 0..600_i32 {
            for x in 0..600_i32 {
                let red = (32.0 + (x as f32 / 600.0) * 70.0 + (y as f32 / 600.0) * 20.0) as u8;
                let blue = (70.0 + (1.0 - x as f32 / 600.0) * 80.0) as u8;
                let mut color = [red, 28, blue, 255];
                if options.grayscale {
                    let gray = (0.299 * color[0] as f32
                        + 0.587 * color[1] as f32
                        + 0.114 * color[2] as f32) as u8;
                    color = [gray, gray, gray, 255];
                }
                canvas.set(x, y, color);
            }
        }
    }

    let initial = username.chars().next().unwrap_or('?').to_ascii_uppercase();
    draw_glyph(&mut canvas, initial, 270, 235, 18, [255, 255, 255, 255]);

    for y in 0..600_i32 {
        for x in 200..600_i32 {
            let alpha = (((x - 200) as f32 / 400.0) * 255.0) as u8;
            canvas.blend(x, y, [0, 0, 0, alpha]);
        }
    }

    let lines = wrap(&content.to_ascii_uppercase(), 20);
    let visible = lines.into_iter().take(11).collect::<Vec<_>>();
    let line_height = 34_i32;
    let author_height = 30_i32;
    let total = visible.len() as i32 * line_height + 60 + author_height + 28;
    let first_y = (600 - total) / 2;
    for (index, line) in visible.iter().enumerate() {
        draw_centered(
            &mut canvas,
            line,
            900,
            first_y + index as i32 * line_height,
            4,
            [255, 255, 255, 255],
        );
    }
    let author_y = first_y + visible.len() as i32 * line_height + 60;
    draw_centered(
        &mut canvas,
        &format!("- {}", username.to_ascii_uppercase()),
        900,
        author_y,
        3,
        [255, 255, 255, 255],
    );
    draw_centered(
        &mut canvas,
        &format!("@{}", username.to_ascii_uppercase()),
        900,
        author_y + 28,
        3,
        [150, 150, 150, 255],
    );

    if options.show_watermark && !options.watermark.is_empty() {
        let watermark = options.watermark.chars().take(32).collect::<String>();
        let width = text_width(&watermark, 2);
        let x = 1180 - width / 2;
        draw_centered(
            &mut canvas,
            &watermark.to_ascii_uppercase(),
            x,
            570,
            2,
            [150, 150, 150, 255],
        );
    }

    canvas.encode()
}

async fn send_quote(message: &Message) -> Result<(), String> {
    let channel = message
        .channel()
        .ok_or_else(|| "No channel for message".to_owned())?;
    let content = message.content().unwrap_or_default();
    if content.trim().is_empty() {
        return Err("That message has no text".to_owned());
    }
    let username = message
        .author()
        .and_then(|author| author.username())
        .unwrap_or_else(|| "Unknown user".to_owned());
    let filename = format!("quote-{}.png", message.id().unwrap_or(0));
    let options = Options::load();
    let avatar = if let Some(url) = avatar_url(message) {
        fetch(HttpRequest {
            method: HttpMethod::Get,
            url,
            headers: Vec::new(),
            body: None,
        })
        .await
        .ok()
        .and_then(|response| decode_avatar(&response.body))
    } else {
        None
    };
    let png = render_quote(&content, &username, avatar.as_ref(), &options)?;

    let prepare = PrepareUpload {
        files: vec![PrepareFile {
            id: "0".to_owned(),
            filename: filename.clone(),
            file_size: png.len() as u64,
            is_clip: false,
        }],
    };
    let prepared = send(Write {
        method: WriteMethod::Post,
        path: format!("/channels/{channel}/attachments"),
        body: Some(prepare.to_json()),
    })
    .await
    .map_err(|err| format!("prepare upload failed: {err:?}"))?;
    if !(200..300).contains(&prepared.status) {
        return Err(format!(
            "Discord returned HTTP {} preparing upload",
            prepared.status
        ));
    }
    let parsed = PreparedUpload::parse(&prepared.body)
        .ok_or_else(|| "Invalid upload response".to_owned())?;
    let attachment = parsed
        .attachments
        .first()
        .ok_or_else(|| "No upload destination".to_owned())?;

    let uploaded = fetch(HttpRequest {
        method: HttpMethod::Put,
        url: attachment.upload_url.clone(),
        headers: vec![("Content-Type".to_owned(), "image/png".to_owned())],
        body: Some(png),
    })
    .await
    .map_err(|err| format!("binary upload failed: {err:?}"))?;
    if !(200..300).contains(&uploaded.status) {
        return Err(format!("Upload host returned HTTP {}", uploaded.status));
    }

    let sent = SendMessage {
        attachments: vec![SendFile {
            id: "0".to_owned(),
            filename,
            uploaded_filename: attachment.upload_filename.clone(),
        }],
    };
    let response = send(Write {
        method: WriteMethod::Post,
        path: format!("/channels/{channel}/messages"),
        body: Some(sent.to_json()),
    })
    .await
    .map_err(|err| format!("send failed: {err:?}"))?;
    if !(200..300).contains(&response.status) {
        return Err(format!(
            "Discord returned HTTP {} sending quote",
            response.status
        ));
    }
    Ok(())
}

struct Qouter;

thread_local! {
   static ACTION: RefCell<Option<Action>> = const { RefCell::new(None) };
}

#[sunbird_sdk::plugin(
   settings: Options,
   grants: [discord_write, http],
   description: "Creates and sends a real PNG quote image from a Discord message",
   version: "1.0.0",
   author: "TheGloved1",
)]
impl Plugin for Qouter {
    async fn init() -> Result<(), String> {
        let action = add_message_action(
            0,
            &MessageAction {
                row: Choice {
                    label: "Quote".to_owned(),
                    icon: Some(Icon::Mana("ChatQuote".to_owned())),
                    danger: false,
                },
                priority: 10,
                conditional: true,
                children: Vec::new(),
            },
        )
        .map_err(|err| format!("could not add Quote action: {}", err.name()))?;
        ACTION.set(Some(action));
        Ok(())
    }

    fn action_visible(_tag: u32, message: &Message) -> bool {
        message
            .content()
            .is_some_and(|content| !content.trim().is_empty())
    }

    async fn message_action(_tag: u32, _child: Option<u32>, message: &Message) {
        match send_quote(message).await {
            Ok(()) => toast("Quote PNG sent"),
            Err(error) => toast(&format!("Qouter failed: {error}")),
        }
    }
}
