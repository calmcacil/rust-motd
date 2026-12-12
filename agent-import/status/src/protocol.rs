use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Workload {
    pub name: String,
    pub state: State,
    pub health: Health,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Running,
    Stopped,
    Failed,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Health {
    Healthy,
    Unhealthy,
    Starting,
    None,
    Unknown,
}

#[derive(Debug, Clone, Copy)]
pub enum CollectError {
    RuntimeUnavailable,
    PermissionDenied,
    Timeout,
    Internal,
}
