use super::{MediaJob, json, plex};
use crate::domain::{MediaResult, ServiceKind};
use reqwest::blocking::Client;
use reqwest::{StatusCode, header::HeaderValue, redirect, retry};
use std::{io::Read, time::Duration};

const LIMIT: u64 = 10 << 20;
const TIMEOUT: Duration = Duration::from_secs(5);

pub(super) fn build() -> reqwest::Result<Client> {
    Client::builder()
        .no_proxy()
        .redirect(redirect::Policy::none())
        .retry(retry::never())
        .build()
}

fn secret(value: &str) -> Result<HeaderValue, &'static str> {
    let mut header = HeaderValue::from_str(value).map_err(|_| "invalid credential header")?;
    header.set_sensitive(true);
    Ok(header)
}

pub(super) fn fetch(client: &Client, job: &MediaJob) -> Result<MediaResult, String> {
    let route = match job.kind {
        ServiceKind::Plex => "/status/sessions",
        ServiceKind::Jellyfin => "/Sessions",
        ServiceKind::Sonarr | ServiceKind::Radarr => "/api/v3/wanted/missing",
        ServiceKind::Seerr => "/api/v1/request/count",
    };
    let mut url = job.url.clone();
    url.set_path(&format!("{}{route}", url.path().trim_end_matches('/')));
    if job.kind == ServiceKind::Radarr {
        url.query_pairs_mut()
            .append_pair("excludeUnavailable", "true");
    }

    let request = client.get(url).timeout(TIMEOUT);
    let key = secret(&job.credential)?;
    let request = match job.kind {
        ServiceKind::Plex => request.header("X-Plex-Token", key),
        ServiceKind::Jellyfin => {
            let auth = secret(&format!("MediaBrowser Token=\"{}\"", job.credential))?;
            request
                .header("X-Emby-Token", key)
                .header("Authorization", auth)
        }
        _ => request.header("X-Api-Key", key),
    };

    // Never forward HTTP errors: they can include the configured URL.
    let response = request.send().map_err(|e| {
        if e.is_timeout() {
            "request timed out"
        } else {
            "request failed"
        }
    })?;
    if response.status() != StatusCode::OK {
        return Err(format!("unexpected status {}", response.status().as_u16()));
    }
    let mut body = Vec::new();
    response
        .take(LIMIT + 1)
        .read_to_end(&mut body)
        .map_err(|_| "response read failed")?;
    if body.len() as u64 > LIMIT {
        return Err("response exceeds 10 MiB".into());
    }
    match job.kind {
        ServiceKind::Plex => plex::sessions(&body).ok_or_else(|| "invalid XML response".into()),
        kind => json::decode(kind, &body).ok_or_else(|| "invalid JSON response".into()),
    }
}
