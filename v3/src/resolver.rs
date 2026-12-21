//! Background reverse-DNS (PTR) resolver.
//!
//! Used as a fallback when the passive DNS/SNI/Host sniffing could not name a remote IP
//! (QUIC, DoH/DoT, connections that started before capture, hard-coded IPs, ...).
//!
//! * `lookup()` never blocks: it returns a cached name immediately, or `None` and queues the
//!   IP for a small pool of worker threads that call the OS resolver (`getnameinfo`).
//! * Results (including failures) are cached so every IP is resolved at most once per TTL.

use std::collections::{HashMap, HashSet, VecDeque};
use std::net::IpAddr;
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

const WORKERS: usize = 4;
const MAX_QUEUE: usize = 512;
const MAX_CACHE: usize = 8192;
const POSITIVE_TTL: Duration = Duration::from_secs(60 * 60);
const NEGATIVE_TTL: Duration = Duration::from_secs(10 * 60);

struct Inner {
    cache: HashMap<String, (Option<String>, Instant)>,
    queue: VecDeque<String>,
    pending: HashSet<String>,
}

struct Resolver {
    inner: Mutex<Inner>,
    wake: Condvar,
}

static RESOLVER: OnceLock<Arc<Resolver>> = OnceLock::new();

fn resolver() -> &'static Arc<Resolver> {
    RESOLVER.get_or_init(|| {
        let r = Arc::new(Resolver {
            inner: Mutex::new(Inner {
                cache: HashMap::new(),
                queue: VecDeque::new(),
                pending: HashSet::new(),
            }),
            wake: Condvar::new(),
        });
        for _ in 0..WORKERS {
            let worker = Arc::clone(&r);
            std::thread::spawn(move || worker_loop(worker));
        }
        r
    })
}

/// Returns the reverse-DNS name for `ip` if already known; otherwise schedules a lookup.
pub fn lookup(ip: &str) -> Option<String> {
    if !is_worth_resolving(ip) {
        return None;
    }
    let r = resolver();
    let mut g = r.inner.lock().ok()?;

    let mut answer = None;
    let mut needs_refresh = true;
    if let Some((name, expires)) = g.cache.get(ip) {
        answer = name.clone();
        needs_refresh = *expires <= Instant::now();
    }

    if needs_refresh && !g.pending.contains(ip) && g.queue.len() < MAX_QUEUE {
        g.pending.insert(ip.to_string());
        g.queue.push_back(ip.to_string());
        r.wake.notify_one();
    }
    answer
}

fn worker_loop(r: Arc<Resolver>) {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::Networking::WinSock::{WSAStartup, WSADATA};
        let mut wsa: WSADATA = std::mem::zeroed();
        WSAStartup(0x0202, &mut wsa);
    }

    loop {
        let ip = {
            let mut g = match r.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            loop {
                if let Some(ip) = g.queue.pop_front() {
                    break ip;
                }
                g = match r.wake.wait(g) {
                    Ok(g) => g,
                    Err(_) => return,
                };
            }
        };

        let name = reverse_lookup(&ip);
        let ttl = if name.is_some() { POSITIVE_TTL } else { NEGATIVE_TTL };

        if let Ok(mut g) = r.inner.lock() {
            if g.cache.len() >= MAX_CACHE {
                let now = Instant::now();
                g.cache.retain(|_, (_, exp)| *exp > now);
                if g.cache.len() >= MAX_CACHE {
                    g.cache.clear();
                }
            }
            g.cache.insert(ip.clone(), (name, Instant::now() + ttl));
            g.pending.remove(&ip);
        }
    }
}

/// Skip addresses that never have a meaningful PTR record.
fn is_worth_resolving(ip: &str) -> bool {
    match ip.parse::<IpAddr>() {
        Ok(IpAddr::V4(v4)) => {
            !(v4.is_unspecified()
                || v4.is_loopback()
                || v4.is_multicast()
                || v4.is_broadcast()
                || v4.is_link_local())
        }
        Ok(IpAddr::V6(v6)) => {
            let first = v6.segments()[0];
            !(v6.is_unspecified() || v6.is_loopback() || v6.is_multicast() || (first & 0xffc0) == 0xfe80)
        }
        Err(_) => false,
    }
}

fn clean_hostname(raw: &str, ip: &str) -> Option<String> {
    let name = raw.trim().trim_end_matches('.').to_ascii_lowercase();
    if name.is_empty() || name == ip || name.parse::<IpAddr>().is_ok() || !name.contains('.') {
        return None;
    }
    Some(name)
}

