mod command;
mod inventory;
mod lookup;

use std::path::Path;

use tokio::time::{Instant, timeout_at};

use crate::protocol::{CollectError, Health, State, Workload};
use inventory::{Definition, Member};
use lookup::Probe;

const WORKERS: usize = 8;

pub async fn collect(home: &Path, deadline: Instant) -> Result<Vec<Workload>, CollectError> {
    let result = timeout_at(deadline, async {
        let mut definitions = inventory::read(home).await?;
        let podman = tokio::task::spawn_blocking(|| crate::config::executable("podman"))
            .await
            .map_err(|_| CollectError::Internal)?
            .ok_or(CollectError::RuntimeUnavailable)?;
        // Group similarly sized pods so their serial member rounds overlap.
        definitions.sort_unstable_by_key(|def| def.members.len());
        let mut rows = Vec::with_capacity(definitions.len());
        for group in definitions.chunks(WORKERS) {
            rows.extend(inspect(group, &podman, deadline).await?);
        }
        Ok(rows)
    })
    .await;
    if Instant::now() >= deadline {
        return Err(CollectError::Timeout);
    }
    result.map_err(|_| CollectError::Timeout)?
}

async fn inspect(
    group: &[Definition],
    podman: &Path,
    deadline: Instant,
) -> Result<Vec<Workload>, CollectError> {
    let units = Probe::Unit
        .lookup(group.iter().map(|def| def.unit.as_str()), deadline)
        .await?;
    let mut rows = Vec::with_capacity(group.len());
    let mut active = Vec::new();
    for def in group {
        let mut row = Workload {
            name: def.name.clone(),
            state: State::Running,
            health: Health::None,
        };
        match units.get(&def.unit).map(|show| unit_state(show)) {
            None => row.state = State::Unknown,
            Some((state @ (State::Failed | State::Stopped), success)) => {
                for member in &def.members {
                    if !(success && member.oneshot) {
                        fold(&mut row, member, state, Health::Unknown);
                    }
                }
            }
            Some(_) => active.push((rows.len(), def.members.as_slice())),
        }
        rows.push(row);
    }

    // Inspect one member per pod per round, never two siblings concurrently.
    while !active.is_empty() {
        let names = active.iter().map(|(_, members)| members[0].name.as_str());
        let statuses = Probe::Container(podman).lookup(names, deadline).await?;
        active.retain_mut(|(index, members)| {
            let member = &members[0];
            let output = statuses.get(&member.name).map_or("", String::as_str);
            if let Some((state, health)) = status(member, output) {
                fold(&mut rows[*index], member, state, health);
            }
            *members = &members[1..];
            !members.is_empty()
        });
    }
    Ok(rows)
}

fn unit_state(show: &str) -> (State, bool) {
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
    (unit, unit == State::Stopped && result == "success")
}

fn fold(row: &mut Workload, member: &Member, state: State, health: Health) {
    if state_rank(state) > state_rank(row.state) {
        row.state = state;
    }
    if member.checked && health_rank(health) > health_rank(row.health) {
        row.health = health;
    }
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
