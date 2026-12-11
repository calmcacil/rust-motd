use std::fmt::Display;

pub fn clean(value: &str) -> String {
    value.chars().filter(|c| !c.is_control()).collect()
}

pub fn debug(enabled: bool, message: impl Display) {
    if enabled {
        eprintln!("[DEBUG] {}", clean(&message.to_string()));
    }
}
