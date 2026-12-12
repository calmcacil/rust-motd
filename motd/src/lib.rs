#[cfg(not(target_os = "linux"))]
compile_error!("motd 1.0 requires Linux");

mod app;
mod config;
mod domain;
mod io;
mod linux;
mod media;
mod output;
mod status;
mod update;

pub use app::run;
