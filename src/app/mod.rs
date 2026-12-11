mod cli;
pub mod configure;

use std::io::{self, Write};
use std::process::ExitCode;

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
                writeln!(io::stderr(), "{message}")?;
                return Ok(ExitCode::FAILURE);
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
    if color {
        writeln!(out, "\x1b[0;31m{message}\x1b[0m")?;
    } else {
        writeln!(out, "{message}")?;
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
            message: clean(&message),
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
        Err(message) if message.starts_with("Error: Legacy YAML") => {
            return failure(out, color, &message);
        }
        Err(message) => {
            return failure(
                out,
                color,
                &format!("Error loading configuration: {}", clean(&message)),
            );
        }
    };
    let selection = match opts.selection() {
        Ok(s) => s,
        Err(message) => return failure(out, color, &format!("Error: {message}")),
    };
    let jobs = media::plan(&settings, &selection, opts.debug);
    let system = &settings.system;
    let terminal = if opts.json {
        None
    } else {
        output::header(out, color, &linux::header(opts.debug))?;
        out.flush()?;
        let notice = if BUILD.distribution == Distribution::Standalone {
            update::notice()
        } else {
            None
        };
        Some((notice, linux::collect(system, opts.debug)))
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
        containers: system.container_status.as_ref().and_then(|cfg| {
            containers::fetch(cfg)
                .inspect_err(|reason| {
                    debug(
                        opts.debug,
                        format_args!("Container status unavailable: {reason}"),
                    );
                })
                .ok()
        }),
        media: Vec::new(),
    };
    if matches!(report.drive_health, Some(DriveReport::Stale { .. })) {
        debug(
            opts.debug,
            "drive health stale: snapshot is older than 36 hours",
        );
    }
    if let Some((notice, facts)) = terminal {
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
