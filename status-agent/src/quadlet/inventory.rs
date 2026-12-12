use std::{collections::HashMap, io, path::Path};

use tokio::fs;

use crate::protocol::CollectError;

pub(super) struct Definition {
    pub name: String,
    pub unit: String,
    pub members: Vec<Member>,
}

#[derive(Default)]
pub(super) struct Member {
    pub name: String,
    pub checked: bool,
    pub oneshot: bool,
}

fn parse(name: String, data: &str) -> (String, Member) {
    let mut member = Member {
        name,
        ..Member::default()
    };
    let mut pod = "";
    let mut relevant = false;
    for line in data.lines().map(str::trim) {
        if line.is_empty() || line.starts_with(['#', ';']) {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            relevant = matches!(line, "[Container]" | "[Service]");
        } else if relevant && let Some((key, value)) = line.split_once('=') {
            let value = value.trim();
            match key.trim() {
                "Pod" => pod = value,
                "HealthCmd" => member.checked = !value.is_empty(),
                "Type" => member.oneshot = value.eq_ignore_ascii_case("oneshot"),
                _ => {}
            }
        }
    }
    (pod.strip_suffix(".pod").unwrap_or(pod).to_owned(), member)
}

fn failure(error: io::Error) -> CollectError {
    match error.kind() {
        io::ErrorKind::PermissionDenied => CollectError::PermissionDenied,
        _ => CollectError::Internal,
    }
}

pub(super) async fn read(home: &Path) -> Result<Vec<Definition>, CollectError> {
    let mut entries = match fs::read_dir(home.join(".config/containers/systemd")).await {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(failure(e)),
    };
    let mut pods = HashMap::new();
    let mut containers = Vec::new();
    while let Some(entry) = entries.next_entry().await.map_err(failure)? {
        let path = entry.path();
        let pod = match path.extension().and_then(|ext| ext.to_str()) {
            Some("pod") => true,
            Some("container") => false,
            _ => continue,
        };
        let kind = entry.file_type().await.map_err(failure)?;
        if kind.is_dir() {
            continue;
        }
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or(CollectError::Internal)?;
        if name.contains(['\r', '\n']) {
            continue;
        }
        if name.trim().is_empty()
            || (!kind.is_file() && !fs::metadata(&path).await.map_err(failure)?.is_file())
        {
            return Err(CollectError::Internal);
        }
        let data = fs::read(&path).await.map_err(failure)?;
        if pod {
            pods.insert(name.to_owned(), Vec::new());
        } else {
            containers.push(parse(name.to_owned(), &String::from_utf8_lossy(&data)));
        }
    }

    let mut definitions = Vec::new();
    for (pod, member) in containers {
        if let Some(members) = pods.get_mut(&pod) {
            members.push(member);
        } else if pods.contains_key(&member.name) {
            return Err(CollectError::Internal);
        } else {
            definitions.push(Definition {
                unit: format!("{}.service", member.name),
                name: member.name.clone(),
                members: vec![member],
            });
        }
    }
    for (name, mut members) in pods {
        if members.is_empty() {
            members.push(Member {
                name: name.clone(),
                ..Member::default()
            });
        }
        definitions.push(Definition {
            unit: format!("{name}-pod.service"),
            name,
            members,
        });
    }
    Ok(definitions)
}
