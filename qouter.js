// @description Create and send an inspirational quote image from a Discord message
// @version 1.0.0
// @author TheGloved1
// @permissions discord,http

/*
 * Qouter is a Sunbird port of Equicord's Quoter plugin.
 *
 * Sunbird JavaScript plugins run in QuickJS rather than a browser page. That
 * means there is no Canvas or file picker available to custom plugins, so the
 * renderer below creates a self-contained SVG and uploads it as a Discord
 * attachment. SVG keeps the quote sharp on every device and needs no bundled
 * binary dependencies.
 */

const CANVAS = {
    width: 1200,
    height: 600,
    quoteX: 640,
    quoteWidth: 520,
};

const FONTS = [
    { value: "M PLUS Rounded 1c", label: "M PLUS Rounded 1c" },
    { value: "Open Sans", label: "Open Sans" },
    { value: "Momo Signature", label: "Momo Signature" },
    { value: "Lora", label: "Lora" },
    { value: "Merriweather", label: "Merriweather" },
];

const settings = phoenix.settings.define({
    quoteFont: {
        type: "select",
        title: "Quote font",
        description: "Font used for the quoted message text",
        options: FONTS,
        default: FONTS[0].value,
    },
    watermark: {
        type: "text",
        title: "Watermark text",
        description: "Used when the watermark is enabled (maximum 32 characters)",
        default: "Made with Qouter",
    },
    grayscale: {
        type: "switch",
        title: "Grayscale by default",
        default: true,
    },
    showWatermark: {
        type: "switch",
        title: "Show watermark by default",
        default: false,
    },
});

