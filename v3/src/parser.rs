use crate::classifier::classify_app;
use crate::dns_cache::DnsCache;
use crate::models::{NetworkConfig, NetworkMode, PacketEvent};
use chrono::Utc;
use std::collections::HashSet;
use std::net::{Ipv4Addr, Ipv6Addr};

pub struct ParsedMeta {
    pub event: PacketEvent,
    pub discovered_host: Option<(String, String)>, // (ip, hostname)
}

/// Parses a raw Layer-2 Ethernet frame (Linux AF_PACKET)
#[cfg_attr(windows, allow(dead_code))]
pub fn parse_ethernet_frame(
    frame: &[u8],
    id: u64,
    config: &NetworkConfig,
    local_ips: &HashSet<String>,
    dns_cache: &mut DnsCache,
) -> Option<ParsedMeta> {
    if frame.len() < 14 {
        return None;
    }
    let mut ethertype = u16::from_be_bytes([frame[12], frame[13]]);
    let mut offset = 14usize;

    // Handle 802.1Q VLAN tag
    if ethertype == 0x8100 && frame.len() >= 18 {
        ethertype = u16::from_be_bytes([frame[16], frame[17]]);
        offset = 18;
    }

    match ethertype {
        0x0800 | 0x86DD => parse_ip_packet(&frame[offset..], frame.len(), id, config, local_ips, dns_cache),
        _ => None,
    }
}