#[cfg(unix)]
fn reverse_lookup(ip: &str) -> Option<String> {
    let addr: IpAddr = ip.parse().ok()?;
    let mut host = [0 as libc::c_char; 1025];

    let rc = unsafe {
        match addr {
            IpAddr::V4(v4) => {
                let mut sa: libc::sockaddr_in = std::mem::zeroed();
                sa.sin_family = libc::AF_INET as libc::sa_family_t;
                sa.sin_addr.s_addr = u32::from_ne_bytes(v4.octets());
                libc::getnameinfo(
                    &sa as *const libc::sockaddr_in as *const libc::sockaddr,
                    std::mem::size_of::<libc::sockaddr_in>() as libc::socklen_t,
                    host.as_mut_ptr(),
                    host.len() as libc::socklen_t,
                    std::ptr::null_mut(),
                    0,
                    libc::NI_NAMEREQD,
                )
            }
            IpAddr::V6(v6) => {
                let mut sa: libc::sockaddr_in6 = std::mem::zeroed();
                sa.sin6_family = libc::AF_INET6 as libc::sa_family_t;
                sa.sin6_addr.s6_addr = v6.octets();
                libc::getnameinfo(
                    &sa as *const libc::sockaddr_in6 as *const libc::sockaddr,
                    std::mem::size_of::<libc::sockaddr_in6>() as libc::socklen_t,
                    host.as_mut_ptr(),
                    host.len() as libc::socklen_t,
                    std::ptr::null_mut(),
                    0,
                    libc::NI_NAMEREQD,
                )
            }
        }
    };
    if rc != 0 {
        return None;
    }
    let name = unsafe { std::ffi::CStr::from_ptr(host.as_ptr()) }.to_string_lossy().into_owned();
    clean_hostname(&name, ip)
}

#[cfg(windows)]
fn reverse_lookup(ip: &str) -> Option<String> {
    use windows_sys::Win32::Networking::WinSock::{
        getnameinfo, AF_INET, AF_INET6, NI_NAMEREQD, SOCKADDR, SOCKADDR_IN, SOCKADDR_IN6,
    };

    let addr: IpAddr = ip.parse().ok()?;
    let mut host = [0u8; 1025];

    let rc = unsafe {
        match addr {
            IpAddr::V4(v4) => {
                let mut sa: SOCKADDR_IN = std::mem::zeroed();
                sa.sin_family = AF_INET;
                sa.sin_addr.S_un.S_addr = u32::from_ne_bytes(v4.octets());
                getnameinfo(
                    &sa as *const SOCKADDR_IN as *const SOCKADDR,
                    std::mem::size_of::<SOCKADDR_IN>() as i32,
                    host.as_mut_ptr(),
                    host.len() as u32,
                    std::ptr::null_mut(),
                    0,
                    NI_NAMEREQD as i32,
                )
            }
            IpAddr::V6(v6) => {
                let mut sa: SOCKADDR_IN6 = std::mem::zeroed();
                sa.sin6_family = AF_INET6;
                sa.sin6_addr.u.Byte = v6.octets();
                getnameinfo(
                    &sa as *const SOCKADDR_IN6 as *const SOCKADDR,
                    std::mem::size_of::<SOCKADDR_IN6>() as i32,
                    host.as_mut_ptr(),
                    host.len() as u32,
                    std::ptr::null_mut(),
                    0,
                    NI_NAMEREQD as i32,
                )
            }
        }
    };
    if rc != 0 {
        return None;
    }
    let end = host.iter().position(|&b| b == 0).unwrap_or(host.len());
    let name = String::from_utf8_lossy(&host[..end]).into_owned();
    clean_hostname(&name, ip)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skips_unresolvable_addresses() {
        assert!(!is_worth_resolving("127.0.0.1"));
        assert!(!is_worth_resolving("224.0.0.251"));
        assert!(!is_worth_resolving("255.255.255.255"));
        assert!(!is_worth_resolving("169.254.1.1"));
        assert!(!is_worth_resolving("ff02::fb"));
        assert!(!is_worth_resolving("fe80::1"));
        assert!(!is_worth_resolving("not-an-ip"));
        assert!(is_worth_resolving("8.8.8.8"));
        assert!(is_worth_resolving("2001:4860:4860::8888"));
    }

    #[test]
    fn cleans_ptr_names() {
        assert_eq!(
            clean_hostname("DNS.Google.", "8.8.8.8").as_deref(),
            Some("dns.google")
        );
        assert_eq!(clean_hostname("8.8.8.8", "8.8.8.8"), None);
        assert_eq!(clean_hostname("localhost", "1.1.1.1"), None);
    }
}
