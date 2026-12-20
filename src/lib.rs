//! Qouter, a Rust/WASM Sunbird port of Equicord's Quoter plugin.
//!
//! Unlike the JavaScript prototype, this build has access to the Rust SDK's
//! binary HTTP body. It renders a real PNG, uploads the bytes to Discord, and
//! sends the resulting image attachment into the channel.

use std::io::Cursor;

use base64::{Engine as _, engine::general_purpose::STANDARD};

#[cfg(not(test))]
use std::cell::RefCell;

#[cfg(not(test))]
use exports::sunbird::plugin::discord_write_handler;
#[cfg(not(test))]
use exports::sunbird::plugin::messages_handler::Verdict as SendVerdict;
#[cfg(not(test))]
use exports::sunbird::plugin::ui_handler::Event as UiEvent;
use fontdue::Font;
#[cfg(not(test))]
use sunbird::plugin::discord_write::intercept_requests;
#[cfg(not(test))]
use sunbird::plugin::{
    appearance::fonts,
    discord::{Interceptor, Method, Request, Route},
    discord_write::{Write, WriteMethod, send},
    entities::{Body, Message},
    host::defer,
    http::{Method as HttpMethod, Request as HttpRequest, fetch},
    messages::{SendHook, hook_send},
    settings::{self, Kind, Select, Spec, SwitchSpec, Value},
    types::{Icon, Place},
    ui::{
        Action, Align, Button, ButtonStyle, Choice, Component, Dialog, DialogSize, Image,
        MessageAction, Mounted, Node, Space, Stack, Text, TextStyle, add_message_action, copy,
        open_dialog, toast,
    },
};
#[cfg(not(test))]
use sunbird_sdk::Api;

#[cfg(not(test))]
struct Options {
    grayscale: bool,
    show_watermark: bool,
    watermark: String,
    font: String,
}

#[cfg(test)]
struct Options {
    grayscale: bool,
    show_watermark: bool,
    watermark: String,
    font: String,
}

#[cfg(not(test))]
#[derive(Clone, Copy, PartialEq, Eq)]
enum OptionsKey {
    Grayscale,
    ShowWatermark,
    Watermark,
    Font,
}

#[cfg(not(test))]
impl std::str::FromStr for OptionsKey {
    type Err = ();

    fn from_str(key: &str) -> Result<Self, Self::Err> {
        match key {
            "grayscale" => Ok(Self::Grayscale),
            "showWatermark" => Ok(Self::ShowWatermark),
            "watermark" => Ok(Self::Watermark),
            "font" => Ok(Self::Font),
            _ => Err(()),
        }
    }
}

#[cfg(not(test))]
fn setting_text(key: &str, default: &str) -> String {
    match settings::get(key) {
        Value::Text(value) => value,
        _ => default.to_owned(),
    }
}

#[cfg(not(test))]
fn setting_switch(key: &str, default: bool) -> bool {
    match settings::get(key) {
        Value::Switch(value) => value,
        _ => default,
    }
}

#[cfg(not(test))]
fn setting_choice(value: &str, label: &str) -> settings::Choice {
    settings::Choice {
        value: value.to_owned(),
        label: label.to_owned(),
    }
}

#[cfg(not(test))]
fn font_choices() -> Vec<settings::Choice> {
    let installed = fonts().unwrap_or_default();
    let installed_label = |family: &str| {
        if installed
            .iter()
            .any(|name| name.eq_ignore_ascii_case(family))
        {
            format!("{family} (installed)")
        } else {
            format!("{family} (bundled)")
        }
    };

    vec![
        setting_choice("noto-sans", &installed_label("Noto Sans")),
        setting_choice("noto-sans-bold", &installed_label("Noto Sans Bold")),
        setting_choice("noto-serif", &installed_label("Noto Serif")),
        setting_choice("noto-serif-bold", &installed_label("Noto Serif Bold")),
        setting_choice("fira-code", &installed_label("Fira Code")),
        setting_choice("fira-code-bold", &installed_label("Fira Code Bold")),
    ]
}

