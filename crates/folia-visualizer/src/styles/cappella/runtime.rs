// Stateful Cappella runtime: deterministic message stream, viewport row selection,
// bubble/character metrics, mount/exit and spring animations, and iced canvas painting.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use folia_core::{AnimationIntensity, Line, Theme};
use iced::alignment::Vertical;
use iced::border::Radius;
use iced::font::{Family as IcedFamily, Weight};
use iced::widget::canvas::gradient;
use iced::widget::canvas::{Frame, Image, Path, Stroke, Text};
use iced::widget::image::Handle;
use iced::widget::text::{LineHeight, Shaping};
use iced::{Color, Font, Point, Rectangle, Size, Vector};

use crate::{Ease, Scene};

use super::Tuning;
use super::message::{
    AVATAR_NAMES, BubbleColors, ChatSide, EMO_NAMES, Message, MessageKind, Motion, TimedState, avatar_url_seed,
    bubble_colors, builtin_avatar_index, format_timestamp, intensity_config, resolved_avatar_cell_index, timed_state,
    visible_line_index_at_time,
};
use super::reveal::{
    BubbleSize, PreparedBubbleMetrics, bubble_target_character_count, build_prepared_metrics, character_count_at_time,
};
use super::text::TextEngine;

const EASE_IN: Ease = Ease::new(0.42, 0.0, 1.0, 1.0);
const BUBBLE_SIZE_DURATION: f64 = 0.2;
const TIMESTAMP_FADE_DURATION: f64 = 0.18;
const EMOJI_WIGGLE_DURATION: f64 = 1.9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AvatarSource {
    Cover,
    Builtin,
    Color,
}

#[derive(Clone, Copy, Debug)]
struct Spring {
    value: f64,
    velocity: f64,
    target: f64,
}

impl Spring {
    fn new(target: f64) -> Self {
        Self { value: target, velocity: 0.0, target }
    }

    fn snap(&mut self, target: f64) {
        self.target = target;
        self.value = target;
        self.velocity = 0.0;
    }

    fn step(&mut self, dt: f64, spring: super::message::AvatarSpring) {
        if dt <= 0.0 {
            return;
        }
        let steps = ((dt / 0.002).ceil() as usize).clamp(1, 160);
        let h = dt / steps as f64;
        for _ in 0..steps {
            let acceleration =
                (-spring.stiffness * (self.value - self.target) - spring.damping * self.velocity) / spring.mass;
            self.velocity += acceleration * h;
            self.value += self.velocity * h;
        }
        if (self.value - self.target).abs() < 1e-4 && self.velocity.abs() < 1e-3 {
            self.value = self.target;
            self.velocity = 0.0;
        }
    }
}

struct RowState {
    message: Message,
    mount_time: f64,
    animate_in: bool,
    initial: bool,
    exit_start: Option<f64>,
    exit_from: Option<(f64, f64, f64)>,
    last_y: f32,
    last_height: f32,
    initialized: bool,
    springs_initialized: bool,
    size_from: BubbleSize,
    size_to: BubbleSize,
    size_start: f64,
    size_duration: f64,
    size_display: BubbleSize,
    scale: Spring,
    opacity: Spring,
    margin: Spring,
    active_since: Option<f64>,
    timestamp_shown_at: Option<f64>,
}

impl RowState {
    fn new(message: Message, time: f64, initial: bool) -> Self {
        Self {
            message,
            mount_time: time,
            animate_in: !initial,
            initial,
            exit_start: None,
            exit_from: None,
            last_y: 0.0,
            last_height: 0.0,
            initialized: false,
            springs_initialized: false,
            size_from: BubbleSize { width: 0.0, height: 0.0 },
            size_to: BubbleSize { width: 0.0, height: 0.0 },
            size_start: time,
            size_duration: BUBBLE_SIZE_DURATION,
            size_display: BubbleSize { width: 0.0, height: 0.0 },
            scale: Spring::new(1.0),
            opacity: Spring::new(1.0),
            margin: Spring::new(0.0),
            active_since: None,
            timestamp_shown_at: None,
        }
    }
}

struct TimestampDraw {
    text: String,
    width: f64,
    opacity: f32,
    y_offset: f32,
}

struct RowDraw {
    side: ChatSide,
    avatar_index: usize,
    is_emo: bool,
    is_active: bool,
    colors: BubbleColors,
    font_size: f32,
    padding_x: f64,
    padding_y: f64,
    line_height_px: f64,
    max_text_width: f64,
    size: BubbleSize,
    content_left: f32,
    row_width: f32,
    inner_width: f32,
    row_top: f32,
    row_height: f32,
    inner_bottom: f32,
    row_translate_y: f32,
    row_scale: f32,
    row_alpha: f32,
    wrapper_scale: f32,
    wrapper_alpha: f32,
    avatar_enter_alpha: f32,
    emoji_enter_alpha: f32,
    emoji_enter_scale: f32,
    emoji_rotation_deg: f32,
    active_since: Option<f64>,
    timestamp: Option<TimestampDraw>,
    text: String,
    active_text: bool,
    reveal_times: Vec<f64>,
    fade_durations_ms: Vec<f64>,
    emoji: Option<&'static str>,
}

struct Ctx<'a, 'b> {
    scene: &'a Scene<'b>,
    height: f64,
    base_font: f64,
    max_text_width: f64,
    family: IcedFamily,
    motion: Motion,
    avatar_source: AvatarSource,
    seed: String,
    content_left: f64,
    content_width: f64,
    inner_ratio: f64,
    current_line_index: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct MetricsKey {
    index: i32,
    start: u64,
    end: u64,
    text_hash: u64,
    word_count: usize,
}

pub struct CappellaState {
    initialized: bool,
    last_time: Option<f64>,
    messages: Vec<Message>,
    source_key: u64,
    layout_key: u64,
    metrics_cache: HashMap<MetricsKey, PreparedBubbleMetrics>,
    rows: HashMap<String, RowState>,
    text: TextEngine,
    avatar_handles: HashMap<&'static str, Handle>,
    emoji_handles: HashMap<&'static str, Handle>,
    assets_loaded: bool,
    cover_handle: Option<Handle>,
    cover_cells: Vec<Option<Handle>>,
}

impl Default for CappellaState {
    fn default() -> Self {
        Self {
            initialized: false,
            last_time: None,
            messages: Vec::new(),
            source_key: 0,
            layout_key: 0,
            metrics_cache: HashMap::new(),
            rows: HashMap::new(),
            text: TextEngine::new(),
            avatar_handles: HashMap::new(),
            emoji_handles: HashMap::new(),
            assets_loaded: false,
            cover_handle: None,
            cover_cells: Vec::new(),
        }
    }
}

fn mix(mut hash: u64, value: u64) -> u64 {
    hash ^= value;
    hash = hash.wrapping_mul(0x100_0000_01b3);
    hash.rotate_left(11)
}

fn hash_str(input: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in input.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100_0000_01b3);
    }
    hash
}

