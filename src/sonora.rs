use std::sync::Arc;

use anyhow::Result;
use tao::{
    event::Event,
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    platform::macos::{ActivationPolicy, EventLoopExtMacOS},
};
use tokio::{runtime::Runtime, sync::mpsc};
use tray_icon::{Icon, TrayIconBuilder, menu::MenuEvent};

use crate::{
    app::App,
    menu::{MenuAction, MenuState, TrayMenuManager},
    platform::macos::{
        self,
        media_center::{MediaMetadata, NSMediaCenter},
    },
};

#[derive(Clone)]
pub enum TrayUpdate {
    SetTooltip(String),
    SetMetadata(MediaMetadata),
    SetPosition(std::time::Duration),
    SetPlaystate(bool),
    RebuildMenu(MenuState),
    Alert(macos::alert::AlertOpts<'static>),
    Quit,
}

pub struct Sonora {
    app: Arc<App>,
}

pub trait AppHandler {
    fn run(&self) -> Result<()>;
}

pub trait AppLifecycle {
    async fn initialize(&self, proxy: EventLoopProxy<TrayUpdate>) -> Result<()>;
    async fn on_mount(&self, proxy: EventLoopProxy<TrayUpdate>) -> Result<()>;
    async fn on_event(&self, action: MenuAction, proxy: EventLoopProxy<TrayUpdate>) -> Result<()>;
}

impl Sonora {
    pub fn new() -> Result<Self> {
        Ok(Self {
            app: Arc::new(App::new()?),
        })
    }

    pub fn load_app_icon(png_bytes: &[u8]) -> Result<Icon> {
        let image = image::load_from_memory(png_bytes)?.into_rgba8();
        let (width, height) = image.dimensions();

        Ok(Icon::from_rgba(image.into_raw(), width, height)?)
    }

    async fn events_runtime(
        app: Arc<App>,
        proxy: EventLoopProxy<TrayUpdate>,
        mut action_rx: mpsc::UnboundedReceiver<MenuAction>,
    ) {
        if let Err(err) = app.on_mount(proxy.clone()).await {
            log::error!("app.on_mount: {}", err)
        }

        while let Some(action) = action_rx.recv().await {
            if let Err(err) = app.on_event(action, proxy.clone()).await {
                log::error!("app.on_event: {}", err)
            }
        }
    }
}

impl AppHandler for Sonora {
    fn run(&self) -> Result<()> {
        let rt = Runtime::new()?;

        let mut event_loop = EventLoopBuilder::<TrayUpdate>::with_user_event().build();
        event_loop.set_activation_policy(ActivationPolicy::Accessory);

        let proxy = event_loop.create_proxy();
        let (action_tx, action_rx) = mpsc::unbounded_channel::<MenuAction>();

        let mut menu_manager = TrayMenuManager::new();

        let png_data = include_bytes!("../assets/tray.png");
        let icon = Self::load_app_icon(png_data)?;

        let initial_menu = menu_manager
            .build_menu(&MenuState::new())?
            .expect("Initial menu should always be built");

        let tray_icon = TrayIconBuilder::new()
            .with_menu(Box::new(initial_menu))
            .with_icon(icon)
            .build()?;

        let app = Arc::clone(&self.app);

        let initialize_app = Arc::clone(&app);
        let initialize_proxy = proxy.clone();

        rt.spawn(async move {
            if let Err(err) = initialize_app.initialize(initialize_proxy).await {
                log::error!("App initialization: {}", err);
            }
        });

        rt.spawn(Self::events_runtime(app, proxy, action_rx));

        let menu_channel = MenuEvent::receiver();

        NSMediaCenter::register_remote_commands(macos::media_center::RemoteCommandHandlers {
            play: Some(Arc::new({
                let action_tx = action_tx.clone();
                move || {
                    let _ = action_tx.send(MenuAction::Play);
                }
            })),
            pause: Some(Arc::new({
                let action_tx = action_tx.clone();
                move || {
                    let _ = action_tx.send(MenuAction::Pause);
                }
            })),
            toggle: None,
            next: Some(Arc::new({
                let action_tx = action_tx.clone();
                move || {
                    let _ = action_tx.send(MenuAction::Next);
                }
            })),
            prev: Some(Arc::new({
                let action_tx = action_tx.clone();
                move || {
                    let _ = action_tx.send(MenuAction::Previous);
                }
            })),
            seek: Some(Arc::new({
                let action_tx = action_tx.clone();
                move |position: std::time::Duration| {
                    let _ = action_tx.send(MenuAction::Seek(position));
                }
            })),
        });

        event_loop.run(move |event, _, control_flow| {
            let _ = &rt;
            *control_flow = ControlFlow::Wait;

            if let Event::UserEvent(update) = event {
                match update {
                    TrayUpdate::Alert(opts) => {
                        let _ = macos::alert::ns_create_alert(opts);
                    }
                    TrayUpdate::SetTooltip(text) => {
                        let _ = tray_icon.set_tooltip(Some(text));
                    }
                    TrayUpdate::RebuildMenu(new_state) => {
                        if let Some(playback) = &new_state.playback_state {
                            NSMediaCenter::set_playback_state(playback.is_playing);
                        }

                        match menu_manager.build_menu(&new_state) {
                            Ok(Some(new_menu)) => {
                                tray_icon.set_menu(Some(Box::new(new_menu)));
                            }
                            Ok(None) => {}
                            Err(err) => {
                                log::error!("Failed to rebuild tray menu: {}", err);
                            }
                        }
                    }
                    TrayUpdate::Quit => {
                        *control_flow = ControlFlow::Exit;
                    }
                    TrayUpdate::SetMetadata(metadata) => {
                        NSMediaCenter::set_metadata(metadata);
                    }
                    TrayUpdate::SetPlaystate(is_playing) => {
                        NSMediaCenter::set_playback_state(is_playing);
                    }
                    TrayUpdate::SetPosition(position) => {
                        NSMediaCenter::set_playback_position(position);
                    }
                }
            }

            if let Ok(menu_event) = menu_channel.try_recv() {
                if let Some(action) = menu_manager.resolve_action(&menu_event.id) {
                    let _ = action_tx.send(action);
                }
            }
        });
    }
}
