use crate::domain::{ServiceKind, ServiceSelection};
use crate::io::clean;
use std::{
    env,
    ffi::{OsStr, OsString},
    path::PathBuf,
};

pub enum Invocation {
    Help,
    Version,
    Report(Options),
    Check(Options),
    Configure(Options),
    Update { force: bool, color: bool },
}

#[derive(Default)]
pub struct Options {
    pub config: Option<PathBuf>,
    pub no_config: bool,
    pub json: bool,
    pub debug: bool,
    pub color: bool,
    pub services: String,
}

impl Options {
    pub fn selection(&self) -> Result<ServiceSelection, String> {
        let mut selected = Vec::new();
        for part in self
            .services
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let kind = ServiceKind::ALL
                .into_iter()
                .find(|k| k.name().eq_ignore_ascii_case(part))
                .ok_or_else(|| format!("unknown service {:?}", part.to_lowercase()))?;
            if !selected.contains(&kind) {
                selected.push(kind);
            }
        }
        Ok(selected)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Report,
    Check,
    Configure,
}

impl Mode {
    fn usage(self, program: &OsStr) -> String {
        let mut usage = String::from("Usage of ");
        usage.push_str(match self {
            Self::Report => program.to_str().unwrap_or("motd"),
            Self::Check => "check-config",
            Self::Configure => "configure",
        });
        usage.push_str(":\n  -config string\n    \t");
        if self == Self::Configure {
            usage.push_str("Write config to a specific JSON file\n");
        } else {
            usage.push_str("Load config from a specific JSON file\n");
        }
        if self == Self::Report {
            usage.push_str("  -d\tEnable debug mode\n  -h\tShow help message\n  -json\n    \tOutput machine-readable JSON\n");
        }
        if self == Self::Check {
            usage.push_str("  -json\n    \tOutput diagnostics as JSON\n");
        }
        usage.push_str("  -no-color\n    \tDisable ANSI colors\n");
        if self == Self::Report {
            usage.push_str("  -no-config\n    \tSkip config loading and show system information only\n  -services string\n    \tOnly show selected media services (comma-separated)\n  -v\tShow version information\n");
        }
        usage
    }
}

pub fn parse() -> Result<Invocation, (u8, String)> {
    let mut args = env::args_os();
    let program = args.next().unwrap_or_default();
    let mut args = args.peekable();
    let env_color = env::var_os("NO_COLOR").is_none_or(|s| s.is_empty());
    let mode = match args.peek().and_then(|s| s.to_str()) {
        Some("self-update") => {
            return Ok(Invocation::Update {
                force: args.nth(1).is_some_and(|s| s == "--force"),
                color: env_color,
            });
        }
        Some("configure") => Mode::Configure,
        Some("check-config") => Mode::Check,
        _ => Mode::Report,
    };
    if mode != Mode::Report {
        args.next();
    }
    let mut options = Options::default();
    let (mut help, mut version, mut no_color) = (false, false, false);
    let fail = |reason: String| (2, format!("{}\n{}", clean(&reason), mode.usage(&program)));
    while let Some(arg) = args.peek() {
        let bytes = arg.as_encoded_bytes();
        if bytes == b"--" {
            args.next();
            break;
        }
        if !bytes.starts_with(b"-") || bytes == b"-" {
            break;
        }
        let arg = args.next().expect("peeked argument");
        let raw = arg.as_encoded_bytes();
        let raw = raw.strip_prefix(b"--").unwrap_or(&raw[1..]);
        if matches!(raw.first(), Some(b'-' | b'=')) {
            return Err(fail(format!("bad flag syntax: {}", arg.to_string_lossy())));
        }
        let mut parts = raw.splitn(2, |b| *b == b'=');
        let name = String::from_utf8_lossy(parts.next().unwrap_or_default());
        let value = parts.next();
        let boolean = || match value {
            None | Some(b"1" | b"t" | b"T" | b"true" | b"True" | b"TRUE") => Ok(true),
            Some(b"0" | b"f" | b"F" | b"false" | b"False" | b"FALSE") => Ok(false),
            Some(v) => Err(fail(format!(
                "invalid boolean value {:?} for -{name}: parse error",
                String::from_utf8_lossy(v)
            ))),
        };
        let mut string = || {
            use std::os::unix::ffi::OsStringExt;
            value
                .map(|v| OsString::from_vec(v.to_vec()))
                .or_else(|| args.next())
                .ok_or_else(|| fail(format!("flag needs an argument: -{name}")))
        };
        match name.as_ref() {
            "h" if mode == Mode::Report => help = boolean()?,
            "h" | "help" => {
                return Err((
                    if mode == Mode::Report { 0 } else { 2 },
                    mode.usage(&program),
                ));
            }
            "v" if mode == Mode::Report => version = boolean()?,
            "d" if mode == Mode::Report => options.debug = boolean()?,
            "no-color" => no_color = boolean()?,
            "no-config" if mode == Mode::Report => options.no_config = boolean()?,
            "json" if mode != Mode::Configure => options.json = boolean()?,
            "config" => {
                let path = string()?;
                options.config =
                    (!path.to_string_lossy().trim().is_empty()).then(|| PathBuf::from(path));
            }
            "services" if mode == Mode::Report => {
                options.services = string()?.to_string_lossy().into_owned()
            }
            _ => return Err(fail(format!("flag provided but not defined: -{name}"))),
        }
    }
    options.color = env_color && !no_color && !options.json;
    Ok(match mode {
        Mode::Report if help => Invocation::Help,
        Mode::Report if version => Invocation::Version,
        Mode::Report => Invocation::Report(options),
        Mode::Check => Invocation::Check(options),
        Mode::Configure => {
            let rest = args.collect::<Vec<_>>();
            if !rest.is_empty() {
                return Err((
                    2,
                    format!(
                        "configure: unexpected arguments: {}\n",
                        clean(&rest.join(OsStr::new(" ")).to_string_lossy())
                    ),
                ));
            }
            Invocation::Configure(options)
        }
    })
}
