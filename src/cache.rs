use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// 超过这个时间的缓存文件会被手动清理，单位秒喵~
pub const STALE_CACHE_SECS: u64 = 7 * 86_400;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Cached<T> {
    pub fetched_at: i64,
    pub data: T,
}

impl<T> Cached<T> {
    pub fn new(data: T) -> Self {
        Self {
            fetched_at: now_epoch(),
            data,
        }
    }

    pub fn age_secs(&self) -> i64 {
        (now_epoch() - self.fetched_at).max(0)
    }

    pub fn is_fresh(&self, ttl_secs: u64) -> bool {
        self.age_secs() <= ttl_secs as i64
    }
}

#[derive(Debug, Clone)]
pub struct Cache {
    dir: PathBuf,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct CacheStats {
    pub files: usize,
    pub bytes: u64,
}

/// 单个缓存文件的小卡片信息，缓存管理页要摆出来喵~
#[derive(Debug, Clone)]
pub struct CacheEntry {
    pub key: String,
    pub bytes: u64,
    pub fetched_at: Option<i64>,
}

impl CacheEntry {
    /// 超过 max_age_secs 没更新就算旧缓存喵~ 读不出来的坏文件也当作旧缓存~
    pub fn is_stale(&self, now: i64, max_age_secs: u64) -> bool {
        match self.fetched_at {
            Some(at) => now - at > max_age_secs as i64,
            None => true,
        }
    }
}

impl Cache {
    pub fn new(dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(&dir);
        secure_dir(&dir);
        Self { dir }
    }

    pub fn load<T: DeserializeOwned>(&self, key: &str) -> Option<Cached<T>> {
        let raw = fs::read(self.file(key)).ok()?;
        serde_json::from_slice(&raw).ok()
    }

    pub fn save<T: Serialize>(&self, key: &str, data: &T) -> std::io::Result<()> {
        self.save_cached(key, &Cached::new(data))
    }

    pub fn save_cached<T: Serialize>(&self, key: &str, cached: &Cached<T>) -> std::io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        let raw = serde_json::to_vec(cached)
            .map_err(|err| std::io::Error::other(format!("serialize cache: {err}")))?;
        let path = self.file(key);
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, raw)?;
        secure_file(&tmp);
        fs::rename(tmp, path)
    }

    pub fn clear(&self) -> std::io::Result<()> {
        if self.dir.exists() {
            // state.toml 是置顶 / 最近 / 下载记录小本本，清缓存时要温柔地留下喵~
            for entry in fs::read_dir(&self.dir)? {
                let entry = entry?;
                if entry.file_name() == "state.toml" {
                    continue;
                }
                let path = entry.path();
                if path.is_dir() {
                    fs::remove_dir_all(path)?;
                } else {
                    fs::remove_file(path)?;
                }
            }
        }
        fs::create_dir_all(&self.dir)?;
        secure_dir(&self.dir);
        Ok(())
    }

    pub fn clear_prefixes(&self, prefixes: &[&str]) -> std::io::Result<CacheStats> {
        let mut removed = CacheStats::default();
        let Ok(entries) = fs::read_dir(&self.dir) else {
            return Ok(removed);
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
                continue;
            }
            let stem = entry.file_name();
            let stem = stem.to_string_lossy();
            if prefixes.iter().any(|prefix| stem.starts_with(prefix)) {
                let size = entry.metadata().map(|meta| meta.len()).unwrap_or(0);
                if fs::remove_file(&path).is_ok() {
                    removed.files += 1;
                    removed.bytes += size;
                }
            }
        }
        Ok(removed)
    }

    pub fn prune_prefixes(
        &self,
        prefixes: &[&str],
        max_age_secs: u64,
    ) -> std::io::Result<CacheStats> {
        let mut removed = CacheStats::default();
        let Ok(entries) = fs::read_dir(&self.dir) else {
            return Ok(removed);
        };
        let now = now_epoch();
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
                continue;
            }
            let stem = entry.file_name();
            let stem = stem.to_string_lossy();
            if !prefixes.iter().any(|prefix| stem.starts_with(prefix)) {
                continue;
            }
            let stale = fs::read(&path)
                .ok()
                .and_then(|raw| serde_json::from_slice::<Cached<serde_json::Value>>(&raw).ok())
                .is_none_or(|cached| now - cached.fetched_at > max_age_secs as i64);
            if !stale {
                continue;
            }
            let size = entry.metadata().map(|meta| meta.len()).unwrap_or(0);
            if fs::remove_file(&path).is_ok() {
                removed.files += 1;
                removed.bytes += size;
            }
        }
        Ok(removed)
    }

    pub fn stats_prefixes(&self, prefixes: &[&str]) -> CacheStats {
        let mut stats = CacheStats::default();
        let Ok(entries) = fs::read_dir(&self.dir) else {
            return stats;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
                continue;
            }
            let stem = entry.file_name();
            let stem = stem.to_string_lossy();
            if !prefixes.iter().any(|prefix| stem.starts_with(prefix)) {
                continue;
            }
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            stats.files += 1;
            stats.bytes += meta.len();
        }
        stats
    }

    pub fn stats(&self) -> CacheStats {
        self.stats_prefixes(&[""])
    }

    /// 把符合前缀的缓存文件都翻出来，按新旧排好，缓存管理页慢慢看喵~
    pub fn entries_prefixes(&self, prefixes: &[&str]) -> Vec<CacheEntry> {
        let mut entries = Vec::new();
        let Ok(read) = fs::read_dir(&self.dir) else {
            return entries;
        };
        for entry in read.flatten() {
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
                continue;
            }
            let stem = entry.file_name();
            let stem = stem.to_string_lossy();
            if !prefixes.iter().any(|prefix| stem.starts_with(prefix)) {
                continue;
            }
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            let fetched_at = fs::read(&path)
                .ok()
                .and_then(|raw| serde_json::from_slice::<Cached<serde_json::Value>>(&raw).ok())
                .map(|cached| cached.fetched_at);
            entries.push(CacheEntry {
                key: stem.trim_end_matches(".json").to_string(),
                bytes: meta.len(),
                fetched_at,
            });
        }
        entries.sort_by(|left, right| {
            right
                .fetched_at
                .unwrap_or(i64::MIN)
                .cmp(&left.fetched_at.unwrap_or(i64::MIN))
                .then_with(|| left.key.cmp(&right.key))
        });
        entries
    }

    pub fn dir(&self) -> &std::path::Path {
        &self.dir
    }

    fn file(&self, key: &str) -> PathBuf {
        self.dir.join(format!("{key}.json"))
    }
}

