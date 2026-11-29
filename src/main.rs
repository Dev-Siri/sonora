#[cfg(not(target_os = "macos"))]
compile_error!("Sonora only supports macOS.");
use crate::sonora::{AppHandler, Sonora};

mod app;
mod auth;
mod menu;
mod sonora;

fn main() {
    env_logger::init();
    Sonora::new().run().expect("Could not run Sonora.")
}
