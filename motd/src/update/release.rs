use reqwest::blocking::{Client, Response};
use reqwest::{StatusCode, redirect::Policy};
use semver::Version;
use serde::Deserialize;
use std::io::{self, Error, Read};
use std::time::Duration;

const LATEST: &str = "https://api.github.com/repos/calmcacil/rust-motd/releases/latest";
const DOWNLOAD: &str = "https://github.com/calmcacil/rust-motd/releases/download";

#[derive(Deserialize)]
struct Metadata {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
pub(super) struct Asset {
    name: String,
    browser_download_url: String,
    size: Option<u64>,
}

pub(super) struct Release {
    client: Client,
    pub version: Version,
    assets: Vec<Asset>,
}

pub(super) fn stable(text: &str) -> Option<Version> {
    Version::parse(text)
        .ok()
        .filter(|v| v.pre.is_empty() && v.build.is_empty())
}

impl Release {
    pub fn lookup() -> io::Result<Self> {
        let client = Client::builder()
            .user_agent("rust-motd/1.0 (https://github.com/calmcacil/rust-motd)")
            .https_only(true)
            .no_proxy()
            .referer(false)
            .redirect(Policy::custom(|attempt| {
                let url = attempt.url();
                if attempt.previous().len() <= 3
                    && attempt
                        .previous()
                        .first()
                        .is_some_and(|u| u.as_str().starts_with(DOWNLOAD))
                    && url.scheme() == "https"
                    && url.port().is_none()
                    && url.username().is_empty()
                    && url.password().is_none()
                    && matches!(
                        url.host_str(),
                        Some(
                            "release-assets.githubusercontent.com"
                                | "objects.githubusercontent.com"
                                | "github-releases.githubusercontent.com"
                        )
                    )
                {
                    attempt.follow()
                } else {
                    attempt.stop()
                }
            }))
            .build()
            .map_err(|_| Error::other("cannot initialize release HTTPS client"))?;
        let bytes = small(get(&client, LATEST)?, (1 << 20) - 1)?;
        let meta: Metadata =
            serde_json::from_slice(&bytes).map_err(|_| Error::other("invalid release JSON"))?;
        let version = meta
            .tag_name
            .strip_prefix('v')
            .and_then(stable)
            .filter(|_| !meta.draft && !meta.prerelease)
            .ok_or_else(|| Error::other("expected a stable vX.Y.Z release"))?;
        Ok(Self {
            client,
            version,
            assets: meta.assets,
        })
    }

    pub fn asset(&self, name: &str) -> io::Result<&Asset> {
        let mut matches = self.assets.iter().filter(|asset| asset.name == name);
        let asset = matches
            .next()
            .ok_or_else(|| Error::other(format!("missing release asset: {name}")))?;
        if matches.next().is_some()
            || asset.browser_download_url != format!("{DOWNLOAD}/v{}/{name}", self.version)
        {
            return Err(Error::other(format!(
                "duplicate or invalid release asset: {name}"
            )));
        }
        Ok(asset)
    }

    pub fn fetch(
        &self,
        asset: &Asset,
        max: u64,
        mut consume: impl FnMut(&[u8]) -> io::Result<()>,
    ) -> io::Result<()> {
        let mut response = get(&self.client, &asset.browser_download_url)?;
        let len = response.content_length();
        if len.is_some_and(|n| n > max) || asset.size.is_some_and(|n| n > max) {
            return Err(Error::other("asset too large"));
        }
        let mut total = 0;
        let mut buffer = [0; 32768];
        loop {
            let count = response
                .read(&mut buffer)
                .map_err(|_| Error::other("asset transfer failed"))?;
            if count == 0 {
                break;
            }
            total += count as u64;
            if total > max {
                return Err(Error::other("asset too large"));
            }
            consume(&buffer[..count])?;
        }
        if [len, asset.size].into_iter().flatten().any(|n| n != total) {
            return Err(Error::other("asset size mismatch"));
        }
        Ok(())
    }
}

fn get(client: &Client, url: &str) -> io::Result<Response> {
    let response = client
        .get(url)
        .timeout(Duration::from_secs(5))
        .send()
        .map_err(|e| {
            Error::other(if e.is_timeout() {
                "HTTPS request timed out"
            } else {
                "HTTPS request failed"
            })
        })?;
    if response.status() != StatusCode::OK {
        return Err(Error::other(format!(
            "GitHub returned HTTP {}",
            response.status()
        )));
    }
    Ok(response)
}

fn small(response: Response, max: u64) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    response
        .take(max + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Error::other("release transfer failed"))?;
    if bytes.len() as u64 > max {
        return Err(Error::other("release JSON too large"));
    }
    Ok(bytes)
}
