//! Atomic on-disk persistence for Collie PCs, SSH key vault, TOFU known hosts,
//! quick replies, theme preferences, and terminal zoom.
//!
//! Stored inside the OS app-private data directory (Android `Activity.getFilesDir()`,
//! Linux `$XDG_DATA_HOME/collie`) with `0600` permissions on Unix and atomic rename.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const STORE_VERSION: u8 = 1;
pub const STORE_FILE_NAME: &str = "collie_state.json";
const MAX_STORE_BYTES: usize = 2 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedJump {
    pub host: String,
    pub port: u16,
    pub username: String,
    #[serde(default)]
    pub server_key: String,
    #[serde(default)]
    pub use_key: bool,
    #[serde(default)]
    pub key_label: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedPc {
    pub id: String,
    #[serde(default)]
    pub name: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    #[serde(default)]
    pub server_key: String,
    #[serde(default)]
    pub use_pin: bool,
    #[serde(default)]
    pub use_key: bool,
    #[serde(default)]
    pub key_label: Option<String>,
    #[serde(default)]
    pub jump: Option<SavedJump>,
    #[serde(default = "default_true")]
    pub herdr_enabled: bool,
    #[serde(default)]
    pub herdr_session: Option<String>,
}

fn default_true() -> bool {
    true
}

impl SavedPc {
    pub fn display_name(&self) -> &str {
        if !self.name.trim().is_empty() {
            self.name.trim()
        } else if !self.host.trim().is_empty() {
            self.host.trim()
        } else {
            "unnamed pc"
        }
    }

    pub fn route_label(&self) -> String {
        match &self.jump {
            Some(j) if !j.host.trim().is_empty() => format!("jump: {}", j.host.trim()),
            _ => "direct".into(),
        }
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredKey {
    pub label: String,
    pub private_key_openssh: String,
}

impl std::fmt::Debug for StoredKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StoredKey")
            .field("label", &self.label)
            .field("private_key_openssh", &"<redacted>")
            .finish()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredKnownHost {
    pub host: String,
    pub port: u16,
    pub public_key: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredQuickReply {
    pub icon: String,
    pub label: String,
    pub text: String,
    pub auto_send: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CollieStore {
    pub version: u8,
    #[serde(default)]
    pub pcs: Vec<SavedPc>,
    #[serde(default)]
    pub active_pc_idx: Option<usize>,
    #[serde(default)]
    pub keys: Vec<StoredKey>,
    #[serde(default)]
    pub active_key_idx: Option<usize>,
    #[serde(default)]
    pub trusted_hosts: Vec<StoredKnownHost>,
    #[serde(default)]
    pub quick_replies: Vec<StoredQuickReply>,
    #[serde(default)]
    pub theme_id: Option<String>,
    #[serde(default)]
    pub appearance: Option<String>,
    #[serde(default)]
    pub terminal_font_size: Option<f32>,
    #[serde(default)]
    pub auto_connect_pc_id: Option<String>,
    #[serde(default)]
    pub last_session_id: Option<String>,
    #[serde(default)]
    pub active_tunnel_targets: Vec<String>,
    #[serde(default)]
    pub confirm_close_session: bool,
    #[serde(default)]
    pub keep_screen_on: bool,
    #[serde(default)]
    pub session_font_sizes: BTreeMap<String, f32>,
    #[serde(default)]
    pub session_aliases: BTreeMap<String, String>,
    #[serde(default)]
    pub manual_pins: BTreeMap<String, bool>,
    #[serde(default)]
    pub session_parents: BTreeMap<String, String>,
    #[serde(default)]
    pub pinned_order: Vec<String>,
    #[serde(default)]
    pub collapsed_parents: Vec<String>,
    #[serde(default)]
    pub seen_tutorial: bool,
    #[serde(default)]
    pub left_handed: bool,
}

impl Default for CollieStore {
    fn default() -> Self {
        Self {
            version: STORE_VERSION,
            pcs: Vec::new(),
            active_pc_idx: None,
            keys: Vec::new(),
            active_key_idx: None,
            trusted_hosts: Vec::new(),
            quick_replies: Vec::new(),
            theme_id: None,
            appearance: None,
            terminal_font_size: None,
            auto_connect_pc_id: None,
            last_session_id: None,
            active_tunnel_targets: Vec::new(),
            confirm_close_session: false,
            keep_screen_on: false,
            session_font_sizes: BTreeMap::new(),
            session_aliases: BTreeMap::new(),
            manual_pins: BTreeMap::new(),
            session_parents: BTreeMap::new(),
            pinned_order: Vec::new(),
            collapsed_parents: Vec::new(),
            seen_tutorial: false,
            left_handed: false,
        }
    }
}

impl CollieStore {
    pub fn file_path(dir: &Path) -> PathBuf {
        dir.join(STORE_FILE_NAME)
    }

    pub fn load_from_dir(dir: &Path) -> Result<Option<Self>, String> {
        let path = Self::file_path(dir);
        let meta = match fs::metadata(&path) {
            Ok(m) => m,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(err) => return Err(format!("Could not stat Collie store: {err}")),
        };
        if meta.len() > MAX_STORE_BYTES as u64 {
            return Err("Collie store file exceeds 2 MiB limit.".into());
        }
        let bytes = match fs::read(&path) {
            Ok(b) => b,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(err) => return Err(format!("Could not read Collie store: {err}")),
        };
        if bytes.len() > MAX_STORE_BYTES {
            return Err("Collie store file exceeds 2 MiB limit.".into());
        }
        let store: Self = serde_json::from_slice(&bytes)
            .map_err(|err| format!("Could not parse Collie store: {err}"))?;
        if store.version != STORE_VERSION {
            return Err(format!("Unsupported Collie store version {}.", store.version));
        }
        Ok(Some(store))
    }

    pub fn save_to_dir(&self, dir: &Path) -> Result<(), String> {
        fs::create_dir_all(dir)
            .map_err(|err| format!("Could not create Collie data dir: {err}"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o700));
        }
        let payload = serde_json::to_vec_pretty(self)
            .map_err(|err| format!("Could not encode Collie store: {err}"))?;
        let final_path = Self::file_path(dir);
        let tmp_path = dir.join(format!("{STORE_FILE_NAME}.tmp"));

        let mut opts = fs::OpenOptions::new();
        opts.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut file = opts
            .open(&tmp_path)
            .map_err(|err| format!("Could not open temp store file: {err}"))?;
        file.write_all(&payload)
            .map_err(|err| format!("Could not write store file: {err}"))?;
        file.sync_all()
            .map_err(|err| format!("Could not flush store file: {err}"))?;
        drop(file);

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&tmp_path, fs::Permissions::from_mode(0o600));
        }
        fs::rename(&tmp_path, &final_path)
            .map_err(|err| format!("Could not commit Collie store: {err}"))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{KeyAlgorithm, LoginKey};

    #[test]
    fn round_trips_pcs_keys_known_hosts_and_prefs_atomically() {
        let dir = std::env::temp_dir().join(format!(
            "collie-store-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        assert_eq!(CollieStore::load_from_dir(&dir).unwrap(), None);

        let key = LoginKey::generate_with(KeyAlgorithm::Ed25519).unwrap();
        let pub_before = key.public_key().unwrap();
        let pem = key.to_openssh_private_key().unwrap();

        let store = CollieStore {
            version: STORE_VERSION,
            pcs: vec![
                SavedPc {
                    id: "pc-1".into(),
                    name: "lappy".into(),
                    host: "workstation.local".into(),
                    port: 22,
                    username: "dev".into(),
                    server_key: String::new(),
                    use_pin: false,
                    use_key: true,
                    key_label: Some("main-ed25519".into()),
                    jump: Some(SavedJump {
                        host: "bastion.example".into(),
                        port: 2222,
                        username: "jump".into(),
                        server_key: String::new(),
                        use_key: true,
                        key_label: Some("main-ed25519".into()),
                    }),
                    herdr_enabled: true,
                    herdr_session: Some(String::new()),
                },
                SavedPc {
                    id: "pc-2".into(),
                    name: String::new(),
                    host: "100.64.0.10".into(),
                    port: 22,
                    username: "root".into(),
                    server_key: "ssh-ed25519 AAAAtest".into(),
                    use_pin: true,
                    use_key: false,
                    key_label: None,
                    jump: None,
                    herdr_enabled: false,
                    herdr_session: None,
                },
            ],
            active_pc_idx: Some(1),
            keys: vec![StoredKey {
                label: "main-ed25519".into(),
                private_key_openssh: pem,
            }],
            active_key_idx: Some(0),
            trusted_hosts: vec![StoredKnownHost {
                host: "workstation.local".into(),
                port: 22,
                public_key: pub_before.clone(),
            }],
            quick_replies: vec![StoredQuickReply {
                icon: "\u{f00c}".into(),
                label: "y".into(),
                text: "y".into(),
                auto_send: true,
            }],
            theme_id: Some("gruvbox".into()),
            appearance: Some("dark".into()),
            terminal_font_size: Some(12.5),
            auto_connect_pc_id: Some("pc-1".into()),
            last_session_id: Some("herdr:pane-1".into()),
            active_tunnel_targets: vec!["http://127.0.0.1:4321".into()],
            confirm_close_session: false,
            keep_screen_on: false,
            session_font_sizes: BTreeMap::from([("herdr:pane-1".into(), 9.2)]),
            session_aliases: BTreeMap::from([("herdr:pane-1".into(), "api-main".into())]),
            manual_pins: BTreeMap::from([("herdr:pane-1".into(), true)]),
            session_parents: BTreeMap::from([("herdr:pane-2".into(), "herdr:pane-1".into())]),
            pinned_order: vec!["herdr:pane-1".into(), "herdr:pane-2".into()],
            collapsed_parents: vec!["herdr:pane-1".into()],
            seen_tutorial: true,
            left_handed: true,
        };

        store.save_to_dir(&dir).unwrap();
        let loaded = CollieStore::load_from_dir(&dir).unwrap().unwrap();
        assert_eq!(loaded, store);

        let restored_key =
            LoginKey::from_private_key(&loaded.keys[0].private_key_openssh, None).unwrap();
        assert_eq!(restored_key.public_key().unwrap(), pub_before);

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(CollieStore::file_path(&dir))
                .unwrap()
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(mode, 0o600);
        }

        let _ = fs::remove_dir_all(&dir);
    }
}
