use crate::domain::*;
use std::path::Path;

pub fn check(
    settings: &Settings,
    valid: fn(&str) -> bool,
    plaintext: fn(&str) -> bool,
    check_agent: fn(&AgentSettings) -> Option<Issue>,
) -> Vec<Issue> {
    let mut issues = Vec::new();
    let mut error = |message| {
        issues.push(Issue {
            level: Level::Error,
            message,
        })
    };
    for (&kind, entries) in &settings.services {
        let Some(entries) = entries else { continue };
        let family = kind.name().to_ascii_lowercase();
        let enabled = entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| entry.enabled);
        let count = enabled.clone().count();
        if count > 32 {
            error(format!(
                "{family} has {count} enabled services; maximum is 32"
            ));
        }
        for (index, entry) in enabled {
            let label = format!("{family}[{index}]");
            if entry.url.is_empty() {
                error(format!("{label} is enabled but missing url"));
            }
            if kind.wants_token() && entry.token.is_empty() {
                error(format!("{label} is enabled but missing token"));
            } else if !kind.wants_token() && entry.api_key.is_empty() {
                error(format!("{label} is enabled but missing api_key"));
            }
            if !entry.url.is_empty() && !valid(&entry.url) {
                error(format!("{label} has an invalid url"));
            }
            if plaintext(&entry.url) {
                error(format!("{label} sends credentials over plaintext HTTP"));
            }
        }
    }
    if let Some(issue) = settings
        .system
        .container_status
        .as_ref()
        .and_then(check_agent)
    {
        issues.push(issue);
    }
    let tank = &settings.system.tank_mount;
    if !tank.is_empty() && !Path::new(tank).is_dir() {
        issues.push(Issue {
            level: Level::Warning,
            message: "tank_mount is set but is not a readable directory".into(),
        });
    }
    if issues.is_empty() {
        issues.push(Issue {
            level: Level::Info,
            message: "Config OK.".into(),
        });
    }
    issues
}
