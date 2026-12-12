use motd_protocol::status::TrafficHistory as History;
use tokio::{
    process::Command,
    time::{Instant, timeout_at},
};

use crate::command;

pub(crate) async fn collect(deadline: Instant) -> Option<History> {
    let mut cmd = Command::new("/usr/bin/vnstat");
    cmd.args(["--json", "m", "2"]);
    let output = timeout_at(deadline, command::run(&mut cmd, deadline))
        .await
        .ok()??;
    let history: History = serde_json::from_str(&output).ok()?;
    (!history.interfaces.is_empty() && history.interfaces.iter().all(|i| i.id.is_some()))
        .then_some(history)
}
