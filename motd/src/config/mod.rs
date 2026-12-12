mod check;
mod decode;
mod edit;

pub use check::check;
pub(crate) use edit::resolve_edit;

use crate::domain::Settings;
use crate::io::{clean, debug};
use rustix::fs::OFlags;
use std::env;
use std::fs::{self, Metadata, OpenOptions};
use std::io::{self, Read};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

pub enum ConfigError {
    Legacy {
        legacy: String,
        replacement: String,
        fallback: Option<String>,
    },
    Unwritable(String),
    Save(String),
    Other(String),
}

impl From<String> for ConfigError {
    fn from(message: String) -> Self {
        Self::Other(message)
    }
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Legacy { legacy, .. } => write!(f, "legacy YAML config detected at {legacy}"),
            Self::Unwritable(path) => write!(f, "Cannot write to {path}"),
            Self::Save(message) => write!(f, "Error saving configuration: {message}"),
            Self::Other(message) => f.write_str(message),
        }
    }
}

pub fn load(
    path: Option<&Path>,
    no_config: bool,
    debug_enabled: bool,
) -> Result<Settings, ConfigError> {
    if no_config {
        debug(debug_enabled, "Config loading skipped by -no-config");
        debug(debug_enabled, "Using system-only defaults");
        return Ok(Settings::default());
    }
    let (path, exists) = discover(path, debug_enabled, false)?;
    let settings = if exists {
        read(&path, debug_enabled, false)?.0
    } else {
        debug(
            debug_enabled,
            "No JSON configuration found; continuing with system-only defaults",
        );
        Settings::default()
    };
    debug(debug_enabled, "Runtime configuration ready");
    Ok(settings)
}

fn label(path: &Path) -> String {
    clean(&path.to_string_lossy())
}

fn metadata(path: &Path) -> io::Result<Option<Metadata>> {
    match fs::symlink_metadata(path) {
        Ok(meta) => Ok(Some(meta)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

fn discover(
    path: Option<&Path>,
    debug_enabled: bool,
    editing: bool,
) -> Result<(PathBuf, bool), ConfigError> {
    let exists = |path: &Path| {
        metadata(path).map(|m| m.is_some()).map_err(|e| {
            let mut error = format!("failed to stat config file {}: {e}", label(path));
            if editing {
                error.push_str("; use a writable path with -config.");
            }
            error
        })
    };
    if let Some(path) = path.filter(|p| !p.to_string_lossy().trim().is_empty()) {
        let found = exists(path)?;
        if !found && !editing {
            return Err(format!("explicit config file does not exist: {}", label(path)).into());
        }
        return Ok((path.to_owned(), found));
    }

    let mut paths = Vec::new();
    if let Some(home) = env::var_os("HOME").filter(|s| !s.is_empty()) {
        paths.push(PathBuf::from(home).join(".config/motd/config.json"));
    }
    paths.push(PathBuf::from("/opt/motd/config.json"));
    for path in &paths {
        if exists(path)? {
            return Ok((path.clone(), true));
        }
    }
    debug(debug_enabled, "No JSON config files found");
    for path in &paths {
        for extension in ["yml", "yaml"] {
            let legacy = path.with_extension(extension);
            if exists(&legacy)? {
                return Err(ConfigError::Legacy {
                    legacy: label(&legacy),
                    replacement: label(path),
                    fallback: paths.get(1).map(|p| label(p)),
                });
            }
        }
    }
    Ok((paths.remove(0), false))
}

fn read(path: &Path, debug_enabled: bool, editing: bool) -> Result<(Settings, Metadata), String> {
    let name = label(path);
    let failure = |e| format!("failed to read config file {name}: {e}");
    let not_regular = || format!("config file path is not a regular file: {name}");
    let mut flags = OFlags::NONBLOCK | OFlags::NOCTTY;
    if editing {
        flags |= OFlags::NOFOLLOW;
        if fs::symlink_metadata(path).map_err(failure)?.is_symlink() {
            return Err(format!(
                "refusing to edit symlink {name}; use -config with its real target"
            ));
        }
    }
    if !fs::metadata(path).map_err(failure)?.is_file() {
        return Err(not_regular());
    }
    debug(
        debug_enabled,
        format_args!("Loading JSON config from: {name}"),
    );
    let mut file = OpenOptions::new()
        .read(true)
        .custom_flags(flags.bits() as i32)
        .open(path)
        .map_err(|e| {
            if e.kind() == io::ErrorKind::PermissionDenied {
                format!("failed to read config file {name}: open {name}: permission denied")
            } else {
                failure(e)
            }
        })?;
    let meta = file.metadata().map_err(failure)?;
    if !meta.is_file() {
        return Err(not_regular());
    }
    let mut data = Vec::new();
    file.read_to_end(&mut data).map_err(failure)?;
    let settings =
        decode::decode(&data).map_err(|e| format!("failed to parse JSON config {name}: {e}"))?;
    debug(
        debug_enabled,
        format_args!("Successfully loaded JSON config from: {name}"),
    );
    Ok((settings, meta))
}
