// Plain data shared between the Music Assistant worker and the renderer.

/// Image proxy sizes accepted by Music Assistant. The worker asks for the largest thumbnail below full size.
pub const ARTWORK_EDGE: u32 = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackState {
    Playing,
    Paused,
    Idle,
    Unknown,
}

impl PlaybackState {
    pub fn parse(value: Option<&str>) -> Self {
        match value {
            Some("playing") => Self::Playing,
            Some("paused") => Self::Paused,
            Some("idle") => Self::Idle,
            _ => Self::Unknown,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lyrics {
    pub lrc: Option<String>,
    pub plain: Option<String>,
}

impl Lyrics {
    pub fn empty() -> Self {
        Self { lrc: None, plain: None }
    }

    pub fn is_empty(&self) -> bool {
        self.lrc.is_none() && self.plain.is_none()
    }
}

#[derive(Debug, Clone)]
pub struct TrackMetadata {
    pub uri: String,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub image_url: Option<String>,
    pub lyrics: Lyrics,
}

#[derive(Debug, Clone)]
pub struct QueueItem {
    pub queue_item_id: String,
    pub uri: Option<String>,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: Option<f64>,
    pub image_url: Option<String>,
    pub lyrics: Lyrics,
    /// Whether the item carried a media-item object with a metadata object.
    pub metadata_loaded: bool,
}

impl QueueItem {
    pub fn key(&self) -> &str {
        if self.queue_item_id.is_empty() { &self.title } else { &self.queue_item_id }
    }
}

#[derive(Debug, Clone)]
pub struct QueueSnapshot {
    pub queue_id: String,
    pub active: bool,
    pub state: PlaybackState,
    pub elapsed_time: f64,
    pub elapsed_time_last_updated: Option<f64>,
    pub playback_speed: f64,
    pub ended: bool,
    pub announcement: bool,
    pub current_item: Option<QueueItem>,
}

#[derive(Debug, Clone)]
pub struct Artwork {
    pub url: String,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct PlayerInfo {
    pub player_id: String,
    pub name: String,
    pub state: String,
    pub available: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    Connecting,
    Connected { server_version: String },
    WaitingForPlayer,
    Unauthorized(String),
    Incompatible(String),
    Disconnected(String),
}

impl Status {
    pub fn message(&self) -> String {
        match self {
            Self::Connecting => "Connecting to Music Assistant…".to_owned(),
            Self::Connected { .. } => "Waiting for the selected player…".to_owned(),
            Self::WaitingForPlayer => "Waiting for the selected player…".to_owned(),
            Self::Unauthorized(message) => format!("Music Assistant access denied: {message}"),
            Self::Incompatible(message) => format!("Music Assistant is not supported: {message}"),
            Self::Disconnected(message) => format!("Music Assistant disconnected: {message}; reconnecting…"),
        }
    }

    pub fn is_fatal(&self) -> bool {
        matches!(self, Self::Unauthorized(_) | Self::Incompatible(_))
    }
}

#[derive(Debug, Clone)]
pub enum Update {
    Status(Status),
    Queue(QueueSnapshot),
    Metadata(TrackMetadata),
    /// The player reported a fresh elapsed position without a full queue snapshot.
    Time {
        queue_id: String,
        queue_item_id: String,
        elapsed_time: f64,
    },
    Artwork(Artwork),
}
