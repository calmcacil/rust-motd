mod command;
mod inventory;

use std::path::Path;

use tokio::{
    process::Command,
    task::JoinSet,
    time::{Instant, timeout_at},
};

use crate::protocol::{CollectError, Health, State, Workload};
use inventory::{Definition, Member};

const WORKERS: usize = 8;
const FORMAT: &str =
    "{{.State.Status}}\t{{.State.ExitCode}}\t{{if .State.Health}}{{.State.Health.Status}}{{end}}";

pub async fn collect(home: &Path, deadline: Instant) -> Result<Vec<Workload>, CollectError> {
    let result = timeout_at(deadline, async {
        let definitions = inventory::read(home).await?;
        let podman = tokio::task::spawn_blocking(|| crate::config::executable("podman"))
            .await
            .map_err(|_| CollectError::Internal)?
            .ok_or(CollectError::RuntimeUnavailable)?;
        let mut jobs = JoinSet::new();
        let mut rows = Vec::with_capacity(definitions.len());
        let mut pending = definitions.into_iter();
        loop {
            for definition in pending.by_ref().take(WORKERS - jobs.len()) {
                let podman = podman.clone();
                jobs.spawn(async move { inspect(definition, &podman, deadline).await });
            }
            let Some(row) = jobs.join_next().await else {
                break;
            };
            rows.push(row.map_err(|_| CollectError::Internal)?);
        }
        Ok(rows)
    })
    .await;
    if Instant::now() >= deadline {
        return Err(CollectError::Timeout);
    }
    result.map_err(|_| CollectError::Timeout)?
}

async fn inspect(def: Definition, podman: &Path, deadline: Instant) -> Workload {
    let mut row = Workload {
        name: def.name,
        state: State::Running,
        health: Health::None,
    };
    let Some(show) = command::run(
        Command::new("systemctl").args([
            "--user",
            "show",
            "--property=ActiveState,SubState,Result",
            "--no-pager",
            "--",
            &def.unit,
        ]),
        deadline,
    )
    .await
    else {
        row.state = State::Unknown;
        return row;
    };
    let mut active = "";
    let mut result = "";
    for line in show.lines() {
        match line.split_once('=') {
            Some(("ActiveState", value)) => active = value,
            Some(("Result", value)) => result = value,
            _ => {}
        }
    }
    let unit = match (active, result) {
        (_, "failed") => State::Failed,
        ("inactive", "" | "success") => State::Stopped,
        ("active", _) => State::Running,
        _ => State::Unknown,
    };
    for member in def.members {
        if unit == State::Stopped && result == "success" && member.oneshot {
            continue;
        }
        let (state, health) = match unit {
            State::Stopped | State::Failed => (unit, Health::Unknown),
            _ => {
                let output = command::run(
                    Command::new(podman).args([
                        "inspect",
                        "--type",
                        "container",
                        "--format",
                        FORMAT,
                        "--",
                        &member.name,
                    ]),
                    deadline,
                )
                .await;
                let Some(status) = status(&member, output.as_deref().unwrap_or_default()) else {
                    continue;
                };
                status
            }
        };
        if state_rank(state) > state_rank(row.state) {
            row.state = state;
        }
        if member.checked && health_rank(health) > health_rank(row.health) {
            row.health = health;
        }
    }
    row
}

// A successful one-shot contributes neither state nor health.
fn status(member: &Member, output: &str) -> Option<(State, Health)> {
    let mut fields = output.trim().split('\t');
    let status = fields.next().unwrap_or_default();
    let exit = fields.next().map(str::trim);
    let state = match status.to_ascii_lowercase().as_str() {
        "running" => State::Running,
        "exited" if member.oneshot && exit.is_some() => {
            if exit == Some("0") {
                return None;
            }
            State::Failed
        }
        "created" | "configured" | "exited" | "stopped" => State::Stopped,
        _ => State::Unknown,
    };
    let health = match fields
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "healthy" => Health::Healthy,
        "unhealthy" => Health::Unhealthy,
        "starting" => Health::Starting,
        _ => Health::Unknown,
    };
    Some((state, health))
}

fn state_rank(state: State) -> u8 {
    match state {
        State::Running => 0,
        State::Unknown => 1,
        State::Stopped => 2,
        State::Failed => 3,
    }
}

fn health_rank(health: Health) -> u8 {
    match health {
        Health::None => 0,
        Health::Healthy => 1,
        Health::Unknown => 2,
        Health::Starting => 3,
        Health::Unhealthy => 4,
    }
}
