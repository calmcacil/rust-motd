mod bandwidth;
mod helpers;
mod sessions;

use crate::domain::{HostFacts, SystemSettings, TrafficHistory, Usage};
use crate::io::{clean, debug};
pub use bandwidth::default_interface;
use std::fs;
use std::io::{self, ErrorKind};

pub fn hostname() -> String {
    let uname = rustix::system::uname();
    let name = uname.nodename().to_string_lossy();
    let short = match name.split_once('.') {
        Some((label, _)) if !label.is_empty() => label,
        _ => &name,
    };
    let mut hostname = clean(short);
    if hostname.is_empty() {
        hostname = "localhost".into();
    }
    hostname
}

pub fn reboot_required(diagnostics: bool) -> bool {
    for path in ["/run/reboot-required", "/var/run/reboot-required"] {
        match fs::metadata(path) {
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            Err(e) => debug(
                diagnostics,
                format_args!("Reboot marker unavailable: {path}: {e}"),
            ),
            Ok(info) if info.is_file() => return true,
            Ok(_) => debug(
                diagnostics,
                format_args!("Reboot marker {path} is not a regular file"),
            ),
        }
        return false;
    }
    false
}

pub fn collect(
    system: &SystemSettings,
    traffic: Option<TrafficHistory>,
    diagnostics: bool,
) -> HostFacts {
    let os = probe("/etc/os-release", diagnostics, |data| {
        let value = data
            .lines()
            .find_map(|line| line.strip_prefix("PRETTY_NAME="))?;
        Some(clean(value.trim_matches('"')))
    })
    .unwrap_or_else(|| "Unknown".into());
    let uptime_seconds = probe("/proc/uptime", diagnostics, |data| {
        let seconds: f64 = data.split_whitespace().next()?.parse().ok()?;
        seconds.is_finite().then(|| seconds.max(0.0) as u64)
    });
    let load = probe("/proc/loadavg", diagnostics, |data| {
        let mut fields = data.split_whitespace();
        Some(clean(
            &[fields.next()?, fields.next()?, fields.next()?].join(", "),
        ))
    })
    .unwrap_or_default();
    let memory = probe("/proc/meminfo", diagnostics, memory);
    let bandwidth = bandwidth::collect(&system.network.interface, traffic, diagnostics);
    let processes = processes()
        .inspect_err(|e| debug(diagnostics, format_args!("Processes: {e}")))
        .ok();
    let users = sessions::count(diagnostics);
    let mut disks = Vec::new();
    for path in ["/", &system.tank_mount] {
        if path.is_empty() {
            continue;
        }
        if let Some(usage) = disk(path) {
            disks.push((path.to_owned(), usage));
        } else {
            debug(diagnostics, "Disk usage unavailable");
        }
    }
    let temperature = temperature();
    if temperature.is_none() {
        debug(diagnostics, "CPU temperature unavailable");
    }
    HostFacts {
        os,
        uptime_seconds,
        load,
        memory,
        bandwidth,
        processes,
        users,
        disks,
        temperature,
    }
}

fn probe<T>(path: &str, diagnostics: bool, parse: impl FnOnce(&str) -> Option<T>) -> Option<T> {
    let data = fs::read_to_string(path)
        .inspect_err(|e| debug(diagnostics, format_args!("{path}: {e}")))
        .ok()?;
    let value = parse(&data);
    if value.is_none() {
        debug(diagnostics, format_args!("Invalid data in {path}"));
    }
    value
}

fn memory(data: &str) -> Option<Usage> {
    let mut total = 0u64;
    let mut available = 0u64;
    for line in data.lines() {
        let mut fields = line.split_whitespace();
        match fields.next() {
            Some("MemTotal:") => total = fields.next()?.parse().ok()?,
            Some("MemAvailable:") => available = fields.next()?.parse().ok()?,
            _ => {}
        }
    }
    if total == 0 {
        return None;
    }
    Some(Usage {
        total: total.checked_mul(1024)?,
        used: total.checked_sub(available)?.checked_mul(1024)?,
    })
}

fn processes() -> io::Result<usize> {
    let mut count = 0;
    for entry in fs::read_dir("/proc")? {
        let entry = entry?;
        if entry
            .file_name()
            .as_encoded_bytes()
            .iter()
            .all(u8::is_ascii_digit)
            && entry.file_type()?.is_dir()
        {
            count += 1;
        }
    }
    Ok(count)
}

fn disk(path: &str) -> Option<Usage> {
    let stats = rustix::fs::statfs(path).ok()?;
    let size = u64::try_from(stats.f_bsize).ok()?;
    let total = stats.f_blocks.checked_mul(size)?;
    let free = stats.f_bavail.checked_mul(size)?;
    Some(Usage {
        total,
        used: total.checked_sub(free)?,
    })
}

fn temperature() -> Option<f64> {
    let mut zones: Vec<_> = fs::read_dir("/sys/class/thermal")
        .ok()?
        .flatten()
        .filter(|entry| {
            entry
                .file_name()
                .as_encoded_bytes()
                .starts_with(b"thermal_zone")
        })
        .map(|entry| entry.path().join("temp"))
        .collect();
    zones.sort_unstable();
    zones.iter().find_map(|path| {
        let value: u32 = fs::read_to_string(path).ok()?.trim().parse().ok()?;
        (1..=150_000)
            .contains(&value)
            .then(|| f64::from(value) / 1000.0)
    })
}
