mod figlet;
mod json;
mod terminal;

use crate::domain::*;
use crate::io::clean;
use std::io::{self, Write};

pub use json::json;
pub use terminal::{header, media, media_heading, system};

const RED: &str = "\x1b[0;31m";
const GREEN: &str = "\x1b[0;32m";
const YELLOW: &str = "\x1b[0;33m";

pub fn check(out: &mut dyn Write, color: bool, issues: &[Issue], json: bool) -> io::Result<()> {
    let mut issues: Vec<_> = issues
        .iter()
        .map(|issue| Issue {
            level: issue.level,
            message: clean(&issue.message),
        })
        .collect();
    if issues.is_empty() {
        issues.push(Issue {
            level: Level::Info,
            message: "Config OK.".into(),
        });
    }
    if json {
        return json::check(out, &issues);
    }
    for issue in issues {
        let (style, level) = match issue.level {
            Level::Info => (GREEN, "info"),
            Level::Warning => (YELLOW, "warning"),
            Level::Error => (RED, "error"),
        };
        writeln!(
            out,
            "{}: {}",
            terminal::styled(color, style, level),
            issue.message
        )?;
    }
    Ok(())
}

fn media_status(result: &MediaResult) -> (&'static str, String) {
    match *result {
        MediaResult::Unavailable => (YELLOW, "unavailable".into()),
        MediaResult::Episodes(n) => count(n, "missing episode"),
        MediaResult::Movies(n) => count(n, "missing movie"),
        MediaResult::Requests(n) => count(n, "pending request"),
        MediaResult::Streams { active: 0, .. } => (GREEN, "No active streams".into()),
        MediaResult::Streams {
            active,
            transcodes,
            mbps,
        } => {
            let (style, mut text) = if transcodes > 0 {
                (RED, format!("{active} streams, {transcodes} transcodes"))
            } else {
                (YELLOW, format!("{active} streams"))
            };
            if let Some(rate) = mbps {
                text.push_str(&format!(" ({rate:.2} Mbps)"));
            }
            (style, text)
        }
    }
}

fn count(n: i64, description: &str) -> (&'static str, String) {
    match n {
        0 => (GREEN, format!("No {description}s")),
        1 => (YELLOW, format!("1 {description}")),
        _ => (YELLOW, format!("{n} {description}s")),
    }
}
