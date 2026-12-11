use std::{env, io, path::PathBuf, process::Stdio};

use nix::unistd::{AccessFlags, access};
use tokio::{
    io::{AsyncRead, AsyncReadExt},
    process::Command,
    sync::{Semaphore, oneshot},
    time::Instant,
};

static PROCESSES: Semaphore = Semaphore::const_new(32);
const MAX_BYTES: usize = 256 * 1024;

pub(super) async fn podman() -> Option<PathBuf> {
    let path = env::var_os("PATH")?;
    tokio::task::spawn_blocking(move || {
        env::split_paths(&path)
            .map(|dir| dir.join("podman"))
            .find(|file| file.is_file() && access(file, AccessFlags::X_OK).is_ok())
            .filter(|file| file.is_absolute())
    })
    .await
    .ok()?
}

async fn read(stream: impl AsyncRead + Unpin) -> io::Result<Vec<u8>> {
    let mut data = Vec::new();
    stream
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut data)
        .await?;
    if data.len() > MAX_BYTES {
        return Err(io::Error::other("command output exceeds limit"));
    }
    Ok(data)
}

pub(super) async fn run(cmd: &mut Command, deadline: Instant) -> Option<String> {
    let permit = PROCESSES.acquire().await.ok()?;
    if Instant::now() >= deadline {
        return None;
    }
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .ok()?;
    let stdout = child.stdout.take()?;
    let stderr = child.stderr.take()?;

    // The supervisor keeps the slot until reaping, even if the caller is dropped.
    let (mut sender, receiver) = oneshot::channel();
    tokio::spawn(async move {
        let _permit = permit;
        let result = tokio::select! {
            _ = sender.closed() => None,
            result = async { tokio::try_join!(child.wait(), read(stdout), read(stderr)) } => result.ok(),
        };
        if let Some((status, output, _)) = result {
            if status.success() {
                let _ = sender.send(output);
            }
        } else {
            let _ = child.kill().await;
        }
    });
    String::from_utf8(receiver.await.ok()?).ok()
}
