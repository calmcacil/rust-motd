mod cache;
mod install;
mod release;
mod verify;

use crate::domain::{BUILD, Distribution};
use crate::io::clean;
use semver::Version;
use std::io::{self, IsTerminal, Write};

pub fn notice() -> Option<String> {
    if BUILD.distribution == Distribution::Deb {
        return None;
    }
    let current = Version::parse(BUILD.version).ok()?;
    let latest = cache::latest()?;
    current.cmp_precedence(&latest).is_lt().then(|| {
        format!("An update is available for motd ({current} → {latest}). Run 'motd self-update' to upgrade.")
    })
}

pub fn run(force: bool, color: bool) -> Result<(), String> {
    update(force, color).map_err(|e| clean(&e.to_string()))
}

fn update(force: bool, color: bool) -> io::Result<()> {
    let mut out = io::stdout().lock();
    let [red, green, yellow, blue, cyan, reset] = if color {
        [
            "\x1b[0;31m",
            "\x1b[0;32m",
            "\x1b[0;33m",
            "\x1b[0;34m",
            "\x1b[0;36m",
            "\x1b[0m",
        ]
    } else {
        [""; 6]
    };
    writeln!(out, "{cyan}Checking for updates...{reset}")?;
    let release = release::Release::lookup()
        .map_err(|e| io::Error::other(format!("Error checking for updates: {e}")))?;
    let current = clean(BUILD.version);
    let latest = &release.version;
    writeln!(out, "Current version: {blue}{current}{reset}")?;
    writeln!(out, "Latest version:  {blue}{latest}{reset}")?;
    if !force {
        if !Version::parse(BUILD.version).is_ok_and(|v| v.cmp_precedence(latest).is_lt()) {
            return writeln!(out, "{green}Already running the latest version!{reset}");
        }
        writeln!(out, "\n{yellow}A new version is available!{reset}")?;
        writeln!(
            out,
            "Update from {red}{current}{reset} to {green}{latest}{reset}?"
        )?;
        if !confirm(&mut out)? {
            return writeln!(out, "Update cancelled.");
        }
    }

    let transaction = install::Transaction::begin()?;
    writeln!(out, "\n{cyan}Updating to version {latest}...{reset}")?;
    transaction.install(&release)?;
    writeln!(
        out,
        "{green}Successfully updated to version {latest}!{reset}"
    )
}

fn confirm(out: &mut impl Write) -> io::Result<bool> {
    let stdin = io::stdin();
    if !stdin.is_terminal() {
        writeln!(
            out,
            "Non-interactive mode detected. Use --force to update without prompt."
        )?;
        return Ok(false);
    }
    write!(out, "Update? [y/N]: ")?;
    out.flush()?;
    let mut answer = String::new();
    stdin.read_line(&mut answer)?;
    Ok(
        answer.ends_with('\n')
            && matches!(answer.trim().to_ascii_lowercase().as_str(), "y" | "yes"),
    )
}
