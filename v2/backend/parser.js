/**
 * parser.js — NetVision V2
 * Converts raw tshark EK-format (NDJSON) lines into structured NetVision events.
 * Supports single-underscore (-e fields), dotted, and double-prefixed EK keys.
 */

const os = require("os");
const dnsCache = require("./dns-cache");
const { classifyApp } = require("./app-classifier");
const { isClientIp } = require("./os-adapter");

let currentSubnet = "192.168.137.";
let networkMode = "local"; // "hotspot" | "local"
let localIp = null;
let gatewayIp = null;
let routerIps = new Set();
let localAllIps = new Set();
let onHostDiscovered = null;

function refreshLocalAddresses() {
  const set = new Set();
  const ifaces = os.networkInterfaces();
  for (const addrs of Object.values(ifaces)) {
    for (const a of addrs) {
      if (!a.internal && a.address) {
        set.add(a.address.toLowerCase());
      }
    }
  }
  localAllIps = set;
}
refreshLocalAddresses();

const parseStats = {
  parsedCount: 0,
  skippedCount: 0,
  errorCount: 0,
  lastError: null
};

function setSubnet(subnet) {
  if (subnet) currentSubnet = subnet;
}

function setNetworkContext(ctx = {}) {
  if (ctx.subnet) currentSubnet = ctx.subnet;
  if (ctx.networkMode) networkMode = ctx.networkMode;
  if (ctx.localIp !== undefined) localIp = ctx.localIp;
  if (ctx.gatewayIp !== undefined) gatewayIp = ctx.gatewayIp;
  if (ctx.routerIps) routerIps = new Set(ctx.routerIps);
  refreshLocalAddresses();
}

function setHostDiscoveredCallback(cb) {
  onHostDiscovered = cb;
}

function getParserStats() {
  return { ...parseStats };
}

const IP_PROTO = {
  "1": "ICMP",
  "6": "TCP",
  "17": "UDP",
  "41": "IPv6",
  "58": "ICMPv6"
};

const TLS_TYPE = {
  "20": "ChangeCipherSpec",
  "21": "Alert",
  "22": "Handshake",
  "23": "AppData",
  "24": "Heartbeat"
};

const TLS_VERSION = {
  "0x0301": "TLSv1.0",
  "0x0302": "TLSv1.1",
  "0x0303": "TLSv1.2",
  "0x0304": "TLSv1.3",
  "769": "TLSv1.0",
  "770": "TLSv1.1",
  "771": "TLSv1.2",
  "772": "TLSv1.3"
};

function firstVal(val) {
  if (val === undefined || val === null) return null;
  if (Array.isArray(val)) return val[0] ?? null;
  return val;
}

function allVals(val) {
  if (!val) return [];
  if (Array.isArray(val)) return val;
  return [val];
}

/**
 * Resolves a Wireshark field name across all tshark -T ek key conventions:
 *  - "ip.src" -> layers["ip_src"] (tshark -T ek -e field)
 *  - "ip.src" -> layers["ip.src"] (dotted)
 *  - "ip.src" -> layers["ip_ip_src"] (full EK without -e)
 */
function lookupRaw(layers, dotName) {
  const single = dotName.replace(/\./g, "_");
  if (layers[single] !== undefined) return layers[single];
  if (layers[dotName] !== undefined) return layers[dotName];
  const prefix = dotName.split(".")[0];
  const doubled = `${prefix}_${single}`;
  if (layers[doubled] !== undefined) return layers[doubled];
  return undefined;
}

function getField(layers, dotName) {
  return firstVal(lookupRaw(layers, dotName));
}

function getFieldAll(layers, dotName) {
  return allVals(lookupRaw(layers, dotName));
}

/**
 * Parses a raw tshark EK line (NDJSON)
 */
