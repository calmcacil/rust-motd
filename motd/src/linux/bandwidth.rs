use super::helpers::{self, Helper};
use crate::domain::{Bandwidth, TrafficHistory};
use crate::io::debug;
use jiff::ZonedDateTime;
use std::fs;

pub fn default_interface() -> Option<String> {
    let routes = fs::read_to_string("/proc/net/route").ok()?;
    routes.lines().skip(1).find_map(|line| {
        let mut fields = line.split_whitespace();
        let interface = fields.next()?;
        (fields.next()? == "00000000").then(|| interface.to_owned())
    })
}

pub(super) fn collect(
    configured: &str,
    traffic: Option<TrafficHistory>,
    diagnostics: bool,
) -> Option<Bandwidth> {
    let configured = configured.trim();
    let automatic = configured.is_empty();
    let route = automatic.then(default_interface).flatten();
    let interface = if automatic {
        route.as_deref().unwrap_or("enp7s0")
    } else {
        configured
    };
    if let Some(usage) = traffic.and_then(|data| monthly_usage(data, interface, automatic)) {
        return Some(usage);
    }
    let tool = Helper::Vnstat
        .resolve()
        .inspect_err(|e| debug(diagnostics, format_args!("vnstat: {e}")))
        .ok()?;
    let mut output = helpers::run(&tool, &["--json", "m", "-i", interface]);
    if automatic && output.is_err() {
        output = helpers::run(&tool, &["--json", "m"]);
    }
    let output = output
        .inspect_err(|e| debug(diagnostics, format_args!("vnstat command failed: {e}")))
        .ok()?;
    let usage = serde_json::from_slice(&output)
        .ok()
        .and_then(|data| monthly_usage(data, interface, true));
    if usage.is_none() {
        debug(diagnostics, "Failed to parse vnstat monthly data");
    }
    usage
}

fn monthly_usage(data: TrafficHistory, preferred: &str, fallback: bool) -> Option<Bandwidth> {
    let interface = data
        .interfaces
        .iter()
        .find(|i| i.id.as_deref() == Some(preferred))
        .or_else(|| data.interfaces.first().filter(|_| fallback))?;
    let months = &interface.traffic.month;
    let today = ZonedDateTime::now().date();
    let month = months
        .iter()
        .find(|m| m.date.year == today.year() && m.date.month == today.month() as u8)
        .or_else(|| months.get(months.len().saturating_sub(2)))?;
    if !(1..=12).contains(&month.date.month) || month.date.year <= 0 {
        return None;
    }
    Some(Bandwidth {
        rx: month.rx,
        tx: month.tx,
        factor: f64::from(today.days_in_month()) / f64::from(today.day()),
    })
}