/// Parses a raw Layer-3 IPv4 or IPv6 packet (Windows SIO_RCVALL or stripped Ethernet payload)
pub fn parse_ip_packet(
    ip_bytes: &[u8],
    total_len: usize,
    id: u64,
    config: &NetworkConfig,
    local_ips: &HashSet<String>,
    dns_cache: &mut DnsCache,
) -> Option<ParsedMeta> {
    if ip_bytes.is_empty() {
        return None;
    }

    let version = ip_bytes[0] >> 4;
    let (src_ip, dst_ip, proto_num, payload) = match version {
        4 => {
            if ip_bytes.len() < 20 {
                return None;
            }
            let ihl = ((ip_bytes[0] & 0x0f) as usize) * 4;
            if ihl < 20 || ip_bytes.len() < ihl {
                return None;
            }
            let proto = ip_bytes[9];
            let src = Ipv4Addr::new(ip_bytes[12], ip_bytes[13], ip_bytes[14], ip_bytes[15]).to_string();
            let dst = Ipv4Addr::new(ip_bytes[16], ip_bytes[17], ip_bytes[18], ip_bytes[19]).to_string();
            (src, dst, proto, &ip_bytes[ihl..])
        }
        6 => {
            if ip_bytes.len() < 40 {
                return None;
            }
            let next_hdr = ip_bytes[6];
            let mut s = [0u8; 16];
            let mut d = [0u8; 16];
            s.copy_from_slice(&ip_bytes[8..24]);
            d.copy_from_slice(&ip_bytes[24..40]);
            let src = Ipv6Addr::from(s).to_string();
            let dst = Ipv6Addr::from(d).to_string();
            (src, dst, next_hdr, &ip_bytes[40..])
        }
        _ => return None,
    };

    // Transport layer
    let (transport_proto, src_port, dst_port, app_payload): (&str, Option<u16>, Option<u16>, &[u8]) =
        match proto_num {
            6 if payload.len() >= 20 => {
                let sp = u16::from_be_bytes([payload[0], payload[1]]);
                let dp = u16::from_be_bytes([payload[2], payload[3]]);
                let data_offset = ((payload[12] >> 4) as usize) * 4;
                let app = if data_offset >= 20 && payload.len() >= data_offset {
                    &payload[data_offset..]
                } else {
                    &[]
                };
                ("TCP", Some(sp), Some(dp), app)
            }
            17 if payload.len() >= 8 => {
                let sp = u16::from_be_bytes([payload[0], payload[1]]);
                let dp = u16::from_be_bytes([payload[2], payload[3]]);
                ("UDP", Some(sp), Some(dp), &payload[8..])
            }
            1 => ("ICMP", None, None, payload),
            58 => ("ICMPv6", None, None, payload),
            _ => ("OTHER", None, None, &[]),
        };

    let mut protocol = transport_proto.to_string();
    let mut domain: Option<String> = None;
    let mut info = String::new();
    let mut discovered_host: Option<(String, String)> = None;

    // 1. DNS (UDP/TCP port 53 or mDNS 5353)
    let is_dns_port = matches!(src_port, Some(53) | Some(5353)) || matches!(dst_port, Some(53) | Some(5353));
    if is_dns_port && !app_payload.is_empty() {
        let dns_slice = if transport_proto == "TCP" && app_payload.len() > 2 {
            &app_payload[2..]
        } else {
            app_payload
        };
        if let Some((qname, resolved_ips)) = parse_dns(dns_slice) {
            protocol = "DNS".to_string();
            for ip in &resolved_ips {
                dns_cache.insert(ip.clone(), qname.clone());
            }
            if qname.ends_with(".local") && src_ip.starts_with(&config.subnet) {
                let clean = qname.trim_end_matches(".local").to_string();
                if !clean.is_empty() {
                    discovered_host = Some((src_ip.clone(), clean));
                }
            }
            info = if resolved_ips.is_empty() {
                format!("Query: {}", qname)
            } else {
                format!("Resp: {} -> {}", qname, resolved_ips[0])
            };
            domain = Some(qname);
        }
    }

    // 2. DHCP (UDP 67/68)
    if protocol != "DNS" && (matches!(src_port, Some(67) | Some(68)) || matches!(dst_port, Some(67) | Some(68))) {
        protocol = "DHCP".to_string();
        if let Some(host) = parse_dhcp_hostname(app_payload) {
            info = format!("DHCP Host: {}", host);
            discovered_host = Some((src_ip.clone(), host));
        } else {
            info = "DHCP Configuration".to_string();
        }
    }

    // 3. TLS / HTTPS (TCP 443 or TLS ClientHello record)
    if protocol == "TCP" {
        if let Some(sni) = parse_tls_sni(app_payload) {
            protocol = "TLS".to_string();
            info = format!("SNI: {}", sni);
            domain = Some(sni);
        } else if matches!(src_port, Some(443)) || matches!(dst_port, Some(443)) {
            protocol = "TLS".to_string();
            info = describe_tls_record(app_payload);
        } else if let Some((method, path, host)) = parse_http_request(app_payload) {
            protocol = "HTTP".to_string();
            info = format!("{} {}", method, path);
            if let Some(h) = host {
                domain = Some(h);
            }
        }
    }

    // 4. QUIC (UDP 443)
    if protocol == "UDP" && (matches!(src_port, Some(443)) || matches!(dst_port, Some(443))) {
        protocol = "QUIC".to_string();
        info = "QUIC Encrypted Stream".to_string();
    }

    // Direction & client attribution
    let (direction, client_ip, remote_ip) = resolve_direction(&src_ip, &dst_ip, config, local_ips);

    if domain.is_none() {
        if let Some(ref rem) = remote_ip {
            // 1) names learned from sniffed DNS answers, 2) background reverse-DNS (PTR) fallback
            domain = dns_cache.get(rem).or_else(|| crate::resolver::lookup(rem));
        }
    }

    let final_domain = domain.unwrap_or_else(|| remote_ip.clone().unwrap_or_else(|| dst_ip.clone()));
    if info.is_empty() {
        info = match (src_port, dst_port) {
            (Some(s), Some(d)) => format!("{} {} -> {}", protocol, s, d),
            _ => protocol.clone(),
        };
    }

    let app = classify_app(&final_domain);

    Some(ParsedMeta {
        event: PacketEvent {
            id,
            timestamp_ms: Utc::now().timestamp_millis(),
            length: total_len,
            src_ip,
            dst_ip,
            src_port,
            dst_port,
            protocol,
            domain: final_domain,
            app,
            info,
            direction,
            client_ip,
        },
        discovered_host,
    })
}

