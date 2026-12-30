use crate::state::HistoryEntry;
use crate::utils::secure_store::EncryptedStore;

/// Encrypted persistence for download history.
pub struct HistoryStore {
    store: EncryptedStore,
}

impl HistoryStore {
    pub fn new() -> Self {
        Self {
            store: EncryptedStore::history(),
        }
    }

    pub fn load(&self) -> Vec<HistoryEntry> {
        let Some(payload) = self.store.load() else {
            return Vec::new();
        };
        let Ok(mut entries) = serde_json::from_slice::<Vec<HistoryEntry>>(&payload) else {
            return Vec::new();
        };
        entries.truncate(50);
        entries
    }

    pub fn save(&self, entries: &[HistoryEntry]) -> Result<(), String> {
        let bounded: Vec<&HistoryEntry> = entries.iter().take(50).collect();
        let payload = serde_json::to_vec(&bounded).map_err(|err| err.to_string())?;
        self.store.save(&payload)
    }

    pub fn clear(&self) -> Result<(), String> {
        self.store.save(b"[]")
    }
}

impl Default for HistoryStore {
    fn default() -> Self {
        Self::new()
    }
}
