mod inventory;
mod probe;
mod publish;
mod verdict;

use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Result, bail};
use tokio::signal::unix::{SignalKind, signal};

pub struct Row {
    pub label: String,
    pub verdict: verdict::Verdict,
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    if std::env::args_os().len() != 1 {
        eprintln!("usage: motd-drive-health");
        return ExitCode::from(2);
    }
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("motd-drive-health: {e:#}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<()> {
    let mut terminate = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    let cancelled = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&cancelled);
    let mut stop = tokio::spawn(async move {
        tokio::select! {
            _ = terminate.recv() => (),
            _ = interrupt.recv() => (),
        }
        flag.store(true, Ordering::Release);
    });
    let rows = tokio::select! {
        biased;
        _ = &mut stop => bail!("collection interrupted"),
        result = probe::collect() => result?,
    };
    for row in &rows {
        eprintln!(
            "motd-drive-health: drive {:?}: {} ({})",
            row.label,
            row.verdict.state(),
            row.verdict.reason()
        );
    }
    tokio::task::spawn_blocking(move || publish::publish(rows, &cancelled)).await?
}