fn lines_hash(lines: &[Line]) -> u64 {
    let mut hash = mix(0xcbf2_9ce4_8422_2325, lines.len() as u64);
    for line in lines {
        hash = mix(hash, hash_str(&line.text));
        hash = mix(hash, line.start.to_bits());
        hash = mix(hash, line.end.to_bits());
        hash = mix(hash, line.agent_id.as_deref().map_or(0, hash_str));
        hash = mix(hash, line.words.len() as u64);
        for word in &line.words {
            hash = mix(hash, hash_str(&word.text));
            hash = mix(hash, word.start.to_bits());
            hash = mix(hash, word.end.to_bits());
        }
    }
    hash
}

fn intensity_code(intensity: AnimationIntensity) -> u64 {
    match intensity {
        AnimationIntensity::Calm => 0,
        AnimationIntensity::Normal => 1,
        AnimationIntensity::Chaotic => 2,
    }
}

fn asset_candidates(subdir: &str, name: &str) -> Option<PathBuf> {
    let relative = format!("assets/cappella/{subdir}/{name}.png");
    let mut paths = vec![PathBuf::from(&relative)];
    if let Ok(exe) = std::env::current_exe()
        && let Some(directory) = exe.parent()
    {
        paths.push(directory.join(&relative));
        if let Some(parent) = directory.parent() {
            paths.push(parent.join(&relative));
        }
    }
    paths.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").join(&relative));
    paths.into_iter().find(|path| path.is_file())
}

fn decode_handle(handle: &Handle) -> Option<(u32, u32, Vec<u8>)> {
    match handle {
        Handle::Rgba { width, height, pixels, .. } => Some((*width, *height, pixels.as_ref().to_vec())),
        Handle::Bytes(_, bytes) => {
            let image = image::load_from_memory(bytes.as_ref()).ok()?.to_rgba8();
            Some((image.width(), image.height(), image.into_raw()))
        }
        Handle::Path(_, path) => {
            let image = image::open(path).ok()?.to_rgba8();
            Some((image.width(), image.height(), image.into_raw()))
        }
    }
}

fn crop_cells(width: u32, height: u32, pixels: &[u8]) -> Vec<Option<Handle>> {
    let mut cells = Vec::with_capacity(9);
    for row in 0..3u32 {
        let y0 = (height * row) / 3;
        let y1 = (height * (row + 1)) / 3;
        for column in 0..3u32 {
            let x0 = (width * column) / 3;
            let x1 = (width * (column + 1)) / 3;
            let cell_width = x1.saturating_sub(x0);
            let cell_height = y1.saturating_sub(y0);
            if cell_width == 0 || cell_height == 0 {
                cells.push(None);
                continue;
            }
            let mut cropped = vec![0u8; (cell_width * cell_height * 4) as usize];
            for row_y in 0..cell_height {
                let source = (((y0 + row_y) * width + x0) * 4) as usize;
                let target = (row_y * cell_width * 4) as usize;
                let source_end = source + (cell_width * 4) as usize;
                if let (Some(src), Some(dst)) =
                    (pixels.get(source..source_end), cropped.get_mut(target..target + (cell_width * 4) as usize))
                {
                    dst.copy_from_slice(src);
                }
            }
            mask_circle(&mut cropped, cell_width, cell_height);
            cells.push(Some(Handle::from_rgba(cell_width, cell_height, cropped)));
        }
    }
    cells
}

fn mask_circle(pixels: &mut [u8], width: u32, height: u32) {
    if width == 0 || height == 0 {
        return;
    }
    for y in 0..height {
        for x in 0..width {
            let mut inside = 0.0_f32;
            for sy in [0.25_f32, 0.75] {
                for sx in [0.25_f32, 0.75] {
                    let nx = (x as f32 + sx) / width as f32 * 2.0 - 1.0;
                    let ny = (y as f32 + sy) / height as f32 * 2.0 - 1.0;
                    if nx * nx + ny * ny <= 1.0 {
                        inside += 1.0;
                    }
                }
            }
            let coverage = inside / 4.0;
            let index = ((y * width + x) * 4 + 3) as usize;
            if let Some(alpha) = pixels.get_mut(index) {
                *alpha = (f32::from(*alpha) * coverage).round() as u8;
            }
        }
    }
}

impl CappellaState {
    fn ensure_assets(&mut self) {
        if self.assets_loaded {
            return;
        }
        self.assets_loaded = true;
        for name in AVATAR_NAMES {
            if let Some(path) = asset_candidates("avatar", name)
                && let Ok(image) = image::open(path)
            {
                let resized =
                    image::imageops::resize(&image.to_rgba8(), 128, 128, image::imageops::FilterType::Lanczos3);
                let mut pixels = resized.into_raw();
                mask_circle(&mut pixels, 128, 128);
                self.avatar_handles.insert(name, Handle::from_rgba(128, 128, pixels));
            }
        }
        for name in EMO_NAMES {
            if let Some(path) = asset_candidates("emo", name) {
                self.emoji_handles.insert(name, Handle::from_path(path));
            }
        }
    }

    fn ensure_cover(&mut self, avatar_source: AvatarSource, portrait: Option<&Handle>) {
        if avatar_source != AvatarSource::Cover {
            return;
        }
        let Some(portrait) = portrait else {
            self.cover_handle = None;
            self.cover_cells.clear();
            return;
        };
        if self.cover_handle.as_ref().is_some_and(|cached| cached.id() == portrait.id()) {
            return;
        }
        self.cover_cells.clear();
        self.cover_handle = Some(portrait.clone());
        if let Some((width, height, pixels)) = decode_handle(portrait) {
            self.cover_cells = crop_cells(width, height, &pixels);
        }
    }

    fn metrics_key(line: &Line, index: i32) -> MetricsKey {
        MetricsKey {
            index,
            start: line.start.to_bits(),
            end: line.end.to_bits(),
            text_hash: hash_str(&line.text),
            word_count: line.words.len(),
        }
    }

