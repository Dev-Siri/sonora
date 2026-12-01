use std::{sync::Arc, time::Duration};

use anyhow::Result;
use rspotify::{
    AuthCodeSpotify,
    clients::OAuthClient,
    model::{AdditionalType, PlayableItem},
};
use tao::event_loop::EventLoopProxy;
use tokio::{
    sync::{Mutex, RwLock},
    time::{MissedTickBehavior, interval},
};

use crate::{
    menu::{MenuState, PlaybackState},
    platform::macos::media_center::MediaMetadata,
    playback::track::PlaybackTrack,
    sonora::TrayUpdate,
};

pub struct PlaybackMonitor {
    state: Arc<Mutex<MenuState>>,
    spotify: RwLock<Option<AuthCodeSpotify>>,
    proxy: RwLock<Option<EventLoopProxy<TrayUpdate>>>,
}

impl PlaybackMonitor {
    pub fn new(state: Arc<Mutex<MenuState>>) -> Result<Self> {
        Ok(Self {
            state,
            spotify: RwLock::new(None),
            proxy: RwLock::new(None),
        })
    }

    pub async fn spotify(&self) -> Option<AuthCodeSpotify> {
        self.spotify.read().await.clone()
    }

    pub async fn authenticate(&self, spotify: AuthCodeSpotify) {
        match spotify.me().await {
            Ok(me) => {
                let state = {
                    let mut state = self.state.lock().await;
                    state.me = Some(me);
                    state.clone()
                };

                if let Some(proxy) = self.proxy.read().await.as_ref() {
                    let _ = proxy.send_event(TrayUpdate::RebuildMenu(state));
                }
            }
            Err(err) => log::error!("spotify.me(): {}", err),
        };

        *self.spotify.write().await = Some(spotify);
    }

    pub async fn initialize(self: &Arc<Self>, proxy: EventLoopProxy<TrayUpdate>) {
        *self.proxy.write().await = Some(proxy.clone());

        let monitor = Arc::clone(self);
        tokio::spawn(async move {
            if let Err(err) = monitor.run().await {
                log::error!("PlaybackMonitor.run(): {}", err);
            }
        });
    }

    pub async fn sync_playback(&self) -> Result<()> {
        let spotify = self.spotify.read().await.clone();
        let Some(spotify) = spotify else {
            return Ok(());
        };

        let additional_types = [AdditionalType::Track, AdditionalType::Episode];
        let playback = spotify
            .current_playback(None, Some(&additional_types))
            .await?;

        let devices = spotify.device().await?;
        let state = {
            let mut state = self.state.lock().await;
            state.devices = devices;
            state.clone()
        };

        if let Some(proxy) = self.proxy.read().await.as_ref() {
            let _ = proxy.send_event(TrayUpdate::RebuildMenu(state));
        }

        match playback {
            Some(ctx) => {
                let state = {
                    let mut state = self.state.lock().await;
                    state.device = Some(ctx.device);
                    state.playback_state = Some(PlaybackState {
                        is_playing: ctx.is_playing,
                        repeat_state: ctx.repeat_state,
                        shuffle_state: ctx.shuffle_state,
                    });
                    state.clone()
                };

                let Some(ref proxy) = *self.proxy.read().await else {
                    return Ok(());
                };

                let _ = proxy.send_event(TrayUpdate::RebuildMenu(state));

                if let Some(item) = ctx.item {
                    match item {
                        PlayableItem::Unknown(value) => {
                            let Ok(track) = serde_json::from_value::<PlaybackTrack>(value) else {
                                return Ok(());
                            };

                            let _ = proxy.send_event(TrayUpdate::SetMetadata(MediaMetadata {
                                title: track.name.clone(),
                                album: track.album.name.clone(),
                                artist: track
                                    .artists
                                    .iter()
                                    .map(|a| a.name.as_str())
                                    .collect::<Vec<_>>()
                                    .join(", "),
                                cover_url: track.album.images.first().map(|i| i.url.clone()),
                                duration: std::time::Duration::from_secs_f32(
                                    track.duration_ms as f32 / 1000.0,
                                ),
                                position: Duration::from_secs_f32(
                                    ctx.progress.unwrap_or_default().as_seconds_f32(),
                                ),
                            }));
                        }
                        PlayableItem::Track(track) => {
                            let _ = proxy.send_event(TrayUpdate::SetMetadata(MediaMetadata {
                                title: track.name.clone(),
                                album: track.album.name.clone(),
                                artist: track
                                    .album
                                    .artists
                                    .iter()
                                    .map(|a| a.name.as_str())
                                    .collect::<Vec<_>>()
                                    .join(", "),
                                cover_url: track.album.images.first().map(|i| i.url.clone()),
                                duration: Duration::from_secs_f32(track.duration.as_seconds_f32()),
                                position: Duration::from_secs_f32(
                                    ctx.progress.unwrap_or_default().as_seconds_f32(),
                                ),
                            }));
                        }
                        PlayableItem::Episode(ep) => {
                            let _ = proxy.send_event(TrayUpdate::SetMetadata(MediaMetadata {
                                title: ep.name.clone(),
                                album: ep.show.name.clone(),
                                artist: "".to_string(),
                                cover_url: ep.images.first().map(|i| i.url.clone()),
                                duration: Duration::from_secs_f32(ep.duration.as_seconds_f32()),
                                position: Duration::from_secs_f32(
                                    ctx.progress.unwrap_or_default().as_seconds_f32(),
                                ),
                            }));
                        }
                    };
                }
            }
            None => {}
        };

        Ok(())
    }

    async fn run(&self) -> Result<()> {
        let mut ticker = interval(Duration::from_secs(5));
        ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);

        loop {
            ticker.tick().await;
            if let Err(err) = self.sync_playback().await {
                log::error!("sync_playback: {}", err);
            }
        }
    }
}
