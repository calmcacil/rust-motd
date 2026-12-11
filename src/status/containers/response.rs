use crate::domain::{ContainerSummary, Workload};
use chrono::{DateTime, TimeDelta, Utc};
use serde_json::Value;

pub(super) fn is_json(header: &str) -> bool {
    let Some((media_type, mut params)) = header.split_once(';') else {
        return header.trim().eq_ignore_ascii_case("application/json");
    };
    if !media_type.trim().eq_ignore_ascii_case("application/json") {
        return false;
    }
    while !params.trim().is_empty() {
        let Some((name, value)) = params.split_once('=') else {
            return false;
        };
        if !token(name.trim()) {
            return false;
        }
        let value = value.trim_start();
        if let Some(quoted) = value.strip_prefix('"') {
            // A quoted parameter may itself contain semicolons or escaped quotes.
            let mut chars = quoted.chars();
            loop {
                match chars.next() {
                    Some('"') => break,
                    Some('\\') => {
                        chars.next();
                    }
                    Some(_) => (),
                    None => return false,
                }
            }
            let tail = chars.as_str().trim_start();
            if tail.is_empty() {
                return true;
            }
            let Some(next) = tail.strip_prefix(';') else {
                return false;
            };
            params = next;
        } else {
            let (value, next) = value.split_once(';').unwrap_or((value, ""));
            if !token(value.trim()) {
                return false;
            }
            params = next;
        }
    }
    true
}

fn token(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
}

pub(super) fn decode(
    body: &[u8],
    received: DateTime<Utc>,
    max_age: TimeDelta,
) -> Result<ContainerSummary, &'static str> {
    let document: Value =
        serde_json::from_slice(body).map_err(|_| "invalid container status JSON")?;
    if document["protocol_version"].as_u64() != Some(1) {
        return Err("unsupported container status protocol version");
    }
    let observed = document["observed_at"]
        .as_str()
        .filter(|s| matches!(s.as_bytes().get(10), Some(b'T' | b't')))
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .ok_or("container status timestamp is invalid")?
        .to_utc();
    let age = received - observed;
    if age < TimeDelta::seconds(-5) {
        return Err("container status timestamp is invalid");
    }
    if age > max_age {
        return Err("container status is stale");
    }
    let items = document["workloads"]
        .as_array()
        .ok_or("invalid container status workloads")?;
    let mut workloads = items.iter().map(workload).collect::<Result<Vec<_>, _>>()?;
    workloads.sort_unstable_by(|a, b| a.name.cmp(&b.name));
    if workloads
        .windows(2)
        .any(|pair| pair[0].name == pair[1].name)
    {
        return Err("duplicate workload name");
    }
    let total = workloads.len();
    let online = workloads.iter().filter(|item| item.online).count();
    let status = if total == 0 {
        "0 workloads".into()
    } else if online == total {
        "All workloads online".into()
    } else {
        format!("{online} of {total} online")
    };
    let timestamp = observed.format("%Y-%m-%dT%H:%M:%S.%9f").to_string();
    Ok(ContainerSummary {
        protocol_version: 1,
        observed_at: format!("{}Z", timestamp.trim_end_matches('0').trim_end_matches('.')),
        online,
        total,
        status,
        workloads,
    })
}

fn workload(item: &Value) -> Result<Workload, &'static str> {
    let name = item["name"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .ok_or("container status contains an empty workload name")?;
    let state = item["state"].as_str().unwrap_or_default();
    let health = item["health"].as_str().unwrap_or_default();
    if !matches!(state, "running" | "stopped" | "failed" | "unknown")
        || !matches!(
            health,
            "healthy" | "unhealthy" | "starting" | "none" | "unknown"
        )
    {
        return Err("container status contains an invalid state or health");
    }
    Ok(Workload {
        name: name.into(),
        state: state.into(),
        health: health.into(),
        online: state == "running" && matches!(health, "healthy" | "none"),
    })
}