function xmlEscape(value) {
    return String(value)
        .replace(/&/g, "&amp;")
        .replace(/</g, "&lt;")
        .replace(/>/g, "&gt;")
        .replace(/"/g, "&quot;")
        .replace(/'/g, "&apos;");
}

function attributeEscape(value) {
    return xmlEscape(value).replace(/\r?\n/g, " ");
}

function fixMentions(text, message) {
    const users = new Map((message.mentions || []).map(user => [user.id, user]));
    return text.replace(/<@!?(\d+)>/g, (match, id) => {
        const user = users.get(id);
        return user ? `@${user.global_name || user.username}` : match;
    });
}

function removeCustomEmojiSyntax(text) {
    return text.replace(/<a?:(\w+):(\d+)>/g, ":$1:");
}

function avatarUrl(user) {
    if (user.avatar) {
        return `https://cdn.discordapp.com/avatars/${user.id}/${user.avatar}.png?size=512`;
    }

    const tail = Number(String(user.id).slice(-3)) || 0;
    return `https://cdn.discordapp.com/embed/avatars/${tail % 5}.png`;
}

function approximateTextWidth(text, fontSize) {
    // A conservative average keeps long words from overflowing the quote area.
    return Array.from(text).length * fontSize * 0.52;
}

function wrapText(text, fontSize, maxWidth) {
    const lines = [];
    const paragraphs = text.replace(/\r/g, "").split("\n");

    for (const paragraph of paragraphs) {
        const words = paragraph.split(/\s+/).filter(Boolean);
        if (!words.length) {
            lines.push("");
            continue;
        }

        let line = "";
        for (const word of words) {
            const candidate = line ? `${line} ${word}` : word;
            if (line && approximateTextWidth(candidate, fontSize) > maxWidth) {
                lines.push(line);
                line = word;
            } else if (!line && approximateTextWidth(word, fontSize) > maxWidth) {
                let chunk = "";
                for (const character of Array.from(word)) {
                    const candidateChunk = chunk + character;
                    if (chunk && approximateTextWidth(candidateChunk, fontSize) > maxWidth) {
                        lines.push(chunk);
                        chunk = character;
                    } else {
                        chunk = candidateChunk;
                    }
                }
                line = chunk;
            } else {
                line = candidate;
            }
        }
        if (line) lines.push(line);
    }

    return lines.length ? lines : [""];
}

function chooseFontSize(text) {
    for (let size = 42; size >= 18; size -= 2) {
        const lines = wrapText(text, size, CANVAS.quoteWidth);
        const totalHeight = lines.length * size * 1.25 + 60 + Math.max(22, size * 0.6) + 10 + Math.max(18, size * 0.45);
        if (totalHeight <= 480) return { size, lines, totalHeight };
    }

    const size = 18;
    return { size, lines: wrapText(text, size, CANVAS.quoteWidth), totalHeight: 480 };
}

function filenamePreview(text) {
    const preview = text.trim().replace(/\s+/g, " ").slice(0, 48);
    return (preview || "quote")
        .replace(/[^a-z0-9 _-]/gi, "")
        .trim()
        .slice(0, 32) || "quote";
}

function utf8Length(text) {
    let length = 0;
    for (const character of text) {
        const codePoint = character.codePointAt(0);
        if (codePoint <= 0x7f) length += 1;
        else if (codePoint <= 0x7ff) length += 2;
        else if (codePoint <= 0xffff) length += 3;
        else length += 4;
    }
    return length;
}

function uploadHost(url) {
    const match = String(url).match(/^https:\/\/([^/]+)/i);
    return match ? match[1] : "";
}

function createQuoteSvg(message) {
    const rawQuote = fixMentions(message.content || "", message);
    const quote = removeCustomEmojiSyntax(rawQuote).trim() || " ";
    const calculation = chooseFontSize(quote);
    const maxLines = 13;
    const lines = calculation.lines.slice(0, maxLines);
    if (calculation.lines.length > maxLines) {
        lines[maxLines - 1] = `${lines[maxLines - 1].slice(0, -1)}…`;
    }

    const lineHeight = calculation.size * 1.25;
    const authorFontSize = Math.max(22, calculation.size * 0.6);
    const usernameFontSize = Math.max(18, calculation.size * 0.45);
    const contentHeight = lines.length * lineHeight + 60 + authorFontSize + 10 + usernameFontSize;
    const firstBaseline = (CANVAS.height - contentHeight) / 2 + calculation.size;
    const author = message.author || {};
    const displayName = author.global_name || author.username || "Unknown user";
    const username = `@${author.username || "unknown"}`;
    const font = attributeEscape(settings.quoteFont || "M PLUS Rounded 1c");
    const watermark = String(settings.watermark || "").slice(0, 32);
    const imageFilter = settings.grayscale ? "url(#grayscale)" : "none";
    const avatar = attributeEscape(avatarUrl(author));

    const quoteText = lines.map((line, index) => (
        `<text x="900" y="${(firstBaseline + index * lineHeight).toFixed(1)}" text-anchor="middle" ` +
        `font-family="${font}, sans-serif" font-size="${calculation.size}px" font-weight="300" fill="#fff">` +
        `${xmlEscape(line)}</text>`
    )).join("");

    const authorY = firstBaseline + lines.length * lineHeight + 60;
    const authorText = `<text x="900" y="${authorY.toFixed(1)}" text-anchor="middle" ` +
        `font-family="M PLUS Rounded 1c, sans-serif" font-size="${authorFontSize.toFixed(1)}px" ` +
        `font-style="italic" font-weight="300" fill="#fff">- ${xmlEscape(displayName)}</text>`;
    const usernameText = `<text x="900" y="${(authorY + 10 + usernameFontSize).toFixed(1)}" text-anchor="middle" ` +
        `font-family="M PLUS Rounded 1c, sans-serif" font-size="${usernameFontSize.toFixed(1)}px" ` +
        `font-weight="300" fill="#888">${xmlEscape(username)}</text>`;
    const watermarkText = settings.showWatermark && watermark
        ? `<text x="1180" y="580" text-anchor="end" font-family="M PLUS Rounded 1c, sans-serif" ` +
          `font-size="18px" font-weight="300" fill="#888">${xmlEscape(watermark)}</text>`
        : "";

    const svg = `<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" ` +
        `width="${CANVAS.width}" height="${CANVAS.height}" viewBox="0 0 ${CANVAS.width} ${CANVAS.height}">` +
        `<defs><filter id="grayscale"><feColorMatrix type="saturate" values="0"/></filter>` +
        `<linearGradient id="fade" x1="0" x2="1"><stop offset="0" stop-color="#000" stop-opacity="0"/>` +
        `<stop offset="1" stop-color="#000" stop-opacity="1"/></linearGradient></defs>` +
        `<rect width="1200" height="600" fill="#000"/>` +
        `<image x="0" y="0" width="600" height="600" preserveAspectRatio="xMidYMid slice" ` +
        `filter="${imageFilter}" href="${avatar}" xlink:href="${avatar}"/>` +
        `<rect x="200" y="0" width="400" height="600" fill="url(#fade)"/>` +
        quoteText + authorText + usernameText + watermarkText + `</svg>`;

    return {
        svg,
        filename: `${filenamePreview(rawQuote)} - ${filenamePreview(username.slice(1))}.svg`,
    };
}

async function uploadQuote(channelId, quote) {
    const attachmentResponse = await phoenix.discord.post(`/channels/${channelId}/attachments`, {
        files: [{
            id: "0",
            filename: quote.filename,
            file_size: utf8Length(quote.svg),
            is_clip: false,
        }],
    });

    if (!attachmentResponse.ok) {
        throw new Error(`Discord could not prepare the upload (${attachmentResponse.status})`);
    }

    const prepared = attachmentResponse.json();
    const attachment = prepared.attachments && prepared.attachments[0];
    if (!attachment || !attachment.upload_url || !attachment.upload_filename) {
        throw new Error("Discord returned no upload destination");
    }

    const uploadResponse = await phoenix.fetch(attachment.upload_url, {
        method: "PUT",
        headers: { "Content-Type": "image/svg+xml" },
        body: quote.svg,
        redirectHosts: [uploadHost(attachment.upload_url)],
    });
    if (!uploadResponse.ok) {
        throw new Error(`The quote upload failed (${uploadResponse.status})`);
    }

    const messageResponse = await phoenix.discord.post(`/channels/${channelId}/messages`, {
        attachments: [{
            id: "0",
            filename: quote.filename,
            uploaded_filename: attachment.upload_filename,
        }],
    });
    if (!messageResponse.ok) {
        throw new Error(`Discord could not send the quote (${messageResponse.status})`);
    }
}

let openPage = null;

async function showQuotePage(ctx) {
    const message = ctx.message;
    if (!message || !message.content) {
        phoenix.ui.toast("Qouter could not read that message");
        return;
    }

    const quote = createQuoteSvg(message);
    const closePage = () => {
        if (openPage) {
            openPage.close();
            openPage = null;
        }
    };

    openPage = phoenix.ui.openPage({
        title: "Qouter",
        sections: [
            {
                type: "text",
                title: "Quote ready",
                text: `From ${message.author.global_name || message.author.username}\n\n${message.content}`,
            },
            {
                type: "buttons",
                title: "Actions",
                buttons: [
                    {
                        label: "Send to channel",
                        primary: true,
                        onPress: async () => {
                            try {
                                await uploadQuote(ctx.channelId || message.channel_id, quote);
                                phoenix.ui.toast("Quote sent");
                                closePage();
                            } catch (error) {
                                phoenix.log.error("Qouter upload failed", error);
                                phoenix.ui.toast(`Could not send quote: ${error.message || error}`);
                            }
                        },
                    },
                    {
                        label: "Copy SVG",
                        onPress: () => {
                            phoenix.ui.copy(quote.svg);
                            phoenix.ui.toast("Quote SVG copied");
                        },
                    },
                ],
            },
            {
                type: "notice",
                title: "SVG output",
                text: "Qouter uses a sharp, device-independent SVG because Sunbird JavaScript plugins do not have browser Canvas access.",
            },
        ],
    });
}

const removeMessageAction = phoenix.ui.addMessageAction({
    label: "Quote",
    priority: 10,
    visible: ctx => Boolean(ctx.message && ctx.message.content),
    onPress: ctx => showQuotePage(ctx),
});

phoenix.onUnload(() => {
    removeMessageAction();
    if (openPage) openPage.close();
    openPage = null;
});
