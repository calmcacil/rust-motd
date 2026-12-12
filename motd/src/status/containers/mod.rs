mod age;
mod response;

use crate::domain::*;
use crate::io::clean;
use jiff::{SignedDuration, Timestamp};
use reqwest::{StatusCode, blocking::Client, header, redirect, retry};
use std::fs;
use std::io::{ErrorKind, Read};
use std::os::unix::fs::FileTypeExt;
use std::path::Path;
use std::time::Duration;

use motd_protocol::status;
const BODY_LIMIT: u64 = status::MAX_BYTES as u64;

pub struct Observation {
    pub summary: ContainerSummary,
    pub bandwidth: Option<TrafficHistory>,
}

struct Agent<'a> {
    path: &'a str,
    max_age: SignedDuration,
}

impl<'a> Agent<'a> {
    fn resolve(settings: &'a AgentSettings) -> Result<Self, &'static str> {
        let path = match settings.socket_path.trim() {
            "" => DEFAULT_SOCKET,
            path if Path::new(path).is_absolute() => path,
            _ => return Err("container_status.socket_path must be absolute"),
        };
        let max_age = match settings.max_age.trim() {
            "" => SignedDuration::from_secs(30),
            value => {
                age::parse(value).ok_or("container_status.max_age must be a positive duration")?
            }
        };
        Ok(Self { path, max_age })
    }

    fn request(&self, bandwidth: bool) -> Result<Observation, String> {
        let client = Client::builder()
            .unix_socket(self.path)
            .http1_only()
            .no_proxy()
            .redirect(redirect::Policy::none())
            .retry(retry::never())
            .pool_max_idle_per_host(0)
            .tls_built_in_root_certs(false)
            .build()
            .map_err(|_| "cannot initialize container status client")?;
        let mut request = client.get(format!("http://motd-status-agent{}", status::PATH));
        if bandwidth {
            request = request.header(status::BANDWIDTH_HEADER, "1");
        }
        let response = request
            .header(header::ACCEPT, "application/json")
            .header(header::CONNECTION, "close")
            // A request deadline also covers the body across successive reads.
            .timeout(Duration::from_secs(1))
            .send()
            .map_err(|err| {
                if err.is_timeout() {
                    "container status request timed out"
                } else {
                    "container status request failed"
                }
            })?;
        if response.status() != StatusCode::OK {
            return Err(format!(
                "agent returned HTTP {}",
                response.status().as_u16()
            ));
        }
        if !response
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .is_some_and(response::is_json)
        {
            return Err("agent returned non-JSON content".into());
        }
        let mut body = Vec::new();
        response
            .take(BODY_LIMIT + 1)
            .read_to_end(&mut body)
            .map_err(|_| "cannot read container status response")?;
        if body.len() as u64 > BODY_LIMIT {
            return Err("container status response exceeds 1 MiB".into());
        }
        Ok(response::decode(&body, Timestamp::now(), self.max_age)?)
    }
}

pub fn fetch(settings: &AgentSettings, bandwidth: bool) -> Result<Observation, String> {
    Agent::resolve(settings)?.request(bandwidth)
}

pub fn check(settings: &AgentSettings) -> Option<Issue> {
    let error = |message: &str| {
        Some(Issue {
            level: Level::Error,
            message: message.into(),
        })
    };
    let agent = match Agent::resolve(settings) {
        Ok(agent) => agent,
        Err(message) => return error(message),
    };
    match fs::symlink_metadata(agent.path) {
        Err(err) if err.kind() == ErrorKind::NotFound => Some(Issue {
            level: Level::Warning,
            message: format!(
                "container status socket {} does not exist",
                clean(agent.path)
            ),
        }),
        Err(err) => error(&format!("lstat {}: {}", clean(agent.path), err.kind())),
        Ok(meta) if !meta.file_type().is_socket() => {
            error("container status path is not a Unix socket")
        }
        Ok(_) if agent.request(false).is_err() => {
            error("container status socket exists but did not return a valid current status")
        }
        Ok(_) => None,
    }
}
