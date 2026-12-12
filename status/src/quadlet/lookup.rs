use std::{collections::HashMap, path::Path};

use tokio::{process::Command, task::JoinSet, time::Instant};

use super::command;
use crate::protocol::CollectError;

const FORMAT: &str = "{{.Name}}\t{{.State.Status}}\t{{.State.ExitCode}}\t{{if .State.Health}}{{.State.Health.Status}}{{end}}";

pub(super) enum Probe<'a> {
    Unit,
    Container(&'a Path),
}

impl Probe<'_> {
    fn command(&self) -> Command {
        match self {
            Self::Unit => {
                let mut cmd = Command::new("systemctl");
                cmd.args([
                    "--user",
                    "show",
                    "--property=Id,ActiveState,SubState,Result",
                    "--no-pager",
                    "--",
                ]);
                cmd
            }
            Self::Container(path) => {
                let mut cmd = Command::new(path);
                cmd.args(["inspect", "--type", "container", "--format", FORMAT, "--"]);
                cmd
            }
        }
    }

    fn records<'a>(&self, output: &'a str) -> Vec<(&'a str, &'a str)> {
        match self {
            Self::Unit => output
                .split("\n\n")
                .filter_map(|block| {
                    let id = block.lines().find_map(|line| line.strip_prefix("Id="))?;
                    Some((id, block))
                })
                .collect(),
            Self::Container(_) => output
                .lines()
                .filter_map(|line| line.split_once('\t'))
                .collect(),
        }
    }

    pub(super) async fn lookup<'a>(
        &self,
        names: impl Iterator<Item = &'a str>,
        deadline: Instant,
    ) -> Result<HashMap<String, String>, CollectError> {
        let names: Vec<_> = names.collect();
        let mut found = HashMap::new();
        if names.len() > 1
            && let Some(output) = command::run(self.command().args(&names), deadline).await
        {
            // Never rely on output order: a missing member must not shift other rows.
            for (name, value) in self.records(&output) {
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
                let mut cmd = self.command();
                cmd.arg(&name);
                jobs.spawn(async move { (name, command::run(&mut cmd, deadline).await) });
            }
        }
        while let Some(result) = jobs.join_next().await {
            let (name, output) = result.map_err(|_| CollectError::Internal)?;
            if let Some(output) = output
                && let [(_, value)] = self.records(&output).as_slice()
            {
                found.insert(name, (*value).to_owned());
            }
        }
        Ok(found)
    }
}