    fn ensure_metrics(
        &mut self,
        line: &Line,
        line_index: i32,
        font_size: f64,
        line_height_px: f64,
        max_text_width: f64,
        padding_x: f64,
        padding_y: f64,
        family: IcedFamily,
    ) {
        let key = Self::metrics_key(line, line_index);
        if self.metrics_cache.contains_key(&key) {
            return;
        }
        if self.metrics_cache.len() >= super::message::CAPPELLA_LAYOUT_CACHE_LIMIT {
            self.metrics_cache.clear();
        }
        let line = line.clone();
        let engine = &mut self.text;
        let metrics = build_prepared_metrics(&line, |text| {
            engine.measure_bubble(text, family, font_size, line_height_px, max_text_width, padding_x, padding_y)
        });
        self.metrics_cache.insert(key, metrics);
    }

    fn estimate_message_height(&mut self, message: &Message, timed: TimedState, ctx: &Ctx<'_, '_>) -> f64 {
        if let MessageKind::Emo { .. } = message.kind {
            let image_size = if timed.is_active { ctx.motion.emo_active_size } else { ctx.motion.emo_inactive_size };
            let overflow = if timed.is_active && ctx.motion.active_scale > 1.0 {
                (image_size * (ctx.motion.active_scale - 1.0)).ceil()
            } else {
                0.0
            };
            return image_size + overflow + 48.0 + 12.0;
        }
        let is_title = matches!(message.kind, MessageKind::Title { .. });
        let font_size = if is_title {
            ctx.base_font
        } else {
            ctx.base_font
                * if timed.is_active { ctx.motion.active_font_multiplier } else { ctx.motion.inactive_font_multiplier }
        };
        let padding_x = if timed.is_active { ctx.motion.active_padding_x } else { ctx.motion.inactive_padding_x };
        let padding_y = if timed.is_active { ctx.motion.active_padding_y } else { ctx.motion.inactive_padding_y };
        let line_height = font_size * 1.45;
        let text = match &message.kind {
            MessageKind::Title { text } => text.as_str(),
            MessageKind::Lyric { line, .. } | MessageKind::Emo { line, .. } => line.text.as_str(),
        };
        let measured = self.text.measure_bubble(
            text,
            ctx.family,
            font_size,
            line_height,
            ctx.max_text_width,
            padding_x,
            padding_y,
        );
        let min_height = if timed.is_active {
            ctx.motion.active_min_height.max(line_height + padding_y * 2.0)
        } else {
            ctx.motion.inactive_min_height.max(line_height + padding_y * 2.0)
        };
        let rendered = measured.height.max(min_height);
        let overflow = if timed.is_active && ctx.motion.active_scale > 1.0 {
            (rendered * (ctx.motion.active_scale - 1.0)).ceil()
        } else {
            0.0
        };
        rendered + overflow + 12.0
    }

    fn select_visible(
        &mut self,
        messages: &[Message],
        ctx: &Ctx<'_, '_>,
        visible_line_index: i32,
        time: f64,
    ) -> Vec<Message> {
        let visible: Vec<Message> = messages
            .iter()
            .filter(|message| match &message.kind {
                MessageKind::Title { .. } => true,
                MessageKind::Emo { activation_start, .. } => time >= *activation_start,
                MessageKind::Lyric { line_index, .. } => *line_index <= visible_line_index,
            })
            .cloned()
            .collect();
        let usable_height = (ctx.height - 240.0).max(200.0);
        let mut accumulated = 0.0;
        let mut result: Vec<Message> = Vec::new();
        for message in visible.into_iter().rev() {
            let timed = timed_state(&message, time, ctx.current_line_index);
            let estimate = self.estimate_message_height(&message, timed, ctx);
            if accumulated + estimate > usable_height && result.len() >= 2 {
                break;
            }
            accumulated += estimate;
            result.push(message);
            if result.len() >= super::message::MAX_VISIBLE_MESSAGES {
                break;
            }
        }
        result.reverse();
        result
    }

