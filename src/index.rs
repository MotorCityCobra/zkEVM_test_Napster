use eyre::{eyre, Result};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, fs, path::{Path, PathBuf}};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndexEntry {
    pub chain_id: u64,
    pub contract_addr: String,
    pub work_id: String,
    pub artist_addr: String,
    pub duration_secs: u32,
    pub note: Option<String>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Index {
    pub by_fingerprint: HashMap<String, Vec<IndexEntry>>,
}

pub fn resolve_index_path() -> PathBuf {
    if let Ok(p) = std::env::var("INDEX_PATH") {
        return PathBuf::from(p);
    }
    PathBuf::from("data").join("index.json")
}

impl Index {
    /// Behavior:
    /// - If file is **missing** or **empty**: return empty Index (OK to start fresh).
    /// - If file exists but JSON is **invalid**: return an **error** (fail fast).
    pub fn load_or_init(path: &Path) -> Result<Self> {
        if let Some(dir) = path.parent() {
            let _ = fs::create_dir_all(dir);
        }
        if !path.exists() {
            return Ok(Self::default());
        }
        let s = fs::read_to_string(path)?;
        if s.trim().is_empty() {
            return Ok(Self::default());
        }
        serde_json::from_str::<Self>(&s)
            .map_err(|e| eyre!("Index JSON is invalid at {}: {e}", path.display()))
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let pretty = serde_json::to_string_pretty(self)?;
        fs::write(path, pretty)?;
        Ok(())
    }

    /// Get the entry for this fingerprint on this chain, if present.
    pub fn get(&self, fp_base64: &str, chain_id: u64) -> Option<&IndexEntry> {
        self.by_fingerprint
            .get(fp_base64)?
            .iter()
            .find(|e| e.chain_id == chain_id)
    }

    /// Insert or replace the entry for (fingerprint, chain_id).
    pub fn upsert(&mut self, fp_base64: String, entry: IndexEntry) {
        let vec = self.by_fingerprint.entry(fp_base64).or_default();
        if let Some(ex) = vec.iter_mut().find(|e| e.chain_id == entry.chain_id) {
            *ex = entry;
        } else {
            vec.push(entry);
        }
    }
}
