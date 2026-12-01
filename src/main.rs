#[cfg(not(target_os = "macos"))]
compile_error!("Sonora only supports macOS.");
use crate::{
    platform::macos,
    sonora::{AppHandler, Sonora},
};

mod app;
mod menu;
mod oauth;
mod platform;
mod playback;
mod sonora;

fn main() {
    env_logger::init();

    if let Err(err) = Sonora::new().expect("Could not build Sonora.").run() {
        log::error!("Could not run Sonora: {}", err);
        let _ = macos::alert::ns_create_alert(macos::alert::AlertOpts {
            message_text: "Unable to Launch Sonora",
            informative_text: "Something went wrong and Sonora could not be launched.",
            alert_style: macos::alert::AlertStyle::Critical,
        });
    }
}