    fn compute_row(
        &mut self,
        message: &Message,
        row: &mut RowState,
        ctx: &Ctx<'_, '_>,
        time: f64,
        dt: f64,
        discontinuity: bool,
        flow_y: Option<f64>,
    ) -> (RowDraw, f64) {
        let timed = timed_state(message, time, ctx.current_line_index);
        let is_active = timed.is_active;
        let is_passed = timed.is_passed;
        let is_emo = matches!(message.kind, MessageKind::Emo { .. });
        let is_title = matches!(message.kind, MessageKind::Title { .. });
        let motion = ctx.motion;

        let font_size = if is_emo {
            ctx.base_font
        } else if is_active {
            ctx.base_font * motion.active_font_multiplier
        } else if is_title {
            ctx.base_font
        } else {
            ctx.base_font * motion.inactive_font_multiplier
        };
        let padding_x = if is_active { motion.active_padding_x } else { motion.inactive_padding_x };
        let padding_y = if is_active { motion.active_padding_y } else { motion.inactive_padding_y };
        let line_height_px = font_size * 1.45;

        let mut reveal_times = Vec::new();
        let mut fade_durations = Vec::new();
        let mut text_draw = String::new();
        let mut active_chars = false;
        let mut timestamp_threshold: Option<f64> = None;
        let mut final_height = motion.active_min_height;

        let target = if is_emo {
            let size = if is_active { motion.emo_active_size } else { motion.emo_inactive_size };
            final_height = size;
            BubbleSize { width: size, height: size }
        } else {
            match &message.kind {
                MessageKind::Title { text } => {
                    let size = self.text.measure_bubble(
                        text,
                        ctx.family,
                        font_size,
                        line_height_px,
                        ctx.max_text_width,
                        padding_x,
                        padding_y,
                    );
                    text_draw = text.clone();
                    size
                }
                MessageKind::Lyric { line, line_index } => {
                    if is_active {
                        self.ensure_metrics(
                            line,
                            *line_index,
                            font_size,
                            line_height_px,
                            ctx.max_text_width,
                            padding_x,
                            padding_y,
                            ctx.family,
                        );
                        let key = Self::metrics_key(line, *line_index);
                        let (target, visible_text, reveals, fades, final_h, timestamp_ready) = {
                            let metrics = self.metrics_cache.get(&key);
                            if let Some(metrics) = metrics {
                                let target_count =
                                    bubble_target_character_count(metrics, time).min(metrics.sizes.len() - 1);
                                let count =
                                    character_count_at_time(&metrics.reveal_times, time).min(metrics.characters.len());
                                (
                                    metrics
                                        .sizes
                                        .get(target_count)
                                        .copied()
                                        .unwrap_or(BubbleSize { width: 0.0, height: motion.active_min_height }),
                                    metrics.characters[..count].concat(),
                                    metrics.reveal_times[..count].to_vec(),
                                    metrics.fade_durations_ms[..count].to_vec(),
                                    metrics.sizes.last().map_or(motion.active_min_height, |size| size.height),
                                    metrics.timestamp_ready_time,
                                )
                            } else {
                                (
                                    BubbleSize { width: 0.0, height: motion.active_min_height },
                                    String::new(),
                                    Vec::new(),
                                    Vec::new(),
                                    motion.active_min_height,
                                    line.end,
                                )
                            }
                        };
                        text_draw = visible_text;
                        reveal_times = reveals;
                        fade_durations = fades;
                        active_chars = true;
                        final_height = final_h;
                        timestamp_threshold = Some(timestamp_ready);
                        target
                    } else {
                        let size = self.text.measure_bubble(
                            &line.text,
                            ctx.family,
                            font_size,
                            line_height_px,
                            ctx.max_text_width,
                            padding_x,
                            padding_y,
                        );
                        text_draw = line.text.clone();
                        timestamp_threshold = Some(line.end);
                        size
                    }
                }
                MessageKind::Emo { .. } => target_emoji_size(is_active, motion),
            }
        };

        let scale_overflow = if is_active && motion.active_scale > 1.0 {
            let base = if is_emo {
                target.height
            } else if active_chars {
                final_height
            } else {
                motion.active_min_height
            };
            (base.max(40.0) * (motion.active_scale - 1.0)).ceil()
        } else {
            0.0
        };

        let duration = if is_emo { motion.emo_size_transition_duration } else { BUBBLE_SIZE_DURATION };
        if !row.initialized {
            row.size_from = target;
            row.size_to = target;
            row.size_display = target;
            row.size_start = time;
            row.size_duration = duration;
            row.initialized = true;
        } else if row.size_to != target {
            let current = tween_size(row.size_from, row.size_to, row.size_start, time, row.size_duration);
            row.size_from = current;
            row.size_to = target;
            row.size_start = time;
            row.size_duration = duration;
        }
        if discontinuity {
            row.size_from = row.size_to;
            row.size_start = time;
        }
        row.size_display = tween_size(row.size_from, row.size_to, row.size_start, time, row.size_duration);

        let scale_target = if is_active {
            motion.active_scale
        } else if is_passed {
            motion.passed_scale
        } else {
            1.0
        };
        let opacity_target = if is_passed { motion.passed_opacity } else { 1.0 };
        if !row.springs_initialized {
            row.scale = Spring::new(scale_target);
            row.opacity = Spring::new(opacity_target);
            row.margin = Spring::new(scale_overflow);
            row.springs_initialized = true;
        } else {
            row.scale.target = scale_target;
            row.opacity.target = opacity_target;
            row.margin.target = scale_overflow;
            if discontinuity {
                row.scale.snap(scale_target);
                row.opacity.snap(opacity_target);
                row.margin.snap(scale_overflow);
            } else {
                row.scale.step(dt, motion.avatar_spring);
                row.opacity.step(dt, motion.avatar_spring);
                row.margin.step(dt, motion.avatar_spring);
            }
        }

        if is_active {
            if row.active_since.is_none() {
                row.active_since = Some(time);
            }
        } else {
            row.active_since = None;
        }

        let timestamp_visible = if let MessageKind::Emo { activation_end, .. } = &message.kind {
            time >= *activation_end || is_passed
        } else if let Some(threshold) = timestamp_threshold {
            is_passed || time >= threshold
        } else {
            false
        };
        if timestamp_visible {
            if row.timestamp_shown_at.is_none() {
                row.timestamp_shown_at = Some(if row.initial { time - TIMESTAMP_FADE_DURATION } else { time });
            }
        } else {
            row.timestamp_shown_at = None;
        }
        let timestamp = row.timestamp_shown_at.map(|shown| {
            let progress = Ease::OUT.at(((time - shown) / TIMESTAMP_FADE_DURATION).clamp(0.0, 1.0));
            let text = {
                let line = message.line();
                line.map_or_else(|| "0:00".to_owned(), |line| format_timestamp(line.end))
            };
            let width = f64::from(self.text.layout(&text, 11.0, 16.5, 1000.0, ctx.family).max_width);
            TimestampDraw { text, width, opacity: (0.62 * progress) as f32, y_offset: (4.0 * (1.0 - progress)) as f32 }
        });

        let padding_top = if is_emo { 48.0 } else { 0.0 };
        let inner_height = row.size_display.height.max(40.0);
        let row_height = padding_top + row.margin.value + inner_height;
        let row_top = flow_y.unwrap_or(row.last_y as f64);
        let inner_bottom = row_top + padding_top + row.margin.value + inner_height;
        let (enter_y, enter_scale, enter_alpha) = enter_state(row, time, &motion);
        let (exit_y, exit_scale, exit_alpha) = exit_state(row, time, &motion);
        let avatar_enter_alpha = if row.animate_in {
            let progress = Ease::OUT.at(((time - row.mount_time) / 0.2).clamp(0.0, 1.0));
            progress as f32
        } else {
            1.0
        };
        let (emoji_enter_alpha, emoji_enter_scale, emoji_rotation_deg) = if is_emo && row.animate_in {
            let progress =
                Ease::OUT.at(((time - row.mount_time) / motion.row_enter_duration.max(1e-6)).clamp(0.0, 1.0));
            let age = (time - row.mount_time).max(0.0);
            let rotation = -(1.6 * (std::f64::consts::TAU * age / EMOJI_WIGGLE_DURATION).cos());
            (
                progress as f32,
                (motion.emo_enter_scale + (1.0 - motion.emo_enter_scale) * progress) as f32,
                rotation as f32,
            )
        } else if is_emo {
            let age = (time - row.mount_time).max(0.0);
            (1.0, 1.0, -(1.6 * (std::f64::consts::TAU * age / EMOJI_WIGGLE_DURATION).cos()) as f32)
        } else {
            (1.0, 1.0, 0.0)
        };

        let emoji = match &message.kind {
            MessageKind::Emo { emoji, .. } => Some(*emoji),
            _ => None,
        };
        let draw = RowDraw {
            side: message.side,
            avatar_index: message.avatar_index,
            is_emo,
            is_active,
            colors: bubble_colors(message, ctx.scene.theme),
            font_size: font_size as f32,
            padding_x,
            padding_y,
            line_height_px,
            max_text_width: ctx.max_text_width,
            size: row.size_display,
            content_left: ctx.content_left as f32,
            row_width: ctx.content_width as f32,
            inner_width: (ctx.content_width * ctx.inner_ratio) as f32,
            row_top: row_top as f32,
            row_height: row_height as f32,
            inner_bottom: inner_bottom as f32,
            row_translate_y: (enter_y + exit_y) as f32,
            row_scale: (enter_scale * exit_scale) as f32,
            row_alpha: (enter_alpha * exit_alpha) as f32,
            wrapper_scale: row.scale.value as f32,
            wrapper_alpha: row.opacity.value as f32,
            avatar_enter_alpha,
            emoji_enter_alpha,
            emoji_enter_scale,
            emoji_rotation_deg,
            active_since: row.active_since,
            timestamp,
            text: text_draw,
            active_text: active_chars,
            reveal_times,
            fade_durations_ms: fade_durations,
            emoji,
        };
        row.last_y = row_top as f32;
        row.last_height = row_height as f32;
        (draw, row_height)
    }

