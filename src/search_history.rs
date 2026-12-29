//! Searches the user committed to (`Enter`, or adding a result), newest
//! first, for the search bar's autocomplete.
//!
//! Kept as `search_history.json` in the session directory and handled like
//! [`crate::recent_dirs`]: written by tmp-then-rename, and best effort — a
//! missing or unreadable file is an empty history.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

const FILE: &str = "search_history.json";

const SCHEMA: u32 = 1;

const MAX_ENTRIES: usize = 200;

#[derive(Serialize, Deserialize)]
struct OnDisk {
    schema: u32,
    queries: Vec<String>,
}

#[derive(Debug, Default)]
pub struct SearchHistory {
    queries: Vec<String>,
    /// Where to save; `None` keeps it in memory only (tests).
    path: Option<PathBuf>,
}

impl SearchHistory {
    pub fn load(session_dir: &Path) -> Self {
        let path = session_dir.join(FILE);
        let queries = fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<OnDisk>(&bytes).ok())
            .filter(|on_disk| on_disk.schema == SCHEMA)
            .map(|on_disk| on_disk.queries)
            .unwrap_or_default();
        Self {
            queries: queries.into_iter().take(MAX_ENTRIES).collect(),
            path: Some(path),
        }
    }

    /// Newest first.
    pub fn list(&self) -> &[String] {
        &self.queries
    }

    /// Put `query` at the front, dropping an older copy in any case. Returns
    /// whether the history changed.
    pub fn push(&mut self, query: &str) -> bool {
        let query = query.trim();
        if query.is_empty() || self.queries.first().is_some_and(|q| q == query) {
            return false;
        }
        let key = query.to_lowercase();
        self.queries.retain(|q| q.to_lowercase() != key);
        self.queries.insert(0, query.to_string());
        self.queries.truncate(MAX_ENTRIES);
        true
    }

    /// Forget everything, on disk too.
    pub fn clear(&mut self) -> io::Result<()> {
        self.queries.clear();
        match &self.path {
            Some(path) => match fs::remove_file(path) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            },
            None => Ok(()),
        }
    }

    pub fn save(&self) -> io::Result<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let body = serde_json::to_vec_pretty(&OnDisk {
            schema: SCHEMA,
            queries: self.queries.clone(),
        })?;
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, body)?;
        fs::rename(&tmp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newest_first_without_duplicates_capped() {
        let mut h = SearchHistory::default();
        assert!(h.push("Arch Linux"));
        assert!(h.push("debian"));
        assert!(h.push("arch linux"));
        assert!(!h.push("arch linux"), "already on top");
        assert!(!h.push("   "));
        assert_eq!(h.list(), ["arch linux", "debian"]);
        for i in 0..300 {
            h.push(&format!("q{i}"));
        }
        assert_eq!(h.list().len(), MAX_ENTRIES);
        assert_eq!(h.list()[0], "q299");
    }

    #[test]
    fn saved_loaded_and_cleared() {
        let dir = tempfile::tempdir().unwrap();
        let mut h = SearchHistory::load(dir.path());
        h.push("debian");
        h.save().unwrap();
        assert_eq!(SearchHistory::load(dir.path()).list(), ["debian"]);
        h.clear().unwrap();
        assert!(h.list().is_empty());
        assert!(!dir.path().join(FILE).exists());
        h.clear().unwrap();
    }
}