fn resolve_direction(
    src_ip: &str,
    dst_ip: &str,
    config: &NetworkConfig,
    local_ips: &HashSet<String>,
) -> (String, Option<String>, Option<String>) {
    let src_lower = src_ip.to_ascii_lowercase();
    let dst_lower = dst_ip.to_ascii_lowercase();

    if config.network_mode == NetworkMode::Local {
        let src_self = src_ip == config.local_ip || local_ips.contains(&src_lower);
        let dst_self = dst_ip == config.local_ip || local_ips.contains(&dst_lower);
        if src_self && !dst_self {
            ("upload".to_string(), Some(config.local_ip.clone()), Some(dst_ip.to_string()))
        } else if dst_self && !src_self {
            ("download".to_string(), Some(config.local_ip.clone()), Some(src_ip.to_string()))
        } else {
            ("other".to_string(), Some(config.local_ip.clone()), Some(dst_ip.to_string()))
        }
    } else {
        let is_client = |ip: &str| -> bool {
            if !ip.starts_with(&config.subnet) {
                return false;
            }
            if ip == config.gateway_ip || ip == config.local_ip || local_ips.contains(&ip.to_ascii_lowercase()) {
                return false;
            }
            if config.router_ips.iter().any(|r| r == ip) {
                return false;
            }
            if let Some(last) = ip.rsplit('.').next() {
                if last == "0" || last == "255" {
                    return false;
                }
            }
            true
        };

        if is_client(src_ip) {
            ("upload".to_string(), Some(src_ip.to_string()), Some(dst_ip.to_string()))
        } else if is_client(dst_ip) {
            ("download".to_string(), Some(dst_ip.to_string()), Some(src_ip.to_string()))
        } else {
            let dir = if src_ip == config.gateway_ip { "download" } else { "upload" };
            (dir.to_string(), None, Some(dst_ip.to_string()))
        }
    }
}

fn describe_tls_record(data: &[u8]) -> String {
    if data.len() >= 3 {
        let content_type = match data[0] {
            20 => "ChangeCipherSpec",
            21 => "Alert",
            22 => "Handshake",
            23 => "AppData",
            _ => "TLS Record",
        };
        let ver = match (data[1], data[2]) {
            (3, 1) => "TLSv1.0",
            (3, 2) => "TLSv1.1",
            (3, 3) => "TLSv1.2",
            (3, 4) => "TLSv1.3",
            _ => "TLS",
        };
        return format!("{} {}", ver, content_type);
    }
    "TLS AppData".to_string()
}

/// Pure-Rust TLS ClientHello SNI extractor (RFC 6066)
pub fn parse_tls_sni(data: &[u8]) -> Option<String> {
    // TLS record header: 0x16 (Handshake), version (2), length (2)
    if data.len() < 43 || data[0] != 0x16 {
        return None;
    }
    // Handshake type 0x01 = ClientHello
    if data[5] != 0x01 {
        return None;
    }
    let mut pos = 5 + 4 + 2 + 32; // handshake header(4) + client_version(2) + random(32)
    if pos >= data.len() {
        return None;
    }
    // Session ID
    let session_id_len = data[pos] as usize;
    pos += 1 + session_id_len;
    if pos + 2 > data.len() {
        return None;
    }
    // Cipher suites
    let cipher_len = u16::from_be_bytes([data[pos], data[pos + 1]]) as usize;
    pos += 2 + cipher_len;
    if pos + 1 > data.len() {
        return None;
    }
    // Compression methods
    let comp_len = data[pos] as usize;
    pos += 1 + comp_len;
    if pos + 2 > data.len() {
        return None;
    }
    // Extensions length
    let ext_total_len = u16::from_be_bytes([data[pos], data[pos + 1]]) as usize;
    pos += 2;
    let ext_end = (pos + ext_total_len).min(data.len());

    while pos + 4 <= ext_end {
        let ext_type = u16::from_be_bytes([data[pos], data[pos + 1]]);
        let ext_len = u16::from_be_bytes([data[pos + 2], data[pos + 3]]) as usize;
        pos += 4;
        if pos + ext_len > ext_end {
            break;
        }
        if ext_type == 0x0000 && ext_len >= 5 {
            // server_name_list_length(2) + name_type(1 == 0 host_name) + name_length(2)
            let name_type = data[pos + 2];
            let name_len = u16::from_be_bytes([data[pos + 3], data[pos + 4]]) as usize;
            if name_type == 0 && pos + 5 + name_len <= ext_end {
                if let Ok(host) = std::str::from_utf8(&data[pos + 5..pos + 5 + name_len]) {
                    if !host.is_empty() {
                        return Some(host.to_string());
                    }
                }
            }
        }
        pos += ext_len;
    }
    None
}

