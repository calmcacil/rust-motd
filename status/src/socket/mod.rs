use std::fs::{self, DirBuilder, File, Metadata, OpenOptions};
use std::io::{ErrorKind, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{DirBuilderExt, FileTypeExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, bail, ensure};
use nix::libc::{O_DIRECTORY, O_NOFOLLOW, O_NONBLOCK, O_PATH};
use nix::sys::stat::{Mode, umask};
use nix::unistd::{Group, Uid};
use tokio::net::{UnixListener, UnixStream};
use tokio::signal::unix::{SignalKind, signal};
use tokio::time::timeout;

pub async fn serve(path: PathBuf, group: String, home: PathBuf) -> Result<()> {
    let mut interrupt = signal(SignalKind::interrupt())?;
    let mut terminate = signal(SignalKind::terminate())?;
    let gid = if group.is_empty() {
        None
    } else {
        Some(
            Group::from_name(&group)?
                .context("socket group not found")?
                .gid
                .as_raw(),
        )
    };
    let (listener, owner) = bind(&path, gid).await.context("prepare status socket")?;
    eprintln!("started socket={}", path.display());
    let result = crate::http::run(listener, home, async {
        tokio::select! {
            _ = interrupt.recv() => (),
            _ = terminate.recv() => (),
        }
    })
    .await;
    owner.remove().context("clean up status socket")?;
    result.context("serve status requests")
}

// Keep descriptors open so replacement entries cannot reuse the original inodes.
struct Entry {
    path: PathBuf,
    file: File,
    identity: String,
}

fn identity(info: &Metadata) -> String {
    format!("{}:{}", info.dev(), info.ino())
}

impl Entry {
    fn new(path: PathBuf, file: File) -> Result<Self> {
        let identity = identity(&file.metadata()?);
        Ok(Self {
            path,
            file,
            identity,
        })
    }

    fn check(&self) -> Result<()> {
        let info = self.path.symlink_metadata()?;
        ensure!(
            identity(&info) == self.identity
                && info.nlink() == 1
                && info.uid() == Uid::effective().as_raw(),
            "socket or ownership marker changed"
        );
        Ok(())
    }

    fn remove(&self) -> Result<()> {
        self.check()?;
        fs::remove_file(&self.path)?;
        Ok(())
    }
}

struct Owner {
    socket: Entry,
    marker: Entry,
}

impl Owner {
    fn publish(&mut self, gid: Option<u32>) -> Result<()> {
        self.marker.file.try_lock().context("lock socket marker")?;
        self.marker
            .file
            .set_permissions(fs::Permissions::from_mode(0o600))?;
        self.marker
            .file
            .write_all(self.socket.identity.as_bytes())?;
        self.check()?;
        let pinned = format!("/proc/self/fd/{}", self.socket.file.as_raw_fd());
        if gid.is_some() {
            std::os::unix::fs::chown(&pinned, None, gid)?;
        }
        fs::set_permissions(pinned, fs::Permissions::from_mode(0o660))?;
        Ok(())
    }

    fn check(&self) -> Result<()> {
        use std::os::unix::fs::FileExt;
        self.marker.check()?;
        let info = self.marker.file.metadata()?;
        ensure!(
            info.is_file() && info.mode() & 0o7777 == 0o600,
            "invalid socket marker"
        );
        let mut bytes = [0; 42]; // two decimal u64s, colon and one excess byte
        let n = self.marker.file.read_at(&mut bytes, 0)?;
        ensure!(
            &bytes[..n] == self.socket.identity.as_bytes(),
            "socket ownership mismatch"
        );
        self.socket.check()
    }

    fn remove(self) -> Result<()> {
        self.check()?;
        self.socket.remove()?;
        self.marker.remove()
    }
}

fn socket_entry(path: &Path) -> Result<Entry> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(O_PATH | O_NOFOLLOW)
        .open(path)?;
    ensure!(
        file.metadata()?.file_type().is_socket(),
        "refusing non-socket collision"
    );
    Entry::new(path.to_owned(), file)
}

async fn bind(path: &Path, gid: Option<u32>) -> Result<(UnixListener, Owner)> {
    ensure!(path.is_absolute(), "socket path must be absolute");
    let parent = path.parent().context("missing socket directory")?;
    DirBuilder::new()
        .recursive(true)
        .mode(0o750)
        .create(parent)?;
    let directory = OpenOptions::new()
        .read(true)
        .custom_flags(O_DIRECTORY | O_NOFOLLOW)
        .open(parent)?;
    directory.try_lock().context("socket directory busy")?;
    let mut marker_path = path.as_os_str().to_owned();
    marker_path.push(".owner");
    let marker_path = PathBuf::from(marker_path);
    match path.symlink_metadata() {
        Ok(_) => {
            let socket = socket_entry(path)?;
            let file = OpenOptions::new()
                .read(true)
                .custom_flags(O_NOFOLLOW | O_NONBLOCK)
                .open(&marker_path)
                .context("refusing unowned socket")?;
            // The listener can close before its owner finishes draining handlers.
            file.try_lock().context("socket owner still active")?;
            let old = Owner {
                socket,
                marker: Entry::new(marker_path.clone(), file)?,
            };
            old.check()?;
            match timeout(Duration::from_millis(100), UnixStream::connect(path)).await {
                Ok(Err(e)) if e.kind() == ErrorKind::ConnectionRefused => old.remove()?,
                Ok(Ok(_)) => bail!("another listener is active"),
                _ => bail!("cannot prove socket is stale"),
            }
        }
        Err(e) if e.kind() == ErrorKind::NotFound => (),
        Err(e) => return Err(e.into()),
    }

    // Bind before dispatching any work. Never yield with the process mask changed.
    let previous = umask(Mode::from_bits_truncate(0o177));
    let listener = UnixListener::bind(path);
    umask(previous);
    let listener = listener?;
    let socket = socket_entry(path)?;
    let marker = OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&marker_path)
        .context("create socket marker")
        .and_then(|file| Entry::new(marker_path, file));
    let marker = match marker {
        Ok(marker) => marker,
        Err(error) => {
            socket.remove()?;
            return Err(error);
        }
    };
    let mut owner = Owner { socket, marker };
    if let Err(error) = owner.publish(gid) {
        owner.socket.remove()?;
        owner.marker.remove()?;
        return Err(error);
    }
    Ok((listener, owner))
}
