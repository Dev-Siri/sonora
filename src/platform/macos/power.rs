use std::sync::{Arc, Weak};

use block2::RcBlock;
use objc2::{rc::Retained, runtime::ProtocolObject};
use objc2_app_kit::{NSWorkspace, NSWorkspaceDidWakeNotification};
use objc2_foundation::{NSNotification, NSNotificationCenter, NSObjectProtocol, NSOperationQueue};
use std::ptr::NonNull;

use crate::playback::monitor::PlaybackMonitor;

pub struct NSWakeListener {
    _center: Retained<NSNotificationCenter>,
    _observer: Retained<ProtocolObject<dyn NSObjectProtocol>>,
}

impl NSWakeListener {
    pub fn new(playback: &Arc<PlaybackMonitor>) -> Self {
        let workspace = NSWorkspace::sharedWorkspace();
        let center = workspace.notificationCenter();
        let main_queue = NSOperationQueue::mainQueue();

        let playback: Weak<PlaybackMonitor> = Arc::downgrade(playback);

        let callback = RcBlock::new(move |_notification: NonNull<NSNotification>| {
            log::info!("macOS woke from sleep; refreshing Spotify state");

            if let Some(playback) = playback.upgrade() {
                playback.request_refresh();
            }
        });

        let observer = unsafe {
            center.addObserverForName_object_queue_usingBlock(
                Some(NSWorkspaceDidWakeNotification),
                Some(workspace.as_ref()),
                Some(&main_queue),
                &callback,
            )
        };

        Self {
            _center: center,
            _observer: observer,
        }
    }
}
