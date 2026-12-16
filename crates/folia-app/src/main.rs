// ma-folia-lyrics: a fullscreen, read-only Music Assistant follower for a wall-mounted screen.

mod clock;
mod config;
mod lyrics_input;

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::anyhow;
use clock::PlaybackClock;
use config::Loaded;
use folia_core::{AudioFrame, Theme};
use folia_ma::Settings;
use folia_ma::types::{Artwork, PlaybackState, QueueItem, QueueSnapshot, Status, TrackMetadata, Update};
use folia_visualizer::{Scene, Typography};
use iced::widget::{column, container, space, stack, text};
use iced::{Alignment, Element, Length, Size, Task, Theme as IcedTheme, window};
use lyrics_input::TimedText;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

const DEFAULT_LOG: &str = "info,wgpu=warn,naga=warn,iced=info,cosmic_text=warn";
const HELP: &str = "folia — ma-folia-lyrics\n\nA fullscreen Music Assistant lyric display.\n\nUsage:\n  folia [--config PATH] [--check-config]\n  folia --list-players [--config PATH]\n  folia --help | --version\n\nThe token is read from FOLIA_MA_TOKEN or the token_file in the configuration.\n";
const SILENT_AUDIO: AudioFrame = AudioFrame::SILENT;

type Updates = Arc<tokio::sync::Mutex<UnboundedReceiver<Update>>>;

enum Message {
    Ready(window::Id),
    Update(Box<Update>),
    Done,
    Tick,
    Monet,
}

impl From<folia_visualizer::styles::monet::Event> for Message {
    fn from(_event: folia_visualizer::styles::monet::Event) -> Self {
        Self::Monet
    }
}

struct CurrentTrack {
    queue_id: String,
    key: String,
    uri: Option<String>,
    title: String,
    artist: String,
    album: String,
    image_url: Option<String>,
}

impl CurrentTrack {
    fn from_item(queue_id: String, item: &QueueItem) -> Self {
        Self {
            queue_id,
            key: item.key().to_owned(),
            uri: item.uri.clone(),
            title: item.title.clone(),
            artist: item.artist.clone(),
            album: item.album.clone(),
            image_url: item.image_url.clone(),
        }
    }

    fn merge_item(&mut self, item: &QueueItem) {
        if !item.title.is_empty() {
            self.title.clone_from(&item.title);
        }
        if !item.artist.is_empty() {
            self.artist.clone_from(&item.artist);
        }
        if !item.album.is_empty() {
            self.album.clone_from(&item.album);
        }
        if item.image_url.is_some() {
            self.image_url.clone_from(&item.image_url);
        }
        if self.uri.is_none() {
            self.uri.clone_from(&item.uri);
        }
    }

    fn merge_metadata(&mut self, metadata: &TrackMetadata) {
        if let Some(title) = metadata.title.as_ref().filter(|title| !title.is_empty()) {
            self.title.clone_from(title);
        }
        if let Some(artist) = metadata.artist.as_ref().filter(|artist| !artist.is_empty()) {
            self.artist.clone_from(artist);
        }
        if let Some(album) = metadata.album.as_ref().filter(|album| !album.is_empty()) {
            self.album.clone_from(album);
        }
        if metadata.image_url.is_some() {
            self.image_url.clone_from(&metadata.image_url);
        }
    }

    fn seed(&self) -> &str {
        self.uri.as_deref().unwrap_or(&self.key)
    }
}

struct Display {
    config: Loaded,
    status: Status,
    current: Option<CurrentTrack>,
    timed: TimedText,
    lyrics_since: f64,
    clock: PlaybackClock,
    playback_state: PlaybackState,
    speed: f64,
    frame_time: f64,
    started: Instant,
    ticking: bool,
    artwork: VecDeque<(String, iced::widget::image::Handle)>,
}

impl Display {
    fn new(config: Loaded) -> Self {
        Self {
            config,
            status: Status::Connecting,
            current: None,
            timed: TimedText::Waiting,
            lyrics_since: 0.0,
            clock: PlaybackClock::new(0.0),
            playback_state: PlaybackState::Idle,
            speed: 1.0,
            frame_time: 0.0,
            started: Instant::now(),
            ticking: false,
            artwork: VecDeque::new(),
        }
    }