#[cfg(not(test))]
impl Options {
    fn define() {
        settings::define(&[
            Spec {
                key: "grayscale".to_owned(),
                title: "Grayscale by default".to_owned(),
                description: Some("Render the avatar side of the quote in grayscale".to_owned()),
                kind: Kind::Switch(SwitchSpec {
                    default: true,
                    holds: None,
                }),
            },
            Spec {
                key: "showWatermark".to_owned(),
                title: "Show watermark by default".to_owned(),
                description: Some("Add the watermark to generated quote images".to_owned()),
                kind: Kind::Switch(SwitchSpec {
                    default: false,
                    holds: None,
                }),
            },
            Spec {
                key: "watermark".to_owned(),
                title: "Watermark text".to_owned(),
                description: Some("Watermark text, limited to 32 characters".to_owned()),
                kind: Kind::Text("Made with Qouter".to_owned()),
            },
            Spec {
                key: "font".to_owned(),
                title: "Quote image font".to_owned(),
                description: Some(
                    "Choose a bundled font. Sunbird can report installed family names, but WASM plugins cannot read arbitrary host font files.".to_owned(),
                ),
                kind: Kind::Select(Select {
                    options: font_choices(),
                    default: "noto-sans".to_owned(),
                }),
            },
        ]);
    }

    fn load() -> Self {
        Self {
            grayscale: setting_switch("grayscale", true),
            show_watermark: setting_switch("showWatermark", false),
            watermark: setting_text("watermark", "Made with Qouter"),
            font: setting_text("font", "noto-sans"),
        }
    }
}

#[cfg(not(test))]
#[derive(sunbird_sdk::ToJson)]
struct PrepareFile {
    id: String,
    filename: String,
    file_size: u64,
    is_clip: bool,
}

#[cfg(not(test))]
#[derive(sunbird_sdk::ToJson)]
struct PrepareUpload {
    files: Vec<PrepareFile>,
}

#[cfg(not(test))]
#[derive(sunbird_sdk::FromJson)]
struct PreparedUpload {
    attachments: Vec<PreparedAttachment>,
}

#[cfg(not(test))]
#[derive(sunbird_sdk::FromJson)]
struct PreparedAttachment {
    upload_url: String,
    upload_filename: String,
}

#[cfg(not(test))]
#[derive(sunbird_sdk::ToJson)]
struct SendFile {
    id: String,
    filename: String,
    uploaded_filename: String,
}

#[cfg(not(test))]
#[derive(sunbird_sdk::ToJson)]
struct SendMessage {
    attachments: Vec<SendFile>,
}

#[cfg(not(test))]
struct QuoteDraft {
    channel: String,
    filename: String,
    png: Vec<u8>,
}

#[cfg(not(test))]
struct QuotePreview {
    _dialog: Mounted,
    _root: Node,
    _footer: Node,
    draft: QuoteDraft,
}

