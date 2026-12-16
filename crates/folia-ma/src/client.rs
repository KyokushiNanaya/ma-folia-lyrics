// Background Music Assistant session: authenticate, observe a player's active queue and fetch display metadata.

use std::collections::VecDeque;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use futures_util::{SinkExt, StreamExt};
use reqwest::StatusCode;
use serde_json::{Value, json};
use thiserror::Error;
use tokio::sync::mpsc::UnboundedSender;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async, tungstenite};
use url::Url;

use crate::protocol::{parse_metadata, parse_queue, text};
use crate::types::{PlayerInfo, QueueSnapshot, Status, TrackMetadata, Update};

const AUTH_TIMEOUT: Duration = Duration::from_secs(12);
const MAX_ARTWORK_BYTES: u64 = 8 * 1024 * 1024;
const ARTWORK_EDGE: u32 = 768;
const RECONNECT_MAX: Duration = Duration::from_secs(30);
const LYRICS_RETRIES: u8 = 3;
const LYRICS_RETRY_DELAY: Duration = Duration::from_secs(20);
const MAX_PENDING_META: usize = 8;

type Socket = WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>;

#[derive(Debug, Clone)]
pub struct Settings {
    pub server_url: String,
    pub token: String,
    pub player_id: String,
    pub poll_interval: Duration,
}

