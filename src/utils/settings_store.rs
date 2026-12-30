use crate::state::Settings;
use crate::utils::secure_store::EncryptedStore;

/// Encrypted persistence for advanced engine settings.
pub struct SettingsStore {
    store: EncryptedStore,
}

impl SettingsStore {
    pub fn new() -> Self {
        Self {
            store: EncryptedStore::settings(),
        }
    }

    pub fn load(&self) -> Option<Settings> {
        let payload = self.store.load()?;
        serde_json::from_slice::<Settings>(&payload).ok()
    }

    pub fn save(&self, settings: &Settings) -> Result<(), String> {
        let payload = serde_json::to_vec(settings).map_err(|err| err.to_string())?;
        self.store.save(&payload)
    }
}

impl Default for SettingsStore {
    fn default() -> Self {
        Self::new()
    }
}
