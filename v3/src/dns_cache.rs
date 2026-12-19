use std::collections::HashMap;
use std::time::{Duration, Instant};

const TTL: Duration = Duration::from_secs(5 * 60);
const MAX_ENTRIES: usize = 5000;

pub struct DnsCache {
    entries: HashMap<String, (String, Instant)>,
}

impl DnsCache {
    pub fn new() -> Self {
        Self {
            entries: HashMap::new(),
        }
    }

    pub fn insert(&mut self, ip: String, domain: String) {
        if ip.is_empty() || domain.is_empty() || ip == domain {
            return;
        }
        if self.entries.len() >= MAX_ENTRIES {
            let now = Instant::now();
            self.entries.retain(|_, (_, exp)| *exp > now);
            if self.entries.len() >= MAX_ENTRIES {
                if let Some(first_key) = self.entries.keys().next().cloned() {
                    self.entries.remove(&first_key);
                }
            }
        }
        self.entries.insert(ip, (domain, Instant::now() + TTL));
    }

    pub fn get(&mut self, ip: &str) -> Option<String> {
        let now = Instant::now();
        if let Some((domain, exp)) = self.entries.get(ip) {
            if *exp > now {
                return Some(domain.clone());
            }
            self.entries.remove(ip);
        }
        None
    }
}
