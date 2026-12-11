use super::helpers::{self, Helper};
use crate::domain::Bandwidth;
use crate::io::debug;
use chrono::{Datelike, Local};
use serde::Deserialize;
use std::fs;

pub fn default_interface() -> Option<String> {
    let routes = fs::read_to_string("/proc/net/route").ok()?;
    routes.lines().skip(1).find_map(|line| {
        let mut fields = line.split_whitespace();
        let interface = fields.next()?;
        (fields.next()? == "00000000").then(|| interface.to_owned())
    })
}

pub(super) fn collect(configured: &str, diagnostics: bool) -> Option<Bandwidth> {
    let tool = Helper::Vnstat
        .resolve()
        .inspect_err(|e| debug(diagnostics, format_args!("vnstat: {e}")))
        .ok()?;
    let configured = configured.trim();
    let automatic = configured.is_empty();
    let route = automatic.then(default_interface).flatten();
    let interface = if automatic {
        route.as_deref().unwrap_or("enp7s0")
    } else {
        configured
    };
    let mut output = helpers::run(&tool, &["--json", "m", "-i", interface]);
    if automatic && output.is_err() {
        output = helpers::run(&tool, &["--json", "m"]);
    }
    let output = output
        .inspect_err(|e| debug(diagnostics, format_args!("vnstat command failed: {e}")))
        .ok()?;
    let usage = monthly_usage(&output, interface);
    if usage.is_none() {
        debug(diagnostics, "Failed to parse vnstat monthly data");
    }
    usage
}

#[derive(Deserialize)]
struct Vnstat {
    interfaces: Vec<Interface>,
}

#[derive(Deserialize)]
struct Interface {
    id: Option<String>,
    traffic: Traffic,
}

#[derive(Deserialize)]
struct Traffic {
    month: Vec<Month>,
}

#[derive(Deserialize)]
struct Month {
    rx: u64,
    tx: u64,
    date: Date,
}

#[derive(Deserialize)]
struct Date {
    year: i32,
    month: u32,
}

fn monthly_usage(output: &[u8], preferred: &str) -> Option<Bandwidth> {
    let data: Vnstat = serde_json::from_slice(output).ok()?;
    let interface = data
        .interfaces
        .iter()
        .find(|i| i.id.as_deref() == Some(preferred))
        .or_else(|| data.interfaces.first())?;
    let months = &interface.traffic.month;
    let today = Local::now().date_naive();
    let month = months
        .iter()
        .find(|m| m.date.year == today.year() && m.date.month == today.month())
        .or_else(|| months.get(months.len().saturating_sub(2)))?;
    Some(Bandwidth {
        rx: month.rx,
        tx: month.tx,
        factor: f64::from(today.num_days_in_month()) / f64::from(today.day()),
    })
}
