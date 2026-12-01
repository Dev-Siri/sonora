use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct PlaybackTrack {
    pub name: String,
    pub artists: Vec<PlaybackArtist>,
    pub album: PlaybackAlbum,
    pub duration_ms: u64,
}

#[derive(Debug, Deserialize)]
pub struct PlaybackArtist {
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub struct PlaybackAlbum {
    pub name: String,
    pub images: Vec<PlaybackImage>,
}

#[derive(Debug, Deserialize)]
pub struct PlaybackImage {
    pub url: String,
}
