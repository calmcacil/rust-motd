use super::release::{Release, stable};
use rustix::fs::OFlags;
use semver::Version;
use serde::{Deserialize, Serialize};
use std::env;
use std::fs::{self, File};
use std::io::{self, Read};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use tempfile::NamedTempFile;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    checked_at: u64,
    latest: String,
}

pub(super) fn latest() -> Option<Version> {
    let path = location();
    if let Some(cached) = path.as_deref().and_then(read) {
        return Some(cached);
    }
    let latest = Release::lookup().ok()?.version;
    if let Some(path) = path {
        let _ = write(&path, &latest);
    }
    Some(latest)
}

fn location() -> Option<PathBuf> {
    let absolute = |name| {
        env::var_os(name)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    let base = absolute("XDG_CACHE_HOME").or_else(|| absolute("HOME").map(|p| p.join(".cache")))?;
    Some(base.join("rust-motd/motd-version-check"))
}

fn now() -> io::Result<u64> {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .map_err(io::Error::other)
}

fn read(path: &Path) -> Option<Version> {
    let file = File::options()
        .read(true)
        .custom_flags((OFlags::NOFOLLOW | OFlags::NONBLOCK).bits() as i32)
        .open(path)
        .ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    if file.take(4097).read_to_end(&mut bytes).ok()? > 4096 {
        return None;
    }
    let entry: Entry = serde_json::from_slice(&bytes).ok()?;
    if now().ok()?.checked_sub(entry.checked_at)? > 900 {
        return None;
    }
    stable(&entry.latest)
}

fn write(path: &Path, version: &Version) -> io::Result<()> {
    let dir = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    fs::create_dir_all(dir)?;
    let file = NamedTempFile::new_in(dir)?;
    serde_json::to_writer(
        &file,
        &Entry {
            checked_at: now()?,
            latest: version.to_string(),
        },
    )?;
    file.persist(path)?;
    Ok(())
}
