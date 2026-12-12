use crate::domain::{ContainerSummary, Workload};
use jiff::{SignedDuration, Timestamp};
use motd_protocol::status::{self, Health, State};
use serde::Deserialize;
use serde_json::Value;

pub(super) fn is_json(header: &str) -> bool {
    let Some((media_type, mut params)) = header.split_once(';') else {
        return header.trim().eq_ignore_ascii_case("application/json");
    };
    if !media_type.trim().eq_ignore_ascii_case("application/json") {
        return false;
    }
    let mut seen = std::collections::HashMap::new();
    while !params.trim().is_empty() {
        let Some((name, value)) = params.split_once('=') else {
            return false;
        };
        if !token(name.trim()) {
            return false;
        }
        let value = value.trim_start();
        let parsed = if let Some(quoted) = value.strip_prefix('"') {
            // A quoted parameter may itself contain semicolons or escaped quotes.
            let mut chars = quoted.chars();
            let mut literal = String::new();
            loop {
                match chars.next() {
                    Some('"') => break,
                    Some('\\') => {
                        let Some(c) = chars.next() else {
                            return false;
                        };
                        literal.push(c);
                    }
                    Some(c) => literal.push(c),
                    None => return false,
                }
            }
            let tail = chars.as_str().trim_start();
            params = match tail.strip_prefix(';') {
                Some(next) => next,
                None if tail.is_empty() => "",
                None => return false,
            };
            literal
        } else {
            let (value, next) = value.split_once(';').unwrap_or((value, ""));
            if !token(value.trim()) {
                return false;
            }
            params = next;
            value.trim().to_owned()
        };
        if seen
            .insert(name.trim().to_ascii_lowercase(), parsed.clone())
            .is_some_and(|prior| prior != parsed)
        {
            return false;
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
    received: Timestamp,
    max_age: SignedDuration,
) -> Result<super::Observation, &'static str> {
    let mut document: Value =
        serde_json::from_slice(body).map_err(|_| "invalid container status JSON")?;
    if document["protocol_version"].as_u64() != Some(u64::from(status::VERSION)) {
        return Err("unsupported container status protocol version");
    }
    let observed = document["observed_at"]
        .as_str()
        .and_then(crate::status::observation)
        .ok_or("container status timestamp is invalid")?;
    let age = received.duration_since(observed);
    if age < SignedDuration::from_secs(-5) {
        return Err("container status timestamp is invalid");
    }
    if age > max_age {
        return Err("container status is stale");
    }
    let items = document["workloads"]
        .as_array()
        .ok_or("invalid container status workloads")?;
    let mut workloads = items.iter().map(workload).collect::<Result<Vec<_>, _>>()?;
    workloads.sort_unstable_by(|a, b| a.wire.name.cmp(&b.wire.name));
    if workloads
        .windows(2)
        .any(|pair| pair[0].wire.name == pair[1].wire.name)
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
    let summary = ContainerSummary {
        protocol_version: status::VERSION,
        observed_at: observed.to_string(),
        online,
        total,
        status,
        workloads,
    };
    Ok(super::Observation {
        summary,
        bandwidth: document
            .get_mut("bandwidth")
            .and_then(|v| serde_json::from_value(v.take()).ok()),
    })
}

fn workload(item: &Value) -> Result<Workload, &'static str> {
    item["name"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .ok_or("container status contains an empty workload name")?;
    if !item["state"].is_string() || !item["health"].is_string() {
        return Err("container status contains an invalid state or health");
    }
    let wire: status::Workload = status::Workload::deserialize(item)
        .map_err(|_| "container status contains an invalid state or health")?;
    let online =
        wire.state == State::Running && matches!(wire.health, Health::Healthy | Health::None);
    Ok(Workload { wire, online })
}