    fn now(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    fn display_time(&mut self, now: f64) -> f64 {
        self.frame_time = (self.clock.position(now) - self.config.lyrics_offset_seconds).max(0.0);
        self.frame_time
    }

    fn apply(&mut self, update: Update) {
        match update {
            Update::Status(status) => {
                if matches!(
                    status,
                    Status::Connecting | Status::Disconnected(_) | Status::Unauthorized(_) | Status::Incompatible(_)
                ) {
                    self.clock.freeze(self.now());
                }
                if status.is_fatal() {
                    self.current = None;
                    self.timed = TimedText::Waiting;
                }
                self.status = status;
            }
            Update::Queue(queue) => self.apply_queue(&queue),
            Update::Metadata(metadata) => self.apply_metadata(&metadata),
            Update::Artwork(artwork) => self.apply_artwork(artwork),
            Update::Time { queue_id, queue_item_id, elapsed_time } => {
                let matches =
                    self.current.as_ref().is_some_and(|track| track.queue_id == queue_id && track.key == queue_item_id);
                if matches && self.playback_state == PlaybackState::Playing && self.clock.is_running() {
                    let now = self.now();
                    self.clock.observe_elapsed(elapsed_time, self.speed, PlaybackState::Playing, now);
                    self.display_time(now);
                }
            }
        }
    }

    fn apply_queue(&mut self, queue: &QueueSnapshot) {
        let now = self.now();
        let follows =
            queue.active && !queue.ended && queue.current_item.is_some() && queue.state != PlaybackState::Idle;
        self.speed = queue.playback_speed;
        self.playback_state = queue.state;
        let Some(item) = queue.current_item.as_ref().filter(|_| follows) else {
            self.current = None;
            self.timed = TimedText::Waiting;
            self.clock.reset(now);
            self.frame_time = 0.0;
            return;
        };
        let same =
            self.current.as_ref().is_some_and(|track| track.key == item.key() && track.queue_id == queue.queue_id);
        if same {
            if let Some(track) = self.current.as_mut() {
                track.merge_item(item);
            }
            if matches!(self.timed, TimedText::Waiting) && !item.lyrics.is_empty() {
                self.set_timed(item.lyrics.lrc.as_deref(), item.lyrics.plain.as_deref(), now);
            }
        } else {
            self.current = Some(CurrentTrack::from_item(queue.queue_id.clone(), item));
            self.clock.reset(now);
            self.set_timed(item.lyrics.lrc.as_deref(), item.lyrics.plain.as_deref(), now);
        }
        if queue.announcement || queue.state == PlaybackState::Unknown {
            self.clock.freeze(now);
        } else {
            self.clock.observe_queue(
                queue.elapsed_time,
                queue.elapsed_time_last_updated,
                queue.playback_speed,
                queue.state,
                unix_now(),
                now,
            );
        }
        self.display_time(now);
    }

    fn set_timed(&mut self, lrc: Option<&str>, plain: Option<&str>, now: f64) {
        self.timed = lyrics_input::from_metadata(lrc, plain);
        if !matches!(self.timed, TimedText::Waiting) {
            self.lyrics_since = now;
        }
    }

    fn apply_metadata(&mut self, metadata: &TrackMetadata) {
        let now = self.now();
        let Some(track) = self.current.as_mut().filter(|track| track.uri.as_deref() == Some(metadata.uri.as_str()))
        else {
            return;
        };
        track.merge_metadata(metadata);
        if !metadata.lyrics.is_empty() {
            self.set_timed(metadata.lyrics.lrc.as_deref(), metadata.lyrics.plain.as_deref(), now);
        }
    }

    fn apply_artwork(&mut self, artwork: Artwork) {
        if self.artwork.iter().any(|(url, _)| *url == artwork.url) {
            return;
        }
        self.artwork.push_back((
            artwork.url,
            iced::widget::image::Handle::from_rgba(artwork.width, artwork.height, artwork.rgba),
        ));
        if self.artwork.len() > 8 {
            self.artwork.pop_front();
        }
    }

    fn artwork_for(&self, url: Option<&str>) -> Option<iced::widget::image::Handle> {
        let url = url?;
        self.artwork.iter().find(|(seen, _)| seen == url).map(|(_, handle)| handle.clone())
    }

    fn effective_fps(&self) -> u32 {
        self.config.style.max_fps().map_or(self.config.max_fps, |cap| cap.min(self.config.max_fps))
    }

    fn keep_animating(&mut self) -> Task<Message> {
        if self.ticking || !self.clock.is_running() {
            return Task::none();
        }
        self.ticking = true;
        let interval = Duration::from_secs_f64(1.0 / f64::from(self.effective_fps().max(1)));
        Task::perform(tokio::time::sleep(interval), |()| Message::Tick)
    }

    fn tick(&mut self) -> Task<Message> {
        self.ticking = false;
        let now = self.now();
        self.display_time(now);
        self.keep_animating()
    }

    fn view(&self) -> Element<'_, Message> {
        let background = folia_visualizer::color(self.config.theme.background, 1.0);
        let base: Element<'_, Message> = container(space())
            .width(Length::Fill)
            .height(Length::Fill)
            .style(move |_| container::Style { background: Some(background.into()), ..Default::default() })
            .into();
        let mut layers = stack![base];
        if let (Some(track), TimedText::Synced(lyrics)) = (&self.current, &self.timed) {
            layers = layers.push(self.synced_view(track, lyrics));
            if let Some(message) = self.transient_message() {
                layers = layers.push(self.banner(message));
            }
        } else {
            layers = layers.push(self.info_view());
        }
        layers.width(Length::Fill).height(Length::Fill).into()
    }

