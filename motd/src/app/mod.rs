mod cli;
pub mod configure;

use std::io::{self, Write};
use std::process::ExitCode;

use crate::config::ConfigError;
use crate::domain::{BUILD, Distribution, DriveReport, Issue, Level, Report};
use crate::io::{clean, debug};
use crate::status::{containers, drives};
use crate::{config, linux, media, output, update};
use cli::{Invocation, Options};

pub fn run() -> ExitCode {
    let action = match cli::parse() {
        Ok(action) => action,
        Err((code, text)) => {
            let _ = io::stderr().write_all(text.as_bytes());
            return code.into();
        }
    };
    let mut out = io::stdout().lock();
    match dispatch(action, &mut out).and_then(|status| {
        out.flush()?;
        Ok(status)
    }) {
        Ok(status) => status,
        Err(err) => {
            let _ = writeln!(io::stderr(), "motd: {err}");
            ExitCode::FAILURE
        }
    }
}

fn dispatch(action: Invocation, out: &mut dyn Write) -> io::Result<ExitCode> {
    match action {
        Invocation::Help => write!(out, "{}", include_str!("../usage.txt"))?,
        Invocation::Version => {
            writeln!(out, "MOTD Script v{} (Built {})", BUILD.version, BUILD.date)?
        }
        Invocation::Report(opts) => return report(out, opts),
        Invocation::Check(opts) => return check(out, opts),
        Invocation::Configure(opts) => {
            if let Err(message) =
                configure::run(opts.config.as_deref(), opts.color, linux::default_interface)
            {
                return config_failure(out, opts.color, message, true);
            }
        }
        Invocation::Update { force, color } => {
            if BUILD.distribution == Distribution::Deb {
                writeln!(
                    io::stderr(),
                    "This binary is managed by dpkg. After configuring the rust-motd APT repository, run: sudo apt update && sudo apt install --only-upgrade rust-motd. Alternatively, install a verified release .deb package."
                )?;
                return Ok(ExitCode::FAILURE);
            }
            if let Err(message) = update::run(force, color) {
                return failure(out, color, &message);
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn failure(out: &mut dyn Write, color: bool, message: &str) -> io::Result<ExitCode> {
    error_line(out, color, message)?;
    Ok(ExitCode::FAILURE)
}

fn error_line(out: &mut dyn Write, color: bool, message: &str) -> io::Result<()> {
    if color {
        writeln!(out, "\x1b[0;31m{message}\x1b[0m")
    } else {
        writeln!(out, "{message}")
    }
}

fn config_failure(
    out: &mut dyn Write,
    color: bool,
    error: ConfigError,
    editing: bool,
) -> io::Result<ExitCode> {
    match error {
        ConfigError::Legacy {
            legacy,
            replacement,
            fallback,
        } => {
            error_line(
                out,
                color,
                "Error: Legacy YAML config is no longer supported in MOTD 2.0.",
            )?;
            writeln!(
                out,
                "Found legacy config at: {legacy}\nCreate a JSON config at: {replacement}"
            )?;
            if let Some(path) = fallback {
                writeln!(out, "Fallback JSON path: {path}")?;
            }
            writeln!(out, "See MIGRATE_v2.md for manual migration guidance.")?;
        }
        ConfigError::Unwritable(_) => {
            error_line(out, color, &error.to_string())?;
            let hint = "Create the file manually or use a writable path with -config.";
            if color {
                writeln!(out, "\x1b[0;33m{hint}\x1b[0m")?;
            } else {
                writeln!(out, "{hint}")?;
            }
        }
        ConfigError::Save(_) => return failure(out, color, &error.to_string()),
        ConfigError::Other(message) if editing => writeln!(io::stderr(), "{message}")?,
        ConfigError::Other(message) => {
            return failure(
                out,
                color,
                &format!("Error loading configuration: {}", clean(&message)),
            );
        }
    }
    Ok(ExitCode::FAILURE)
}

fn check(out: &mut dyn Write, opts: Options) -> io::Result<ExitCode> {
    let issues = match config::load(opts.config.as_deref(), false, false) {
        Ok(settings) => config::check(
            &settings,
            media::valid_url,
            media::plaintext_remote,
            containers::check,
        ),
        Err(message) => vec![Issue {
            level: Level::Error,
            message: message.to_string(),
        }],
    };
    output::check(out, opts.color, &issues, opts.json)?;
    Ok(if issues.iter().any(|i| i.level == Level::Error) {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

fn report(out: &mut dyn Write, opts: Options) -> io::Result<ExitCode> {
    let color = opts.color;
    let settings = match config::load(opts.config.as_deref(), opts.no_config, opts.debug) {
        Ok(settings) => settings,
        Err(error) => return config_failure(out, color, error, false),
    };
    let selection = match opts.selection() {
        Ok(s) => s,
        Err(message) => {
            debug(
                opts.debug,
                format_args!("Service selection failed: {message}"),
            );
            return failure(out, color, &format!("Error: {message}"));
        }
    };
    let jobs = media::plan(&settings, &selection, opts.debug);
    let system = &settings.system;
    let notice = if opts.json {
        None
    } else {
        output::header(
            out,
            color,
            &linux::hostname(),
            settings.header.unwrap_or_default(),
        )?;
        out.flush()?;
        update::notice()
    };
    let observation = system.container_status.as_ref().and_then(|cfg| {
        containers::fetch(cfg, !opts.json)
            .inspect_err(|reason| {
                debug(
                    opts.debug,
                    format_args!("Container status unavailable: {reason}"),
                )
            })
            .ok()
    });
    let (containers, bandwidth) = match observation {
        Some(status) => (Some(status.summary), status.bandwidth),
        None => (None, None),
    };
    let mut report = Report {
        tank_mount: system.tank_mount.clone(),
        interface: system.network.interface.clone(),
        reboot_required: linux::reboot_required(opts.debug),
        drive_health: system.drive_health.then(|| {
            drives::read_snapshot().unwrap_or_else(|reason| {
                debug(
                    opts.debug,
                    format_args!("Drive health unavailable: {reason}"),
                );
                DriveReport::Unavailable
            })
        }),
        containers,
        media: Vec::new(),
    };
    if matches!(report.drive_health, Some(DriveReport::Stale { .. })) {
        debug(
            opts.debug,
            "drive health stale: snapshot is older than 36 hours",
        );
    }
    if !opts.json {
        let facts = linux::collect(system, bandwidth, opts.debug);
        output::system(out, color, notice.as_deref(), &facts, &report)?;
        if !jobs.is_empty() {
            output::media_heading(out, color)?;
        }
        out.flush()?;
    }
    if !jobs.is_empty() {
        report.media = media::collect(jobs, opts.debug);
    }
    if opts.json {
        output::json(out, color, &report)?;
    } else {
        output::media(out, color, &report.media)?;
    }
    Ok(ExitCode::SUCCESS)
}
