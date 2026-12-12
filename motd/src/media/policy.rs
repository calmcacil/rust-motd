use super::MediaJob;
use crate::domain::{ServiceEntry, ServiceKind, Settings};
use crate::io::{clean, debug};
use reqwest::Url;

const PER_FAMILY: usize = 32;

fn authority(raw: &str) -> Option<&str> {
    let (scheme, rest) = raw.split_once("://")?;
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return None;
    }
    rest.split(['/', '?', '#']).next()
}

fn parse_url(raw: &str) -> Option<Url> {
    let host = authority(raw)?;
    if host.is_empty() || host.contains('@') || raw.contains('\\') || raw.contains(char::is_control)
    {
        return None;
    }
    // URL parsers may accept stray percent signs, but they are not valid path escapes.
    let path = raw.split(['?', '#']).next()?;
    for escape in path.split('%').skip(1) {
        if !escape
            .as_bytes()
            .get(..2)?
            .iter()
            .all(u8::is_ascii_hexdigit)
        {
            return None;
        }
    }
    Url::parse(raw).ok().filter(Url::has_host)
}

pub fn valid_url(raw: &str) -> bool {
    parse_url(raw).is_some()
}

pub fn plaintext_remote(raw: &str) -> bool {
    let Some((scheme, _)) = raw.split_once(':') else {
        return false;
    };
    if !scheme.eq_ignore_ascii_case("http") || Url::parse(raw).is_err() {
        return false;
    }
    !literal_loopback(raw)
}

fn literal_loopback(raw: &str) -> bool {
    // URL normalization turns hosts such as 127.1 and 2130706433 into 127.0.0.1.
    let Some(authority) = authority(raw) else {
        return false;
    };
    let host_port = authority.rsplit('@').next().unwrap_or_default();
    let host = match host_port.rsplit_once(':') {
        Some((host, port)) if port.bytes().all(|c| c.is_ascii_digit()) => host,
        _ => host_port,
    };
    host.eq_ignore_ascii_case("localhost") || matches!(host, "127.0.0.1" | "[::1]")
}

fn eligible(kind: ServiceKind, entry: &ServiceEntry) -> Result<(Url, &str), &'static str> {
    if !entry.enabled {
        return Err("disabled");
    }
    let credential = if kind.wants_token() {
        if entry.token.is_empty() {
            return Err("missing credential: token");
        }
        &entry.token
    } else {
        if entry.api_key.is_empty() {
            return Err("missing credential: api_key");
        }
        &entry.api_key
    };
    let url = parse_url(&entry.url).ok_or("invalid URL")?;
    if url.scheme() == "http" && !literal_loopback(&entry.url) {
        return Err("remote HTTP blocked; use HTTPS or loopback HTTP");
    }
    Ok((url, credential))
}

pub fn plan(settings: &Settings, selected: &[ServiceKind], verbose: bool) -> Vec<MediaJob> {
    let mut jobs = Vec::new();
    for kind in ServiceKind::ALL {
        if !selected.is_empty() && !selected.contains(&kind) {
            continue;
        }
        let Some(Some(entries)) = settings.services.get(&kind) else {
            continue;
        };
        let family = kind.name();
        let start = jobs.len();
        for entry in entries {
            if jobs.len() - start == PER_FAMILY {
                break;
            }
            let name = match entry.name.as_str() {
                "" | "Default" => family.to_owned(),
                name => format!("{family} ({})", clean(name)),
            };
            match eligible(kind, entry) {
                Ok((url, credential)) => jobs.push(MediaJob {
                    kind,
                    name,
                    url,
                    credential: credential.to_owned(),
                }),
                Err(reason) => debug(verbose, format_args!("Skipping {name}: {reason}")),
            }
        }
    }
    jobs
}