function parsePacket(raw) {
  if (!raw) return null;

  let obj = raw;
  if (typeof raw === "string") {
    try {
      obj = JSON.parse(raw);
    } catch (err) {
      parseStats.errorCount += 1;
      parseStats.lastError = `JSON parse error: ${err.message}`;
      return null;
    }
  }

  // Skip EK index header lines like {"index":{"_index":"packets-..."}}
  if (obj.index && !obj.layers) {
    return null;
  }

  const layers = obj.layers || (obj._source && obj._source.layers) || null;
  if (!layers) {
    parseStats.skippedCount += 1;
    return null;
  }

  // Frame metadata
  const frameTime = getField(layers, "frame.time_epoch");
  const timestamp = frameTime
    ? Math.round(parseFloat(frameTime) * 1000)
    : obj.timestamp
    ? parseInt(obj.timestamp, 10)
    : Date.now();
  const length = parseInt(getField(layers, "frame.len") || "0", 10);

  // IP Layer (IPv4 or IPv6)
  let srcIp = getField(layers, "ip.src");
  let dstIp = getField(layers, "ip.dst");

  if (!srcIp) {
    srcIp = getField(layers, "ipv6.src");
    dstIp = getField(layers, "ipv6.dst");
  }

  if (!srcIp || !dstIp) {
    parseStats.skippedCount += 1;
    return null;
  }

  // Transport Layer
  const tcpSrcPort = getField(layers, "tcp.srcport");
  const tcpDstPort = getField(layers, "tcp.dstport");
  const udpSrcPort = getField(layers, "udp.srcport");
  const udpDstPort = getField(layers, "udp.dstport");

  const srcPort = tcpSrcPort ? parseInt(tcpSrcPort, 10) : udpSrcPort ? parseInt(udpSrcPort, 10) : null;
  const dstPort = tcpDstPort ? parseInt(tcpDstPort, 10) : udpDstPort ? parseInt(udpDstPort, 10) : null;

  const ipProtoNum = getField(layers, "ip.proto");
  const transportProto = tcpSrcPort ? "TCP" : udpSrcPort ? "UDP" : IP_PROTO[ipProtoNum] || "OTHER";

  // Protocol & application layer identification
  let protocol = transportProto;
  let domain = null;
  let info = "";

  // 1. DNS
  const dnsFlags = getField(layers, "dns.flags");
  const dnsQry = getField(layers, "dns.qry.name");
  const dnsResp = getField(layers, "dns.resp.name");
  const hasDns = !!(dnsFlags || dnsQry || dnsResp || layers["dns"]);

  if (hasDns) {
    protocol = "DNS";
    const query = dnsQry || dnsResp;

    // Cache DNS responses mapping IP -> domain
    const dnsIps = [
      ...getFieldAll(layers, "dns.a"),
      ...getFieldAll(layers, "dns.aaaa")
    ];

    if (query && dnsIps.length > 0) {
      for (const ip of dnsIps) {
        if (ip) dnsCache.set(ip, query);
      }
    }

    // Check mDNS host discovery (e.g. "my-iphone.local")
    if (query && query.endsWith(".local") && onHostDiscovered && srcIp.startsWith(currentSubnet)) {
      const cleanHost = query.replace(/\.local$/, "");
      onHostDiscovered(srcIp, cleanHost, "mDNS");
    }

    domain = query;
    info = query ? `Query: ${query}` : "DNS packet";
  }

  // 2. TLS / HTTPS
  const tlsSni = getField(layers, "tls.handshake.extensions_server_name");
  const tlsContentType = getField(layers, "tls.record.content_type");
  const tlsVersion = getField(layers, "tls.record.version");
  const hasTls = !!(tlsSni || tlsContentType || tlsVersion || layers["tls"] || layers["ssl"]);

  if ((hasTls || (transportProto === "TCP" && (dstPort === 443 || srcPort === 443))) && !hasDns) {
    protocol = "TLS";
    if (tlsSni) {
      domain = tlsSni;
      info = `SNI: ${tlsSni}`;
    } else {
      const typeName = TLS_TYPE[tlsContentType] || "AppData";
      const verName = TLS_VERSION[tlsVersion] || "TLS";
      info = `${verName} ${typeName}`;
    }
  }

  // 3. QUIC / HTTP3 (QUIC uses tls.handshake.extensions_server_name in Wireshark 4.x)
  const quicVer = getField(layers, "quic.version");
  const hasQuic = !!(quicVer || layers["quic"] || (transportProto === "UDP" && (dstPort === 443 || srcPort === 443)));
  if (hasQuic && !hasDns) {
    protocol = "QUIC";
    if (tlsSni) {
      domain = tlsSni;
      info = `QUIC SNI: ${tlsSni}`;
    } else {
      info = quicVer ? `QUIC (${quicVer}) Encrypted Stream` : "QUIC Encrypted Handshake/Stream";
    }
  }

  // 4. HTTP / HTTP2
  const httpHost = getField(layers, "http.host");
  const httpUri = getField(layers, "http.request.uri");
  const httpMethod = getField(layers, "http.request.method");

  if (httpHost || httpMethod || layers["http"]) {
    protocol = "HTTP";
    domain = httpHost || domain;
    info = `${httpMethod || "GET"} ${httpUri || "/"}`;
  } else if (layers["http2"]) {
    protocol = "HTTP2";
    info = "HTTP/2 Multiplexed Stream";
  }

  // 5. DHCP (Host discovery hook)
  const dhcpHost = getField(layers, "dhcp.option.hostname") || getField(layers, "bootp.option.hostname");
  if (dstPort === 67 || dstPort === 68 || srcPort === 67 || srcPort === 68 || dhcpHost) {
    protocol = "DHCP";
    info = dhcpHost ? `DHCP Host: ${dhcpHost}` : "DHCP Configuration";
    if (dhcpHost && onHostDiscovered && srcIp) {
      onHostDiscovered(srcIp, dhcpHost, "DHCP");
    }
  }

  // Direction & client attribution
  let direction = "other";
  let clientIp = null;
  let remoteIp = null;

  const srcLower = srcIp.toLowerCase();
  const dstLower = dstIp.toLowerCase();

  if (networkMode === "local") {
    // Hotspot is OFF -> monitoring this machine itself ("This Device")
    const srcIsSelf = srcIp === localIp || localAllIps.has(srcLower);
    const dstIsSelf = dstIp === localIp || localAllIps.has(dstLower);

    if (srcIsSelf && !dstIsSelf) {
      direction = "upload";
      clientIp = localIp || srcIp;
      remoteIp = dstIp;
    } else if (dstIsSelf && !srcIsSelf) {
      direction = "download";
      clientIp = localIp || dstIp;
      remoteIp = srcIp;
    } else {
      direction = "other";
      clientIp = localIp || null;
      remoteIp = dstIp;
    }
  } else {
    // Hotspot is ON -> attribute packets strictly to connected hotspot clients
    const filterOpts = { localIps: localAllIps, routerIps, gatewayIp };
    const srcIsClient = isClientIp(srcIp, currentSubnet, filterOpts);
    const dstIsClient = isClientIp(dstIp, currentSubnet, filterOpts);

    if (srcIsClient) {
      direction = "upload";
      clientIp = srcIp;
      remoteIp = dstIp;
    } else if (dstIsClient) {
      direction = "download";
      clientIp = dstIp;
      remoteIp = srcIp;
    } else {
      direction = srcIp === gatewayIp ? "download" : "upload";
      remoteIp = dstIp;
    }
  }

  // Resolve domain fallback from DNS cache
  if (!domain && remoteIp) {
    domain = dnsCache.get(remoteIp) || null;
  }
  if (!domain) {
    domain = remoteIp || "Unknown";
  }

  if (!info) {
    info = `${protocol} ${srcPort || ""} → ${dstPort || ""}`.trim();
  }

  // High-Level App Classification (Instagram, YouTube, etc.)
  const app = classifyApp(domain, remoteIp);
  parseStats.parsedCount += 1;

  return {
    id: `${timestamp}-${Math.random().toString(36).slice(2, 9)}`,
    timestamp,
    length,
    srcIp,
    dstIp,
    srcPort,
    dstPort,
    protocol,
    domain,
    app,
    info,
    direction,
    clientIp
  };
}

module.exports = {
  parsePacket,
  setSubnet,
  setNetworkContext,
  setHostDiscoveredCallback,
  getParserStats
};
