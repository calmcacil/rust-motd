use std::{collections::HashMap, path::Path};

use tokio::{process::Command, task::JoinSet, time::Instant};

use crate::command;
use crate::protocol::CollectError;

const FORMAT: &str = "{{.Name}}\t{{.State.Status}}\t{{.State.ExitCode}}\t{{if .State.Health}}{{.State.Health.Status}}{{end}}";

fn inspect(path: &Path) -> Command {
    let mut cmd = Command::new(path);
    cmd.args(["inspect", "--type", "container", "--format", FORMAT, "--"]);
    cmd
}

pub(super) async fn containers<'a>(
    path: &Path,
    names: impl Iterator<Item = &'a str>,
    deadline: Instant,
) -> Result<HashMap<String, String>, CollectError> {
    let names: Vec<_> = names.collect();
    let mut found = HashMap::new();
    if names.len() > 1
        && let Some(output) = command::run(inspect(path).args(&names), deadline).await
    {
        // Never rely on output order: a missing member must not shift other rows.
        for (name, value) in output.lines().filter_map(|line| line.split_once('\t')) {
            if names.contains(&name) {
                found.insert(name.to_owned(), value.to_owned());
            }
        }
    }
    // A single missing container can fail the whole command. Isolate unresolved
    // names under the original process cap and request deadline, including aliases.
    let mut jobs = JoinSet::new();
    for name in names {
        if !found.contains_key(name) {
            let name = name.to_owned();
            let mut cmd = inspect(path);
            cmd.arg(&name);
            jobs.spawn(async move { (name, command::run(&mut cmd, deadline).await) });
        }
    }
    while let Some(result) = jobs.join_next().await {
        let (name, output) = result.map_err(|_| CollectError::Internal)?;
        if let Some(output) = output
            && let Some((_, value)) = output.trim_end_matches('\n').split_once('\t')
            && !value.contains('\n')
        {
            found.insert(name, value.to_owned());
        }
    }
    Ok(found)
}
