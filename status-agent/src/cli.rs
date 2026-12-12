use std::path::PathBuf;

use anyhow::{Result, bail};

use crate::config::{self, Config};

pub const USAGE: &str = "usage: motd-status-agent {serve|check|install|uninstall|version} [flags]";

pub enum Command {
    Serve(PathBuf, String),
    Check(PathBuf, Option<String>),
    Install(Config, Option<PathBuf>),
    Uninstall(Option<String>, Option<PathBuf>),
}

fn help(command: &str, current: &str) {
    eprintln!(
        "Usage of {command}:\n  -config string\n    \tconfiguration file (default {:?})",
        config::current_path()
    );
    if command == "install" {
        eprintln!(
            "  -group string\n    \tlocal status access group (default {:?})\n  -linger\n    \tkeep user manager active after logout (default true)\n  -socket string\n    \tabsolute Unix socket path (default {:?})",
            config::GROUP,
            config::SOCKET
        );
    }
    eprint!("  -user string\n    \tworkload-owning user");
    if matches!(command, "serve" | "install") {
        eprintln!(" (default {current:?})");
    } else {
        eprintln!("; inferred from config when omitted");
    }
}

pub fn parse(
    command: &str,
    current: &str,
    mut args: impl Iterator<Item = String>,
) -> Result<Command> {
    let mut path = None;
    let mut user = None;
    let mut group = config::GROUP.to_owned();
    let mut socket = PathBuf::from(config::SOCKET);
    let mut linger = true;
    while let Some(arg) = args.next() {
        if !arg.starts_with('-') || matches!(arg.as_str(), "-" | "--") {
            break;
        }
        let flag = arg.strip_prefix("--").unwrap_or(&arg[1..]);
        let (name, inline) = flag
            .split_once('=')
            .map_or((flag, None), |(k, v)| (k, Some(v)));
        let mut value = || {
            inline
                .map(String::from)
                .or_else(|| args.next())
                .ok_or_else(|| anyhow::anyhow!("flag needs an argument: -{name}"))
        };
        match name {
            "config" => path = Some(PathBuf::from(value()?)),
            "user" => user = Some(value()?),
            "socket" if command == "install" => socket = value()?.into(),
            "group" if command == "install" => group = value()?,
            "linger" if command == "install" => {
                linger = match inline.unwrap_or("true") {
                    "1" | "t" | "T" | "TRUE" | "true" | "True" => true,
                    "0" | "f" | "F" | "FALSE" | "false" | "False" => false,
                    invalid => bail!("invalid boolean value {invalid:?} for -linger: parse error"),
                }
            }
            "help" | "h" => bail!("flag: help requested"),
            _ if name.is_empty() || name.starts_with('-') => bail!("bad flag syntax: {arg}"),
            _ => bail!("flag provided but not defined: -{name}"),
        }
    }
    Ok(match command {
        "serve" => Command::Serve(
            path.unwrap_or_else(config::current_path),
            user.unwrap_or_else(|| current.into()),
        ),
        "check" => Command::Check(path.unwrap_or_else(config::current_path), user),
        "install" => Command::Install(
            Config {
                user: user.unwrap_or_else(|| current.into()),
                group,
                socket_path: socket,
                linger,
            },
            path,
        ),
        "uninstall" => Command::Uninstall(user, path),
        _ => unreachable!("command validated before flag parsing"),
    })
}

pub fn report_flag_error(command: &str, current: &str, error: &anyhow::Error) {
    if error.to_string() != "flag: help requested" {
        eprintln!("{error}");
    }
    help(command, current);
}
