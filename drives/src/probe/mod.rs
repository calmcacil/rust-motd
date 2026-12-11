use std::io::ErrorKind;
use std::process::Stdio;
use std::time::Duration;

use nix::sys::signal::{Signal, killpg};
use nix::unistd::Pid;
use tokio::io::AsyncReadExt;
use tokio::process::{Child, Command};
use tokio::time::timeout;

use crate::Row;
use crate::inventory::{self, Device, Drive, Kind};
use crate::verdict::{
    self,
    Verdict::{self, *},
};

pub async fn collect() -> anyhow::Result<Vec<Row>> {
    let entries = inventory::load()?;
    let need_ata = entries
        .iter()
        .any(|e| e.device.as_ref().is_ok_and(|d| d.kind() == Kind::Ata));
    let ata = if need_ata {
        standby_support().await
    } else {
        Ok(())
    };
    let mut rows = Vec::with_capacity(entries.len());
    for entry in entries {
        let verdict = match entry.device {
            Err(reason) => reason,
            Ok(device) => match read_report(&entry.drive, &device, ata).await {
                Ok((exit, data)) => verdict::classify(&entry.drive, &device, &data, exit),
                Err(reason) => reason,
            },
        };
        rows.push(Row {
            label: entry.drive.label,
            verdict,
        });
    }
    Ok(rows)
}

async fn read_report(
    drive: &Drive,
    device: &Device,
    ata: Result<(), Verdict>,
) -> Result<(u8, Vec<u8>), Verdict> {
    let kind = device.kind();
    let mut cmd = Command::new("/usr/sbin/smartctl");
    cmd.args(["-j", "-i", "-H", "-A", "-d", kind.name()]);
    if kind == Kind::Ata {
        ata?;
        cmd.args(["-n", "standby,3,5"]);
    }
    device.recheck(drive)?;
    let (exit, data) = run(cmd.arg(&device.path), 256 * 1024).await?;
    // The requested ATA standby sentinels take precedence over the exit bitmask.
    if kind == Kind::Ata {
        match exit {
            3 => return Err(Sleeping),
            5 => return Err(Unsupported),
            _ => (),
        }
    }
    if exit & 1 != 0 {
        return Err(ProbeError);
    }
    if exit & 2 != 0 {
        return Err(match device.path.metadata() {
            Err(e) if e.kind() == ErrorKind::NotFound => Missing,
            _ => AccessDenied,
        });
    }
    device.recheck(drive)?;
    Ok((exit, data))
}

async fn standby_support() -> Result<(), Verdict> {
    let (exit, data) = run(
        Command::new("/usr/sbin/smartctl").arg("--version"),
        64 * 1024,
    )
    .await
    .map_err(|reason| {
        if reason == Timeout {
            Timeout
        } else {
            ProbeError
        }
    })?;
    if exit != 0 {
        return Err(ProbeError);
    }
    let text = String::from_utf8_lossy(&data);
    let version = text
        .lines()
        .find_map(|line| {
            let mut words = line.split_whitespace();
            if words.next()? == "smartctl" {
                words.next()
            } else {
                None
            }
        })
        .ok_or(ProbeError)?;
    let (major, minor) = version.split_once('.').ok_or(ProbeError)?;
    let number = |s: &str| {
        s.split(|c: char| !c.is_ascii_digit())
            .next()
            .and_then(|n| n.parse::<i64>().ok())
            .ok_or(ProbeError)
    };
    if (number(major)?, number(minor)?) < (7, 3) {
        return Err(Unsupported);
    }
    Ok(())
}

// Keep the leader unreaped until stdout closes. On cancellation its PID still
// names this process group, even if a descendant holds the pipe open.
struct ProbeChild(Child);

impl Drop for ProbeChild {
    fn drop(&mut self) {
        if let Some(id) = self.0.id() {
            let _ = killpg(Pid::from_raw(id as i32), Signal::SIGKILL);
        }
    }
}

async fn run(cmd: &mut Command, limit: usize) -> Result<(u8, Vec<u8>), Verdict> {
    let mut child = ProbeChild(
        cmd.process_group(0)
            .kill_on_drop(true)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|_| ProbeError)?,
    );
    let stdout = child.0.stdout.take().ok_or(ProbeError)?;
    timeout(Duration::from_secs(10), async {
        let mut data = Vec::new();
        stdout
            .take(limit as u64 + 1)
            .read_to_end(&mut data)
            .await
            .map_err(|_| ProbeError)?;
        if data.len() > limit {
            return Err(InvalidResponse);
        }
        let status = child.0.wait().await.map_err(|_| ProbeError)?;
        let code = status.code().ok_or(ProbeError)?;
        Ok((code as u8, data))
    })
    .await
    .map_err(|_| Timeout)?
}