    fn synced_view<'a>(&'a self, track: &'a CurrentTrack, lyrics: &'a folia_core::Lyrics) -> Element<'a, Message> {
        let tuning = self.config.tuning.clone();
        let scene = Scene {
            render_quality: tuning.render_quality(self.config.quality),
            static_mode: false,
            typography: Typography { hide_subtitle: true, ..Typography::default() },
            style: self.config.style,
            lyrics,
            time: self.frame_time,
            theme: &self.config.theme,
            daylight: self.config.theme == Theme::DAYLIGHT,
            smart_beat: folia_core::SmartBeat::default(),
            paused: !self.clock.is_running(),
            font_scale: 1.0,
            seed: track.seed(),
            stage: None,
            tuning,
            backdrop: true,
            title: track.title.clone(),
            artist: track.artist.clone(),
            album: track.album.clone(),
            portrait: self.artwork_for(track.image_url.as_deref()),
            preview: false,
            audio: &SILENT_AUDIO,
        };
        let view: Element<'a, Message> = folia_visualizer::lyric_view(scene);
        view
    }

    fn transient_message(&self) -> Option<String> {
        match &self.status {
            Status::Connected { .. } | Status::WaitingForPlayer => None,
            other => Some(other.message()),
        }
    }

    fn info_view(&self) -> Element<'_, Message> {
        let ink = folia_visualizer::color(self.config.theme.primary, 1.0);
        let muted = folia_visualizer::color(self.config.theme.secondary, 1.0);
        let mut body = column![].spacing(18).align_x(Alignment::Center).max_width(1180);
        if let Some(track) = &self.current {
            if !track.title.is_empty() {
                body = body.push(text(track.title.as_str()).size(54).color(ink));
            }
            if !track.artist.is_empty() {
                body = body.push(text(track.artist.as_str()).size(28).color(muted));
            }
        }
        match &self.timed {
            TimedText::Plain(words) => {
                let excerpt: String = words.lines().take(24).collect::<Vec<_>>().join("\n");
                body = body.push(text(excerpt).size(27).line_height(1.55).color(ink));
                body = body.push(
                    text("Unsynchronized lyrics — no timing is supplied by Music Assistant.").size(17).color(muted),
                );
            }
            TimedText::Waiting => {
                let message = if self.current.is_none() {
                    self.status.message()
                } else if self.now() - self.lyrics_since > 4.0 {
                    "No timed lyrics are available for this track.".to_owned()
                } else {
                    "Waiting for lyrics from Music Assistant…".to_owned()
                };
                body = body.push(text(message).size(24).color(muted));
                if let Some(note) = self.transient_message() {
                    body = body.push(text(note).size(18).color(muted));
                }
            }
            TimedText::Synced(_) => {}
        }
        container(body)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(48)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .into()
    }

    fn banner(&self, message: String) -> Element<'_, Message> {
        let ink = folia_visualizer::color(self.config.theme.primary, 1.0);
        let mut bg = self.config.theme.background;
        bg.r = bg.r.saturating_add(12);
        bg.g = bg.g.saturating_add(12);
        bg.b = bg.b.saturating_add(12);
        let surface = iced::Color::from_rgba8(bg.r, bg.g, bg.b, 0.92);
        container(text(message).size(18).color(ink))
            .padding([10, 18])
            .style(move |_| container::Style {
                background: Some(surface.into()),
                border: iced::border::rounded(8),
                ..Default::default()
            })
            .into()
    }
}

fn unix_now() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |elapsed| elapsed.as_secs_f64())
}

async fn receive_update(updates: Updates) -> Option<Update> {
    updates.lock().await.recv().await
}

fn listen(updates: Updates) -> Task<Message> {
    Task::perform(receive_update(updates), |update| {
        update.map_or(Message::Done, |update| Message::Update(Box::new(update)))
    })
}

fn update(display: &mut Display, updates: Updates, message: Message) -> Task<Message> {
    match message {
        Message::Ready(id) => window::set_mode(id, window::Mode::Fullscreen),
        Message::Update(update) => {
            display.apply(*update);
            Task::batch([listen(updates), display.keep_animating()])
        }
        Message::Done => Task::none(),
        Message::Tick => display.tick(),
        Message::Monet => Task::none(),
    }
}

