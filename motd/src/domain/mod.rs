mod config;
mod report;

pub use config::*;
pub use motd_protocol::status::TrafficHistory;
pub use report::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Distribution {
    Standalone,
    Deb,
}

#[derive(Clone, Copy)]
pub struct BuildInfo {
    pub version: &'static str,
    pub date: &'static str,
    pub distribution: Distribution,
}

pub const BUILD: BuildInfo = BuildInfo {
    version: match option_env!("MOTD_VERSION") {
        Some(v) => v,
        None => "dev",
    },
    date: match option_env!("MOTD_BUILD_DATE") {
        Some(v) => v,
        None => "unknown",
    },
    distribution: if cfg!(feature = "deb") {
        Distribution::Deb
    } else {
        Distribution::Standalone
    },
};
