use super::{release::Release, verify};
use std::env;
use std::fs::{self, File, Permissions};
use std::io::{self, Error};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::PathBuf;
use tempfile::{Builder, TempDir};

pub(super) struct Transaction {
    destination: PathBuf,
    current: File,
    directory: File,
    work: TempDir,
}

impl Transaction {
    pub fn begin() -> io::Result<Self> {
        let destination =
            env::current_exe().map_err(|e| Error::other(format!("resolve executable: {e}")))?;
        let parent = destination
            .parent()
            .ok_or_else(|| Error::other("executable has no parent"))?;
        let denied = |e| {
            Error::other(format!(
                "Cannot write to {}: {e}. Install motd in ~/.local/bin and add it to PATH.",
                parent.display()
            ))
        };
        let directory = File::open(parent).map_err(denied)?;
        // The directory remains locked even when the executable inode changes.
        directory
            .try_lock()
            .map_err(|e| Error::other(format!("update directory busy or cannot lock: {e}")))?;
        let current = File::open("/proc/self/exe")
            .map_err(|e| Error::other(format!("open current executable: {e}")))?;
        let work = Builder::new()
            .prefix(".motd-update-")
            .permissions(Permissions::from_mode(0o700))
            .tempdir_in(parent)
            .map_err(denied)?;
        let transaction = Self {
            destination,
            current,
            directory,
            work,
        };
        transaction.check_identity()?;
        Ok(transaction)
    }

    fn check_identity(&self) -> io::Result<()> {
        let running = self.current.metadata()?;
        let target = fs::symlink_metadata(&self.destination)
            .map_err(|e| Error::other(format!("check destination: {e}")))?;
        if (running.dev(), running.ino()) != (target.dev(), target.ino()) {
            return Err(Error::other(
                "executable changed during update; retry with the installed version",
            ));
        }
        Ok(())
    }

    pub fn install(mut self, release: &Release) -> io::Result<()> {
        // Download directly on the destination filesystem; no cross-device move.
        let staged = self.work.path().join("new");
        verify::stage(release, &staged).map_err(|e| Error::other(format!("stage update: {e}")))?;
        let backup = self.work.path().join("backup");
        self.backup(&backup)
            .map_err(|e| Error::other(format!("back up executable: {e}")))?;
        self.check_identity()?;
        fs::rename(&staged, &self.destination)
            .map_err(|e| Error::other(format!("replace executable: {e}; original retained")))?;
        if let Err(error) = self.directory.sync_all() {
            if let Err(rollback) = fs::rename(&backup, &self.destination) {
                let _ = self.work.keep();
                return Err(Error::other(format!(
                    "sync replacement: {error}; rollback failed: {rollback}; backup retained at {}",
                    backup.display()
                )));
            }
            self.directory.sync_all().map_err(|rollback| {
                Error::other(format!(
                    "sync replacement: {error}; restored original but sync failed: {rollback}"
                ))
            })?;
            return Err(Error::other(format!(
                "sync replacement: {error}; restored original"
            )));
        }
        Ok(())
    }

    fn backup(&mut self, path: &std::path::Path) -> io::Result<()> {
        let mut backup = File::create_new(path)?;
        let original = self.current.metadata()?;
        if io::copy(&mut self.current, &mut backup)? != original.len() {
            return Err(Error::other("incomplete backup"));
        }
        backup.set_permissions(Permissions::from_mode(original.mode() & 0o777))?;
        backup.sync_all()?;
        File::open(self.work.path())?.sync_all()?;
        self.directory.sync_all()
    }
}
