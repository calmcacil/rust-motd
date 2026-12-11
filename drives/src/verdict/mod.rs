use serde::Deserialize;
use serde_json::Value;

use crate::inventory::{Device, Drive, Kind, Namespace};
use Verdict::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Passed,
    OverallFailed,
    NvmeCritical,
    AtaPrefailNow,
    NvmeAdvisory,
    Missing,
    IdentityMismatch,
    AccessDenied,
    Sleeping,
    Unsupported,
    Timeout,
    InvalidResponse,
    ProbeError,
}

impl Verdict {
    pub fn state(&self) -> &'static str {
        match self {
            Passed => "healthy",
            OverallFailed | NvmeCritical => "failed",
            AtaPrefailNow | NvmeAdvisory => "warning",
            Missing | IdentityMismatch | AccessDenied | Sleeping | Unsupported | Timeout
            | InvalidResponse | ProbeError => "unknown",
        }
    }

    pub fn reason(&self) -> &'static str {
        match self {
            Passed => "passed",
            OverallFailed => "overall_failed",
            NvmeCritical => "nvme_critical",
            AtaPrefailNow => "ata_prefail_now",
            NvmeAdvisory => "nvme_advisory",
            Missing => "missing",
            IdentityMismatch => "identity_mismatch",
            AccessDenied => "access_denied",
            Sleeping => "sleeping",
            Unsupported => "unsupported",
            Timeout => "timeout",
            InvalidResponse => "invalid_response",
            ProbeError => "probe_error",
        }
    }
}

#[derive(Deserialize)]
struct Report {
    device: ReportDevice,
    model_name: Option<String>,
    serial_number: Option<String>,
    smart_support: Option<Support>,
    smart_status: Option<Status>,
    ata_smart_attributes: Option<Attributes>,
    nvme_namespace: Option<Namespace>,
    nvme_smart_health_information_log: Option<Health>,
}

#[derive(Deserialize)]
struct ReportDevice {
    r#type: String,
}

#[derive(Deserialize)]
struct Support {
    available: Option<bool>,
    enabled: Option<bool>,
}

#[derive(Deserialize)]
struct Status {
    passed: Option<bool>,
}

#[derive(Deserialize)]
struct Attributes {
    table: Option<Vec<Option<Attribute>>>,
}

#[derive(Deserialize)]
struct Attribute {
    value: Option<i64>,
    thresh: Option<i64>,
    flags: Option<Flags>,
}

#[derive(Deserialize)]
struct Flags {
    prefailure: Option<bool>,
    updated: Option<bool>,
}

#[derive(Deserialize)]
struct Health {
    critical_warning: Option<i64>,
}

const SMART_COMMAND_FAILED: u8 = 1 << 2;
const DISK_FAILING: u8 = 1 << 3;
const PREFAIL_NOW: u8 = 1 << 4;

// Positional arrays can deserialize as Rust structs but are not SMART objects.
fn parse_report(data: &[u8]) -> Option<Report> {
    let value: Value = serde_json::from_slice(data).ok()?;
    let object_or_null = |v: &Value| v.is_object() || v.is_null();
    if !value["device"].is_object()
        || ![
            "smart_support",
            "smart_status",
            "ata_smart_attributes",
            "nvme_namespace",
            "nvme_smart_health_information_log",
        ]
        .iter()
        .all(|key| object_or_null(&value[*key]))
    {
        return None;
    }
    if let Some(table) = value["ata_smart_attributes"]["table"].as_array()
        && !table
            .iter()
            .all(|row| object_or_null(row) && object_or_null(&row["flags"]))
    {
        return None;
    }
    serde_json::from_value(value).ok()
}

pub(crate) fn classify(drive: &Drive, device: &Device, data: &[u8], exit: u8) -> Verdict {
    let Some(report) = parse_report(data) else {
        return InvalidResponse;
    };
    if let Err(reason) = device.verify(
        drive,
        &report.device.r#type,
        report.model_name.as_deref().unwrap_or_default(),
        report.serial_number.as_deref().unwrap_or_default(),
        report.nvme_namespace.as_ref(),
    ) {
        return reason;
    }
    let passed = report.smart_status.and_then(|s| s.passed);
    if passed == Some(false) || exit & DISK_FAILING != 0 {
        return OverallFailed;
    }
    match device.kind() {
        Kind::Ata => {
            match report.smart_support {
                Some(Support {
                    available: Some(true),
                    enabled: Some(true),
                }) => (),
                Some(Support {
                    available: Some(_),
                    enabled: Some(_),
                }) => return Unsupported,
                _ => return InvalidResponse,
            }
            let Some(table) = report.ata_smart_attributes.and_then(|a| a.table) else {
                return InvalidResponse;
            };
            if passed.is_none() || table.is_empty() {
                return InvalidResponse;
            }
            for attribute in table.into_iter().flatten() {
                let Some(Flags {
                    prefailure: Some(true),
                    updated: Some(true),
                }) = attribute.flags
                else {
                    continue;
                };
                let Some(threshold) = attribute.thresh.filter(|v| *v > 0) else {
                    continue;
                };
                let Some(value) = attribute.value else {
                    return InvalidResponse;
                };
                if value <= threshold {
                    return AtaPrefailNow;
                }
            }
        }
        Kind::Nvme => {
            let Some(bits) = report
                .nvme_smart_health_information_log
                .and_then(|h| h.critical_warning)
                .and_then(|v| u8::try_from(v).ok())
            else {
                return InvalidResponse;
            };
            if bits & 0x0d != 0 {
                return NvmeCritical;
            }
            if passed.is_none() {
                return InvalidResponse;
            }
            if bits & 0x72 != 0 {
                return NvmeAdvisory;
            }
            if bits != 0 {
                return ProbeError;
            }
        }
    }
    // Historical events (bits 5-7) do not describe a current fault.
    if exit & (SMART_COMMAND_FAILED | PREFAIL_NOW) != 0 {
        InvalidResponse
    } else {
        Passed
    }
}