    pub fn render(&mut self, scene: &Scene<'_>, frame: &mut Frame, size: Size) {
        let tuning = Tuning::read(&scene.tuning);
        let config = intensity_config(scene.theme.intensity);
        let title_text = {
            let trimmed = scene.title.trim();
            if trimmed.is_empty() { super::message::NO_TRACK_TEXT.to_owned() } else { trimmed.to_owned() }
        };
        let width = f64::from(size.width.max(1.0));
        let height = f64::from(size.height.max(1.0));
        let small = width < 640.0;
        let large = width >= 1024.0;
        let pad_x = if large {
            56.0
        } else if !small {
            32.0
        } else {
            16.0
        };
        let pad_top = if large {
            80.0
        } else if !small {
            64.0
        } else {
            48.0
        };
        let max_panel_width = (width - 32.0).clamp(1.0, 896.0);
        let ratio = if !small { 0.68 } else { 0.78 };
        let max_text_width = (max_panel_width * ratio - 56.0).floor().max(96.0);
        let base_font = (18.0 * f64::from(scene.font_scale)).clamp(15.0, 26.0);
        let content_width = (width - pad_x * 2.0).clamp(1.0, 896.0);
        let content_left = (width - content_width) / 2.0;
        let font = scene.typography.font(Font { weight: Weight::Normal, ..Font::DEFAULT });
        let family = font.family;
        let seed = avatar_url_seed(scene.seed, &title_text).to_owned();
        let avatar_source = match tuning.avatar_source {
            "builtin" => AvatarSource::Builtin,
            "color" => AvatarSource::Color,
            _ => AvatarSource::Cover,
        };
        let motion = config.motion;

        self.ensure_assets();

        let source_key = {
            let mut key = lines_hash(&scene.lyrics.lines);
            key = mix(key, hash_str(&title_text));
            key = mix(key, intensity_code(scene.theme.intensity));
            key = mix(key, u64::from(tuning.show_emo_messages));
            key = mix(key, u64::from(scene.preview));
            key
        };
        if source_key != self.source_key {
            self.source_key = source_key;
            self.messages = super::message::build_messages(
                &scene.lyrics.lines,
                &title_text,
                &config,
                tuning.show_emo_messages,
                scene.preview,
            );
            self.metrics_cache.clear();
        }

        let layout_key = {
            let mut key = scene.layout_key();
            key = mix(key, width.to_bits());
            key = mix(key, max_text_width.to_bits());
            key = mix(key, base_font.to_bits());
            key = mix(key, hash_str(&format!("{family:?}")));
            key = mix(key, intensity_code(scene.theme.intensity));
            key
        };
        if layout_key != self.layout_key {
            self.layout_key = layout_key;
            self.metrics_cache.clear();
            self.text.clear_cache();
        }

        let time = scene.time;
        let initial = !self.initialized;
        let dt = self.last_time.map_or(0.0, |last| time - last);
        let discontinuity = self.last_time.is_some_and(|_last| dt < -0.001 || dt > 0.5);
        let step_dt = if initial || discontinuity { 0.0 } else { dt.max(0.0) };
        self.last_time = Some(time);
        if discontinuity {
            self.rows.retain(|_, row| row.exit_start.is_none());
            for row in self.rows.values_mut() {
                row.animate_in = false;
            }
        }

        let current_line_index = scene.lyrics.line_at(time).map_or(-1, |index| index as i32);
        let visible_line_index = visible_line_index_at_time(&scene.lyrics.lines, time);
        let ctx = Ctx {
            scene,
            height,
            base_font,
            max_text_width,
            family,
            motion,
            avatar_source,
            seed,
            content_left,
            content_width,
            inner_ratio: ratio,
            current_line_index,
        };
        let current_messages = std::mem::take(&mut self.messages);
        let visible_messages = self.select_visible(&current_messages, &ctx, visible_line_index, time);
        let visible_ids: HashSet<String> = visible_messages.iter().map(|message| message.id.clone()).collect();

        for row in self.rows.values_mut() {
            if let Some(message) = current_messages.iter().find(|message| message.id == row.message.id) {
                row.message = message.clone();
            }
        }
        for row in self.rows.values_mut() {
            if !visible_ids.contains(&row.message.id) && row.exit_start.is_none() {
                let (y, scale, opacity) = enter_state(row, time, &motion);
                row.exit_start = Some(time);
                row.exit_from = Some((y, scale, opacity));
            } else if visible_ids.contains(&row.message.id) {
                row.exit_start = None;
                row.exit_from = None;
            }
        }
        for message in &visible_messages {
            if !self.rows.contains_key(&message.id) {
                let row = RowState::new(message.clone(), time, initial);
                self.rows.insert(message.id.clone(), row);
            }
        }

        self.ensure_cover(avatar_source, scene.portrait.as_ref());
        let mut draws: Vec<RowDraw> = Vec::new();
        let mut flow_y = pad_top;
        let mut new_rows: HashMap<String, RowState> = HashMap::with_capacity(self.rows.len());
        for message in &visible_messages {
            let Some(mut row) = self.rows.remove(&message.id) else { continue };
            let (draw, row_height) =
                self.compute_row(message, &mut row, &ctx, time, step_dt, discontinuity, Some(flow_y));
            flow_y += row_height + 12.0;
            draws.push(draw);
            new_rows.insert(message.id.clone(), row);
        }
        let remaining = std::mem::take(&mut self.rows);
        for (id, mut row) in remaining {
            let Some(exit_start) = row.exit_start else {
                new_rows.insert(id, row);
                continue;
            };
            if time - exit_start >= motion.row_exit_duration {
                continue;
            }
            let message = row.message.clone();
            let last_y = row.last_y;
            let (draw, _) = self.compute_row(&message, &mut row, &ctx, time, step_dt, false, Some(last_y as f64));
            draws.push(draw);
            new_rows.insert(id, row);
        }
        self.rows = new_rows;
        self.messages = current_messages;
        self.initialized = true;

        for draw in &draws {
            self.draw_row(draw, &ctx, frame, time);
        }
    }

