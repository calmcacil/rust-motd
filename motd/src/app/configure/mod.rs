mod services;

use crate::config::{ConfigError, resolve_edit};
use crate::domain::{DEFAULT_SOCKET, ServiceKind, SystemSettings};
use crate::io::clean;
use std::io::{self, BufRead, StdinLock, StdoutLock, Write};
use std::path::Path;

pub fn run(
    path: Option<&Path>,
    color: bool,
    default_interface: fn() -> Option<String>,
) -> Result<(), ConfigError> {
    let (target, mut settings) = resolve_edit(path)?;
    let name = target.label();
    let mut wizard = Wizard {
        input: io::stdin().lock(),
        output: io::stdout().lock(),
        color,
    };
    let action = if target.exists() {
        "Editing existing config at"
    } else {
        "No existing config found. Creating new config at"
    };
    wizard.line(&format!("{action} {}\n", wizard.style("0;36", &name)))?;
    wizard.line(&wizard.style("1", "━━━ System Setup ━━━"))?;
    wizard.system(&mut settings.system, default_interface)?;
    wizard.line("")?;
    wizard.line(&wizard.style("1", "━━━ Service Setup ── toggle services on/off ──"))?;
    for kind in ServiceKind::ALL {
        wizard.services(kind, settings.services.entry(kind).or_default())?;
    }
    target
        .save(&settings)
        .map_err(|e| ConfigError::Save(clean(&e.to_string())))?;
    wizard.line("")?;
    wizard.line(&wizard.style("0;32", &format!("Configuration saved to {name}")))?;
    Ok(())
}

struct Wizard {
    input: StdinLock<'static>,
    output: StdoutLock<'static>,
    color: bool,
}

impl Wizard {
    fn style(&self, code: &str, text: &str) -> String {
        if self.color {
            format!("\x1b[{code}m{text}\x1b[0m")
        } else {
            text.into()
        }
    }

    fn line(&mut self, text: &str) -> Result<(), String> {
        writeln!(self.output, "{text}")
            .map_err(|e| format!("Cannot write configuration prompt: {e}"))
    }

    fn answer(&mut self, label: &str, display: &str) -> Result<String, String> {
        write!(self.output, "{label} [{}]: ", clean(display))
            .and_then(|()| self.output.flush())
            .map_err(|e| format!("Cannot write configuration prompt: {e}"))?;
        let mut line = String::new();
        self.input
            .read_line(&mut line)
            .map_err(|e| format!("Cannot read configuration: {e}"))?;
        if !line.ends_with('\n') {
            return Err("Configuration cancelled: unexpected end of input".into());
        }
        Ok(line.trim().to_owned())
    }

    fn setting(&mut self, label: &str, value: &mut String, fallback: &str) -> Result<(), String> {
        if value.is_empty() {
            *value = fallback.into();
        }
        let answer = self.answer(label, value)?;
        if !answer.is_empty() {
            *value = answer;
        }
        Ok(())
    }

    fn confirm(&mut self, label: &str, default: bool) -> Result<bool, String> {
        let hint = if default { "Y/n" } else { "y/N" };
        Ok(
            match self.answer(label, hint)?.to_ascii_lowercase().as_str() {
                "y" | "yes" => true,
                "n" | "no" => false,
                _ => default,
            },
        )
    }

    fn system(
        &mut self,
        system: &mut SystemSettings,
        default_interface: fn() -> Option<String>,
    ) -> Result<(), String> {
        let interface = &mut system.network.interface;
        if interface.is_empty() {
            *interface = default_interface().unwrap_or_default();
        }
        self.setting("Network interface", interface, "eth0")?;
        self.setting(
            "Tank mount path (leave empty to skip)",
            &mut system.tank_mount,
            "",
        )?;
        let keep = system.container_status.is_some();
        let question = if keep {
            "Keep container status agent"
        } else {
            "Setup container status agent"
        };
        if self.confirm(question, keep)? {
            let agent = system.container_status.get_or_insert_default();
            self.setting(
                "Container status socket",
                &mut agent.socket_path,
                DEFAULT_SOCKET,
            )?;
            self.setting("Maximum status age", &mut agent.max_age, "30s")?;
        } else {
            system.container_status = None;
        }
        Ok(())
    }
}
