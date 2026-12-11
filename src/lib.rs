#[cfg(not(target_os = "linux"))]
compile_error!("motd 1.0 requires Linux");

pub mod domain;
pub mod io;
pub mod linux;
pub mod media;
pub mod output;
pub mod status;
