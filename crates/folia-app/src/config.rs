// The appliance configuration: no account state, library data or playback controls live here.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use folia_core::{LyricAntialias, LyricRenderQuality, Theme};
use folia_visualizer::Style;
use serde::Deserialize;

const DEFAULT_SERVER_URL: &str = "ws://localhost:8095/ws";
const DEFAULT_STYLE: &str = "classic";

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ConfigFile {
    pub server_url: String,
    pub player_id: String,
    pub style: String,
    pub theme: String,
    pub lyrics_offset_ms: i64,
    pub max_fps: u32,
    pub poll_interval_ms: u64,
    pub render_scale: f32,
    pub antialias: String,
    pub token_file: Option<PathBuf>,
    pub tuning: BTreeMap<String, toml::Value>,
}

impl Default for ConfigFile {
    fn default() -> Self {
        Self {
            server_url: DEFAULT_SERVER_URL.to_owned(),
            player_id: String::new(),
            style: DEFAULT_STYLE.to_owned(),
            theme: "midnight".to_owned(),
            lyrics_offset_ms: 0,
            max_fps: 30,
            poll_interval_ms: 1_000,
            render_scale: 1.0,
            antialias: "auto".to_owned(),
            token_file: None,
            tuning: BTreeMap::new(),
        }
    }
}

#[derive(Clone)]
pub struct Loaded {
    pub server_url: String,
    pub player_id: String,
    pub style: Style,
    pub theme: Theme,
    pub tuning: folia_visualizer::Values,
    pub lyrics_offset_seconds: f64,
    pub max_fps: u32,
    pub poll_interval: Duration,
    pub quality: LyricRenderQuality,
    pub token: String,
}

impl Loaded {
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        let config: ConfigFile =
            toml::from_str(&text).map_err(|error| format!("invalid configuration {}: {error}", path.display()))?;
        let dir = path.parent().unwrap_or_else(|| Path::new("."));
        Self::resolve(config, dir)
    }

    fn resolve(config: ConfigFile, dir: &Path) -> Result<Self, String> {
        if !config.server_url.starts_with("ws://") && !config.server_url.starts_with("wss://") {
            return Err("server_url must start with ws:// or wss://".to_owned());
        }
        if !config.server_url.trim_end_matches('/').ends_with("/ws") {
            return Err("server_url must point to the Music Assistant WebSocket endpoint (ending in /ws)".to_owned());
        }
        let style = Style::from_id(&config.style).ok_or_else(|| {
            let allowed = Style::ALL.iter().map(|style| style.id()).collect::<Vec<_>>().join(", ");
            format!("unknown style {:?}; choose one of {allowed}", config.style)
        })?;
        let theme = match config.theme.as_str() {
            "midnight" => Theme::MIDNIGHT,
            "daylight" => Theme::DAYLIGHT,
            "transparent" => Theme::TRANSPARENT,
            other => return Err(format!("unknown theme {other:?}; choose midnight, daylight or transparent")),
        };
        if !(1..=120).contains(&config.max_fps) {
            return Err("max_fps must be between 1 and 120".to_owned());
        }
        if !(250..=10_000).contains(&config.poll_interval_ms) {
            return Err("poll_interval_ms must be between 250 and 10000".to_owned());
        }
        if !folia_core::LYRIC_RENDER_SCALES.contains(&config.render_scale) {
            return Err("render_scale must be one of 0.5, 0.75, 1, 1.5 or 2".to_owned());
        }
        let antialias = match config.antialias.as_str() {
            "auto" => LyricAntialias::Auto,
            "on" => LyricAntialias::On,
            "off" => LyricAntialias::Off,
            other => return Err(format!("unknown antialias mode {other:?}; choose auto, on or off")),
        };
        if config.lyrics_offset_ms.unsigned_abs() > 60_000 {
            return Err("lyrics_offset_ms must be between -60000 and 60000".to_owned());
        }
        let token = read_token(config.token_file.as_deref(), dir)?;
        Ok(Self {
            server_url: config.server_url.trim().to_owned(),
            player_id: config.player_id.trim().to_owned(),
            tuning: style.load(&config.tuning),
            style,
            theme,
            lyrics_offset_seconds: config.lyrics_offset_ms as f64 / 1000.0,
            max_fps: config.max_fps,
            poll_interval: Duration::from_millis(config.poll_interval_ms),
            quality: LyricRenderQuality { scale: config.render_scale, antialias }.normalized(),
            token,
        })
    }
}

fn read_token(token_file: Option<&Path>, config_dir: &Path) -> Result<String, String> {
    if let Ok(token) = std::env::var("FOLIA_MA_TOKEN") {
        let token = token.trim();
        if !token.is_empty() {
            return Ok(token.to_owned());
        }
    }
    let Some(path) = token_file else {
        return Err("no Music Assistant token: set FOLIA_MA_TOKEN or configure token_file".to_owned());
    };
    let path = if path.is_absolute() { path.to_owned() } else { config_dir.join(path) };
    inspect_secret_permissions(&path)?;
    let token = std::fs::read_to_string(&path)
        .map_err(|error| format!("cannot read token_file {}: {error}", path.display()))?
        .trim()
        .to_owned();
    if token.is_empty() {
        return Err(format!("token_file {} is empty", path.display()));
    }
    Ok(token)
}

#[cfg(unix)]
fn inspect_secret_permissions(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let mode = std::fs::metadata(path)
        .map_err(|error| format!("cannot inspect token_file {}: {error}", path.display()))?
        .permissions()
        .mode();
    if mode & 0o077 != 0 {
        return Err(format!("token_file {} must not be accessible by group or others (use chmod 600)", path.display()));
    }
    Ok(())
}

#[cfg(not(unix))]
fn inspect_secret_permissions(_path: &Path) -> Result<(), String> {
    Ok(())
}

pub fn default_config_path() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("FOLIA_CONFIG") {
        return Some(PathBuf::from(path));
    }
    #[cfg(windows)]
    {
        std::env::var_os("APPDATA").map(|base| PathBuf::from(base).join("folia").join("config.toml"))
    }
    #[cfg(not(windows))]
    {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
        Some(base.join("folia").join("config.toml"))
    }
}