pub fn secure_dir(path: &std::path::Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o700));
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
}

fn secure_file(path: &std::path::Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
}

pub fn now_epoch() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

pub fn search_key(query: &str, sort: &str) -> String {
    let mut hash = 0xcbf29ce484222325_u64;
    for byte in query.as_bytes().iter().chain(b"|").chain(sort.as_bytes()) {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("search_{hash:016x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
    struct Item {
        value: String,
    }

    #[test]
    fn saves_and_loads() {
        let dir = std::env::temp_dir().join(format!("gitx-tui-cache-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let cache = Cache::new(dir.clone());
        cache
            .save(
                "item",
                &Item {
                    value: "ok".to_string(),
                },
            )
            .unwrap();
        let loaded: Cached<Item> = cache.load("item").unwrap();
        assert_eq!(loaded.data.value, "ok");
        assert!(loaded.is_fresh(10));
        let stats = cache.stats();
        assert_eq!(stats.files, 1);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(dir.join("item.json"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(mode, 0o600);
        }
        cache.clear().unwrap();
        assert_eq!(cache.stats().files, 0);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn prunes_only_old_matching_entries() {
        let dir = std::env::temp_dir().join(format!("gitx-tui-cache-prune-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let cache = Cache::new(dir.clone());
        let item = Item {
            value: "ok".to_string(),
        };
        cache.save("fresh", &item).unwrap();
        cache
            .save_cached(
                "repo_old",
                &Cached {
                    fetched_at: 0,
                    data: item.clone(),
                },
            )
            .unwrap();
        cache
            .save_cached(
                "search_old",
                &Cached {
                    fetched_at: 0,
                    data: item,
                },
            )
            .unwrap();

        let removed = cache.prune_prefixes(&["repo_"], STALE_CACHE_SECS).unwrap();
        assert_eq!(removed.files, 1);
        assert!(cache.load::<Item>("repo_old").is_none());
        assert!(cache.load::<Item>("search_old").is_some());
        assert!(cache.load::<Item>("fresh").is_some());

        let removed = cache.prune_prefixes(&[""], STALE_CACHE_SECS).unwrap();
        assert_eq!(removed.files, 1);
        assert_eq!(cache.stats().files, 1);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn search_keys_are_stable_and_distinct() {
        let first = search_key("ratatui", "best");
        assert_eq!(first, search_key("ratatui", "best"));
        assert_ne!(first, search_key("ratatui", "stars"));
        assert_ne!(first, search_key("crossterm", "best"));
    }
}
