/**
 * app-classifier.js — NetVision V2
 * Identifies high-level applications and services from domains, SNIs, and IP signatures.
 * Groups thousands of fragmented CDN hostnames into recognizable apps.
 */

const APP_RULES = [
  // Social & Media
  {
    name: "Instagram",
    category: "Social Media",
    icon: "📸",
    color: "#E1306C",
    match: [/instagram\.com$/i, /cdninstagram\.com$/i]
  },
  {
    name: "YouTube",
    category: "Streaming Video",
    icon: "▶️",
    color: "#FF0000",
    match: [/youtube\.com$/i, /googlevideo\.com$/i, /ytimg\.com$/i, /youtu\.be$/i]
  },
  {
    name: "TikTok",
    category: "Social Video",
    icon: "🎵",
    color: "#00f2fe",
    match: [/tiktok\.com$/i, /tiktokcdn\.com$/i, /byteoversea\.com$/i, /ibytedtos\.com$/i]
  },
  {
    name: "WhatsApp",
    category: "Messaging",
    icon: "💬",
    color: "#25D366",
    match: [/whatsapp\.com$/i, /whatsapp\.net$/i, /wa\.me$/i]
  },
  {
    name: "Discord",
    category: "Chat & Voice",
    icon: "🎮",
    color: "#5865F2",
    match: [/discord\.gg$/i, /discord\.com$/i, /discordapp\.com$/i, /discordapp\.net$/i]
  },
  {
    name: "Spotify",
    category: "Audio Streaming",
    icon: "🎧",
    color: "#1DB954",
    match: [/spotify\.com$/i, /scdn\.co$/i, /spotifycdn\.com$/i]
  },
  {
    name: "Netflix",
    category: "Streaming Video",
    icon: "🍿",
    color: "#E50914",
    match: [/netflix\.com$/i, /nflxvideo\.net$/i, /nflxext\.com$/i, /nflximg\.net$/i]
  },
  {
    name: "Telegram",
    category: "Messaging",
    icon: "✈️",
    color: "#229ED9",
    match: [/telegram\.org$/i, /t\.me$/i, /telesco\.pe$/i]
  },
  {
    name: "Twitter / X",
    category: "Social Media",
    icon: "🐦",
    color: "#1DA1F2",
    match: [/twitter\.com$/i, /x\.com$/i, /twimg\.com$/i]
  },
  {
    name: "Facebook",
    category: "Social Media",
    icon: "👥",
    color: "#1877F2",
    match: [/facebook\.com$/i, /fbcdn\.net$/i, /meta\.com$/i]
  },

  // Developer & Productivity
  {
    name: "GitHub",
    category: "Developer",
    icon: "🐙",
    color: "#8957e5",
    match: [/github\.com$/i, /githubusercontent\.com$/i, /githubassets\.com$/i]
  },
  {
    name: "ChatGPT / OpenAI",
    category: "AI & Productivity",
    icon: "🤖",
    color: "#10a37f",
    match: [/openai\.com$/i, /chatgpt\.com$/i, /oaistatic\.com$/i]
  },

  // Big Tech Platforms & CDNs
  {
    name: "Apple Services",
    category: "Cloud & OS",
    icon: "🍎",
    color: "#999999",
    match: [/apple\.com$/i, /icloud\.com$/i, /aaplimg\.com$/i, /mzstatic\.com$/i, /apple-dns\.net$/i]
  },
  {
    name: "Google Services",
    category: "Cloud & Search",
    icon: "🔍",
    color: "#4285F4",
    match: [/google\.com$/i, /gstatic\.com$/i, /googleapis\.com$/i, /googleusercontent\.com$/i, /1e100\.net$/i]
  },
  {
    name: "Microsoft / Windows",
    category: "Cloud & OS",
    icon: "🪟",
    color: "#00A4EF",
    match: [/microsoft\.com$/i, /live\.com$/i, /windowsupdate\.com$/i, /office\.com$/i, /msftconnecttest\.com$/i]
  },
  {
    name: "Amazon / AWS",
    category: "Cloud & Shopping",
    icon: "📦",
    color: "#FF9900",
    match: [/amazon\.com$/i, /amazonaws\.com$/i, /cloudfront\.net$/i]
  },
  {
    name: "Cloudflare",
    category: "CDN & Security",
    icon: "☁️",
    color: "#F38020",
    match: [/cloudflare\.com$/i, /cloudflare-dns\.com$/i, /1\.1\.1\.1$/i]
  },
  {
    name: "Reddit",
    category: "Social Media",
    icon: "👽",
    color: "#FF4500",
    match: [/reddit\.com$/i, /redd\.it$/i, /redditstatic\.com$/i, /redditmedia\.com$/i]
  },
  {
    name: "Twitch",
    category: "Streaming Video",
    icon: "🟣",
    color: "#9146FF",
    match: [/twitch\.tv$/i, /ttvnw\.net$/i, /jtvnw\.net$/i]
  },
  {
    name: "Steam",
    category: "Gaming",
    icon: "🕹️",
    color: "#1b2838",
    match: [/steampowered\.com$/i, /steamstatic\.com$/i, /steamcommunity\.com$/i, /steamcontent\.com$/i]
  },
  {
    name: "Zoom",
    category: "Video Conferencing",
    icon: "📹",
    color: "#2D8CFF",
    match: [/zoom\.us$/i, /zoom\.com$/i]
  },
  {
    name: "Slack",
    category: "Messaging",
    icon: "💼",
    color: "#4A154B",
    match: [/slack\.com$/i, /slack-edge\.com$/i]
  },
  {
    name: "LinkedIn",
    category: "Social Media",
    icon: "🔗",
    color: "#0A66C2",
    match: [/linkedin\.com$/i, /licdn\.com$/i]
  },
  {
    name: "Snapchat",
    category: "Social Media",
    icon: "👻",
    color: "#FFFC00",
    match: [/snapchat\.com$/i, /sc-cdn\.net$/i, /snap\.com$/i]
  }
];

