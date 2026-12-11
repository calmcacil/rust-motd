use super::{discover, label, metadata, read};
use crate::domain::Settings;
use rustix::fs::OFlags;
use std::fs::{self, File, Metadata, OpenOptions, Permissions};
use std::io::{self, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use tempfile::NamedTempFile;

pub(crate) struct EditTarget {
    path: PathBuf,
    directory: File,
    original: Option<Metadata>,
}

fn parent(path: &Path) -> &Path {
    path.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

fn preflight(dir: &Path) -> io::Result<File> {
    fs::create_dir_all(dir)?;
    let directory = OpenOptions::new()
        .read(true)
        .custom_flags(OFlags::DIRECTORY.bits() as i32)
        .open(dir)?;
    NamedTempFile::new_in(dir)?.close()?;
    Ok(directory)
}

pub(crate) fn resolve_edit(path: Option<&Path>) -> Result<(EditTarget, Settings), String> {
    let (path, exists) = discover(path, false, true)?;
    let dir = parent(&path);
    let directory = preflight(dir).map_err(|e| format!(
        "Cannot write to {}: {e}\nCreate the file manually or use a writable path with -config.", label(dir)
    ))?;
    let (settings, original) = if exists {
        let (settings, meta) =
            read(&path, false, true).map_err(|e| format!("Error loading configuration: {e}"))?;
        (settings, Some(meta))
    } else {
        (Settings::default(), None)
    };
    Ok((
        EditTarget {
            path,
            directory,
            original,
        },
        settings,
    ))
}

fn identity(meta: &Metadata) -> (u64, u64) {
    (meta.dev(), meta.ino())
}

fn revision(meta: &Metadata) -> ((u64, u64), i64, i64, u64) {
    (identity(meta), meta.ctime(), meta.ctime_nsec(), meta.len())
}

impl EditTarget {
    pub(crate) fn label(&self) -> String {
        label(&self.path)
    }
    pub(crate) fn exists(&self) -> bool {
        self.original.is_some()
    }

    pub(crate) fn save(self, settings: &Settings) -> io::Result<()> {
        let dir = parent(&self.path);
        let mut temp = NamedTempFile::new_in(dir)?;
        temp.as_file()
            .set_permissions(Permissions::from_mode(0o600))?;
        serde_json::to_writer_pretty(&mut temp, settings)?;
        writeln!(temp)?;
        temp.flush()?;
        temp.as_file().sync_all()?;
        let temp = temp.into_temp_path();

        // The directory stays put across renames. Lock only for the compare-and-replace.
        self.directory.lock()?;
        if identity(&self.directory.metadata()?) != identity(&fs::metadata(dir)?)
            || self.original.as_ref().map(revision) != metadata(&self.path)?.as_ref().map(revision)
        {
            return Err(io::Error::other(format!(
                "{} changed during configuration; reopen it and try again",
                self.label()
            )));
        }
        if self.exists() {
            temp.persist(&self.path)?;
        } else {
            temp.persist_noclobber(&self.path)?;
        }
        self.directory.sync_all().map_err(|e| {
            io::Error::other(format!(
                "{} committed but durability uncertain: failed to sync directory: {e}",
                self.label()
            ))
        })
    }
}