    fn avatar_handle(&self, draw: &RowDraw, ctx: &Ctx<'_, '_>) -> Option<Handle> {
        if draw.side == ChatSide::Right {
            // Right-side rows always use the right avatar for builtin/cover.
        }
        if ctx.avatar_source == AvatarSource::Color {
            return None;
        }
        if ctx.avatar_source == AvatarSource::Cover && ctx.scene.portrait.is_some() && !self.cover_cells.is_empty() {
            let index = resolved_avatar_cell_index(draw.avatar_index, draw.side);
            if let Some(Some(handle)) = self.cover_cells.get(index) {
                return Some(handle.clone());
            }
        }
        let index = builtin_avatar_index(draw.avatar_index, draw.side, &ctx.seed)?;
        let name = AVATAR_NAMES.get(index)?;
        self.avatar_handles.get(name).cloned()
    }

    fn draw_row(&mut self, draw: &RowDraw, ctx: &Ctx<'_, '_>, frame: &mut Frame, time: f64) {
        let content_left = draw.content_left;
        let row_width = draw.row_width;
        let inner_width = draw.inner_width;
        let inner_left = match draw.side {
            ChatSide::Left => content_left,
            ChatSide::Right => content_left + row_width - inner_width,
        };
        let avatar_x = match draw.side {
            ChatSide::Left => inner_left,
            ChatSide::Right => inner_left + inner_width - 40.0,
        };
        let base_alpha = draw.row_alpha * draw.wrapper_alpha;
        let theme = ctx.scene.theme;
        let family = ctx.family;
        let avatar_handle = self.avatar_handle(draw, ctx);

        let center = Point::new(content_left + row_width / 2.0, draw.row_top + draw.row_height / 2.0);
        let inner_bottom = draw.inner_bottom;
        let inner_origin = Point::new(
            match draw.side {
                ChatSide::Left => inner_left,
                ChatSide::Right => inner_left + inner_width,
            },
            inner_bottom,
        );
        // iced canvas text ignores the frame transform/clip stack, so all layers are
        // placed through this explicit uniform transform instead.
        let transform = row_transform(draw, center, inner_origin);
        let scale = transform.scale;
        let alpha = base_alpha.clamp(0.0, 1.0);
        // Avatar (the avatar itself fades in over 0.2s separately).
        let avatar_rect =
            transform.rect(Rectangle::new(Point::new(avatar_x, inner_bottom - 40.0), Size::new(40.0, 40.0)));
        self.paint_avatar(frame, avatar_rect, avatar_handle.as_ref(), theme, alpha * draw.avatar_enter_alpha, scale);

        let x = match draw.side {
            ChatSide::Left => inner_left + 52.0,
            ChatSide::Right => inner_left + inner_width - 40.0 - 12.0 - draw.size.width as f32,
        };
        let content_rect = Rectangle::new(
            Point::new(x, inner_bottom - draw.size.height as f32),
            Size::new(draw.size.width as f32, draw.size.height as f32),
        );
        if draw.is_emo {
            self.paint_emoji(frame, draw, transform.rect(content_rect), alpha, scale);
        } else {
            self.paint_bubble(frame, draw, transform.rect(content_rect), alpha, ctx, time, scale);
            self.paint_bubble_text(frame, draw, content_rect, transform, alpha, family);
        }

        if let Some(timestamp) = &draw.timestamp {
            let (anchor_x, anchor_bottom) = if draw.is_emo {
                let right = x + draw.size.width as f32;
                if draw.side == ChatSide::Right {
                    (x - 8.0, inner_bottom + 2.0)
                } else {
                    (right + 8.0, inner_bottom + 2.0)
                }
            } else {
                let right = x + draw.size.width as f32;
                if draw.side == ChatSide::Right {
                    (x - 8.0, inner_bottom - 4.0)
                } else {
                    (right + 8.0, inner_bottom - 4.0)
                }
            };
            let text_width = timestamp.width as f32;
            let text_x = if draw.side == ChatSide::Right { anchor_x - text_width } else { anchor_x };
            let text_y = anchor_bottom - 16.5 + timestamp.y_offset;
            let position = transform.point(Point::new(text_x, text_y));
            let color = with_alpha(opaque_color(theme.secondary), alpha * timestamp.opacity);
            let font = ctx.scene.typography.font(Font { weight: Weight::Medium, ..Font::DEFAULT });
            frame.fill_text(Text {
                content: timestamp.text.clone(),
                position,
                max_width: 10000.0,
                color,
                size: (11.0 * scale).into(),
                line_height: LineHeight::Absolute((16.5 * scale).into()),
                font,
                align_x: iced::widget::text::Alignment::Left,
                align_y: Vertical::Top,
                shaping: Shaping::Advanced,
            });
        }
    }

    fn paint_avatar(
        &self,
        frame: &mut Frame,
        rect: Rectangle,
        handle: Option<&Handle>,
        theme: &Theme,
        alpha: f32,
        scale: f32,
    ) {
        if alpha <= 0.001 {
            return;
        }
        let center = Point::new(rect.x + rect.width / 2.0, rect.y + rect.height / 2.0);
        // Tailwind shadow-lg approximation.
        let shadow = Path::circle(Point::new(center.x, center.y + 7.0 * scale), rect.width / 2.0 + 2.0 * scale);
        frame.fill(&shadow, Color::from_rgba8(0, 0, 0, (0.16 * alpha).clamp(0.0, 1.0)));
        if let Some(handle) = handle {
            let mut image = Image::new(handle.clone());
            image.opacity = alpha;
            frame.draw_image(rect, image);
        } else {
            let center = Point::new(rect.x + rect.width / 2.0, rect.y + rect.height / 2.0);
            let circle = Path::circle(center, rect.width / 2.0);
            let primary = with_alpha(opaque_color(theme.primary), alpha);
            let accent = with_alpha(opaque_color(theme.accent), alpha);
            let gradient = gradient::Linear::new(
                Point::new(rect.x, rect.y),
                Point::new(rect.x + rect.width, rect.y + rect.height),
            )
            .add_stop(0.0, primary)
            .add_stop(1.0, accent);
            frame.fill(&circle, gradient);
        }
        let ring = Path::circle(center, rect.width / 2.0 - 0.5 * scale);
        frame.stroke(
            &ring,
            Stroke::default().with_width(scale).with_color(Color::from_rgba8(
                255,
                255,
                255,
                (0.24 * alpha).clamp(0.0, 1.0),
            )),
        );
    }

