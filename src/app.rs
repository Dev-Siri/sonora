use std::sync::Arc;

use anyhow::Result;
use rspotify::clients::OAuthClient;
use tao::event_loop::EventLoopProxy;
use tokio::sync::Mutex;

use crate::{
    menu::{MenuAction, MenuState},
    oauth::Oauth,
    platform::macos::{self, alert::AlertOpts},
    playback::monitor::PlaybackMonitor,
    sonora::{AppLifecycle, TrayUpdate},
};

pub struct App {
    state: Arc<Mutex<MenuState>>,
    oauth: Oauth,
    playback: Arc<PlaybackMonitor>,
}

impl App {
    pub fn new() -> Result<Self> {
        let state = Arc::new(Mutex::new(MenuState::new()));

        Ok(Self {
            oauth: Oauth::new(),
            playback: Arc::new(PlaybackMonitor::new(state.clone())?),
            state,
        })
    }

    pub fn playback(&self) -> &Arc<PlaybackMonitor> {
        &self.playback
    }
}

impl AppLifecycle for App {
    async fn initialize(&self, proxy: EventLoopProxy<TrayUpdate>) -> Result<()> {
        self.playback.initialize(proxy).await;
        Ok(())
    }

    async fn set_playing(&self, is_playing: bool, proxy: &EventLoopProxy<TrayUpdate>) {
        let state = {
            let mut s = self.state.lock().await;
            if let Some(p) = s.playback_state.as_mut() {
                p.is_playing = is_playing;
            }
            s.clone()
        };
        let _ = proxy.send_event(TrayUpdate::RebuildMenu(state));
    }

    async fn on_mount(&self, proxy: EventLoopProxy<TrayUpdate>) -> Result<()> {
        let _ = proxy.send_event(TrayUpdate::SetTooltip("Sonora".to_string()));

        if let Some(oauth_token) = self.oauth.get_cached_token().await? {
            let _ = proxy.send_event(TrayUpdate::SetTooltip("Spotify Premium".to_string()));
            let spotify = self.oauth.to_spotify(&oauth_token);

            {
                let mut state = self.state.lock().await;
                state.oauth_token = Some(oauth_token);
            };

            self.playback.authenticate(spotify).await;
        }

        Ok(())
    }

    async fn on_event(&self, action: MenuAction, proxy: EventLoopProxy<TrayUpdate>) -> Result<()> {
        match action {
            MenuAction::Refresh => self.playback.request_refresh(),
            MenuAction::Seek(position) => {
                if let Some(spotify) = self.playback.spotify().await {
                    if let Ok(_) = spotify
                        .seek_track(
                            chrono::Duration::from_std(position)
                                .unwrap_or_else(|_| chrono::Duration::zero()),
                            None,
                        )
                        .await
                    {
                        let _ = proxy.send_event(TrayUpdate::SetPosition(position));
                        self.playback.sync_playback().await?;
                    }
                }
            }
            MenuAction::Next => {
                if let Some(spotify) = self.playback.spotify().await {
                    if let Ok(_) = spotify.next_track(None).await {
                        self.playback.sync_playback().await?;
                    }
                }
            }
            MenuAction::Previous => {
                if let Some(spotify) = self.playback.spotify().await {
                    if let Ok(_) = spotify.previous_track(None).await {
                        self.playback.sync_playback().await?;
                    }
                }
            }
            MenuAction::Play => {
                if let Some(spotify) = self.playback.spotify().await {
                    if let Ok(_) = spotify.resume_playback(None, None).await {
                        self.set_playing(true, &proxy).await;
                    }
                } else {
                    let _ = proxy.send_event(TrayUpdate::Alert(macos::alert::AlertOpts {
                        message_text: "Unable to Play Playback",
                        informative_text: "Spotify couldn't start playback. Check your internet connection and try again.",
                        alert_style: macos::alert::AlertStyle::Informational,
                    }));
                }
            }
            MenuAction::Pause => {
                if let Some(spotify) = self.playback.spotify().await {
                    match spotify.pause_playback(None).await {
                        Ok(_) => self.set_playing(false, &proxy).await,
                        Err(err) => log::error!("pause: {err}"),
                    }
                }
            }
            MenuAction::SetRepeatMode { repeat_mode } => {
                if let Some(spotify) = self.playback.spotify().await {
                    if let Ok(_) = spotify.repeat(repeat_mode, None).await {
                        self.playback.sync_playback().await?;
                    } else {
                        let _ = proxy.send_event(TrayUpdate::Alert(macos::alert::AlertOpts {
                            message_text: "Unable to Change Repeat",
                            informative_text: "Spotify couldn't update the repeat mode. Check your internet connection and try again.",
                            alert_style: macos::alert::AlertStyle::Informational,
                        }));
                    }
                }
            }
            MenuAction::SetShuffle { enabled } => {
                if let Some(spotify) = self.playback.spotify().await {
                    if let Ok(_) = spotify.shuffle(enabled, None).await {
                        self.playback.sync_playback().await?;
                    } else {
                        let _ = proxy.send_event(TrayUpdate::Alert(macos::alert::AlertOpts {
                            message_text: "Unable to Change Shuffle",
                            informative_text: "Spotify couldn't update the shuffle setting. Check your internet connection and try again.",
                            alert_style: macos::alert::AlertStyle::Informational,
                        }));
                    }
                }
            }
            MenuAction::TransferPlayback(device_id) => {
                if let Some(spotify) = self.playback.spotify().await {
                    let is_playing = {
                        let state = self.state.lock().await;
                        state
                            .playback_state
                            .clone()
                            .and_then(|p| Some(p.is_playing))
                    };
                    if let Ok(_) = spotify.transfer_playback(&device_id, is_playing).await {
                        self.playback.sync_playback().await?;
                    } else {
                        let _ = proxy.send_event(TrayUpdate::Alert(macos::alert::AlertOpts {
                            message_text: "Unable to Transfer Playback",
                            informative_text: "Spotify couldn't transfer playback to the selected device. Check your internet connection and try again.",
                            alert_style: macos::alert::AlertStyle::Informational,
                        }));
                    }
                }
            }
            MenuAction::Login => match self.oauth.login().await {
                Ok(oauth_token) => {
                    let spotify = self.oauth.to_spotify(&oauth_token);
                    self.playback.authenticate(spotify).await;

                    let mut state = self.state.lock().await;
                    state.oauth_token = Some(oauth_token);

                    let _ = proxy.send_event(TrayUpdate::RebuildMenu(state.clone()));
                }
                Err(err) => {
                    log::error!("Login: {}", err);
                    let _ = proxy.send_event(TrayUpdate::Alert(AlertOpts {
                        message_text: "Login Failed",
                        informative_text: "There was an error logging in to Spotify. Please try again.",
                        alert_style: macos::alert::AlertStyle::Critical,
                    }));
                }
            },
            MenuAction::Logout => {
                if let Ok(()) = self.oauth.logout().await {
                    let mut state = self.state.lock().await;
                    *state = MenuState::new();

                    let _ = proxy.send_event(TrayUpdate::RebuildMenu(state.clone()));
                }
            }
            MenuAction::Quit => {
                let _ = proxy.send_event(TrayUpdate::Quit);
            }
        };

        Ok(())
    }
}
