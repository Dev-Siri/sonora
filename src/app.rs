use anyhow::Result;
use tao::event_loop::EventLoopProxy;
use tokio::sync::Mutex;

use crate::{
    auth::oauth::Oauth,
    menu::{MenuAction, MenuState},
    sonora::{AppLifecycle, TrayUpdate},
};

pub struct App {
    state: Mutex<MenuState>,
}

impl App {
    pub fn new() -> Self {
        Self {
            state: Mutex::new(MenuState::new()),
        }
    }
}

impl AppLifecycle for App {
    async fn on_mount(&self, proxy: EventLoopProxy<TrayUpdate>) -> Result<()> {
        let _ = proxy.send_event(TrayUpdate::SetTooltip("Sonora".to_string()));

        let mut state = self.state.lock().await;
        if let Some(session) = Oauth::get_cached_session().await? {
            state.session = Some(session);
            let _ = proxy.send_event(TrayUpdate::RebuildMenu(state.clone()));
        }

        Ok(())
    }

    async fn on_event(&self, action: MenuAction, proxy: EventLoopProxy<TrayUpdate>) -> Result<()> {
        match action {
            MenuAction::Login => {
                if let Ok(session) = Oauth::login().await {
                    let mut state = self.state.lock().await;
                    state.session = Some(session);

                    let _ = proxy.send_event(TrayUpdate::RebuildMenu(state.clone()));
                }
            }
            MenuAction::Logout => {
                let mut state = self.state.lock().await;
                *state = MenuState::new();

                let _ = proxy.send_event(TrayUpdate::RebuildMenu(state.clone()));
            }
            MenuAction::SelectDevice(_device) => {
                // let _ = proxy.send_event(TrayUpdate::Quit);
            }
            MenuAction::Quit => {
                let _ = proxy.send_event(TrayUpdate::Quit);
            }
        };

        Ok(())
    }
}
