use super::{GREEN, RED, YELLOW, media_status};
use crate::domain::*;
use crate::io::clean;
use std::fmt::Display;
use std::io::{self, Write};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

const BLUE: &str = "\x1b[0;34m";
const MAGENTA: &str = "\x1b[0;35m";
const CYAN: &str = "\x1b[0;36m";
const BOLD_CYAN: &str = "\x1b[1m\x1b[0;36m";
const LABEL_WIDTH: usize = 22;

pub(super) fn styled(color: bool, style: &str, value: impl Display) -> String {
    if color {
        format!("{style}{value}\x1b[0m")
    } else {
        value.to_string()
    }
}

struct Terminal<'a> {
    out: &'a mut dyn Write,
    color: bool,
}

impl Terminal<'_> {
    fn line(&mut self, style: &str, value: impl Display) -> io::Result<()> {
        writeln!(self.out, "{}", styled(self.color, style, value))
    }

    fn heading(&mut self, title: &str) -> io::Result<()> {
        writeln!(self.out)?;
        self.line(BOLD_CYAN, format_args!("━━━ {title} ━━━"))
    }

    fn row(&mut self, label: &str, style: &str, value: impl Display) -> io::Result<()> {
        let dots = LABEL_WIDTH.saturating_sub(label.width());
        write!(self.out, "{label}{:.<dots$}: ", "")?;
        self.line(style, value)
    }
}

pub fn header(
    out: &mut dyn Write,
    color: bool,
    host: &str,
    header: HeaderSettings,
) -> io::Result<()> {
    if matches!(header.style, HeaderStyle::None) {
        return Ok(());
    }
    writeln!(out)?;
    let mut term = Terminal { out, color };
    if matches!(header.style, HeaderStyle::Figlet)
        && let Some(banner) = super::figlet::render(host, header.font)
    {
        term.color &= header.rainbow;
        let rainbow = [RED, YELLOW, GREEN, CYAN, BLUE, MAGENTA];
        for (line, style) in banner.trim_end().lines().zip(rainbow.into_iter().cycle()) {
            term.line(style, clean(line))?;
        }
        return Ok(());
    }

    let text = format!("Connected to: {host}");
    if matches!(header.style, HeaderStyle::Plain) {
        return term.line(BOLD_CYAN, text);
    }
    let width = (text.len() + 5).max(40);
    let rule = "═".repeat(width - 2);
    let padding = " ".repeat(width - 4 - text.width());
    term.line(BOLD_CYAN, format_args!("╔{rule}╗"))?;
    term.line(BOLD_CYAN, format_args!("║  {text}{padding}║"))?;
    term.line(BOLD_CYAN, format_args!("╚{rule}╝"))
}

fn uptime(seconds: u64) -> String {
    let units = [
        (seconds / 86400, "day"),
        (seconds / 3600 % 24, "hour"),
        (seconds / 60 % 60, "minute"),
    ];
    let mut parts = Vec::new();
    for (n, unit) in units {
        if n > 0 {
            let suffix = if n == 1 { "" } else { "s" };
            parts.push(format!("{n} {unit}{suffix}"));
        }
    }
    if parts.is_empty() {
        "0 minutes".into()
    } else {
        parts.join(", ")
    }
}

fn gb(bytes: u64) -> f64 {
    bytes as f64 / 1_073_741_824.0
}

fn usage(value: &Usage) -> String {
    format!("{:.2} GB / {:.2} GB", gb(value.used), gb(value.total))
}

fn drive_status(report: &DriveReport) -> String {
    let drives = match report {
        DriveReport::Unavailable => return "unavailable".into(),
        DriveReport::Stale { .. } => return "stale".into(),
        DriveReport::Fresh { drives, .. } => drives,
    };
    let affected: Vec<_> = drives
        .iter()
        .filter(|drive| drive.state != "healthy")
        .map(|drive| format!("{} ({})", drive.label, drive.state))
        .collect();
    if affected.is_empty() {
        "healthy".into()
    } else {
        format!("degraded: {}", affected.join(", "))
    }
}

pub fn system(
    out: &mut dyn Write,
    color: bool,
    notice: Option<&str>,
    facts: &HostFacts,
    report: &Report,
) -> io::Result<()> {
    let mut term = Terminal { out, color };
    if let Some(message) = notice {
        term.line(YELLOW, format_args!("⚠ {}", clean(message)))?;
        writeln!(term.out)?;
    }
    term.heading("System Information")?;
    let os = clean(&facts.os);
    term.row(
        "OS Release",
        BLUE,
        if os.is_empty() { "Unknown" } else { &os },
    )?;
    term.row(
        "Uptime",
        BLUE,
        facts
            .uptime_seconds
            .map_or_else(|| "unknown".into(), uptime),
    )?;
    term.row("CPU Load", BLUE, clean(&facts.load))?;
    if let Some(memory) = &facts.memory {
        term.row("Memory", BLUE, usage(memory))?;
    }
    if let Some(bw) = &facts.bandwidth {
        for (label, bytes) in [("Bandwidth (rx)", bw.rx), ("Bandwidth (tx)", bw.tx)] {
            let used = gb(bytes);
            let estimate = used * bw.factor;
            term.row(
                label,
                BLUE,
                format_args!("{used:.2} GB / {estimate:.2} GB est"),
            )?;
        }
    }
    if report.reboot_required {
        term.row("Reboot", YELLOW, "Required")?;
    }
    if let Some(drives) = &report.drive_health {
        term.row("Drives", BLUE, drive_status(drives))?;
    }

    term.heading("Services & Resources")?;
    if let Some(summary) = &report.containers
        && summary.total > 0
    {
        let style = if summary.online == summary.total {
            GREEN
        } else {
            YELLOW
        };
        term.row("Containers", style, &summary.status)?;
    }
    if let Some(count) = facts.processes {
        term.row("Processes", BLUE, count)?;
    }
    if let Some(count) = facts.users {
        term.row("Logged in users", BLUE, count)?;
    }
    for (path, disk) in &facts.disks {
        let percent = if disk.total == 0 {
            0.0
        } else {
            disk.used as f64 / disk.total as f64 * 100.0
        };
        let label = format!("Disk ({})", clean(path));
        term.row(
            &label,
            BLUE,
            format_args!("{} ({percent:.0}% used)", usage(disk)),
        )?;
    }
    if let Some(temp) = facts.temperature {
        term.row("CPU Temperature", RED, format_args!("{temp:.0}°C"))?;
    }
    Ok(())
}

fn instance_label(name: &str) -> String {
    let mut label = clean(name);
    if label.ends_with(')') && label.width() > LABEL_WIDTH {
        let mut cells = 0;
        for (index, cluster) in label.grapheme_indices(true) {
            cells += cluster.width();
            if cells > LABEL_WIDTH - 2 {
                label.truncate(index);
                label.push_str("…)");
                break;
            }
        }
    }
    label
}

pub fn media_heading(out: &mut dyn Write, color: bool) -> io::Result<()> {
    Terminal { out, color }.heading("Media Services")
}

pub fn media(out: &mut dyn Write, color: bool, items: &[MediaOutcome]) -> io::Result<()> {
    let mut term = Terminal { out, color };
    for item in items {
        let (style, text) = media_status(&item.result);
        term.row(&instance_label(&item.name), style, text)?;
    }
    writeln!(out)
}