#[cfg(not(test))]
thread_local! {
    static PREVIEW: RefCell<Option<QuotePreview>> = const { RefCell::new(None) };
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

fn bitmap_text_width(text: &str, scale: i32) -> i32 {
    text.chars().count() as i32 * scale * 6 - scale
}

fn draw_centered_bitmap(
    canvas: &mut Canvas,
    text: &str,
    center_x: i32,
    y: i32,
    scale: i32,
    color: [u8; 4],
) {
    let mut x = center_x - bitmap_text_width(text, scale) / 2;
    for character in text.chars() {
        draw_glyph(canvas, character, x, y, scale, color);
        x += scale * 6;
    }
}

const NOTO_SANS: &[u8] = include_bytes!("../assets/noto-sans-regular.ttf");
const NOTO_SANS_BOLD: &[u8] = include_bytes!("../assets/noto-sans-bold.ttf");
const NOTO_SERIF: &[u8] = include_bytes!("../assets/noto-serif-regular.ttf");
const NOTO_SERIF_BOLD: &[u8] = include_bytes!("../assets/noto-serif-bold.ttf");
const FIRA_CODE: &[u8] = include_bytes!("../assets/fira-code-regular.ttf");
const FIRA_CODE_BOLD: &[u8] = include_bytes!("../assets/fira-code-bold.ttf");

fn quote_font(name: &str) -> Font {
    let bytes = match name {
        "noto-sans-bold" => NOTO_SANS_BOLD,
        "noto-serif" => NOTO_SERIF,
        "noto-serif-bold" => NOTO_SERIF_BOLD,
        "fira-code" => FIRA_CODE,
        "fira-code-bold" => FIRA_CODE_BOLD,
        _ => NOTO_SANS,
    };
    Font::from_bytes(bytes, fontdue::FontSettings::default())
        .expect("bundled Qouter font must be valid")
}

fn font_text_width(font: &Font, text: &str, size: f32) -> i32 {
    text.chars()
        .map(|character| font.metrics(character, size).advance_width)
        .sum::<f32>()
        .ceil() as i32
}

fn draw_font_text(
    canvas: &mut Canvas,
    font: &Font,
    text: &str,
    x: i32,
    baseline_y: i32,
    size: f32,
    color: [u8; 4],
) {
    let mut cursor_x = x as f32;
    for character in text.chars() {
        let (metrics, bitmap) = font.rasterize(character, size);
        for bitmap_y in 0..metrics.height {
            for bitmap_x in 0..metrics.width {
                let coverage = bitmap[bitmap_y * metrics.width + bitmap_x] as u16;
                if coverage == 0 {
                    continue;
                }
                let alpha = ((color[3] as u16 * coverage) / 255) as u8;
                canvas.blend(
                    cursor_x.round() as i32 + metrics.xmin + bitmap_x as i32,
                    // `fontdue` returns the glyph bitmap relative to its
                    // baseline. Ignoring `ymin` makes descenders such as
                    // commas render at the top of the glyph like apostrophes.
                    baseline_y - metrics.ymin - metrics.height as i32 + bitmap_y as i32,
                    [color[0], color[1], color[2], alpha],
                );
            }
        }
        cursor_x += metrics.advance_width;
    }
}

fn draw_font_centered(
    canvas: &mut Canvas,
    font: &Font,
    text: &str,
    center_x: i32,
    y: i32,
    size: f32,
    color: [u8; 4],
) {
    let width = font_text_width(font, text, size);
    let ascent = font
        .horizontal_line_metrics(size)
        .map_or(size.ceil() as i32, |metrics| metrics.ascent.ceil() as i32);
    draw_font_text(
        canvas,
        font,
        text,
        center_x - width / 2,
        y + ascent,
        size,
        color,
    );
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

#[cfg(not(test))]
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
    let font = quote_font(&options.font);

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
        // Only draw the initial in the fallback panel. It must never be drawn
        // over a real avatar returned by Discord.
        let initial = username.chars().next().unwrap_or('?');
        draw_font_centered(
            &mut canvas,
            &font,
            &initial.to_string(),
            300,
            205,
            180.0,
            [255, 255, 255, 255],
        );
    }

    for y in 0..600_i32 {
        for x in 200..600_i32 {
            let alpha = (((x - 200) as f32 / 400.0) * 255.0) as u8;
            canvas.blend(x, y, [0, 0, 0, alpha]);
        }
    }

    let lines = wrap(content, 20);
    let visible = lines.into_iter().take(11).collect::<Vec<_>>();
    // Scale long quotes down instead of squeezing 42px glyphs into a fixed
    // line height. This keeps short quotes prominent while preserving clear
    // breathing room for messages that wrap onto many lines.
    let line_count = visible.len().max(1) as f32;
    let body_size = (400.0 / (line_count * 1.18)).clamp(24.0, 42.0);
    let line_height = (body_size * 1.18).ceil() as i32;
    let author_size = (body_size * 0.60).clamp(18.0, 26.0);
    let handle_size = (body_size * 0.44).clamp(15.0, 20.0);
    let author_gap = (body_size * 0.60).round() as i32;
    let handle_gap = 6_i32;
    let author_height = (author_size * 1.2).ceil() as i32;
    let handle_height = (handle_size * 1.2).ceil() as i32;
    let total = visible.len() as i32 * line_height
        + author_gap
        + author_height
        + handle_gap
        + handle_height;
    let first_y = (600 - total) / 2;
    for (index, line) in visible.iter().enumerate() {
        draw_font_centered(
            &mut canvas,
            &font,
            line,
            900,
            first_y + index as i32 * line_height,
            body_size,
            [255, 255, 255, 255],
        );
    }
    let author_y = first_y + visible.len() as i32 * line_height + author_gap;
    draw_font_centered(
        &mut canvas,
        &font,
        &format!("- {username}"),
        900,
        author_y,
        author_size,
        [255, 255, 255, 255],
    );
    draw_font_centered(
        &mut canvas,
        &font,
        &format!("@{username}"),
        900,
        author_y + author_height + handle_gap,
        handle_size,
        [150, 150, 150, 255],
    );

    if options.show_watermark && !options.watermark.is_empty() {
        let watermark = options.watermark.chars().take(32).collect::<String>();
        let width = font_text_width(&font, &watermark, 20.0);
        let x = 1180 - width / 2;
        draw_font_centered(
            &mut canvas,
            &font,
            &watermark,
            x,
            570,
            20.0,
            [150, 150, 150, 255],
        );
    }

    canvas.encode()
}

