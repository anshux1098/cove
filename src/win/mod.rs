pub mod apps;
pub mod camera;
pub mod capture;
pub mod clipboard;
pub mod control;
pub mod downloads;
pub mod focus;
pub mod media;
pub mod ports;
pub mod sound;
pub mod startup;
pub mod system;
pub mod tray;

use std::sync::mpsc::Sender;

use rune::OverlayHandle;

use crate::state::{IslandState, MediaCommand, VolumeCommand};

pub struct PlatformChannels {
    pub media_tx: Sender<MediaCommand>,
    pub volume_tx: Sender<VolumeCommand>,
}

/// Spawns background Windows platform workers (SMTC media + lyrics, clipboard history,
/// battery/RAM/volume/mic/hotkeys/fullscreen auto-hide).
pub fn spawn_workers(overlay: OverlayHandle<IslandState>) -> PlatformChannels {
    let media_tx = media::spawn(overlay.clone());
    let volume_tx = system::spawn(overlay.clone());
    ports::spawn(overlay.clone());
    downloads::spawn(overlay);
    PlatformChannels { media_tx, volume_tx }
}