#[derive(Debug, Error)]
enum ClientError {
    #[error("WebSocket: {0}")]
    WebSocket(#[from] tungstenite::Error),
    #[error("HTTP: {0}")]
    Http(#[from] reqwest::Error),
    #[error("JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Music Assistant returned error {error_code}: {details}")]
    Server { error_code: i64, details: String },
    #[error("{0}")]
    Protocol(String),
}

enum Failure {
    Retry(ClientError),
    TimedOut(&'static str),
    Fatal(Status),
    Closed,
}

impl From<ClientError> for Failure {
    fn from(error: ClientError) -> Self {
        Self::Retry(error)
    }
}

#[derive(Debug)]
struct PendingMeta {
    uri: String,
}

struct LyricAttempt {
    uri: String,
    tries: u8,
    last: Option<Instant>,
    pending: bool,
}

struct ArtworkState {
    recent: VecDeque<String>,
    client: reqwest::Client,
}

impl ArtworkState {
    fn start(&mut self, url: String, token: String, output: UnboundedSender<Update>) {
        if self.recent.iter().any(|seen| *seen == url) {
            return;
        }
        self.recent.push_back(url.clone());
        if self.recent.len() > 8 {
            self.recent.pop_front();
        }
        let client = self.client.clone();
        tokio::spawn(async move {
            match fetch_artwork(&client, &token, &url).await {
                Ok(artwork) => {
                    let _ = output.send(Update::Artwork(artwork));
                }
                Err(error) => tracing::warn!(%error, "artwork unavailable"),
            }
        });
    }
}

/// Starts the network worker on its own thread. Updates are snapshots, not deltas; the renderer keys them by track.
pub fn spawn(settings: Settings, output: UnboundedSender<Update>) -> std::io::Result<std::thread::JoinHandle<()>> {
    std::thread::Builder::new().name("folia-ma".to_owned()).spawn(move || {
        match tokio::runtime::Builder::new_current_thread().enable_all().build() {
            Ok(runtime) => runtime.block_on(run(settings, output)),
            Err(error) => tracing::error!(%error, "cannot start Music Assistant runtime"),
        }
    })
}

fn api_base(server_url: &str) -> Result<String, String> {
    let mut url = Url::parse(server_url).map_err(|error| format!("invalid server URL: {error}"))?;
    match url.scheme() {
        "ws" => {
            url.set_scheme("http").map_err(|()| "invalid WebSocket URL".to_owned())?;
        }
        "wss" => {
            url.set_scheme("https").map_err(|()| "invalid WebSocket URL".to_owned())?;
        }
        other => return Err(format!("server URL must use ws:// or wss://, not {other}://")),
    }
    let path = url.path().trim_end_matches('/').to_owned();
    let Some(base_path) = path.strip_suffix("/ws") else {
        return Err("server URL must end in /ws".to_owned());
    };
    url.set_path(base_path);
    url.set_query(None);
    url.set_fragment(None);
    Ok(url.to_string().trim_end_matches('/').to_owned())
}

fn retry_delay(failures: u32) -> Duration {
    let exponent = failures.saturating_sub(1).min(5);
    let base = Duration::from_millis(800).saturating_mul(1_u32 << exponent).min(RECONNECT_MAX);
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.subsec_nanos());
    base + Duration::from_millis(u64::from(nanos % 400))
}

async fn run(settings: Settings, output: UnboundedSender<Update>) {
    let base = match api_base(&settings.server_url) {
        Ok(base) => base,
        Err(message) => {
            let _ = output.send(Update::Status(Status::Incompatible(message)));
            return;
        }
    };
    let mut failures = 0_u32;
    loop {
        if output.send(Update::Status(Status::Connecting)).is_err() {
            return;
        }
        let started = Instant::now();
        match session(&settings, &base, &output).await {
            Ok(()) | Err(Failure::Closed) => {
                if output.is_closed() {
                    return;
                }
            }
            Err(Failure::Fatal(status)) => {
                let _ = output.send(Update::Status(status));
                return;
            }
            Err(Failure::Retry(error)) => {
                tracing::warn!(%error, "Music Assistant session ended");
                let _ = output.send(Update::Status(Status::Disconnected(error.to_string())));
            }
            Err(Failure::TimedOut(what)) => {
                tracing::warn!(what, "Music Assistant session timed out");
                let _ = output.send(Update::Status(Status::Disconnected(format!("timed out waiting for {what}"))));
            }
        }
        failures = if started.elapsed() > Duration::from_secs(30) { 0 } else { failures + 1 };
        tokio::time::sleep(retry_delay(failures)).await;
    }
}

fn server_error(value: &Value) -> Option<ClientError> {
    let error_code = value.get("error_code")?.as_i64()?;
    let details = value.get("details").and_then(Value::as_str).unwrap_or("Music Assistant request failed").to_owned();
    Some(ClientError::Server { error_code, details })
}

async fn next_message(socket: &mut Socket, what: &'static str) -> Result<Value, Failure> {
    loop {
        let message = timeout(AUTH_TIMEOUT, socket.next()).await.map_err(|_| Failure::TimedOut(what))?;
        let Some(message) = message else {
            return Err(Failure::Retry(ClientError::Protocol("connection closed".to_owned())));
        };
        match message.map_err(|error| Failure::Retry(error.into()))? {
            Message::Text(text) => {
                return serde_json::from_str(text.as_str()).map_err(|error| Failure::Retry(error.into()));
            }
            Message::Ping(_) | Message::Pong(_) | Message::Frame(_) => {}
            Message::Binary(_) => {
                return Err(Failure::Retry(ClientError::Protocol("unexpected binary WebSocket message".to_owned())));
            }
            Message::Close(_) => {
                return Err(Failure::Retry(ClientError::Protocol("connection closed".to_owned())));
            }
        }
    }
}

async fn authenticate(socket: &mut Socket, token: &str) -> Result<String, Failure> {
    let info = loop {
        let message = next_message(socket, "server information").await?;
        if message.get("schema_version").is_some() || message.get("sdk_version").is_some() {
            break message;
        }
        if let Some(error) = server_error(&message) {
            return Err(Failure::Fatal(Status::Unauthorized(error.to_string())));
        }
    };
    if info.get("schema_version").and_then(Value::as_i64).is_some_and(|schema| schema < 32) {
        let version = text(&info, "server_version").unwrap_or_else(|| "unknown version".to_owned());
        return Err(Failure::Fatal(Status::Incompatible(format!(
            "Music Assistant schema is older than supported ({version})"
        ))));
    }
    let version = text(&info, "server_version").unwrap_or_else(|| "unknown version".to_owned());
    let auth = json!({"message_id": "auth", "command": "auth", "args": {"token": token}});
    socket.send(Message::Text(auth.to_string().into())).await.map_err(|error| Failure::Retry(error.into()))?;
    loop {
        let message = next_message(socket, "authentication").await?;
        if message.get("message_id").and_then(Value::as_str) != Some("auth") {
            continue;
        }
        if let Some(error) = server_error(&message) {
            return Err(Failure::Fatal(Status::Unauthorized(error.to_string())));
        }
        if message.get("result").is_some() {
            return Ok(version);
        }
    }
}

struct Followed {
    active_queue: Option<String>,
    current_uri: Option<String>,
    current_item_key: Option<String>,
    lyrics_empty: bool,
    lyric_attempt: Option<LyricAttempt>,
    pending_meta: Vec<(String, PendingMeta)>,
    pending_poll: Option<(String, Instant)>,
    artwork: ArtworkState,
}

impl Followed {
    fn new(client: reqwest::Client) -> Self {
        Self {
            active_queue: None,
            current_uri: None,
            current_item_key: None,
            lyrics_empty: true,
            lyric_attempt: None,
            pending_meta: Vec::new(),
            pending_poll: None,
            artwork: ArtworkState { recent: VecDeque::new(), client },
        }
    }

    fn reset_track(&mut self) {
        self.current_uri = None;
        self.current_item_key = None;
        self.lyrics_empty = true;
        self.lyric_attempt = None;
    }

    fn apply_queue(
        &mut self,
        queue: &QueueSnapshot,
        settings: &Settings,
        output: &UnboundedSender<Update>,
    ) -> Result<(), Failure> {
        let item = queue.current_item.as_ref();
        self.current_uri = item.and_then(|item| item.uri.clone());
        self.current_item_key = item.map(|item| item.key().to_owned());
        self.lyrics_empty = item.is_none_or(|item| item.lyrics.is_empty());
        if let Some(item) = item {
            if let Some(url) = item.image_url.clone() {
                self.artwork.start(url, settings.token.clone(), output.clone());
            }
            let uri = item.uri.as_deref().unwrap_or_default();
            if self.lyric_attempt.as_ref().is_none_or(|attempt| attempt.uri != uri) {
                self.lyric_attempt = item.uri.as_ref().filter(|_| self.lyrics_empty).map(|uri| LyricAttempt {
                    uri: uri.clone(),
                    tries: 0,
                    last: None,
                    pending: false,
                });
            }
        } else {
            self.lyric_attempt = None;
        }
        send(output, Update::Queue(queue.clone()))
    }

    fn handle_poll(
        &mut self,
        value: &Value,
        api_base: &str,
        settings: &Settings,
        output: &UnboundedSender<Update>,
    ) -> Result<(), Failure> {
        self.pending_poll = None;
        if let Some(error) = server_error(value) {
            return match error {
                ClientError::Server { error_code: 401 | 403, .. } => {
                    Err(Failure::Fatal(Status::Unauthorized(error.to_string())))
                }
                other => Err(Failure::Retry(other)),
            };
        }
        let Some(queue) =
            value.get("result").filter(|queue| !queue.is_null()).and_then(|queue| parse_queue(queue, api_base))
        else {
            self.active_queue = None;
            self.reset_track();
            return send(output, Update::Status(Status::WaitingForPlayer));
        };
        self.active_queue = Some(queue.queue_id.clone());
        self.apply_queue(&queue, settings, output)
    }

    fn observe_metadata(
        &mut self,
        metadata: &TrackMetadata,
        settings: &Settings,
        output: &UnboundedSender<Update>,
    ) -> Result<(), Failure> {
        if !metadata.lyrics.is_empty() {
            self.lyrics_empty = false;
        }
        if let Some(url) = metadata.image_url.clone() {
            self.artwork.start(url, settings.token.clone(), output.clone());
        }
        send(output, Update::Metadata(metadata.clone()))
    }

    fn handle_event(
        &mut self,
        event: &str,
        value: &Value,
        api_base: &str,
        settings: &Settings,
        output: &UnboundedSender<Update>,
    ) -> Result<(), Failure> {
        let object_id = value.get("object_id").and_then(Value::as_str);
        let data = value.get("data").unwrap_or(&Value::Null);
        match event {
            "queue_updated" | "queue_items_updated" | "queue_added" => {
                let Some(queue) = parse_queue(data, api_base) else { return Ok(()) };
                if self.active_queue.as_deref().is_some_and(|active| active == queue.queue_id) {
                    self.apply_queue(&queue, settings, output)?;
                }
            }
            "queue_time_updated" => {
                // An elapsed-only push has no snapshot generation. Never let it overtake a poll already in flight.
                if self.pending_poll.is_some() {
                    return Ok(());
                }
                if let (Some(id), Some(elapsed), Some(item)) =
                    (object_id, data.as_f64().filter(|elapsed| elapsed.is_finite()), self.current_item_key.clone())
                    && self.active_queue.as_deref() == Some(id)
                {
                    send(
                        output,
                        Update::Time { queue_id: id.to_owned(), queue_item_id: item, elapsed_time: elapsed.max(0.0) },
                    )?;
                }
            }
            "media_item_updated" => {
                if let Some(metadata) = parse_metadata(data, api_base)
                    && self.current_uri.as_deref() == Some(metadata.uri.as_str())
                {
                    self.observe_metadata(&metadata, settings, output)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
}

async fn session(settings: &Settings, api_base: &str, output: &UnboundedSender<Update>) -> Result<(), Failure> {
    let (mut socket, _) =
        connect_async(settings.server_url.as_str()).await.map_err(|error| Failure::Retry(error.into()))?;
    let server_version = authenticate(&mut socket, &settings.token).await?;
    send(output, Update::Status(Status::Connected { server_version }))?;
    let (mut writer, mut reader) = socket.split();
    let http = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|error| Failure::Retry(error.into()))?;
    let mut followed = Followed::new(http);
    let mut ids = 0_u32;
    let mut next_id = |prefix: &str| {
        ids += 1;
        format!("{prefix}-{ids}")
    };
    let poll_interval = settings.poll_interval.max(Duration::from_millis(250));
    let mut ticker = tokio::time::interval(poll_interval);
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let poll_timeout = poll_interval.saturating_mul(4).max(Duration::from_secs(6));

    loop {
        if output.is_closed() {
            return Err(Failure::Closed);
        }
        tokio::select! {
            _ = ticker.tick(), if followed.pending_poll.is_none() => {
                let id = next_id("poll");
                let args = json!({"player_id": settings.player_id});
                send_command(&mut writer, &id, "player_queues/get_active_queue", args).await?;
                followed.pending_poll = Some((id, Instant::now()));
            }
            incoming = reader.next() => {
                let Some(incoming) = incoming else {
                    return Err(Failure::Retry(ClientError::Protocol("connection closed".to_owned())));
                };
                let message = incoming.map_err(|error| Failure::Retry(error.into()))?;
                let Message::Text(raw) = message else { continue };
                let value: Value = serde_json::from_str(raw.as_str()).map_err(|error| Failure::Retry(error.into()))?;
                if let Some(id) = value.get("message_id").and_then(Value::as_str) {
                    if followed.pending_poll.as_ref().is_some_and(|(poll, _)| poll == id) {
                        followed.handle_poll(&value, api_base, settings, output)?;
                    } else if let Some(index) = followed.pending_meta.iter().position(|(pending, _)| pending == id) {
                        let (_, meta) = followed.pending_meta.swap_remove(index);
                        if let Some(attempt) = followed.lyric_attempt.as_mut()
                            && attempt.uri == meta.uri
                        {
                            attempt.pending = false;
                        }
                        if let Some(error) = server_error(&value) {
                            tracing::warn!(%error, "lyrics lookup failed");
                        } else if followed.current_uri.as_deref() == Some(meta.uri.as_str())
                            && let Some(metadata) =
                                value.get("result").and_then(|result| parse_metadata(result, api_base))
                        {
                            followed.observe_metadata(&metadata, settings, output)?;
                        }
                    }
                } else if let Some(event) = value.get("event").and_then(Value::as_str) {
                    followed.handle_event(event, &value, api_base, settings, output)?;
                } else if let Some(error) = server_error(&value) {
                    return Err(Failure::Retry(error));
                }
            }
        }
        if followed.pending_poll.as_ref().is_some_and(|(_, since)| since.elapsed() > poll_timeout) {
            return Err(Failure::TimedOut("an active queue update"));
        }
        if let Some(attempt) = followed.lyric_attempt.as_mut()
            && !attempt.pending
            && attempt.tries < LYRICS_RETRIES
            && attempt.last.is_none_or(|last| last.elapsed() >= LYRICS_RETRY_DELAY)
        {
            let id = next_id("lyrics");
            let uri = attempt.uri.clone();
            send_command(&mut writer, &id, "music/item_by_uri", json!({"uri": uri, "allow_update_metadata": true}))
                .await?;
            followed.pending_meta.push((id, PendingMeta { uri }));
            attempt.tries += 1;
            attempt.last = Some(Instant::now());
            attempt.pending = true;
        }
        if followed.pending_meta.len() > MAX_PENDING_META {
            followed.pending_meta.remove(0);
        }
    }
}

async fn send_command<W>(writer: &mut W, id: &str, command: &str, args: Value) -> Result<(), Failure>
where
    W: futures_util::Sink<Message, Error = tungstenite::Error> + Unpin,
{
    let payload = json!({"message_id": id, "command": command, "args": args}).to_string();
    writer.send(Message::Text(payload.into())).await.map_err(|error| Failure::Retry(error.into()))
}

fn describe_failure(failure: Failure) -> String {
    match failure {
        Failure::Retry(error) => error.to_string(),
        Failure::TimedOut(what) => format!("timed out waiting for {what}"),
        Failure::Fatal(status) => status.message(),
        Failure::Closed => "operation was interrupted".to_owned(),
    }
}

/// One-shot authenticated player listing for setup. It does not subscribe to events or start a worker.
pub fn list_players(server_url: &str, token: &str, wait: Duration) -> Result<Vec<PlayerInfo>, String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| format!("cannot start network runtime: {error}"))?;
    runtime.block_on(async {
        let work = async {
            let (mut socket, _) = connect_async(server_url).await.map_err(|error| Failure::Retry(error.into()))?;
            let _ = authenticate(&mut socket, token).await?;
            socket
                .send(Message::Text(
                    json!({"message_id": "players", "command": "players/all", "args": {}}).to_string().into(),
                ))
                .await
                .map_err(|error| Failure::Retry(error.into()))?;
            loop {
                let value = next_message(&mut socket, "the player list").await?;
                if value.get("message_id").and_then(Value::as_str) != Some("players") {
                    continue;
                }
                if let Some(error) = server_error(&value) {
                    return Err(Failure::Fatal(Status::Unauthorized(error.to_string())));
                }
                let list = value.get("result").and_then(Value::as_array).cloned().unwrap_or_default();
                let players = list
                    .iter()
                    .filter_map(|player| {
                        let player_id = text(player, "player_id")?;
                        Some(PlayerInfo {
                            player_id,
                            name: text(player, "name").or_else(|| text(player, "display_name")).unwrap_or_default(),
                            state: text(player, "state")
                                .or_else(|| text(player, "playback_state"))
                                .unwrap_or_else(|| "unknown".to_owned()),
                            available: player.get("available").and_then(Value::as_bool).unwrap_or(false),
                        })
                    })
                    .collect();
                return Ok(players);
            }
        };
        timeout(wait.max(AUTH_TIMEOUT), work)
            .await
            .map_err(|_| "timed out waiting for the player list".to_owned())?
            .map_err(describe_failure)
    })
}

fn send(output: &UnboundedSender<Update>, update: Update) -> Result<(), Failure> {
    output.send(update).map_err(|_| Failure::Closed)
}

async fn fetch_artwork(client: &reqwest::Client, token: &str, url: &str) -> Result<crate::types::Artwork, String> {
    let response =
        client.get(url).bearer_auth(token).send().await.map_err(|error| format!("request failed: {error}"))?;
    if response.status() == StatusCode::UNAUTHORIZED || response.status() == StatusCode::FORBIDDEN {
        return Err(format!("image request was denied ({})", response.status()));
    }
    let response = response.error_for_status().map_err(|error| format!("request failed: {error}"))?;
    if response.content_length().is_some_and(|size| size > MAX_ARTWORK_BYTES) {
        return Err("artwork is larger than the download limit".to_owned());
    }
    let bytes = response.bytes().await.map_err(|error| format!("download failed: {error}"))?;
    if bytes.len() as u64 > MAX_ARTWORK_BYTES {
        return Err("artwork is larger than the download limit".to_owned());
    }
    let raw = bytes.to_vec();
    let (width, height, rgba) = tokio::task::spawn_blocking(move || decode_artwork(&raw))
        .await
        .map_err(|error| format!("decoder task failed: {error}"))??;
    Ok(crate::types::Artwork { url: url.to_owned(), width, height, rgba })
}

fn decode_artwork(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let image = image::load_from_memory(bytes).map_err(|error| format!("cannot decode artwork: {error}"))?;
    let thumbnail = image.thumbnail(ARTWORK_EDGE, ARTWORK_EDGE).to_rgba8();
    let (width, height) = thumbnail.dimensions();
    Ok((width, height, thumbnail.into_raw()))
}
