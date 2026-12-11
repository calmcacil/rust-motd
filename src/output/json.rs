use super::media_status;
use crate::domain::*;
use serde::Serialize;
use std::io::{self, Write};

#[derive(Serialize)]
struct CheckReport<'a> {
    ok: bool,
    issues: &'a [Issue],
}

#[derive(Serialize)]
struct OutputReport<'a> {
    version: &'static str,
    system: SystemReport<'a>,
    #[serde(skip_serializing_if = "Option::is_none")]
    drive_health: Option<&'a DriveReport>,
    #[serde(skip_serializing_if = "Option::is_none")]
    containers: Option<&'a ContainerSummary>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    media: Vec<MediaItem<'a>>,
}

#[derive(Serialize)]
struct SystemReport<'a> {
    #[serde(skip_serializing_if = "str::is_empty")]
    tank_mount: &'a str,
    #[serde(skip_serializing_if = "str::is_empty")]
    interface: &'a str,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    reboot_required: bool,
}

#[derive(Serialize)]
struct MediaItem<'a> {
    name: &'a str,
    status: &'static str,
    text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<&'static str>,
}

impl<'a> From<&'a MediaOutcome> for MediaItem<'a> {
    fn from(item: &'a MediaOutcome) -> Self {
        let failed = matches!(item.result, MediaResult::Unavailable);
        Self {
            name: &item.name,
            status: if failed { "error" } else { "ok" },
            text: media_status(&item.result).1,
            error: failed.then_some("unavailable"),
        }
    }
}

fn document(out: &mut dyn Write, value: &impl Serialize) -> io::Result<()> {
    let mut bytes = serde_json::to_vec_pretty(value)?;
    bytes.push(b'\n');
    out.write_all(&bytes)
}

pub(super) fn check(out: &mut dyn Write, issues: &[Issue]) -> io::Result<()> {
    let ok = !issues.iter().any(|issue| issue.level == Level::Error);
    document(out, &CheckReport { ok, issues })
}

pub fn json(out: &mut dyn Write, _color: bool, report: &Report) -> io::Result<()> {
    let output = OutputReport {
        version: BUILD.version,
        system: SystemReport {
            tank_mount: &report.tank_mount,
            interface: &report.interface,
            reboot_required: report.reboot_required,
        },
        drive_health: report.drive_health.as_ref(),
        containers: report.containers.as_ref(),
        media: report.media.iter().map(MediaItem::from).collect(),
    };
    document(out, &output)
}
