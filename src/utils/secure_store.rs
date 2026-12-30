use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use fernet::Fernet;

use super::file_manager::{state_dir, tmp_dir};

/// Fernet-encrypted file store with the same layout as the original implementation.
///
/// `STREAMNEST_HISTORY_KEY` / `STREAMNEST_SETTINGS_KEY` override the on-disk key,
/// and files fall back to `$TMPDIR/streamnest` when the state directory is not writable.
pub struct EncryptedStore {
    root: PathBuf,
    data_name: String,
    key_name: String,
    tmp_prefix: &'static str,
    env_key: &'static str,
}

impl EncryptedStore {
    pub fn history() -> Self {
        Self::new(
            "download_history.enc",
            ".history.key",
            ".tmp_history_",
            "STREAMNEST_HISTORY_KEY",
        )
    }

    pub fn settings() -> Self {
        Self::new(
            "settings.enc",
            ".settings.key",
            ".tmp_settings_",
            "STREAMNEST_SETTINGS_KEY",
        )
    }

    fn new(
        data_name: &str,
        key_name: &str,
        tmp_prefix: &'static str,
        env_key: &'static str,
    ) -> Self {
        Self {
            root: state_dir(),
            data_name: data_name.to_string(),
            key_name: key_name.to_string(),
            tmp_prefix,
            env_key,
        }
    }

    fn fallback_root(&self) -> PathBuf {
        tmp_dir().join("streamnest")
    }

    /// Loads and decrypts the payload; tries the fallback directory when needed.
    pub fn load(&self) -> Option<Vec<u8>> {
        if let Some(payload) = self.try_load(
            &self.root.join(&self.data_name),
            &self.root.join(&self.key_name),
        ) {
            return Some(payload);
        }
        let fallback = self.fallback_root();
        let data_file = fallback.join(&self.data_name);
        if !data_file.exists() {
            return None;
        }
        self.try_load(&data_file, &fallback.join(&self.key_name))
    }

    fn try_load(&self, data_file: &Path, key_file: &Path) -> Option<Vec<u8>> {
        let token = fs::read_to_string(data_file).ok()?;
        let token = token.trim();
        if token.is_empty() {
            return None;
        }
        let key = self.read_or_create_key(key_file);
        let fernet = Fernet::new(&key)?;
        fernet.decrypt(token).ok()
    }

    /// Encrypts and atomically writes the payload.
    pub fn save(&self, payload: &[u8]) -> Result<(), String> {
        match self.write_payload(&self.root, payload) {
            Ok(()) => Ok(()),
            Err(primary_error) => {
                let fallback = self.fallback_root();
                self.write_payload(&fallback, payload)
                    .map_err(|fallback_error| {
                        format!("{primary_error}; fallback failed: {fallback_error}")
                    })
            }
        }
    }

    fn write_payload(&self, root: &Path, payload: &[u8]) -> Result<(), String> {
        let key_file = root.join(&self.key_name);
        let key = self.read_or_create_key(&key_file);
        let fernet = Fernet::new(&key).ok_or_else(|| "invalid encryption key".to_string())?;
        let token: String = fernet.encrypt(payload);
        self.write_atomic(&root.join(&self.data_name), token.as_bytes())
    }

    fn write_atomic(&self, path: &Path, data: &[u8]) -> Result<(), String> {
        let parent = path.parent().unwrap_or_else(|| Path::new("."));
        fs::create_dir_all(parent).map_err(|err| err.to_string())?;

        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|value| value.as_nanos())
            .unwrap_or(0);
        let tmp_path = parent.join(format!(
            "{}{}_{}",
            self.tmp_prefix,
            std::process::id(),
            stamp
        ));

        {
            let mut file = fs::File::create(&tmp_path).map_err(|err| err.to_string())?;
            file.write_all(data).map_err(|err| {
                let _ = fs::remove_file(&tmp_path);
                err.to_string()
            })?;
            let _ = file.sync_all();
        }

        fs::rename(&tmp_path, path).map_err(|err| {
            let _ = fs::remove_file(&tmp_path);
            err.to_string()
        })
    }

    fn read_or_create_key(&self, key_file: &Path) -> String {
        if let Ok(value) = std::env::var(self.env_key) {
            let trimmed = value.trim();
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }

        if let Ok(existing) = fs::read_to_string(key_file) {
            let trimmed = existing.trim();
            if !trimmed.is_empty() {
                self.enforce_key_permissions(key_file);
                return trimmed.to_string();
            }
        }

        let key = Fernet::generate_key();
        if let Some(parent) = key_file.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if fs::write(key_file, key.as_bytes()).is_ok() {
            self.enforce_key_permissions(key_file);
        }
        key
    }

    #[cfg(unix)]
    fn enforce_key_permissions(&self, key_file: &Path) {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(metadata) = fs::metadata(key_file) {
            if metadata.permissions().mode() & 0o777 != 0o600 {
                let _ = fs::set_permissions(key_file, fs::Permissions::from_mode(0o600));
            }
        }
    }

    #[cfg(not(unix))]
    fn enforce_key_permissions(&self, _key_file: &Path) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_payload_through_fernet() {
        let dir =
            std::env::temp_dir().join(format!("streamnest-store-test-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let store = EncryptedStore {
            root: dir.clone(),
            data_name: "test.enc".to_string(),
            key_name: ".test.key".to_string(),
            tmp_prefix: ".tmp_test_",
            env_key: "STREAMNEST_TEST_KEY",
        };

        store.save(b"hello streamnest").expect("save should work");
        let raw = fs::read_to_string(dir.join("test.enc")).expect("encrypted file should exist");
        assert!(
            !raw.contains("hello streamnest"),
            "payload must be encrypted"
        );

        let loaded = store.load().expect("load should succeed");
        assert_eq!(loaded, b"hello streamnest");

        let _ = fs::remove_dir_all(&dir);
    }
}
