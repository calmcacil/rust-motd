use anyhow::{Context, Result, ensure};
use nix::{
    libc,
    unistd::{Gid, Uid, fchown},
};
use std::{
    fs::{self, File, Metadata, Permissions},
    io::{ErrorKind, Read, Write},
    os::{
        fd::AsRawFd,
        unix::{
            fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt},
            process::CommandExt,
        },
    },
    path::{Component, Path, PathBuf},
    process::Command,
};
use tempfile::NamedTempFile;

pub fn absolute(path: &Path) -> Result<&str> {
    let text = path.to_str().context("expected UTF-8 path")?;
    ensure!(
        path.is_absolute()
            && !text.chars().any(char::is_control)
            && !text
                .split('/')
                .skip(1)
                .any(|part| matches!(part, "" | "." | "..")),
        "expected clean absolute path: {path:?}"
    );
    Ok(text)
}

pub fn anchored(dir: &File) -> PathBuf {
    PathBuf::from(format!("/proc/self/fd/{}", dir.as_raw_fd()))
}

fn open_dir(path: &Path) -> std::io::Result<File> {
    File::options()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
        .open(path)
}

// Pin every component before descending. A workload-owned ancestor must never
// redirect a privileged operation through a symlink, even during replacement.
pub fn directory(path: &Path, owner: Option<Uid>, create: Option<Gid>) -> Result<Option<File>> {
    walk(path, owner, create, false)
}

pub fn config_parent(path: &Path) -> Result<Option<File>> {
    walk(path, None, None, true)
}

fn walk(
    path: &Path,
    mut owner: Option<Uid>,
    create: Option<Gid>,
    infer: bool,
) -> Result<Option<File>> {
    let mut dir = open_dir(Path::new("/"))?;
    for part in path.components().skip(1) {
        let Component::Normal(name) = part else {
            anyhow::bail!("unsafe path: {path:?}")
        };
        let child = anchored(&dir).join(name);
        let next = match open_dir(&child) {
            Err(e) if e.kind() == ErrorKind::NotFound => {
                let Some(group) = create else { return Ok(None) };
                if dir.metadata()?.uid() == 0 {
                    fs::DirBuilder::new().mode(0o700).create(&child)?;
                    let new = open_dir(&child)?;
                    fchown(&new, owner, Some(group))?;
                    new
                } else {
                    // Never chown an entry that the workload can swap before open.
                    let user = owner.context("missing directory owner")?;
                    let status = Command::new("/usr/bin/mkdir")
                        .env_clear()
                        .current_dir(anchored(&dir))
                        .uid(user.as_raw())
                        .gid(group.as_raw())
                        .args(["-m", "0700", "--"])
                        .arg(name)
                        .status()?;
                    ensure!(
                        status.success(),
                        "create directory {path:?} as {user}: {status}"
                    );
                    open_dir(&child)?
                }
            }
            result => {
                result.with_context(|| format!("open directory {path:?} without symlinks"))?
            }
        };
        let m = next.metadata()?;
        if infer && m.uid() != 0 {
            owner.get_or_insert(Uid::from_raw(m.uid()));
        }
        ensure!(
            (m.uid() == 0 || Some(Uid::from_raw(m.uid())) == owner) && m.mode() & 0o022 == 0,
            "unsafe directory ownership or permissions: {path:?} at {name:?}"
        );
        dir = next;
    }
    Ok(Some(dir))
}

pub fn trusted(path: &Path) -> Result<File> {
    directory(path, None, None)?.with_context(|| format!("missing trusted directory {path:?}"))
}

pub fn executable(path: &Path) -> Result<()> {
    absolute(path)?;
    let dir = trusted(path.parent().unwrap())?;
    let m = anchored(&dir)
        .join(path.file_name().unwrap())
        .symlink_metadata()
        .with_context(|| format!("missing executable {path:?}"))?;
    ensure!(
        m.is_file() && m.uid() == 0 && m.mode() & 0o6022 == 0 && m.mode() & 0o111 != 0,
        "expected trusted root-owned executable: {path:?}"
    );
    Ok(())
}

pub struct Saved {
    pub data: Vec<u8>,
    pub meta: Metadata,
}

pub fn read(path: &Path) -> Result<Option<Saved>> {
    let file = match File::options()
        .read(true)
        .custom_flags(libc::O_PATH | libc::O_NOFOLLOW)
        .open(path)
    {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        result => result?,
    };
    let meta = file.metadata()?;
    ensure!(
        meta.is_file() && meta.nlink() == 1 && meta.mode() & 0o7022 == 0,
        "unsafe file {path:?}"
    );
    let mut data = Vec::new();
    File::open(anchored(&file))?
        .take(65537)
        .read_to_end(&mut data)?;
    ensure!(data.len() <= 65536, "oversized file {path:?}");
    Ok(Some(Saved { data, meta }))
}

pub struct Entry {
    parent: File,
    path: PathBuf,
    pub prior: Option<Saved>,
    changed: bool,
}

impl Entry {
    pub fn open(path: &Path, parent: File) -> Result<Self> {
        let name = anchored(&parent).join(path.file_name().context("missing filename")?);
        let prior = read(&name).with_context(|| format!("inspect {path:?}"))?;
        Ok(Self {
            parent,
            path: name,
            prior,
            changed: false,
        })
    }

    pub fn verify_parent(&self, dir: &File) -> Result<()> {
        ensure!(
            same(&self.parent.metadata()?, &dir.metadata()?),
            "config directory changed"
        );
        Ok(())
    }

    pub fn system(path: &str) -> Result<Self> {
        let path = Path::new(path);
        let entry = Self::open(path, trusted(path.parent().unwrap())?)?;
        ensure!(
            entry.prior.as_ref().is_none_or(|old| old.meta.uid() == 0),
            "untrusted system file {path:?}"
        );
        Ok(entry)
    }

    fn replace(&self, data: &[u8], uid: Uid, gid: Gid, mode: u32) -> Result<()> {
        let mut tmp = NamedTempFile::new_in(self.path.parent().unwrap())?;
        tmp.write_all(data)?;
        fchown(tmp.as_file(), Some(uid), Some(gid))?;
        tmp.as_file()
            .set_permissions(Permissions::from_mode(mode))?;
        tmp.as_file().sync_all()?;
        tmp.persist(&self.path)?;
        Ok(())
    }

    pub fn write(&mut self, data: &[u8], uid: Uid, gid: Gid, mode: u32) -> Result<()> {
        self.replace(data, uid, gid, mode)?;
        self.changed = true;
        Ok(())
    }

    pub fn remove(&mut self) -> Result<()> {
        if let Some(old) = &self.prior {
            let m = self.path.symlink_metadata()?;
            ensure!(
                same(&m, &old.meta),
                "file changed during removal: {:?}",
                self.path
            );
            fs::remove_file(&self.path)?;
            self.changed = true;
        }
        Ok(())
    }

    pub fn restore(&self) -> Result<()> {
        if self.changed {
            if let Some(old) = &self.prior {
                self.replace(
                    &old.data,
                    Uid::from_raw(old.meta.uid()),
                    Gid::from_raw(old.meta.gid()),
                    old.meta.mode() & 0o777,
                )?;
            } else {
                fs::remove_file(&self.path)?;
            }
        }
        Ok(())
    }
}

pub fn same(a: &Metadata, b: &Metadata) -> bool {
    a.dev() == b.dev() && a.ino() == b.ino()
}
