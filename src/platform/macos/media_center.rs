use std::{ptr::NonNull, sync::Arc, time::Duration};

use block2::RcBlock;
use objc2::{AnyThread, rc::Retained, runtime::AnyObject};
use objc2_app_kit::NSImage;
use objc2_foundation::{NSData, NSDictionary, NSNumber, NSSize, NSString, NSURL};
use objc2_media_player::{
    MPChangePlaybackPositionCommandEvent, MPMediaItemArtwork, MPMediaItemPropertyAlbumTitle,
    MPMediaItemPropertyArtist, MPMediaItemPropertyArtwork, MPMediaItemPropertyPlaybackDuration,
    MPMediaItemPropertyTitle, MPNowPlayingInfoCenter, MPNowPlayingInfoPropertyElapsedPlaybackTime,
    MPNowPlayingInfoPropertyPlaybackRate, MPNowPlayingPlaybackState, MPRemoteCommand,
    MPRemoteCommandCenter, MPRemoteCommandEvent, MPRemoteCommandHandlerStatus,
};

#[derive(Debug, Clone)]
pub struct MediaMetadata {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub cover_url: Option<String>,
    pub duration: Duration,
    pub position: Duration,
}

pub struct NSMediaCenter;

pub type Handler = Arc<dyn Fn() + Send + Sync + 'static>;
pub type SeekHandler = Arc<dyn Fn(Duration) + Send + Sync + 'static>;

/// Opaque token returned by addTargetWithHandler.
pub type CommandToken = Retained<AnyObject>;

#[derive(Default, Clone)]
pub struct RemoteCommandHandlers {
    pub play: Option<Handler>,
    pub pause: Option<Handler>,
    pub toggle: Option<Handler>,
    pub next: Option<Handler>,
    pub prev: Option<Handler>,
    pub seek: Option<SeekHandler>,
}

impl NSMediaCenter {
    unsafe fn bind(command: &MPRemoteCommand, handler: Option<Handler>) -> Option<CommandToken> {
        let Some(handler) = handler else {
            unsafe { command.setEnabled(false) };
            return None;
        };

        unsafe { command.setEnabled(true) };

        Some(unsafe {
            command.addTargetWithHandler(&RcBlock::new(move |_e: NonNull<MPRemoteCommandEvent>| {
                handler();
                MPRemoteCommandHandlerStatus::Success
            }))
        })
    }

    unsafe fn bind_seek(
        center: &MPRemoteCommandCenter,
        handler: Option<SeekHandler>,
    ) -> Option<CommandToken> {
        let command = unsafe { center.changePlaybackPositionCommand() };

        let Some(handler) = handler else {
            unsafe { command.setEnabled(false) };
            return None;
        };

        unsafe { command.setEnabled(true) };

        Some(unsafe {
            command.addTargetWithHandler(&RcBlock::new(move |e: NonNull<MPRemoteCommandEvent>| {
                let event = e.cast::<MPChangePlaybackPositionCommandEvent>().as_ref();
                let secs = event.positionTime().max(0.0);
                handler(Duration::from_secs_f64(secs));
                MPRemoteCommandHandlerStatus::Success
            }))
        })
    }

    pub fn register_remote_commands(handlers: RemoteCommandHandlers) -> Vec<CommandToken> {
        unsafe {
            let center = MPRemoteCommandCenter::sharedCommandCenter();

            [
                Self::bind_seek(&center, handlers.seek),
                Self::bind(&center.playCommand(), handlers.play),
                Self::bind(&center.pauseCommand(), handlers.pause),
                Self::bind(&center.togglePlayPauseCommand(), handlers.toggle),
                Self::bind(&center.nextTrackCommand(), handlers.next),
                Self::bind(&center.previousTrackCommand(), handlers.prev),
            ]
            .into_iter()
            .flatten()
            .collect()
        }
    }

    pub fn set_playback_state(is_playing: bool) {
        let center = unsafe { MPNowPlayingInfoCenter::defaultCenter() };

        unsafe {
            center.setPlaybackState(if is_playing {
                MPNowPlayingPlaybackState::Playing
            } else {
                MPNowPlayingPlaybackState::Paused
            })
        };
    }

    pub fn set_metadata(metadata: MediaMetadata) {
        let center = unsafe { MPNowPlayingInfoCenter::defaultCenter() };

        let title = NSString::from_str(&metadata.title);
        let artist = NSString::from_str(&metadata.artist);
        let album = NSString::from_str(&metadata.album);

        let duration = NSNumber::new_f64(metadata.duration.as_secs_f64());
        let elapsed = NSNumber::new_f64(metadata.position.as_secs_f64());
        let rate = NSNumber::new_f64(1.0);

        let mut keys: Vec<&NSString> = unsafe {
            vec![
                MPMediaItemPropertyTitle,
                MPMediaItemPropertyArtist,
                MPMediaItemPropertyAlbumTitle,
                MPMediaItemPropertyPlaybackDuration,
                MPNowPlayingInfoPropertyElapsedPlaybackTime,
                MPNowPlayingInfoPropertyPlaybackRate,
            ]
        };

        let mut values: Vec<Retained<AnyObject>> = vec![
            title.into(),
            artist.into(),
            album.into(),
            duration.into(),
            elapsed.into(),
            rate.into(),
        ];

        let artwork = metadata.cover_url.as_ref().and_then(|url| unsafe {
            let nsurl = NSURL::URLWithString(&NSString::from_str(url))?;
            let data = NSData::dataWithContentsOfURL(&nsurl)?;
            let image = NSImage::initWithData(NSImage::alloc(), &data)?;
            let size = image.size();

            let block = RcBlock::new(move |_requested: NSSize| NonNull::from(&*image));

            Some(MPMediaItemArtwork::initWithBoundsSize_requestHandler(
                MPMediaItemArtwork::alloc(),
                size,
                &block,
            ))
        });

        if let Some(artwork) = artwork {
            keys.push(unsafe { MPMediaItemPropertyArtwork });
            values.push(artwork.into());
        }

        let value_refs: Vec<&AnyObject> = values.iter().map(|v| &**v).collect();

        let info = NSDictionary::from_slices(&keys, &value_refs);

        unsafe {
            center.setNowPlayingInfo(Some(&info));
        }
    }

    pub fn set_playback_position(position: Duration) {
        let center = unsafe { MPNowPlayingInfoCenter::defaultCenter() };

        let elapsed = NSNumber::new_f64(position.as_secs_f64());

        let keys: Vec<&NSString> = unsafe { vec![MPNowPlayingInfoPropertyElapsedPlaybackTime] };
        let values: Vec<Retained<AnyObject>> = vec![elapsed.into()];

        let value_refs: Vec<&AnyObject> = values.iter().map(|v| &**v).collect();

        let info = NSDictionary::from_slices(&keys, &value_refs);

        unsafe {
            center.setNowPlayingInfo(Some(&info));
        }
    }
}