/// Pure-Rust DNS query & A/AAAA answer extractor
pub fn parse_dns(data: &[u8]) -> Option<(String, Vec<String>)> {
    if data.len() < 12 {
        return None;
    }
    let qdcount = u16::from_be_bytes([data[4], data[5]]) as usize;
    let ancount = u16::from_be_bytes([data[6], data[7]]) as usize;
    if qdcount == 0 {
        return None;
    }

    let (qname, mut pos) = read_dns_name(data, 12, 0)?;
    if pos + 4 > data.len() {
        return Some((qname, Vec::new()));
    }
    pos += 4; // QTYPE + QCLASS

    // Skip extra questions
    for _ in 1..qdcount {
        let (_, next_pos) = read_dns_name(data, pos, 0)?;
        if next_pos + 4 > data.len() {
            break;
        }
        pos = next_pos + 4;
    }

    let mut ips = Vec::new();
    for _ in 0..ancount.min(16) {
        let (_, next_pos) = match read_dns_name(data, pos, 0) {
            Some(v) => v,
            None => break,
        };
        if next_pos + 10 > data.len() {
            break;
        }
        let rtype = u16::from_be_bytes([data[next_pos], data[next_pos + 1]]);
        let rdlength = u16::from_be_bytes([data[next_pos + 8], data[next_pos + 9]]) as usize;
        let rdata_start = next_pos + 10;
        let rdata_end = rdata_start + rdlength;
        if rdata_end > data.len() {
            break;
        }
        if rtype == 1 && rdlength == 4 {
            let ip = Ipv4Addr::new(
                data[rdata_start],
                data[rdata_start + 1],
                data[rdata_start + 2],
                data[rdata_start + 3],
            );
            ips.push(ip.to_string());
        } else if rtype == 28 && rdlength == 16 {
            let mut b = [0u8; 16];
            b.copy_from_slice(&data[rdata_start..rdata_end]);
            ips.push(Ipv6Addr::from(b).to_string());
        }
        pos = rdata_end;
    }

    Some((qname, ips))
}

fn read_dns_name(data: &[u8], mut pos: usize, depth: usize) -> Option<(String, usize)> {
    if depth > 8 || pos >= data.len() {
        return None;
    }
    let mut labels = Vec::new();
    let jumped = false;
    let mut end_pos = pos;

    while pos < data.len() {
        let len = data[pos];
        if len == 0 {
            if !jumped {
                end_pos = pos + 1;
            }
            break;
        }
        if (len & 0xC0) == 0xC0 {
            if pos + 1 >= data.len() {
                return None;
            }
            let ptr = (((len & 0x3F) as usize) << 8) | (data[pos + 1] as usize);
            if !jumped {
                end_pos = pos + 2;
            }
            let (rest, _) = read_dns_name(data, ptr, depth + 1)?;
            if !rest.is_empty() {
                labels.push(rest);
            }
            break;
        } else {
            let l = len as usize;
            pos += 1;
            if pos + l > data.len() {
                return None;
            }
            if let Ok(label) = std::str::from_utf8(&data[pos..pos + l]) {
                labels.push(label.to_string());
            }
            pos += l;
            if !jumped {
                end_pos = pos;
            }
        }
    }

    if labels.is_empty() {
        None
    } else {
        Some((labels.join("."), end_pos))
    }
}