    fn paint_emoji(&self, frame: &mut Frame, draw: &RowDraw, rect: Rectangle, alpha: f32, scale: f32) {
        let Some(emoji) = draw.emoji else { return };
        let Some(handle) = self.emoji_handles.get(emoji) else { return };
        let center = Point::new(rect.x + rect.width / 2.0, rect.y + rect.height / 2.0);
        frame.with_save(|frame| {
            frame.translate(Vector::new(center.x, center.y));
            frame.rotate((draw.emoji_rotation_deg).to_radians());
            frame.scale(draw.emoji_enter_scale);
            frame.translate(Vector::new(-center.x, -center.y));
            let mut image = Image::new(handle.clone());
            image.border_radius = Radius::from(16.0 * scale);
            image.opacity = (alpha * draw.emoji_enter_alpha).clamp(0.0, 1.0);
            frame.draw_image(rect, image);
        });
    }

    fn paint_bubble(
        &self,
        frame: &mut Frame,
        draw: &RowDraw,
        rect: Rectangle,
        alpha: f32,
        ctx: &Ctx<'_, '_>,
        time: f64,
        scale: f32,
    ) {
        let right = draw.side == ChatSide::Right;
        let radius = Radius {
            top_left: 24.0 * scale,
            top_right: 24.0 * scale,
            bottom_right: (if right { 6.0 } else { 24.0 }) * scale,
            bottom_left: (if right { 24.0 } else { 6.0 }) * scale,
        };
        let path = Path::rounded_rectangle(rect.position(), rect.size(), radius);
        let theme = ctx.scene.theme;
        let motion = ctx.motion;
        // Shadow: Tailwind shadow-lg, or the active colored 0 18px 48px shadow.
        if draw.is_active {
            let shadow_color = mix_rgba_color(theme.background, theme.accent, 0.2, motion.active_shadow_alpha as f32);
            let spread = 22.0_f32 * scale;
            for layer in (0..8).rev() {
                let expand = spread * (layer + 1) as f32 / 8.0;
                let soft = Rectangle::new(
                    Point::new(rect.x - expand, rect.y + 14.0 * scale - expand * 0.25),
                    Size::new(rect.width + expand * 2.0, rect.height + expand * 2.0),
                );
                frame.fill(
                    &Path::rounded_rectangle(
                        soft.position(),
                        soft.size(),
                        Radius {
                            top_left: radius.top_left + expand,
                            top_right: radius.top_right + expand,
                            bottom_right: radius.bottom_right + expand,
                            bottom_left: radius.bottom_left + expand,
                        },
                    ),
                    with_alpha(shadow_color, alpha * 0.055),
                );
            }
        } else {
            let spread = 8.0_f32 * scale;
            for layer in (0..4).rev() {
                let expand = spread * (layer + 1) as f32 / 4.0;
                let shadow = Rectangle::new(
                    Point::new(rect.x - expand, rect.y + 7.0 * scale - expand * 0.25),
                    Size::new(rect.width + expand * 2.0, rect.height + expand * 2.0),
                );
                frame.fill(
                    &Path::rounded_rectangle(
                        shadow.position(),
                        shadow.size(),
                        Radius {
                            top_left: radius.top_left + expand,
                            top_right: radius.top_right + expand,
                            bottom_right: radius.bottom_right + expand,
                            bottom_left: radius.bottom_left + expand,
                        },
                    ),
                    Color::from_rgba8(0, 0, 0, (0.035 * alpha).clamp(0.0, 1.0)),
                );
            }
        }
        frame.fill(&path, with_alpha(draw.colors.background, alpha));
        // Active white glow band: linear-gradient(105deg) on a 200% wide strip
        // translating from 0 to -50% over glowDuration.
        if draw.is_active
            && let Some(active_since) = draw.active_since
        {
            let phase = (((time - active_since).max(0.0) / motion.glow_duration) % 1.0) as f32;
            let glow_alpha = if right { motion.glow_right_alpha } else { motion.glow_left_alpha } as f32;
            let strong =
                Color::from_rgba8(255, 255, 255, (motion.glow_opacity as f32 * glow_alpha * alpha).clamp(0.0, 1.0));
            let clear = Color::from_rgba8(255, 255, 255, 0.0);
            let w = rect.width;
            let h = rect.height;
            let direction = Vector::new(0.966_f32, 0.259_f32);
            let length = w * 2.0 * direction.x.abs() + h * direction.y.abs();
            let background_center = Point::new(rect.x + (1.0 - phase) * w, rect.y + h / 2.0);
            let start = Point::new(
                background_center.x - direction.x * length / 2.0,
                background_center.y - direction.y * length / 2.0,
            );
            let end = Point::new(
                background_center.x + direction.x * length / 2.0,
                background_center.y + direction.y * length / 2.0,
            );
            let gradient = gradient::Linear::new(start, end)
                .add_stop(0.0, clear)
                .add_stop(0.23, strong)
                .add_stop(0.34, clear)
                .add_stop(0.5, clear)
                .add_stop(0.73, strong)
                .add_stop(0.84, clear)
                .add_stop(1.0, clear);
            let inset_amount = scale;
            let inset = Rectangle::new(
                Point::new(rect.x + inset_amount, rect.y + inset_amount),
                Size::new((w - inset_amount * 2.0).max(0.0), (h - inset_amount * 2.0).max(0.0)),
            );
            frame.fill(
                &Path::rounded_rectangle(
                    inset.position(),
                    inset.size(),
                    Radius {
                        top_left: (radius.top_left - inset_amount).max(0.0),
                        top_right: (radius.top_right - inset_amount).max(0.0),
                        bottom_right: (radius.bottom_right - inset_amount).max(0.0),
                        bottom_left: (radius.bottom_left - inset_amount).max(0.0),
                    },
                ),
                gradient,
            );
        }
        frame.stroke(&path, Stroke::default().with_width(scale).with_color(with_alpha(draw.colors.border, alpha)));
    }

