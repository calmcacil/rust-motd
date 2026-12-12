mod bandwidth;
mod cli;
mod command;
mod config;
mod http;
mod install;
mod protocol;
mod quadlet;
mod socket;

use std::process::ExitCode;

use anyhow::{Context, Result, ensure};
use nix::unistd::{User, geteuid, getuid};

use cli::Command;
use config::Config;

// OpenOptions masks O_PATH. Pin the entry without following links or opening
// sockets, devices or FIFOs for I/O before their type has been checked.
fn pin_entry(path: &std::path::Path) -> std::io::Result<std::fs::File> {
    use nix::fcntl::{OFlag, open};
    let flags = OFlag::O_PATH | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC;
    Ok(open(path, flags, nix::sys::stat::Mode::empty())?.into())
}

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let command = args.next();
    let command = match command.as_deref().and_then(|name| name.to_str()) {
        Some("version") => {
            if cfg!(debug_assertions) {
                println!("dev");
            } else {
                println!("v{}", env!("CARGO_PKG_VERSION"));
            }
            return ExitCode::SUCCESS;
        }
        Some(name @ ("check" | "serve" | "install" | "uninstall")) => name,
        _ => {
            eprintln!("{}", cli::USAGE);
            return ExitCode::from(2);
        }
    };
    let Ok(args) = args
        .map(|arg| arg.into_string())
        .collect::<Result<Vec<_>, _>>()
    else {
        eprintln!("arguments must be valid UTF-8");
        return ExitCode::FAILURE;
    };
    match run(command, args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error:#}");
            ExitCode::FAILURE
        }
    }
}

fn run(command: &str, args: Vec<String>) -> Result<()> {
    let current = User::from_uid(getuid())?.context("current user not found")?;
    let cmd = cli::parse(command, &current.name, args.into_iter())
        .inspect_err(|e| cli::report_flag_error(command, &current.name, e))?;
    match cmd {
        Command::Check(path, user) => Config::load(&path)
            .context("configuration")?
            .check(user.as_deref()),
        Command::Install(config, path) => install::install(config, path),
        Command::Uninstall(user, path) => install::uninstall(user, path),
        Command::Serve(path, user) => {
            let config = Config::load(&path).context("load configuration")?;
            let owner = if config.user.is_empty() {
                user
            } else {
                config.user
            };
            ensure!(
                owner == current.name,
                "configured workload user {owner:?} does not match current user {:?}",
                current.name
            );
            ensure!(
                !current.uid.is_root() && geteuid() == current.uid,
                "serve must run as the unprivileged workload user, not root"
            );
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()?
                .block_on(socket::serve(config.socket_path, config.group, current.dir))
        }
    }
}
