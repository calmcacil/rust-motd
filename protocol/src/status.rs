use serde::{Deserialize, Serialize};
pub const VERSION: u8 = 1;
pub const PATH: &str = "/v1/status";
pub const BANDWIDTH_HEADER: &str = "X-Motd-Bandwidth";
pub const MAX_BYTES: usize = 1024 * 1024;

#[derive(Debug, Serialize, Deserialize)]
pub struct Workload {
    pub name: String,
    pub state: State,
    pub health: Health,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Running,
    Stopped,
    Failed,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Health {
    Healthy,
    Unhealthy,
    Starting,
    None,
    Unknown,
}

#[derive(Serialize)]
pub struct Snapshot {
    pub protocol_version: u8,
    pub observed_at: String,
    pub workloads: Vec<Workload>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bandwidth: Option<TrafficHistory>,
}

#[derive(Deserialize, Serialize)]
pub struct TrafficHistory {
    pub interfaces: Vec<Interface>,
}

#[derive(Deserialize, Serialize)]
pub struct Interface {
    #[serde(alias = "name")]
    pub id: Option<String>,
    pub traffic: Traffic,
}

#[derive(Deserialize, Serialize)]
pub struct Traffic {
    pub month: Vec<Month>,
}

#[derive(Deserialize, Serialize)]
pub struct Month {
    pub rx: u64,
    pub tx: u64,
    pub date: Date,
}

#[derive(Deserialize, Serialize)]
pub struct Date {
    pub year: i16,
    pub month: u8,
}
