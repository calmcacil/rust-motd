use std::env;
use std::fs::File;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};
use nix::unistd::{AccessFlags, access};
use serde::{Deserialize, Serialize};

pub const GROUP: &str = "motd-status";
pub const SOCKET: &str = "/var/run/motd-status/agent.sock";

pub fn default_path(home: &Path) -> PathBuf {
    home.join(".config/motd-status-agent/config.json")
}

pub fn current_path() -> PathBuf {
    default_path(Path::new(&env::var_os("HOME").unwrap_or_default()))
}

pub fn executable(name: &str) -> Option<PathBuf> {
    env::split_paths(&env::var_os("PATH")?)
        .map(|dir| dir.join(name))
        .find(|path| path.is_file() && access(path, AccessFlags::X_OK).is_ok())
        .filter(|path| path.is_absolute())
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Config {
    pub user: String,
    pub group: String,
    pub socket_path: PathBuf,
    pub linger: bool,
}

impl Config {
    pub fn load(path: &Path) -> Result<Self> {
        let file = File::open(path).map_err(|e| {
            let reason = match e.kind() {
                std::io::ErrorKind::NotFound => "no such file or directory".to_owned(),
                std::io::ErrorKind::PermissionDenied => "permission denied".to_owned(),
                _ => e.to_string(),
            };
            anyhow::anyhow!("open {}: {reason}", path.display())
        })?;
        let mut document: serde_json::Value =
            match serde_json::from_reader(std::io::BufReader::new(file)) {
                Err(error) if error.is_eof() => bail!("parse config: unexpected end of JSON input"),
                result => result.context("parse config")?,
            };
        // Go accepts null for scalar fields and matches field names case-insensitively.
        if document.is_null() {
            document = serde_json::Value::Object(Default::default());
        }
        let fields = document
            .as_object_mut()
            .context("parse config: expected object")?;
        let mut normalized = serde_json::Map::new();
        for (key, value) in std::mem::take(fields) {
            if !value.is_null() {
                normalized.insert(key.to_ascii_lowercase(), value);
            }
        }
        let mut config: Self = serde_json::from_value(serde_json::Value::Object(normalized))
            .context("parse config")?;
        if config.group.is_empty() {
            config.group = GROUP.into();
        }
        if config.socket_path.as_os_str().is_empty() {
            config.socket_path = SOCKET.into();
        }
        Ok(config)
    }

    pub fn check(&self, user: Option<&str>) -> Result<()> {
        ensure!(
            self.socket_path.is_absolute(),
            "socket path must be absolute"
        );
        if let Some(user) = user.filter(|user| !user.is_empty())
            && !self.user.is_empty()
            && self.user != user
        {
            bail!(
                "requested user {user:?} does not match configured user {:?}",
                self.user
            );
        }
        for command in ["podman", "systemctl"] {
            ensure!(
                executable(command).is_some(),
                "{command} is not available in PATH"
            );
        }
        println!(
            "configuration is valid: socket={} group={} linger={}",
            self.socket_path.display(),
            self.group,
            self.linger
        );
        Ok(())
    }
}
