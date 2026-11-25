use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

const HALF_LIFE_SECS: f64 = 14.0 * 86400.0;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    pub count: u32,
    pub last_used: u64,
}

#[derive(Debug, Clone)]
pub struct History {
    entries: HashMap<String, Entry>,
    limit: usize,
}

impl History {
    pub fn new(limit: usize) -> Self {
        Self {
            entries: HashMap::new(),
            limit,
        }
    }

    pub fn load(path: &Path, limit: usize) -> Self {
        let Ok(text) = fs::read_to_string(path) else {
            return Self::new(limit);
        };
        let Ok(entries) = serde_json::from_str::<HashMap<String, Entry>>(&text) else {
            return Self::new(limit);
        };
        Self { entries, limit }
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_vec(&self.entries)?)?;
        fs::rename(&tmp, path)
    }

    pub fn record(&mut self, ch: &str, now: SystemTime) {
        let secs = unix_secs(now);
        let entry = self
            .entries
            .entry(ch.to_string())
            .or_insert(Entry {
                count: 0,
                last_used: secs,
            });
        entry.count += 1;
        entry.last_used = secs;

        while self.entries.len() > self.limit {
            let victim = self
                .entries
                .iter()
                .min_by(|(ka, a), (kb, b)| {
                    self.frecency(ka, now)
                        .partial_cmp(&self.frecency(kb, now))
                        .unwrap_or(Ordering::Equal)
                        .then_with(|| a.last_used.cmp(&b.last_used))
                        .then_with(|| ka.cmp(kb))
                })
                .map(|(key, _)| key.clone());
            match victim {
                Some(key) => {
                    self.entries.remove(&key);
                }
                None => break,
            }
        }
    }

    pub fn frecency(&self, ch: &str, now: SystemTime) -> f64 {
        let Some(entry) = self.entries.get(ch) else {
            return 0.0;
        };
        let age = unix_secs(now).saturating_sub(entry.last_used) as f64;
        entry.count as f64 * 0.5_f64.powf(age / HALF_LIFE_SECS)
    }

    pub fn recent(&self, limit: usize, now: SystemTime) -> Vec<String> {
        let mut items: Vec<&String> = self.entries.keys().collect();
        items.sort_by(|a, b| {
            self.frecency(b, now)
                .partial_cmp(&self.frecency(a, now))
                .unwrap_or(Ordering::Equal)
                .then_with(|| {
                    self.entries[*b]
                        .last_used
                        .cmp(&self.entries[*a].last_used)
                })
                .then_with(|| b.cmp(a))
        });
        items.into_iter().take(limit).cloned().collect()
    }
}

fn unix_secs(now: SystemTime) -> u64 {
    now.duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, SystemTime};

    #[test]
    fn record_and_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("history.json");
        let mut h = History::new(256);
        h.record("😂", SystemTime::UNIX_EPOCH);
        h.save(&path).unwrap();
        let loaded = History::load(&path, 256);
        assert_eq!(loaded.recent(5, SystemTime::UNIX_EPOCH), vec!["😂"]);
    }

    #[test]
    fn corrupted_history_is_ignored() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("history.json");
        std::fs::write(&path, "{not json").unwrap();
        assert!(History::load(&path, 256)
            .recent(5, SystemTime::UNIX_EPOCH)
            .is_empty());
    }

    #[test]
    fn cap_and_decay() {
        let mut h = History::new(2);
        h.record("a", SystemTime::UNIX_EPOCH);
        h.record("b", SystemTime::UNIX_EPOCH);
        h.record("c", SystemTime::UNIX_EPOCH);
        assert_eq!(h.recent(9, SystemTime::UNIX_EPOCH), vec!["c", "b"]);
        let t0 = SystemTime::UNIX_EPOCH;
        let later = t0 + Duration::from_secs(14 * 86400);
        assert!(h.frecency("c", t0) > h.frecency("c", later));
    }
}
