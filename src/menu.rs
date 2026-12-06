use crate::playback::track::PlaybackTrack;
use librespot_oauth::OAuthToken;
use rspotify::model::{CurrentUserQueue, Device, PlayableItem, PrivateUser, RepeatState};
use std::collections::HashMap;
use tray_icon::menu::{CheckMenuItem, Menu, MenuId, MenuItem, PredefinedMenuItem, Submenu};

#[derive(Debug, Clone)]
pub enum MenuAction {
    TransferPlayback(String),
    SetShuffle { enabled: bool },
    SetRepeatMode { repeat_mode: RepeatState },
    Seek(std::time::Duration),
    Refresh,
    Play,
    Pause,
    Next,
    Previous,
    Login,
    Logout,
    Quit,
}

#[derive(Debug, Clone)]
pub struct MenuState {
    pub me: Option<PrivateUser>,
    pub oauth_token: Option<OAuthToken>,
    pub device: Option<Device>,
    pub playback_state: Option<PlaybackState>,
    pub devices: Vec<Device>,
    pub queue: Option<CurrentUserQueue>,
}

#[derive(Debug, Clone)]
pub struct PlaybackState {
    pub is_playing: bool,
    pub shuffle_state: bool,
    pub repeat_state: RepeatState,
}

fn get_repeat_state_name<'a>(state: RepeatState) -> &'a str {
    match state {
        RepeatState::Off => "Off",
        RepeatState::Track => "One",
        RepeatState::Context => "All",
    }
}

impl MenuState {
    pub fn new() -> Self {
        Self {
            me: None,
            oauth_token: None,
            device: None,
            playback_state: None,
            devices: vec![],
            queue: None,
        }
    }

    // yeah make sure to update this everytime you add a new state member
    pub fn has_changed(&self, other: &Self) -> bool {
        self.me.as_ref().map(|me| &me.id) != other.me.as_ref().map(|me| &me.id)
            || self.device.as_ref().map(|d| (&d.id, &d.name))
                != other.device.as_ref().map(|d| (&d.id, &d.name))
            || self
                .devices
                .iter()
                .map(|d| (&d.id, &d.name, d.is_active, d.is_restricted))
                .collect::<Vec<_>>()
                != other
                    .devices
                    .iter()
                    .map(|d| (&d.id, &d.name, d.is_active, d.is_restricted))
                    .collect::<Vec<_>>()
            || self
                .playback_state
                .as_ref()
                .map(|p| (p.is_playing, p.repeat_state, p.shuffle_state))
                != other
                    .playback_state
                    .as_ref()
                    .map(|p| (p.is_playing, p.repeat_state, p.shuffle_state))
            || self
                .queue
                .as_ref()
                .map(|q| (&q.currently_playing, &q.queue))
                != other
                    .queue
                    .as_ref()
                    .map(|q| (&q.currently_playing, &q.queue))
    }
}

pub struct TrayMenuManager {
    actions: HashMap<MenuId, MenuAction>,
    previous_state: Option<MenuState>,
}

impl TrayMenuManager {
    pub fn new() -> Self {
        Self {
            actions: HashMap::new(),
            previous_state: None,
        }
    }

