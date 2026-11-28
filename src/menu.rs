use librespot_core::Session;
use std::collections::HashMap;
use tray_icon::menu::{Menu, MenuId, MenuItem, PredefinedMenuItem};

#[derive(Debug, Clone)]
pub enum MenuAction {
    Login,
    Logout,
    SelectDevice(String),
    Quit,
}

#[derive(Clone)]
pub struct MenuState {
    pub session: Option<Session>,
}

impl MenuState {
    pub fn new() -> Self {
        Self { session: None }
    }
}

pub struct TrayMenuManager {
    actions: HashMap<MenuId, MenuAction>,
}

impl TrayMenuManager {
    pub fn new() -> Self {
        Self {
            actions: HashMap::new(),
        }
    }

    pub fn build_menu(&mut self, state: &MenuState) -> anyhow::Result<Menu> {
        self.actions.clear();
        let menu = Menu::new();

        if let Some(session) = &state.session {
            let user_label = format!("Signed in as {}", session.client_name());
            menu.append(&MenuItem::new(user_label, false, None))?;
            menu.append(&PredefinedMenuItem::separator())?;

            // if state.devices.is_empty() {
            //     menu.append(&MenuItem::new("No devices found", false, None))?;
            // } else {
            //     for device in &state.devices {
            //         let is_active = state.active_device.as_deref() == Some(device.as_str());
            //         let label = if is_active {
            //             format!("✓ {}", device)
            //         } else {
            //             device.clone()
            //         };

            //         let item = MenuItem::new(label, true, None);
            //         self.actions
            //             .insert(item.id().clone(), MenuAction::SelectDevice(device.clone()));
            //         menu.append(&item)?;
            //     }
            // }

            menu.append(&PredefinedMenuItem::separator())?;

            let logout_item = MenuItem::new("Log Out", true, None);
            self.actions
                .insert(logout_item.id().clone(), MenuAction::Logout);
            menu.append(&logout_item)?;
        } else {
            let login_item = MenuItem::new("Login to Spotify", true, None);
            self.actions
                .insert(login_item.id().clone(), MenuAction::Login);
            menu.append(&login_item)?;
        }

        menu.append(&PredefinedMenuItem::separator())?;

        let quit_item = MenuItem::new("Quit Sonora", true, None);
        self.actions
            .insert(quit_item.id().clone(), MenuAction::Quit);
        menu.append(&quit_item)?;

        Ok(menu)
    }

    /// Resolves a clicked MenuId into a strongly-typed MenuAction
    pub fn resolve_action(&self, id: &MenuId) -> Option<MenuAction> {
        self.actions.get(id).cloned()
    }
}
