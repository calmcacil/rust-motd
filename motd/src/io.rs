use std::fmt::Display;
use std::io::{self, Write};

pub fn clean(value: &str) -> String {
    value.chars().filter(|c| !c.is_control()).collect()
}

pub fn debug(enabled: bool, message: impl Display) {
    if enabled {
        let _ = writeln!(io::stderr(), "[DEBUG] {}", clean(&message.to_string()));
    }
}