    pub fn build_menu(&mut self, state: &MenuState) -> anyhow::Result<Option<Menu>> {
        if let Some(previous) = &self.previous_state {
            if !state.has_changed(previous) {
                return Ok(None);
            }
        }

        self.actions.clear();
        let menu = Menu::new();

        if let Some(me) = &state.me {
            let user_label = format!(
                "Signed in as {}",
                me.display_name.clone().unwrap_or("Unknown".to_string())
            );
            menu.append(&MenuItem::new(user_label, false, None))?;
            menu.append(&PredefinedMenuItem::separator())?;

            if let Some(playback) = &state.playback_state {
                let play_item = MenuItem::new(
                    if playback.is_playing { "Pause" } else { "Play" },
                    true,
                    None,
                );

                menu.append(&play_item)?;
                self.actions.insert(
                    play_item.id().clone(),
                    if playback.is_playing {
                        MenuAction::Pause
                    } else {
                        MenuAction::Play
                    },
                );

                let next_item = MenuItem::new("Next", true, None);
                menu.append(&next_item)?;
                self.actions
                    .insert(next_item.id().clone(), MenuAction::Next);

                let prev_item = MenuItem::new("Previous", true, None);
                menu.append(&prev_item)?;
                self.actions
                    .insert(prev_item.id().clone(), MenuAction::Previous);

                menu.append(&PredefinedMenuItem::separator())?;

                let shuffle_item =
                    CheckMenuItem::new("Shuffle", true, playback.shuffle_state, None);

                menu.append(&shuffle_item)?;
                self.actions.insert(
                    shuffle_item.id().clone(),
                    MenuAction::SetShuffle {
                        enabled: !playback.shuffle_state,
                    },
                );

                let repeat_menu = Submenu::new(
                    format!(
                        "Repeat Mode: {}",
                        get_repeat_state_name(playback.repeat_state)
                    ),
                    true,
                );

                if let Some(queue) = &state.queue {
                    let queue_menu = Submenu::new("Queue", true);

                    if let Some(currently_playing) = &queue.currently_playing {
                        let track_name = match currently_playing {
                            PlayableItem::Track(track) => {
                                format!("{} · {}", track.name, track.artists[0].name)
                            }
                            PlayableItem::Episode(ep) => ep.name.to_string(),
                            PlayableItem::Unknown(unknown_item) => {
                                if let Ok(track) =
                                    serde_json::from_value::<PlaybackTrack>(unknown_item.clone())
                                {
                                    format!("{} · {}", track.name, track.artists[0].name)
                                } else {
                                    "Unknown".to_string()
                                }
                            }
                        };

                        queue_menu.append(&PredefinedMenuItem::section_header("Now Playing"))?;
                        queue_menu.append(&MenuItem::new(track_name, true, None))?;
                        queue_menu.append(&PredefinedMenuItem::section_header("Queue"))?;
                    }

                    for item in &queue.queue {
                        let track_name = match item {
                            PlayableItem::Track(track) => {
                                format!("{} · {}", track.name, track.artists[0].name)
                            }
                            PlayableItem::Episode(ep) => ep.name.to_string(),
                            PlayableItem::Unknown(unknown_item) => {
                                if let Ok(track) =
                                    serde_json::from_value::<PlaybackTrack>(unknown_item.clone())
                                {
                                    format!("{} · {}", track.name, track.artists[0].name)
                                } else {
                                    "Unknown".to_string()
                                }
                            }
                        };

                        queue_menu.append(&MenuItem::new(track_name, true, None))?;
                    }

                    menu.append(&queue_menu)?;
                }

                for mode in [RepeatState::Off, RepeatState::Context, RepeatState::Track] {
                    let repeat_menu_mode = CheckMenuItem::new(
                        get_repeat_state_name(mode),
                        true,
                        playback.repeat_state == mode,
                        None,
                    );

                    repeat_menu.append(&repeat_menu_mode)?;
                    self.actions.insert(
                        repeat_menu_mode.id().clone(),
                        MenuAction::SetRepeatMode { repeat_mode: mode },
                    );
                }

                menu.append(&repeat_menu)?;

                if let Some(device) = &state.device {
                    let connect_menu = Submenu::new(format!("Playing on {}", device.name), true);

                    for device in &state.devices {
                        let device_item = CheckMenuItem::new(
                            &device.name,
                            !device.is_restricted,
                            device.is_active,
                            None,
                        );

                        if let Some(device_id) = &device.id {
                            self.actions.insert(
                                device_item.id().clone(),
                                MenuAction::TransferPlayback(device_id.clone()),
                            );
                        }

                        connect_menu.append(&device_item)?;
                    }

                    menu.append(&connect_menu)?;
                }
            }

            menu.append(&PredefinedMenuItem::separator())?;

            let refresh_item = MenuItem::new("Refresh", true, None);
            self.actions
                .insert(refresh_item.id().clone(), MenuAction::Refresh);
            menu.append(&refresh_item)?;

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

        self.previous_state = Some(state.clone());
        Ok(Some(menu))
    }

    /// Resolves a clicked MenuId into a strongly-typed MenuAction
    pub fn resolve_action(&self, id: &MenuId) -> Option<MenuAction> {
        self.actions.get(id).cloned()
    }
}
