use super::Wizard;
use crate::domain::{ServiceEntry, ServiceKind};
use crate::io::clean;
use reqwest::Url;

// Only show the origin: a URL may also contain credentials, keys in paths, or queries.
fn safe_url(raw: &str) -> String {
    if raw.is_empty() {
        return String::new();
    }
    match Url::parse(raw) {
        Ok(url) if matches!(url.scheme(), "http" | "https") && url.has_host() => {
            url.origin().ascii_serialization()
        }
        _ => "[invalid URL]".into(),
    }
}

fn instance(entry: &ServiceEntry) -> String {
    format!("{} {}", clean(&entry.name), safe_url(&entry.url))
}

impl Wizard {
    pub(super) fn services(
        &mut self,
        kind: ServiceKind,
        list: &mut Option<Vec<ServiceEntry>>,
    ) -> Result<(), String> {
        let family = kind.name();
        let entries = match list {
            Some(entries) if !entries.is_empty() => entries,
            _ => {
                if self.confirm(&format!("Setup {family}"), false)? {
                    let mut entry = ServiceEntry {
                        enabled: true,
                        ..Default::default()
                    };
                    self.edit_instance(kind, &mut entry)?;
                    *list = Some(vec![entry]);
                }
                return Ok(());
            }
        };

        self.line(&format!("\n{family} configured:"))?;
        for (i, entry) in entries.iter().enumerate() {
            self.line(&format!("  Instance {}: {}", i + 1, instance(entry)))?;
        }
        let action = self.answer(&format!("Update/delete {family}"), "Y/n/d")?;
        match action.to_ascii_lowercase().as_str() {
            "n" | "no" => (),
            "d" | "del" | "delete" => {
                for i in (0..entries.len()).rev() {
                    let question =
                        format!("  Delete instance {}: {}?", i + 1, instance(&entries[i]));
                    if self.answer(&question, "y/N")?.eq_ignore_ascii_case("y") {
                        entries.remove(i);
                    }
                }
            }
            _ => {
                for (i, entry) in entries.iter_mut().enumerate() {
                    self.line(&format!("  --- Instance {} ---", i + 1))?;
                    self.edit_instance(kind, entry)?;
                }
            }
        }
        Ok(())
    }

    fn edit_instance(&mut self, kind: ServiceKind, entry: &mut ServiceEntry) -> Result<(), String> {
        let (name, port) = match kind {
            ServiceKind::Plex => ("Main", 32400),
            ServiceKind::Jellyfin => ("Main", 8096),
            ServiceKind::Sonarr => ("HD", 8989),
            ServiceKind::Radarr => ("HD", 7878),
            ServiceKind::Seerr => ("Main", 5055),
        };
        self.setting("  name", &mut entry.name, name)?;
        if entry.url.is_empty() {
            entry.url = format!("http://localhost:{port}");
        }
        let url = self.answer("  url", &safe_url(&entry.url))?;
        if !url.is_empty() {
            entry.url = url;
        }
        if let Ok(url) = Url::parse(&entry.url)
            && url.scheme() == "http"
            && !matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))
        {
            let warning = format!(
                "Warning: API key/token will be sent in plaintext over HTTP to {}",
                safe_url(&entry.url)
            );
            self.line(&format!("  {}", self.style("0;33", &warning)))?;
        }
        let (label, credential) = if kind.wants_token() {
            ("  token", &mut entry.token)
        } else {
            ("  api_key", &mut entry.api_key)
        };
        let hint = if credential.is_empty() { "" } else { "******" };
        let answer = self.answer(label, hint)?;
        if !answer.is_empty() {
            *credential = answer;
        }
        Ok(())
    }
}
