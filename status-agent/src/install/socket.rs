use super::files::{absolute, anchored, directory, read, same};
use anyhow::{Context, Result, ensure};
use nix::unistd::{Gid, Uid};
use std::{
    fs::{self, File, Permissions},
    io::ErrorKind,
    os::unix::{
        fs::{FileTypeExt, MetadataExt, PermissionsExt},
        net::UnixStream,
    },
    path::{Path, PathBuf},
};

const DEFAULT_DIR: &str = "/run/motd-status";

fn parent(path: &Path) -> Result<PathBuf> {
    ensure!(absolute(path)?.len() < 108, "socket path too long");
    let parent = path.parent().unwrap();
    let parent = if let Ok(rest) = parent.strip_prefix("/var/run") {
        ensure!(
            fs::canonicalize("/var/run")? == Path::new("/run"),
            "unexpected /var/run location"
        );
        Path::new("/run").join(rest)
    } else {
        parent.to_owned()
    };
    ensure!(
        parent.components().count() >= 3,
        "socket path must include a dedicated parent directory: {path:?}"
    );
    Ok(parent)
}

fn dedicated(dir: &File, uid: Uid, gid: Gid) -> Result<()> {
    let m = dir.metadata()?;
    ensure!(
        m.uid() == uid.as_raw() && m.gid() == gid.as_raw() && m.mode() & 0o7777 == 0o2750,
        "socket directory must be dedicated, owned by {uid}:{gid} with mode 02750"
    );
    Ok(())
}

pub fn prepare(path: &Path, uid: Uid, gid: Gid) -> Result<()> {
    let parent = parent(path)?;
    if let Some(dir) = directory(Path::new(DEFAULT_DIR), Some(uid), None)? {
        dedicated(&dir, uid, gid).context(DEFAULT_DIR)?;
    }
    if parent != Path::new(DEFAULT_DIR) {
        if let Some(dir) = directory(&parent, Some(uid), None)? {
            dedicated(&dir, uid, gid).with_context(|| format!("inspect {parent:?}"))?;
        } else {
            let base = parent.parent().unwrap();
            directory(base, Some(uid), None)?
                .with_context(|| format!("provision {base:?} before installing"))?;
            let dir = directory(&parent, Some(uid), Some(gid))?.unwrap();
            ensure!(
                dir.metadata()?.uid() == uid.as_raw(),
                "socket directory changed"
            );
            dir.set_permissions(Permissions::from_mode(0o2750))?;
            dedicated(&dir, uid, gid)?;
        }
        eprintln!(
            "ensure {parent:?} is provisioned after reboot; tmpfiles manages only {DEFAULT_DIR}"
        );
    }
    Ok(())
}

// Only the root-owned unit supplies this path. The service usually removes
// both entries on SIGTERM; a stale pair needs independent proof of ownership.
pub fn cleanup(path: &Path, uid: Uid) -> Result<()> {
    let Some(dir) = directory(&parent(path)?, Some(uid), None)? else {
        return Ok(());
    };
    let name = path.file_name().unwrap();
    let socket = anchored(&dir).join(name);
    let m = match socket.symlink_metadata() {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        result => result?,
    };
    ensure!(
        dir.metadata()?.uid() == uid.as_raw()
            && m.file_type().is_socket()
            && m.uid() == uid.as_raw(),
        "unowned socket at {path:?}"
    );
    let marker = anchored(&dir).join(format!("{}.owner", name.to_string_lossy()));
    let saved = read(&marker)?.context("missing socket ownership marker")?;
    ensure!(
        saved.meta.uid() == uid.as_raw()
            && saved.meta.mode() & 0o777 == 0o600
            && saved.data == format!("{}:{}", m.dev(), m.ino()).as_bytes(),
        "invalid socket marker for {path:?}"
    );
    ensure!(
        matches!(UnixStream::connect(&socket), Err(e) if e.kind() == ErrorKind::ConnectionRefused),
        "socket may still be active at {path:?}"
    );
    ensure!(same(&socket.symlink_metadata()?, &m), "socket replaced");
    fs::remove_file(socket)?;
    ensure!(
        same(&marker.symlink_metadata()?, &saved.meta),
        "marker replaced"
    );
    fs::remove_file(marker)?;
    Ok(())
}
