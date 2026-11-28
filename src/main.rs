use crate::sonora::{App, Sonora};

mod auth;
mod menu;
mod sonora;

fn main() {
    Sonora::new().run().expect("Could not run Sonora.")
}
