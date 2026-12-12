use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ServiceKind {
    Plex,
    Jellyfin,
    Sonarr,
    Radarr,
    Seerr,
}

impl ServiceKind {
    pub const ALL: [Self; 5] = [
        Self::Plex,
        Self::Jellyfin,
        Self::Sonarr,
        Self::Radarr,
        Self::Seerr,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Plex => "Plex",
            Self::Jellyfin => "Jellyfin",
            Self::Sonarr => "Sonarr",
            Self::Radarr => "Radarr",
            Self::Seerr => "Seerr",
        }
    }
    pub fn wants_token(self) -> bool {
        matches!(self, Self::Plex | Self::Jellyfin)
    }
}

pub type ServiceSelection = Vec<ServiceKind>;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub header: Option<HeaderSettings>,
    pub services: BTreeMap<ServiceKind, Option<Vec<ServiceEntry>>>,
    pub system: SystemSettings,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum HeaderStyle {
    Figlet,
    Box,
    Plain,
    None,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum HeaderFont {
    Standard,
    Small,
    Slant,
    Big,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct HeaderSettings {
    pub style: HeaderStyle,
    pub font: HeaderFont,
    pub rainbow: bool,
}

impl Default for HeaderSettings {
    fn default() -> Self {
        Self {
            style: HeaderStyle::Figlet,
            font: HeaderFont::Standard,
            rainbow: true,
        }
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ServiceEntry {
    pub name: String,
    pub url: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub api_key: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub token: String,
    pub enabled: bool,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SystemSettings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub container_status: Option<AgentSettings>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub drive_health: bool,
    pub tank_mount: String,
    pub network: NetworkSettings,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NetworkSettings {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub interface: String,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AgentSettings {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub socket_path: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub max_age: String,
}
pub const DEFAULT_SOCKET: &str = "/var/run/motd-status/agent.sock";

#[derive(Serialize, PartialEq, Eq, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Info,
    Warning,
    Error,
}
#[derive(Serialize)]
pub struct Issue {
    pub level: Level,
    pub message: String,
}