    fn paint_bubble_text(
        &mut self,
        frame: &mut Frame,
        draw: &RowDraw,
        rect: Rectangle,
        transform: Transform,
        alpha: f32,
        family: IcedFamily,
    ) {
        if draw.text.is_empty() {
            return;
        }
        let layout =
            self.text.layout(&draw.text, f64::from(draw.font_size), draw.line_height_px, draw.max_text_width, family);
        let text_x = rect.x + 1.0 + draw.padding_x as f32;
        let text_top = rect.y + 1.0 + draw.padding_y as f32;
        let line_height = draw.line_height_px as f32;
        let font_size = draw.font_size * transform.scale;
        let line_height_scaled = line_height * transform.scale;
        let color = draw.colors.text;
        let font = Font { family, weight: Weight::Normal, ..Font::DEFAULT };
        let now = self.last_time.unwrap_or(0.0);
        let mut index = 0usize;
        let count =
            if draw.active_text { draw.reveal_times.len().min(layout.positions.len()) } else { layout.positions.len() };
        let opacity_at = |index: usize| -> f32 {
            if !draw.active_text {
                return 1.0;
            }
            let reveal = draw.reveal_times.get(index).copied().unwrap_or(f64::INFINITY);
            let fade_ms = draw.fade_durations_ms.get(index).copied().unwrap_or(super::message::DEFAULT_CHAR_FADE_MS);
            let progress = ((now - reveal) / (fade_ms / 1000.0).max(1e-6)).clamp(0.0, 1.0);
            Ease::OUT.at(progress) as f32
        };
        while index < count {
            let Some(position) = layout.positions.get(index).copied().flatten() else {
                index += 1;
                continue;
            };
            let opacity = opacity_at(index);
            if opacity >= 0.999 {
                let line = position.line;
                let start_index = index;
                let mut end_index = index;
                while end_index + 1 < count {
                    let Some(next) = layout.positions.get(end_index + 1).copied().flatten() else { break };
                    if next.line != line || opacity_at(end_index + 1) < 0.999 {
                        break;
                    }
                    end_index += 1;
                }
                let (start_byte, _) = layout.grapheme_ranges[start_index];
                let (_, end_byte) = layout.grapheme_ranges[end_index];
                if let Some(chunk) = draw.text.get(start_byte..end_byte) {
                    frame.fill_text(Text {
                        content: chunk.to_owned(),
                        position: transform
                            .point(Point::new(text_x + position.x, text_top + line as f32 * line_height)),
                        max_width: 10000.0,
                        color: with_alpha(color, alpha),
                        size: font_size.into(),
                        line_height: LineHeight::Absolute(line_height_scaled.into()),
                        font,
                        align_x: iced::widget::text::Alignment::Left,
                        align_y: Vertical::Top,
                        shaping: Shaping::Advanced,
                    });
                }
                index = end_index + 1;
            } else {
                let (start_byte, end_byte) = layout.grapheme_ranges[index];
                if let Some(character) = draw.text.get(start_byte..end_byte)
                    && !character.trim().is_empty()
                {
                    frame.fill_text(Text {
                        content: character.to_owned(),
                        position: transform
                            .point(Point::new(text_x + position.x, text_top + position.line as f32 * line_height)),
                        max_width: 10000.0,
                        color: with_alpha(color, alpha * opacity),
                        size: font_size.into(),
                        line_height: LineHeight::Absolute(line_height_scaled.into()),
                        font,
                        align_x: iced::widget::text::Alignment::Left,
                        align_y: Vertical::Top,
                        shaping: Shaping::Advanced,
                    });
                }
                index += 1;
            }
        }
    }
}

fn target_emoji_size(is_active: bool, motion: Motion) -> BubbleSize {
    let size = if is_active { motion.emo_active_size } else { motion.emo_inactive_size };
    BubbleSize { width: size, height: size }
}

fn tween_size(from: BubbleSize, to: BubbleSize, start: f64, now: f64, duration: f64) -> BubbleSize {
    if duration <= 0.0 {
        return to;
    }
    let elapsed = (now - start).max(0.0);
    if elapsed >= duration {
        return to;
    }
    let progress = Ease::OUT.at(elapsed / duration);
    BubbleSize {
        width: from.width + (to.width - from.width) * progress,
        height: from.height + (to.height - from.height) * progress,
    }
}

fn enter_state(row: &RowState, time: f64, motion: &Motion) -> (f64, f64, f64) {
    if !row.animate_in {
        return (0.0, 1.0, 1.0);
    }
    let progress = Ease::OUT.at(((time - row.mount_time) / motion.row_enter_duration.max(1e-6)).clamp(0.0, 1.0));
    (
        motion.row_enter_y * (1.0 - progress),
        motion.row_enter_scale + (1.0 - motion.row_enter_scale) * progress,
        progress,
    )
}

fn exit_state(row: &RowState, time: f64, motion: &Motion) -> (f64, f64, f64) {
    match (row.exit_start, row.exit_from) {
        (Some(start), Some((from_y, from_scale, from_alpha))) => {
            let progress = EASE_IN.at(((time - start) / motion.row_exit_duration.max(1e-6)).clamp(0.0, 1.0));
            (
                from_y + (motion.row_exit_y - from_y) * progress,
                from_scale + (motion.row_exit_scale - from_scale) * progress,
                from_alpha * (1.0 - progress),
            )
        }
        _ => (0.0, 1.0, 1.0),
    }
}

#[derive(Clone, Copy)]
struct Transform {
    scale: f32,
    tx: f32,
    ty: f32,
}

impl Transform {
    fn point(self, point: Point) -> Point {
        Point::new(point.x * self.scale + self.tx, point.y * self.scale + self.ty)
    }

    fn rect(self, rect: Rectangle) -> Rectangle {
        Rectangle::new(self.point(rect.position()), Size::new(rect.width * self.scale, rect.height * self.scale))
    }
}

fn row_transform(draw: &RowDraw, center: Point, origin: Point) -> Transform {
    let r = draw.row_scale;
    let w = draw.wrapper_scale;
    Transform {
        scale: r * w,
        tx: center.x * (1.0 - r) * w + origin.x * (1.0 - w),
        ty: center.y * (1.0 - r) * w + origin.y * (1.0 - w) + draw.row_translate_y * w,
    }
}

fn opaque_color(rgb: folia_core::Rgb) -> Color {
    Color::from_rgba8(rgb.r, rgb.g, rgb.b, 1.0)
}

fn with_alpha(color: Color, alpha: f32) -> Color {
    Color { a: (color.a * alpha).clamp(0.0, 1.0), ..color }
}

fn mix_rgba_color(from: folia_core::Rgb, to: folia_core::Rgb, amount: f32, alpha: f32) -> Color {
    let amount = amount.clamp(0.0, 1.0);
    let mix = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * amount).round().clamp(0.0, 255.0) as u8;
    Color::from_rgba8(mix(from.r, to.r), mix(from.g, to.g), mix(from.b, to.b), alpha.clamp(0.0, 1.0))
}
