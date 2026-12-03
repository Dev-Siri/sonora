use std::{sync::Arc, time::Duration};

use anyhow::Result;
use rspotify::{
    AuthCodeSpotify,
    clients::OAuthClient,
    model::{AdditionalType, PlayableItem},
};
use tao::event_loop::EventLoopProxy;
use tokio::{
    sync::{Mutex, Notify, RwLock},
    time::{MissedTickBehavior, interval},
};

use crate::{
    menu::{MenuState, PlaybackState},
    platform::macos::media_center::MediaMetadata,
    playback::track::PlaybackTrack,
    sonora::TrayUpdate,
};

// catch up with playback state every 7 seconds
// since multiple separate api calls are made, it's better to wait a bit more than 5s
const REFRESH_INTERVAL: Duration = Duration::from_secs(7);

pub struct PlaybackMonitor {
    state: Arc<Mutex<MenuState>>,
    spotify: RwLock<Option<AuthCodeSpotify>>,
    proxy: RwLock<Option<EventLoopProxy<TrayUpdate>>>,
    refresh: Notify,
}

impl PlaybackMonitor {
    pub fn new(state: Arc<Mutex<MenuState>>) -> Result<Self> {
        Ok(Self {
            state,
            spotify: RwLock::new(None),
            proxy: RwLock::new(None),
            refresh: Notify::new(),
        })
    }

    pub async fn spotify(&self) -> Option<AuthCodeSpotify> {
        self.spotify.read().await.clone()
    }

    pub fn request_refresh(&self) {
        self.refresh.notify_one();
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

        let (playback, devices, queue) = tokio::try_join!(
            spotify.current_playback(None, Some(&additional_types)),
            spotify.device(),
            spotify.current_user_queue(),
        )?;

        let state = {
            let mut state = self.state.lock().await;
            state.devices = devices;
            state.queue = Some(queue);

            match &playback {
                Some(ctx) => {
                    state.device = Some(ctx.device.clone());
                    state.playback_state = Some(PlaybackState {
                        is_playing: ctx.is_playing,
                        repeat_state: ctx.repeat_state,
                        shuffle_state: ctx.shuffle_state,
                    });
                }
                None => {
                    if let Some(p) = state.playback_state.as_mut() {
                        p.is_playing = false;
                    }
                }
            }
            state.clone()
        };

        if let Some(proxy) = self.proxy.read().await.as_ref() {
            let _ = proxy.send_event(TrayUpdate::RebuildMenu(state));
        }

        match playback {
            Some(ctx) => {
                let Some(ref proxy) = *self.proxy.read().await else {
                    return Ok(());
                };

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
        let mut ticker = interval(REFRESH_INTERVAL);
        ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);

        loop {
            tokio::select! {
                _ = ticker.tick() => {},
                _ = self.refresh.notified() => {},
            }

            if let Err(err) = self.sync_playback().await {
                log::error!("sync_playback: {}", err);
            }
        }
    }
}