fn parse_http_request(data: &[u8]) -> Option<(String, String, Option<String>)> {
    if data.len() < 12 {
        return None;
    }
    let text = std::str::from_utf8(&data[..data.len().min(512)]).ok()?;
    let mut lines = text.split("\r\n");
    let first = lines.next()?;
    let mut parts = first.split_whitespace();
    let method = parts.next()?;
    if !matches!(method, "GET" | "POST" | "PUT" | "DELETE" | "HEAD" | "PATCH" | "OPTIONS") {
        return None;
    }
    let path = parts.next().unwrap_or("/").to_string();
    let mut host = None;
    for line in lines {
        if line.is_empty() {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            if k.eq_ignore_ascii_case("host") {
                host = Some(v.trim().to_string());
                break;
            }
        }
    }
    Some((method.to_string(), path, host))
}

fn parse_dhcp_hostname(data: &[u8]) -> Option<String> {
    // DHCP magic cookie at offset 236: 99, 130, 83, 99
    if data.len() < 244 || data[236..240] != [99, 130, 83, 99] {
        return None;
    }
    let mut pos = 240;
    while pos < data.len() {
        let opt = data[pos];
        if opt == 255 {
            break;
        }
        if opt == 0 {
            pos += 1;
            continue;
        }
        if pos + 1 >= data.len() {
            break;
        }
        let len = data[pos + 1] as usize;
        pos += 2;
        if pos + len > data.len() {
            break;
        }
        if opt == 12 {
            if let Ok(name) = std::str::from_utf8(&data[pos..pos + len]) {
                let trimmed = name.trim().to_string();
                if !trimmed.is_empty() {
                    return Some(trimmed);
                }
            }
        }
        pos += len;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_tls_sni_from_client_hello() {
        let host = b"api.github.com";
        let mut sni_ext = Vec::new();
        sni_ext.extend_from_slice(&0x0000u16.to_be_bytes()); // ext type SNI
        let list_len = (1 + 2 + host.len()) as u16;
        let ext_len = (2 + list_len) as u16;
        sni_ext.extend_from_slice(&ext_len.to_be_bytes());
        sni_ext.extend_from_slice(&list_len.to_be_bytes());
        sni_ext.push(0x00); // host_name
        sni_ext.extend_from_slice(&(host.len() as u16).to_be_bytes());
        sni_ext.extend_from_slice(host);

        let mut body = Vec::new();
        body.extend_from_slice(&[0x03, 0x03]); // TLS 1.2
        body.extend_from_slice(&[0u8; 32]); // random
        body.push(0); // session id len
        body.extend_from_slice(&2u16.to_be_bytes());
        body.extend_from_slice(&[0x13, 0x01]); // cipher
        body.push(1);
        body.push(0); // compression
        body.extend_from_slice(&(sni_ext.len() as u16).to_be_bytes());
        body.extend_from_slice(&sni_ext);

        let mut rec = vec![0x16, 0x03, 0x01];
        let hs_len = (4 + body.len()) as u16;
        rec.extend_from_slice(&hs_len.to_be_bytes());
        rec.push(0x01); // ClientHello
        rec.push(0);
        rec.extend_from_slice(&(body.len() as u16).to_be_bytes());
        rec.extend_from_slice(&body);

        assert_eq!(parse_tls_sni(&rec).as_deref(), Some("api.github.com"));
    }

    #[test]
    fn parses_dns_query_name() {
        let mut pkt = vec![0u8; 12];
        pkt[4] = 0;
        pkt[5] = 1; // QDCOUNT = 1
        pkt.push(6);
        pkt.extend_from_slice(b"github");
        pkt.push(3);
        pkt.extend_from_slice(b"com");
        pkt.push(0);
        pkt.extend_from_slice(&[0, 1, 0, 1]); // QTYPE A, QCLASS IN

        let (name, ips) = parse_dns(&pkt).expect("dns parsed");
        assert_eq!(name, "github.com");
        assert!(ips.is_empty());
    }
}