fn host_view(display: &Display, _window: window::Id) -> Element<'_, Message, IcedTheme, folia_render::HostRenderer> {
    folia_render::host(display.view())
}

fn window_settings() -> window::Settings {
    window::Settings {
        icon: None,
        size: Size::new(1280.0, 720.0),
        position: window::Position::Centered,
        decorations: false,
        exit_on_close_request: false,
        ..window::Settings::default()
    }
}

#[derive(Default)]
struct Args {
    config: Option<PathBuf>,
    check: bool,
    list_players: bool,
    help: bool,
    version: bool,
}

fn parse_args() -> Result<Args, String> {
    let mut parsed = Args::default();
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        let value = arg.to_string_lossy();
        match value.as_ref() {
            "--config" => {
                let Some(path) = args.next() else { return Err("--config needs a path".to_owned()) };
                parsed.config = Some(PathBuf::from(path));
            }
            "--check-config" => parsed.check = true,
            "--list-players" => parsed.list_players = true,
            "--help" | "-h" => parsed.help = true,
            "--version" | "-V" => parsed.version = true,
            other => return Err(format!("unknown argument {other:?}; use --help")),
        }
    }
    Ok(parsed)
}

fn init_logging() {
    use tracing_subscriber::EnvFilter;
    let filter = EnvFilter::try_from_env("FOLIA_LOG").unwrap_or_else(|_| EnvFilter::new(DEFAULT_LOG));
    let _ = tracing_subscriber::fmt().with_env_filter(filter).with_writer(std::io::stderr).try_init();
}

fn main() -> anyhow::Result<()> {
    init_logging();
    let args = parse_args().map_err(anyhow::Error::msg)?;
    if args.help {
        tracing::info!("{HELP}");
        return Ok(());
    }
    if args.version {
        tracing::info!("ma-folia-lyrics (folia) {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    let path = args.config.or_else(config::default_config_path).ok_or_else(|| anyhow!("no configuration path"))?;
    let loaded = Loaded::load(&path).map_err(anyhow::Error::msg)?;
    if args.check {
        if loaded.player_id.trim().is_empty() {
            return Err(anyhow!(
                "player_id is required; run folia --list-players to find the Music Assistant player id"
            ));
        }
        tracing::info!(path = %path.display(), player = %loaded.player_id, style = loaded.style.id(), "configuration is valid");
        return Ok(());
    }
    if args.list_players {
        return list_players(&loaded);
    }
    if loaded.player_id.trim().is_empty() {
        return Err(anyhow!("player_id is required; run folia --list-players to find the Music Assistant player id"));
    }
    folia_render::typeface::install();
    let (output, input) = unbounded_channel();
    let settings = Settings {
        server_url: loaded.server_url.clone(),
        token: loaded.token.clone(),
        player_id: loaded.player_id.clone(),
        poll_interval: loaded.poll_interval,
    };
    let worker =
        folia_ma::spawn(settings, output).map_err(|error| anyhow!("cannot start Music Assistant worker: {error}"))?;
    drop(worker);
    let updates: Updates = Arc::new(tokio::sync::Mutex::new(input));
    let opened_updates = updates.clone();
    let result = iced::daemon(
        move || {
            let (_id, open) = window::open(window_settings());
            let display = Display::new(loaded.clone());
            (display, Task::batch([open.map(Message::Ready), listen(opened_updates.clone())]))
        },
        move |display: &mut Display, message| update(display, updates.clone(), message),
        host_view,
    )
    .default_font(folia_render::typeface::SYSTEM)
    .title(|_: &Display, _: window::Id| "ma-folia-lyrics".to_owned())
    .theme(|_: &Display, _: window::Id| IcedTheme::Dark)
    .style(|_: &Display, _: &IcedTheme| iced::theme::Style {
        background_color: iced::Color::BLACK,
        text_color: iced::Color::WHITE,
    })
    .subscription(|_: &Display| iced::Subscription::none())
    .run();
    result.map_err(|error| anyhow!("graphics initialization failed: {error}"))
}

fn list_players(loaded: &Loaded) -> anyhow::Result<()> {
    let players =
        folia_ma::list_players(&loaded.server_url, &loaded.token, loaded.poll_interval).map_err(anyhow::Error::msg)?;
    if players.is_empty() {
        tracing::info!("Music Assistant returned no visible players");
    }
    for player in players {
        tracing::info!(player_id = %player.player_id, name = %player.name, state = %player.state, "player");
    }
    Ok(())
}
