use serde::Serialize;

#[derive(Default)]
pub struct HostFacts {
    pub os: String,
    pub uptime_seconds: Option<u64>,
    pub load: String,
    pub memory: Option<Usage>,
    pub bandwidth: Option<Bandwidth>,
    pub processes: Option<usize>,
    pub users: Option<usize>,
    pub disks: Vec<(String, Usage)>,
    pub temperature: Option<f64>,
}
pub struct Usage {
    pub used: u64,
    pub total: u64,
}
pub struct Bandwidth {
    pub rx: u64,
    pub tx: u64,
    pub factor: f64,
}
pub struct Header {
    pub hostname: String,
    pub figlet: Option<String>,
}

#[derive(Serialize)]
pub struct ContainerSummary {
    pub protocol_version: u8,
    pub observed_at: String,
    pub online: usize,
    pub total: usize,
    pub status: String,
    pub workloads: Vec<Workload>,
}
#[derive(Serialize)]
pub struct Workload {
    pub name: String,
    pub state: String,
    pub health: String,
    pub online: bool,
}

#[derive(Serialize)]
#[serde(tag = "status", rename_all = "lowercase")]
pub enum DriveReport {
    Fresh {
        observed_at: String,
        drives: Vec<DriveRow>,
    },
    Stale {
        observed_at: String,
    },
    Unavailable,
}
#[derive(Serialize)]
pub struct DriveRow {
    pub label: String,
    pub state: String,
    pub reason: String,
}

pub struct MediaOutcome {
    pub name: String,
    pub result: MediaResult,
}
pub enum MediaResult {
    Streams {
        active: i64,
        transcodes: i64,
        mbps: Option<f64>,
    },
    Episodes(i64),
    Movies(i64),
    Requests(i64),
    Unavailable,
}

#[derive(Default)]
pub struct Report {
    pub tank_mount: String,
    pub interface: String,
    pub reboot_required: bool,
    pub drive_health: Option<DriveReport>,
    pub containers: Option<ContainerSummary>,
    pub media: Vec<MediaOutcome>,
}