const IPV4_REGEX = /^\d{1,3}(?:\.\d{1,3}){3}$/;
const IPV6_REGEX = /^[0-9a-f:]+$/i;

function isIpLiteral(value) {
  if (!value) return false;
  return IPV4_REGEX.test(value) || (value.includes(":") && IPV6_REGEX.test(value));
}

/**
 * Classifies a domain or SNI into an app
 */
function classifyApp(domain, remoteIp) {
  if (!domain || domain === "Unknown" || isIpLiteral(domain)) {
    return {
      name: "Direct IP Traffic",
      category: "Network Traffic",
      icon: "🌐",
      color: "#64748b"
    };
  }

  const cleanDomain = domain.toLowerCase().trim().replace(/\.$/, "");

  for (const rule of APP_RULES) {
    for (const pattern of rule.match) {
      if (pattern.test(cleanDomain)) {
        return {
          name: rule.name,
          category: rule.category,
          icon: rule.icon,
          color: rule.color
        };
      }
    }
  }

  // Fallback: extract root domain name (e.g. example.com, twitch.tv)
  const parts = cleanDomain.split(".").filter(Boolean);
  let label = cleanDomain;
  if (parts.length >= 2) {
    // Handle common two-part TLDs like co.uk, com.au
    const lastTwo = parts.slice(-2).join(".");
    if (parts.length >= 3 && /^(co|com|org|net|gov|edu)\.[a-z]{2}$/i.test(lastTwo)) {
      label = parts[parts.length - 3];
    } else {
      label = parts[parts.length - 2];
    }
  }

  const appTitle = label ? label.charAt(0).toUpperCase() + label.slice(1) : "Web Service";

  return {
    name: appTitle,
    category: "Web Service",
    icon: "🌐",
    color: "#3b82f6"
  };
}

module.exports = {
  classifyApp,
  APP_RULES
};
