use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::Result;

const VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Journal {
    pub version: u32,
    pub url: String,
    pub size: Option<u64>,
    pub validator: Option<String>,
    pub ranged: bool,
    pub segments: Vec<[u64; 3]>,
}

impl Journal {
    pub fn new(url: String, size: Option<u64>, validator: Option<String>, ranged: bool) -> Self {
        Self {
            version: VERSION,
            url,
            size,
            validator,
            ranged,
            segments: Vec::new(),
        }
    }

    pub fn path_for(part: &Path) -> PathBuf {
        let mut name = part.as_os_str().to_owned();
        name.push(".json");
        PathBuf::from(name)
    }

    pub async fn load(path: &Path) -> Option<Self> {
        let bytes = tokio::fs::read(path).await.ok()?;
        let j: Self = serde_json::from_slice(&bytes).ok()?;
        (j.version == VERSION).then_some(j)
    }

    pub fn matches(&self, other: &Self) -> bool {
        self.ranged
            && other.ranged
            && self.size.is_some()
            && self.size == other.size
            && self.validator == other.validator
    }

    pub async fn save(&self, path: &Path) -> Result<()> {
        let tmp = path.with_extension("json.tmp");
        tokio::fs::write(&tmp, serde_json::to_vec(self)?).await?;
        // rename atomik, yarım json kalmasın diye tmp ye yazıyoz
        tokio::fs::rename(&tmp, path).await?;
        Ok(())
    }
}