#[cfg(not(test))]
async fn build_quote(message: &Message) -> Result<QuoteDraft, String> {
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

    Ok(QuoteDraft {
        channel: channel.to_string(),
        filename,
        png,
    })
}

#[cfg(not(test))]
async fn send_quote(draft: QuoteDraft) -> Result<(), String> {
    let QuoteDraft {
        channel,
        filename,
        png,
        ..
    } = draft;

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

fn png_data_uri(png: &[u8]) -> String {
    format!("data:image/png;base64,{}", STANDARD.encode(png))
}

fn decode_pasted_png(text: &str) -> Option<Vec<u8>> {
    let encoded = text.trim().strip_prefix("data:image/png;base64,")?;
    if encoded.len() > 12 * 1024 * 1024 {
        return None;
    }
    let png = STANDARD.decode(encoded).ok()?;
    png.starts_with(b"\x89PNG\r\n\x1a\n").then_some(png)
}

#[cfg(not(test))]
fn open_quote_preview(draft: QuoteDraft) -> Result<QuotePreview, String> {
    let image = Node::create(
        1,
        &Component::Image(Image {
            url: png_data_uri(&draft.png),
            width: 720,
            height: 360,
        }),
    )?;
    let hint = Node::create(
        2,
        &Component::Text(Text {
            value: "Preview ready. Send the PNG, or copy its data and paste it into Discord."
                .to_owned(),
            style: TextStyle::Muted,
            color: None,
        }),
    )?;
    let root = Node::create(
        0,
        &Component::Column(Stack {
            gap: Space::Sm,
            align: Align::Stretch,
            wrap: false,
        }),
    )?;
    root.insert(&image, None);
    root.insert(&hint, None);

    let footer = Node::create(
        3,
        &Component::Row(Stack {
            gap: Space::Sm,
            align: Align::Center,
            wrap: false,
        }),
    )?;
    for (tag, label, style) in [
        (4, "Cancel", ButtonStyle::Secondary),
        (5, "Copy PNG data", ButtonStyle::Secondary),
        (6, "Send to channel", ButtonStyle::Primary),
    ] {
        let button = Node::create(
            tag,
            &Component::Button(Button {
                label: label.to_owned(),
                icon: None,
                style,
                active: false,
                disabled: false,
            }),
        )?;
        footer.insert(&button, None);
    }

    let dialog = open_dialog(
        &Dialog {
            title: "Quote preview".to_owned(),
            subtitle: Some("Review the image before posting it".to_owned()),
            size: DialogSize::Large,
        },
        &root,
        Some(&footer),
    )
    .map_err(|err| format!("could not open preview: {}", err.name()))?;

    Ok(QuotePreview {
        _dialog: dialog,
        _root: root,
        _footer: footer,
        draft,
    })
}

#[cfg(not(test))]
struct Qouter;

#[cfg(not(test))]
#[derive(Clone, Copy, PartialEq, Eq, sunbird_sdk::Tag)]
enum Hook {
    Paste,
    Message,
}

#[cfg(not(test))]
thread_local! {
   static ACTION: RefCell<Option<Action>> = const { RefCell::new(None) };
   static SEND: RefCell<Option<SendHook>> = const { RefCell::new(None) };
   static MESSAGE_INTERCEPTOR: RefCell<Option<Interceptor>> = const { RefCell::new(None) };
   static PENDING_PNGS: RefCell<Vec<(u64, u64, Vec<u8>)>> = const { RefCell::new(Vec::new()) };
   static COPIED_PNG: RefCell<Option<Vec<u8>>> = const { RefCell::new(None) };
   static NEXT_PASTE_ID: std::cell::Cell<u64> = const { std::cell::Cell::new(1) };
}

#[cfg(not(test))]
#[sunbird_sdk::plugin(
   settings: Options,
   grants: [discord_write, http, messages],
   description: "Creates PNG quote images and turns copied PNG data into image messages",
   version: "1.1.3",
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
        SEND.set(Some(hook_send(Hook::Paste.into())));
        MESSAGE_INTERCEPTOR.set(Some(intercept_requests(
            Hook::Message.into(),
            &Route {
                method: Some(Method::Post),
                endpoint: Api::Messages.into(),
            },
        )));
        Ok(())
    }

    fn action_visible(_tag: u32, message: &Message) -> bool {
        message
            .content()
            .is_some_and(|content| !content.trim().is_empty())
    }

    async fn message_action(_tag: u32, _child: Option<u32>, message: &Message) {
        if PREVIEW.with_borrow(|preview| preview.is_some()) {
            toast("A quote preview is already open");
            return;
        }
        match build_quote(message).await.and_then(open_quote_preview) {
            Ok(preview) => PREVIEW.set(Some(preview)),
            Err(error) => toast(&format!("Qouter failed: {error}")),
        }
    }

    async fn ui_event(tag: u32, event: UiEvent, _place: Place) {
        if matches!(event, UiEvent::Dismissed) && tag == 0 {
            PREVIEW.take();
            return;
        }
        if !matches!(event, UiEvent::Press) {
            return;
        }

        match tag {
            4 => {
                PREVIEW.take();
                COPIED_PNG.take();
            }
            5 => {
                let png = PREVIEW.with_borrow(|preview| {
                    preview.as_ref().map(|preview| preview.draft.png.clone())
                });
                if let Some(png) = png {
                    copy(&png_data_uri(&png));
                    COPIED_PNG.set(Some(png));
                    toast("PNG data copied — paste it into Discord and send to create an image");
                }
            }
            6 => {
                let Some(preview) = PREVIEW.take() else {
                    return;
                };
                COPIED_PNG.take();
                match send_quote(preview.draft).await {
                    Ok(()) => toast("Quote PNG sent"),
                    Err(error) => toast(&format!("Qouter failed: {error}")),
                }
            }
            _ => {}
        }
    }

    fn send(_tag: u32, text: String, place: Place) -> SendVerdict {
        let Some(channel) = place.channel else {
            return SendVerdict::Keep;
        };
        let Some(png) = decode_pasted_png(&text) else {
            return SendVerdict::Keep;
        };
        let id = NEXT_PASTE_ID.with(|next| {
            let id = next.get();
            next.set(id.wrapping_add(1).max(1));
            id
        });
        PENDING_PNGS.with_borrow_mut(|pending| pending.push((id, channel, png)));
        defer(Hook::Paste.into(), id);
        SendVerdict::Drop
    }

    fn discord_request(
        tag: u32,
        request: Request,
        body: &Body,
    ) -> discord_write_handler::RequestVerdict {
        if tag != Hook::Message.into() {
            return discord_write_handler::RequestVerdict::Keep;
        }
        let has_text_file = body.messages().into_iter().any(|message| {
            message.attachments().into_iter().any(|attachment| {
                attachment
                    .filename()
                    .is_some_and(|filename| filename == "message.txt")
            })
        });
        if !has_text_file {
            COPIED_PNG.take();
            return discord_write_handler::RequestVerdict::Keep;
        }
        let Some(channel) = request.channel else {
            return discord_write_handler::RequestVerdict::Keep;
        };
        let Some(png) = COPIED_PNG.take() else {
            return discord_write_handler::RequestVerdict::Keep;
        };
        let id = NEXT_PASTE_ID.with(|next| {
            let id = next.get();
            next.set(id.wrapping_add(1).max(1));
            id
        });
        PENDING_PNGS.with_borrow_mut(|pending| pending.push((id, channel, png)));
        defer(Hook::Paste.into(), id);
        discord_write_handler::RequestVerdict::Drop
    }

    async fn deferred(tag: u32, id: u64) {
        if tag != Hook::Paste.into() {
            return;
        }
        let Some((_, channel, png)) = PENDING_PNGS.with_borrow_mut(|pending| {
            pending
                .iter()
                .position(|entry| entry.0 == id)
                .map(|index| pending.remove(index))
        }) else {
            return;
        };
        let draft = QuoteDraft {
            channel: channel.to_string(),
            filename: format!("qouter-pasted-{id}.png"),
            png,
        };
        match send_quote(draft).await {
            Ok(()) => toast("Pasted PNG sent as an image"),
            Err(error) => toast(&format!("Qouter failed: {error}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    const BUNDLED_FONTS: [&str; 6] = [
        "noto-sans",
        "noto-sans-bold",
        "noto-serif",
        "noto-serif-bold",
        "fira-code",
        "fira-code-bold",
    ];

    fn options(font: &str) -> Options {
        Options {
            grayscale: false,
            show_watermark: true,
            watermark: "Qouter preview".to_owned(),
            font: font.to_owned(),
        }
    }

    fn decode_png(bytes: &[u8]) -> (png::OutputInfo, Vec<u8>) {
        let decoder = png::Decoder::new(Cursor::new(bytes));
        let mut reader = decoder.read_info().expect("generated PNG should decode");
        let mut buffer = vec![0; reader.output_buffer_size()];
        let info = reader
            .next_frame(&mut buffer)
            .expect("generated PNG should have a frame");
        buffer.truncate(info.buffer_size());
        (info, buffer)
    }

    fn preview_dir() -> PathBuf {
        let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("qouter-previews");
        fs::create_dir_all(&directory).expect("preview directory should be writable");
        directory
    }

    fn sample_avatar() -> Avatar {
        let mut pixels = Vec::with_capacity(512 * 512 * 4);
        for y in 0..512_u32 {
            for x in 0..512_u32 {
                pixels.extend_from_slice(&[(x / 2) as u8, (y / 2) as u8, 190, 255]);
            }
        }
        Avatar {
            width: 512,
            height: 512,
            pixels,
        }
    }

    fn has_antialiased_text(info: &png::OutputInfo, pixels: &[u8]) -> bool {
        let channels = match info.color_type {
            png::ColorType::Rgba => 4,
            png::ColorType::Rgb => 3,
            _ => return false,
        };
        pixels
            .chunks_exact(channels)
            .enumerate()
            .filter(|(index, _)| {
                let x = *index as u32 % info.width;
                let y = *index as u32 / info.width;
                // The quote text is rendered on the right half over black.
                x >= 600 && y < 560
            })
            .any(|(_, pixel)| {
                let red = pixel[0];
                let green = pixel[1];
                let blue = pixel[2];
                red == green && green == blue && red > 0 && red < 255
            })
    }

    #[test]
    fn generates_smooth_png_preview_for_every_bundled_font() {
        let directory = preview_dir();
        for font in BUNDLED_FONTS {
            let bytes = render_quote(
                "Hello, world! Mixed Case 123 — smooth punctuation.",
                "Gloves",
                None,
                &options(font),
            )
            .expect("quote rendering should succeed");
            let (info, pixels) = decode_png(&bytes);
            assert_eq!((info.width, info.height), (1200, 600));
            assert_eq!(info.color_type, png::ColorType::Rgba);
            assert!(
                has_antialiased_text(&info, &pixels),
                "{font} preview should contain anti-aliased text pixels"
            );
            fs::write(directory.join(format!("{font}.png")), bytes)
                .expect("preview PNG should be writable");
        }

        let long_quote = render_quote(
            "This longer message checks responsive type sizing, clean line spacing, and smooth punctuation across a full quote card.",
            "Gloves",
            None,
            &options("noto-sans"),
        )
        .expect("long quote rendering should succeed");
        let (info, pixels) = decode_png(&long_quote);
        assert_eq!((info.width, info.height), (1200, 600));
        assert!(has_antialiased_text(&info, &pixels));
        fs::write(directory.join("long-quote.png"), long_quote)
            .expect("long quote preview should be writable");

        let avatar = sample_avatar();
        let avatar_quote = render_quote(
            "Real avatar path with smooth text.",
            "Gloves",
            Some(&avatar),
            &options("noto-sans"),
        )
        .expect("avatar quote rendering should succeed");
        let (info, pixels) = decode_png(&avatar_quote);
        assert_eq!((info.width, info.height), (1200, 600));
        fs::write(directory.join("avatar-preview.png"), avatar_quote)
            .expect("avatar preview should be writable");
        assert!(pixels.len() >= (info.width * info.height * 4) as usize);
    }

    #[test]
    fn preserves_case_and_distinguishes_punctuation() {
        let mixed = render_quote(
            "Hello, World! mixed Case",
            "Gloves",
            None,
            &options("noto-sans"),
        )
        .expect("mixed-case quote should render");
        let uppercase = render_quote(
            "HELLO, WORLD! MIXED CASE",
            "Gloves",
            None,
            &options("noto-sans"),
        )
        .expect("uppercase quote should render");
        assert_ne!(
            mixed, uppercase,
            "quote rendering must preserve letter case"
        );

        let comma = render_quote("comma,", "Gloves", None, &options("noto-sans"))
            .expect("comma quote should render");
        let apostrophe = render_quote("comma'", "Gloves", None, &options("noto-sans"))
            .expect("apostrophe quote should render");
        assert_ne!(
            comma, apostrophe,
            "comma and apostrophe must remain distinct glyphs"
        );
    }

    #[test]
    fn preview_data_uri_contains_the_generated_png() {
        let png = render_quote("Preview this image", "Gloves", None, &options("noto-sans"))
            .expect("preview quote should render");
        let uri = png_data_uri(&png);
        let encoded = uri
            .strip_prefix("data:image/png;base64,")
            .expect("preview should use a PNG data URI");
        let decoded = STANDARD
            .decode(encoded)
            .expect("preview data URI should contain valid base64");
        assert_eq!(decoded, png, "preview must display the exact generated PNG");
    }

    #[test]
    fn pasted_png_data_uri_round_trips_to_png_bytes() {
        let png = render_quote("Paste this image", "Gloves", None, &options("noto-sans"))
            .expect("paste quote should render");
        let encoded = png_data_uri(&png);
        assert_eq!(decode_pasted_png(&encoded), Some(png));
        assert!(decode_pasted_png("data:image/png;base64,not-a-png").is_none());
    }

    #[test]
    fn does_not_draw_fallback_initial_over_a_real_avatar() {
        let avatar = sample_avatar();
        let first = render_quote("Same quote", "Alice", Some(&avatar), &options("noto-sans"))
            .expect("first avatar quote should render");
        let second = render_quote("Same quote", "Zelda", Some(&avatar), &options("noto-sans"))
            .expect("second avatar quote should render");
        let (first_info, first_pixels) = decode_png(&first);
        let (second_info, second_pixels) = decode_png(&second);
        assert_eq!(first_info, second_info);
        let row_bytes = first_info.width as usize * 4;
        for row in 0..first_info.height as usize {
            let left_end = row * row_bytes + 600 * 4;
            assert_eq!(
                &first_pixels[row * row_bytes..left_end],
                &second_pixels[row * row_bytes..left_end],
                "avatar half changed with the username initial"
            );
        }
    }
}
