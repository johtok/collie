//! Versioned connection settings. SSH credentials are not part of this format.

use russh::keys::PublicKey;
use serde::{Deserialize, Serialize};

pub const PROFILE_VERSION: u8 = 1;
const MAX_JSON_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LoginMode {
    Password,
    Key,
}

#[derive(Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Address {
    pub host: String,
    pub port: u16,
    pub username: String,
    #[serde(default)]
    pub server_key: String,
}

#[derive(Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Diagnostics {
    pub login_public_key: Option<String>,
    pub last_ssh_result: Option<String>,
}

#[derive(Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub version: u8,
    pub target: Address,
    pub login: LoginMode,
    pub jump: Option<Address>,
    pub herdr_session: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diagnostics: Option<Diagnostics>,
}

impl Address {
    fn validate(&mut self, label: &str) -> Result<(), String> {
        self.host = self.host.trim().to_owned();
        self.username = self.username.trim().to_owned();
        let address_field = |s: &str| {
            !s.is_empty()
                && s.len() <= 255
                && !s
                    .chars()
                    .any(|c| c.is_whitespace() || c.is_control() || c == '/')
        };
        if !address_field(&self.host) || !address_field(&self.username) || self.port == 0 {
            return Err(format!("{label}: enter a host, username, and valid port."));
        }
        // Server key is optional (blank = TOFU on first connect). If provided, validate strictly.
        let trimmed_key = self.server_key.trim();
        if trimmed_key.is_empty() {
            self.server_key.clear();
        } else {
            self.server_key = clean_public_key(trimmed_key)
                .ok_or_else(|| format!("{label}: enter a valid SSH server public key."))?;
        }
        Ok(())
    }
}

fn clean_public_key(value: &str) -> Option<String> {
    let (algorithm, body) = crate::parse_public_key(value)?;
    if value.contains('\n') || value.contains('\r') {
        return None;
    }
    let line = format!("{algorithm} {body}");
    PublicKey::from_openssh(&line).ok()?;
    Some(line)
}

impl Profile {
    pub fn from_json(text: &str) -> Result<Self, String> {
        if text.len() > MAX_JSON_BYTES {
            return Err("JSON profile exceeds 64 KiB.".into());
        }
        let mut profile: Self = serde_json::from_str(text).map_err(|error| {
            format!("Invalid Collie JSON at line {}, column {}. Check the profile format; secrets are not accepted.", error.line(), error.column())
        })?;
        // An imported report cannot choose an identity or set the current diagnostic status.
        profile.diagnostics = None;
        profile.validate()?;
        Ok(profile)
    }

    pub fn to_json(mut self) -> Result<String, String> {
        self.validate()?;
        if let Some(report) = &mut self.diagnostics {
            report.login_public_key = report
                .login_public_key
                .as_deref()
                .and_then(clean_public_key);
        }
        serde_json::to_string_pretty(&self).map_err(|_| "Could not export JSON.".into())
    }

    fn validate(&mut self) -> Result<(), String> {
        if self.version != PROFILE_VERSION {
            return Err("Unsupported Collie JSON profile version.".into());
        }
        self.target.validate("Target")?;
        if let Some(jump) = &mut self.jump {
            jump.validate("Jump host")?;
        }
        if let Some(session) = &mut self.herdr_session {
            if session.len() > 255 || session.chars().any(char::is_control) {
                return Err("Invalid Herdr session name.".into());
            }
            *session = session.trim().to_owned();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PUBLIC_KEY: &str =
        "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAICn80MCyjDrR9FvMfBtFVU+x+DlV/zJEYFV6vF0eAKma";

    fn profile() -> Profile {
        let address = |host: &str, port| Address {
            host: host.into(),
            port,
            username: "operator".into(),
            server_key: format!("{PUBLIC_KEY} discard-comment"),
        };
        Profile {
            version: PROFILE_VERSION,
            target: address("host.example", 22),
            login: LoginMode::Key,
            jump: Some(address("jump.example", 2222)),
            herdr_session: Some(String::new()),
            diagnostics: None,
        }
    }

    #[test]
    fn round_trips_connection_settings_without_secret_material() {
        let mut source = profile();
        source.diagnostics = Some(Diagnostics {
            login_public_key: Some(PUBLIC_KEY.into()),
            last_ssh_result: Some("Host key mismatch".into()),
        });
        let text = source.to_json().unwrap();
        assert!(text.contains("Host key mismatch"));
        assert!(text.contains("login_public_key"));
        assert!(!text.contains("discard-comment"));
        assert!(!text.contains("private_key"));
        assert!(!text.contains("password"));
        let decoded = Profile::from_json(&text).unwrap();
        assert_eq!(decoded.target.port, 22);
        assert_eq!(decoded.target.server_key, PUBLIC_KEY);
        assert_eq!(decoded.login, LoginMode::Key);
        assert_eq!(decoded.jump.unwrap().port, 2222);
        assert_eq!(decoded.herdr_session.as_deref(), Some(""));
        assert!(decoded.diagnostics.is_none());
    }

    #[test]
    fn refuses_credentials_bad_pins_and_bad_versions() {
        let text = profile().to_json().unwrap();
        for entry in [
            r#""password": "never load me","#,
            r#""private_key": "never load me","#,
        ] {
            assert!(Profile::from_json(&text.replacen('{', &format!("{{{entry}"), 1)).is_err());
        }
        assert!(Profile::from_json(&text.replace("\"version\": 1", "\"version\": 2")).is_err());
        assert!(
            Profile::from_json(&text.replace(PUBLIC_KEY, "-----BEGIN OPENSSH PRIVATE KEY-----"))
                .is_err()
        );
        assert!(Profile::from_json(&text.replace("\"port\": 22", "\"port\": 0")).is_err());
    }

    #[test]
    fn allows_omitted_or_blank_server_key_for_tofu() {
        let json = r#"{
            "version": 1,
            "target": { "host": "192.168.1.10", "port": 22, "username": "dev" },
            "login": "password",
            "jump": null,
            "herdr_session": null
        }"#;
        let decoded = Profile::from_json(json).unwrap();
        assert_eq!(decoded.target.server_key, "");
        let exported = decoded.to_json().unwrap();
        assert_eq!(Profile::from_json(&exported).unwrap().target.server_key, "");
    }
}
