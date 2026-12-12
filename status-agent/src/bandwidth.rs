use serde::{Deserialize, Serialize};
use tokio::{
    process::Command,
    time::{Instant, timeout_at},
};

use crate::command;

// Only publish monthly counters, never aliases or other vnStat metadata.
#[derive(Deserialize, Serialize)]
pub(crate) struct History {
    interfaces: Vec<Interface>,
}

#[derive(Deserialize, Serialize)]
struct Interface {
    #[serde(alias = "name")]
    id: String,
    traffic: Traffic,
}

#[derive(Deserialize, Serialize)]
struct Traffic {
    month: Vec<Month>,
}

#[derive(Deserialize, Serialize)]
struct Month {
    date: Date,
    rx: u64,
    tx: u64,
}

#[derive(Deserialize, Serialize)]
struct Date {
    year: i16,
    month: u8,
}

pub(crate) async fn collect(deadline: Instant) -> Option<History> {
    let mut cmd = Command::new("/usr/bin/vnstat");
    cmd.args(["--json", "m", "2"]);
    let output = timeout_at(deadline, command::run(&mut cmd, deadline))
        .await
        .ok()??;
    let history: History = serde_json::from_str(&output).ok()?;
    (!history.interfaces.is_empty()).then_some(history)
}
