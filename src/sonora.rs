use anyhow::Result;
use tao::{
    event::Event,
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    platform::macos::{ActivationPolicy, EventLoopExtMacOS},
};
use tokio::{runtime::Runtime, sync::mpsc};
use tray_icon::{Icon, TrayIconBuilder, menu::MenuEvent};

use crate::{
    auth::oauth::get_or_login_session,
    menu::{MenuAction, MenuState, TrayMenuManager},
};

#[derive(Clone)]
pub enum TrayUpdate {
    SetIcon(Icon),
    SetTooltip(String),
    RebuildMenu(MenuState),
}

pub struct Sonora;

pub trait App {
    fn run(&self) -> Result<()>;
}

impl Sonora {
    pub fn new() -> Self {
        Self {}
    }

    pub fn load_app_icon(png_bytes: &[u8]) -> Result<Icon> {
        let image = image::load_from_memory(png_bytes)?.into_rgba8();
        let (width, height) = image.dimensions();
        Ok(Icon::from_rgba(image.into_raw(), width, height)?)
    }

    async fn events_runtime(
        proxy: EventLoopProxy<TrayUpdate>,
        mut action_rx: mpsc::UnboundedReceiver<MenuAction>,
    ) {
        let mut current_state = MenuState::new();

        while let Some(action) = action_rx.recv().await {
            match action {
                MenuAction::Login => {
                    match get_or_login_session().await {
                        Ok(session) => {
                            current_state.session = Some(session.clone());
                        }
                        Err(_) => {}
                    };

                    let _ = proxy.send_event(TrayUpdate::RebuildMenu(current_state.clone()));
                }
                MenuAction::Logout => {
                    current_state = MenuState::new();
                    let _ = proxy.send_event(TrayUpdate::RebuildMenu(current_state.clone()));
                }
                MenuAction::SelectDevice(device) => {
                    // current_state.active_device = Some(device);
                    let _ = proxy.send_event(TrayUpdate::RebuildMenu(current_state.clone()));
                }
                MenuAction::Quit => break,
            }
        }
    }
}

impl App for Sonora {
    fn run(&self) -> Result<()> {
        let rt = Runtime::new()?;

        let mut event_loop = EventLoopBuilder::<TrayUpdate>::with_user_event().build();
        event_loop.set_activation_policy(ActivationPolicy::Accessory);

        let proxy = event_loop.create_proxy();
        let (action_tx, action_rx) = mpsc::unbounded_channel::<MenuAction>();

        let mut menu_manager = TrayMenuManager::new();
        let initial_menu = menu_manager.build_menu(&MenuState::new())?;

        let png_data = include_bytes!("../assets/tray.png");
        let icon = Self::load_app_icon(png_data)?;

        let tray_icon = TrayIconBuilder::new()
            .with_menu(Box::new(initial_menu))
            .with_icon(icon)
            .build()?;

        rt.spawn(Self::events_runtime(proxy, action_rx));

        let menu_channel = MenuEvent::receiver();

        event_loop.run(move |event, _, control_flow| {
            let _ = &rt;
            *control_flow = ControlFlow::Wait;

            if let Event::UserEvent(update) = event {
                match update {
                    TrayUpdate::SetIcon(new_icon) => {
                        let _ = tray_icon.set_icon(Some(new_icon));
                    }
                    TrayUpdate::SetTooltip(text) => {
                        let _ = tray_icon.set_tooltip(Some(text));
                    }
                    TrayUpdate::RebuildMenu(new_state) => {
                        if let Ok(new_menu) = menu_manager.build_menu(&new_state) {
                            tray_icon.set_menu(Some(Box::new(new_menu)));
                        }
                    }
                }
            }

            if let Ok(menu_event) = menu_channel.try_recv() {
                if let Some(action) = menu_manager.resolve_action(&menu_event.id) {
                    if matches!(action, MenuAction::Quit) {
                        *control_flow = ControlFlow::Exit;
                    } else {
                        let _ = action_tx.send(action);
                    }
                }
            }
        });
    }
}
