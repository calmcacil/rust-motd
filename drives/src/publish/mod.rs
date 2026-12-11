use std::fs::{self, File, Permissions};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Context, Result, ensure};
use nix::fcntl::OFlag;
use serde::Serialize;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

use crate::Row;

const STATE_DIR: &str = "/var/lib/motd-drive-health";

#[derive(Serialize)]
struct Snapshot {
    schema_version: u8,
    observed_at: String,
    drives: Vec<Drive>,
}

#[derive(Serialize)]
struct Drive {
    label: String,
    state: &'static str,
    reason: &'static str,
}

fn encode(mut rows: Vec<Row>) -> Result<Vec<u8>> {
    ensure!(
        (1..=32).contains(&rows.len()),
        "snapshot requires 1-32 drives"
    );
    rows.sort_unstable_by(|a, b| a.label.cmp(&b.label));
    for (index, row) in rows.iter().enumerate() {
        let label = &row.label;
        ensure!(
            (1..=32).contains(&label.len())
                && label.bytes().all(|b| (b' '..=b'~').contains(&b))
                && label.trim() == label,
            "snapshot drive {index}: invalid label"
        );
        ensure!(
            index == 0 || rows[index - 1].label != *label,
            "snapshot drive {index}: duplicate label"
        );
    }

    // Verdict encodes only valid state/reason pairs.
    let drives = rows
        .into_iter()
        .map(|row| Drive {
            label: row.label,
            state: row.verdict.state(),
            reason: row.verdict.reason(),
        })
        .collect();
    let snapshot = Snapshot {
        schema_version: 1,
        observed_at: OffsetDateTime::now_utc()
            .replace_nanosecond(0)?
            .format(&Rfc3339)?,
        drives,
    };
    let mut data = serde_json::to_vec_pretty(&snapshot).context("encode snapshot")?;
    data.push(b'\n');
    ensure!(data.len() <= 65536, "snapshot exceeds 65536 bytes");
    Ok(data)
}

fn prepare_directory(path: &Path) -> Result<File> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o755)
        .create(path)
        .context("prepare state directory")?;
    let directory = File::options()
        .read(true)
        .custom_flags((OFlag::O_DIRECTORY | OFlag::O_NOFOLLOW).bits())
        .open(path)
        .context("open state directory")?;
    let info = directory.metadata().context("stat state directory")?;
    ensure!(info.uid() == 0, "state directory must be owned by root");
    ensure!(
        info.mode() & 0o022 == 0,
        "state directory must not be writable by group or others"
    );
    Ok(directory)
}

pub fn publish(rows: Vec<Row>, cancelled: &AtomicBool) -> Result<()> {
    let data = encode(rows)?;
    ensure!(!cancelled.load(Ordering::Acquire), "publication cancelled");
    let path = Path::new(STATE_DIR);
    let directory = prepare_directory(path)?;
    let (mut file, temporary) = tempfile::Builder::new()
        .prefix(".status-")
        .suffix(".tmp")
        .tempfile_in(path)
        .context("create temporary snapshot")?
        .into_parts();
    file.set_permissions(Permissions::from_mode(0o644))
        .context("set temporary snapshot mode")?;
    let info = file.metadata().context("stat temporary snapshot")?;
    ensure!(
        info.is_file() && info.uid() == 0 && info.mode() & 0o7777 == 0o644,
        "snapshot must be a root-owned regular file with mode 0644"
    );
    file.write_all(&data).context("write temporary snapshot")?;
    file.sync_all().context("sync temporary snapshot")?;
    nix::unistd::close(file).context("close temporary snapshot")?;

    ensure!(!cancelled.load(Ordering::Acquire), "publication cancelled");
    temporary
        .persist(path.join("status.json"))
        .context("publish snapshot")?;
    directory
        .sync_all()
        .context("snapshot committed but durability uncertain: sync state directory")
}
