use rust_motd::domain::BUILD;
use std::io::{self, Write};

fn main() -> io::Result<()> {
    match std::env::args_os()
        .nth(1)
        .as_deref()
        .and_then(|s| s.to_str())
    {
        Some("-v" | "--v") => writeln!(
            io::stdout(),
            "MOTD Script v{} (Built {})",
            BUILD.version,
            BUILD.date
        ),
        Some("-h" | "--h") => write!(io::stdout(), "{}", include_str!("usage.txt")),
        _ => Err(io::Error::other("report mode not linked yet")),
    }
}
