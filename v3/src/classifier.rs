use crate::models::AppTag;
use std::net::IpAddr;

struct AppRule {
    name: &'static str,
    category: &'static str,
    color: [u8; 3],
    suffixes: &'static [&'static str],
}

const APP_RULES: &[AppRule] = &[
    AppRule {
        name: "YouTube",
        category: "Streaming Video",
        color: [239, 68, 68],
        suffixes: &["youtube.com", "googlevideo.com", "ytimg.com", "youtu.be"],
    },
    AppRule {
        name: "Instagram",
        category: "Social Media",
        color: [225, 48, 108],
        suffixes: &["instagram.com", "cdninstagram.com"],
    },
    AppRule {
        name: "TikTok",
        category: "Social Video",
        color: [6, 182, 212],
        suffixes: &["tiktok.com", "tiktokcdn.com", "byteoversea.com", "ibytedtos.com"],
    },
    AppRule {
        name: "WhatsApp",
        category: "Messaging",
        color: [34, 197, 94],
        suffixes: &["whatsapp.com", "whatsapp.net", "wa.me"],
    },
    AppRule {
        name: "Discord",
        category: "Chat & Voice",
        color: [88, 101, 242],
        suffixes: &["discord.gg", "discord.com", "discordapp.com", "discordapp.net"],
    },
    AppRule {
        name: "Spotify",
        category: "Audio Streaming",
        color: [29, 185, 84],
        suffixes: &["spotify.com", "scdn.co", "spotifycdn.com"],
    },
    AppRule {
        name: "Netflix",
        category: "Streaming Video",
        color: [229, 9, 20],
        suffixes: &["netflix.com", "nflxvideo.net", "nflxext.com", "nflximg.net"],
    },
    AppRule {
        name: "Telegram",
        category: "Messaging",
        color: [34, 158, 217],
        suffixes: &["telegram.org", "t.me", "telesco.pe"],
    },
    AppRule {
        name: "Twitter / X",
        category: "Social Media",
        color: [29, 161, 242],
        suffixes: &["twitter.com", "x.com", "twimg.com"],
    },
    AppRule {
        name: "Facebook",
        category: "Social Media",
        color: [24, 119, 242],
        suffixes: &["facebook.com", "fbcdn.net", "meta.com"],
    },
    AppRule {
        name: "GitHub",
        category: "Developer",
        color: [137, 87, 229],
        suffixes: &["github.com", "githubusercontent.com", "githubassets.com"],
    },
    AppRule {
        name: "OpenAI / ChatGPT",
        category: "AI & Productivity",
        color: [16, 163, 127],
        suffixes: &["openai.com", "chatgpt.com", "oaistatic.com"],
    },
    AppRule {
        name: "Apple Services",
        category: "Cloud & OS",
        color: [148, 163, 184],
        suffixes: &["apple.com", "icloud.com", "aaplimg.com", "mzstatic.com"],
    },
    AppRule {
        name: "Google Services",
        category: "Cloud & Search",
        color: [66, 133, 244],
        suffixes: &["google.com", "gstatic.com", "googleapis.com", "googleusercontent.com", "1e100.net"],
    },
    AppRule {
        name: "Microsoft",
        category: "Cloud & OS",
        color: [0, 164, 239],
        suffixes: &["microsoft.com", "live.com", "windowsupdate.com", "office.com", "msftconnecttest.com"],
    },
    AppRule {
        name: "Amazon / AWS",
        category: "Cloud & Shopping",
        color: [245, 158, 11],
        suffixes: &["amazon.com", "amazonaws.com", "cloudfront.net"],
    },
    AppRule {
        name: "Cloudflare",
        category: "CDN & Security",
        color: [243, 128, 32],
        suffixes: &["cloudflare.com", "cloudflare-dns.com"],
    },
    AppRule {
        name: "Reddit",
        category: "Social Media",
        color: [255, 69, 0],
        suffixes: &["reddit.com", "redd.it", "redditstatic.com", "redditmedia.com"],
    },
    AppRule {
        name: "Twitch",
        category: "Streaming Video",
        color: [145, 70, 255],
        suffixes: &["twitch.tv", "ttvnw.net", "jtvnw.net"],
    },
    AppRule {
        name: "Steam",
        category: "Gaming",
        color: [59, 130, 246],
        suffixes: &["steampowered.com", "steamstatic.com", "steamcommunity.com", "steamcontent.com"],
    },
];

pub fn classify_app(domain: &str) -> AppTag {
    let clean = domain.trim().trim_end_matches('.').to_ascii_lowercase();
    if clean.is_empty() || clean == "unknown" || clean.parse::<IpAddr>().is_ok() {
        return AppTag {
            name: "Direct IP Traffic".to_string(),
            category: "Network Traffic".to_string(),
            color: [100, 116, 139],
        };
    }

    for rule in APP_RULES {
        for suffix in rule.suffixes {
            if clean == *suffix || clean.ends_with(&format!(".{}", suffix)) {
                return AppTag {
                    name: rule.name.to_string(),
                    category: rule.category.to_string(),
                    color: rule.color,
                };
            }
        }
    }

    let parts: Vec<&str> = clean.split('.').filter(|s| !s.is_empty()).collect();
    let label = if parts.len() >= 2 {
        parts[parts.len() - 2]
    } else {
        clean.as_str()
    };

    let mut chars = label.chars();
    let title = match chars.next() {
        Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
        None => "Web Service".to_string(),
    };

    AppTag {
        name: title,
        category: "Web Service".to_string(),
        color: [59, 130, 246],
    }
}

pub fn lookup_vendor(mac: &str) -> String {
    let clean = mac.to_ascii_lowercase();
    if clean.len() < 8 {
        return "Unknown Vendor".to_string();
    }
    let prefix = &clean[..8];
    match prefix {
        "3c:06:30" | "f4:f5:d8" | "a4:83:e7" | "ac:bc:32" | "28:cf:da" | "f0:18:98" => "Apple, Inc.".to_string(),
        "50:8a:06" | "cc:07:ab" | "84:25:db" | "bc:44:86" | "a8:7c:01" => "Samsung Electronics".to_string(),
        "1c:ce:51" | "3c:58:c2" | "a4:34:d9" | "00:1b:21" | "8c:c6:81" => "Intel Corporate".to_string(),
        "00:15:5d" | "28:18:78" => "Microsoft Corporation".to_string(),
        "dc:a6:32" | "b8:27:eb" | "e4:5f:01" => "Raspberry Pi".to_string(),
        "f8:ff:c2" | "44:07:0b" | "3c:28:6d" => "Google, Inc.".to_string(),
        "00:0c:29" | "00:50:56" => "VMware, Inc.".to_string(),
        "60:a4:4c" | "18:31:bf" => "ASUSTek Computer".to_string(),
        "b0:be:76" | "50:c7:bf" | "c0:25:e9" => "TP-Link".to_string(),
        "64:cc:2e" | "78:11:dc" | "28:6c:07" => "Xiaomi".to_string(),
        "9c:2e:a1" | "c0:ee:fb" => "OnePlus".to_string(),
        _ => {
            if let Ok(first_byte) = u8::from_str_radix(&clean[..2], 16) {
                if (first_byte & 0x02) != 0 {
                    return "Randomized MAC (Private)".to_string();
                }
            }
            "Unknown Vendor".to_string()
        }
    }
}
