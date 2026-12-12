use rustix::fs::{Mode, OFlags, open, openat};
use std::fs::{File, Metadata};
use std::io::Read;
use std::os::unix::fs::MetadataExt;

const DIRECTORY: &str = "/var/lib/motd-drive-health";
use motd_protocol::drives::MAX_BYTES;

fn trusted_metadata(file: &File, name: &str) -> Result<Metadata, String> {
    let meta = file.metadata().map_err(|e| format!("stat {name}: {e}"))?;
    if meta.uid() != 0 || meta.mode() & 0o022 != 0 {
        return Err(format!("{name} is not trusted"));
    }
    Ok(meta)
}

pub(super) fn read() -> Result<String, String> {
    let flags = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW;
    let dir = open(DIRECTORY, flags | OFlags::DIRECTORY, Mode::empty())
        .map(File::from)
        .map_err(|e| format!("open state directory: {e}"))?;
    trusted_metadata(&dir, "state directory")?;

    let file = openat(&dir, "status.json", flags | OFlags::NONBLOCK, Mode::empty())
        .map(File::from)
        .map_err(|e| format!("open snapshot: {e}"))?;
    let meta = trusted_metadata(&file, "snapshot")?;
    if !meta.is_file() || meta.len() > MAX_BYTES {
        return Err("snapshot metadata is unsafe".into());
    }

    let mut data = String::new();
    file.take(MAX_BYTES + 1)
        .read_to_string(&mut data)
        .map_err(|e| format!("read snapshot: {e}"))?;
    if data.len() as u64 > MAX_BYTES {
        return Err("snapshot exceeds size limit".into());
    }
    Ok(data)
}
