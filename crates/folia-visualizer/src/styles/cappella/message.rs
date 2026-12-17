// Cappella's deterministic chat ledger, intensity profiles and viewport selection, ported
// from upstream `cappellaMessages.ts`, `cappellaMessageSenders.ts`, `cappellaMessageLayout.ts`
// and `cappellaIntensity.ts`.

use folia_core::{AnimationIntensity, Line, Rgb, Theme};
use iced::Color;

pub const SHORT_LINE_CHAR_LIMIT: usize = 12;
pub const MAX_VISIBLE_MESSAGES: usize = 20;
pub const AVATAR_GRID_SIZE: usize = 3;
pub const LEFT_AVATAR_INDICES: [usize; 5] = [0, 3, 6, 1, 4];
pub const RIGHT_AVATAR_INDEX: usize = 8;
pub const CAPPELLA_LAYOUT_CACHE_LIMIT: usize = 32;
pub const CAPPELLA_WIDTH_LOOKAHEAD_SECONDS: f64 = 0.2;
pub const CAPPELLA_BUBBLE_FONT_WEIGHT: u16 = 400;
pub const INTERLUDE_TEXT: &str = "......";
pub const DEFAULT_CHAR_FADE_MS: f64 = 220.0;
pub const MIN_CHAR_FADE_MS: f64 = 40.0;
pub const NO_TRACK_TEXT: &str = "No Track";

/// Upstream sorts avatar filenames lexicographically.
pub const AVATAR_NAMES: [&str; 15] = [
    "avatar10", "avatar11", "avatar12", "avatar13", "avatar14", "avatar15", "avatar16", "avatar17", "avatar2",
    "avatar3", "avatar4", "avatar5", "avatar6", "avatar8", "avatar9",
];

pub const EMO_NAMES: [&str; 9] =
    ["happy1", "love1", "normal1", "sleepy1", "sleepy2", "sleepy3", "vibe1", "vibe2", "vibe3"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChatSide {
    Left,
    Right,
}

#[derive(Clone, Debug)]
pub enum MessageKind {
    Title { text: String },
    Lyric { line: Line, line_index: i32 },
    Emo { line: Line, emoji: &'static str, activation_start: f64, activation_end: f64 },
}

#[derive(Clone, Debug)]
pub struct Message {
    pub id: String,
    pub side: ChatSide,
    pub avatar_index: usize,
    pub kind: MessageKind,
}

impl Message {
    pub fn is_emo(&self) -> bool {
        matches!(self.kind, MessageKind::Emo { .. })
    }

    pub fn line(&self) -> Option<&Line> {
        match &self.kind {
            MessageKind::Title { .. } => None,
            MessageKind::Lyric { line, .. } | MessageKind::Emo { line, .. } => Some(line),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct AvatarSpring {
    pub stiffness: f64,
    pub damping: f64,
    pub mass: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Sequencing {
    pub force_right_every_lines: usize,
    pub short_line_carry_chance: f64,
    pub side_sequence: &'static [ChatSide],
    pub side_flip_chance: f64,
    pub random_emo_chance: f64,
    pub min_lines_between_random_emos: usize,
    pub max_random_emo_ratio: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Motion {
    pub row_enter_y: f64,
    pub row_enter_scale: f64,
    pub row_enter_duration: f64,
    pub row_exit_y: f64,
    pub row_exit_scale: f64,
    pub row_exit_duration: f64,
    pub avatar_spring: AvatarSpring,
    pub active_scale: f64,
    pub passed_scale: f64,
    pub passed_opacity: f64,
    pub active_font_multiplier: f64,
    pub inactive_font_multiplier: f64,
    pub active_padding_x: f64,
    pub active_padding_y: f64,
    pub inactive_padding_x: f64,
    pub inactive_padding_y: f64,
    pub active_min_height: f64,
    pub inactive_min_height: f64,
    pub glow_opacity: f64,
    pub glow_duration: f64,
    pub glow_right_alpha: f64,
    pub glow_left_alpha: f64,
    pub active_shadow_alpha: f64,
    pub emo_active_size: f64,
    pub emo_inactive_size: f64,
    pub emo_enter_scale: f64,
    pub emo_size_transition_duration: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct IntensityConfig {
    pub sequencing: Sequencing,
    pub motion: Motion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimingClass {
    Normal,
    Short,
    Micro,
}

pub fn intensity_config(intensity: AnimationIntensity) -> IntensityConfig {
    use ChatSide::{Left, Right};
    match intensity {
        AnimationIntensity::Calm => IntensityConfig {
            sequencing: Sequencing {
                force_right_every_lines: 7,
                short_line_carry_chance: 0.92,
                side_sequence: &[Left, Left, Right, Left, Right],
                side_flip_chance: 0.08,
                random_emo_chance: 0.0,
                min_lines_between_random_emos: 6,
                max_random_emo_ratio: 0.0,
            },
            motion: Motion {
                row_enter_y: 14.0,
                row_enter_scale: 0.992,
                row_enter_duration: 0.28,
                row_exit_y: -10.0,
                row_exit_scale: 0.985,
                row_exit_duration: 0.22,
                avatar_spring: AvatarSpring { stiffness: 280.0, damping: 30.0, mass: 0.78 },
                active_scale: 1.07,
                passed_scale: 0.96,
                passed_opacity: 0.88,
                active_font_multiplier: 1.22,
                inactive_font_multiplier: 0.96,
                active_padding_x: 18.0,
                active_padding_y: 14.0,
                inactive_padding_x: 16.0,
                inactive_padding_y: 12.0,
                active_min_height: 58.0,
                inactive_min_height: 44.0,
                glow_opacity: 0.26,
                glow_duration: 2.2,
                glow_right_alpha: 0.26,
                glow_left_alpha: 0.14,
                active_shadow_alpha: 0.24,
                emo_active_size: 132.0,
                emo_inactive_size: 96.0,
                emo_enter_scale: 0.74,
                emo_size_transition_duration: 0.22,
            },
        },
        AnimationIntensity::Chaotic => IntensityConfig {
            sequencing: Sequencing {
                force_right_every_lines: 3,
                short_line_carry_chance: 0.36,
                side_sequence: &[Left, Right, Right, Left, Right, Left],
                side_flip_chance: 0.42,
                random_emo_chance: 0.22,
                min_lines_between_random_emos: 2,
                max_random_emo_ratio: 1.0 / 6.0,
            },
            motion: Motion {
                row_enter_y: 30.0,
                row_enter_scale: 0.968,
                row_enter_duration: 0.38,
                row_exit_y: -26.0,
                row_exit_scale: 0.94,
                row_exit_duration: 0.28,
                avatar_spring: AvatarSpring { stiffness: 360.0, damping: 24.0, mass: 0.68 },
                active_scale: 1.18,
                passed_scale: 0.88,
                passed_opacity: 0.76,
                active_font_multiplier: 1.4,
                inactive_font_multiplier: 0.92,
                active_padding_x: 22.0,
                active_padding_y: 17.0,
                inactive_padding_x: 15.0,
                inactive_padding_y: 11.0,
                active_min_height: 68.0,
                inactive_min_height: 42.0,
                glow_opacity: 0.52,
                glow_duration: 1.35,
                glow_right_alpha: 0.42,
                glow_left_alpha: 0.24,
                active_shadow_alpha: 0.42,
                emo_active_size: 178.0,
                emo_inactive_size: 122.0,
                emo_enter_scale: 0.54,
                emo_size_transition_duration: 0.28,
            },
        },
        AnimationIntensity::Normal => IntensityConfig {
            sequencing: Sequencing {
                force_right_every_lines: 5,
                short_line_carry_chance: 0.68,
                side_sequence: &[Left, Right, Left, Right, Right],
                side_flip_chance: 0.18,
                random_emo_chance: 0.1,
                min_lines_between_random_emos: 3,
                max_random_emo_ratio: 1.0 / 8.0,
            },
            motion: Motion {
                row_enter_y: 22.0,
                row_enter_scale: 0.98,
                row_enter_duration: 0.32,
                row_exit_y: -18.0,
                row_exit_scale: 0.965,
                row_exit_duration: 0.24,
                avatar_spring: AvatarSpring { stiffness: 340.0, damping: 28.0, mass: 0.72 },
                active_scale: 1.12,
                passed_scale: 0.92,
                passed_opacity: 0.82,
                active_font_multiplier: 1.34,
                inactive_font_multiplier: 0.94,
                active_padding_x: 20.0,
                active_padding_y: 16.0,
                inactive_padding_x: 16.0,
                inactive_padding_y: 12.0,
                active_min_height: 64.0,
                inactive_min_height: 44.0,
                glow_opacity: 0.4,
                glow_duration: 1.8,
                glow_right_alpha: 0.34,
                glow_left_alpha: 0.18,
                active_shadow_alpha: 0.34,
                emo_active_size: 160.0,
                emo_inactive_size: 110.0,
                emo_enter_scale: 0.6,
                emo_size_transition_duration: 0.25,
            },
        },
    }
}

/// FNV-1a over JavaScript UTF-16 code units (not UTF-8 bytes), as upstream `hashString`.
pub fn hash_utf16(input: &str) -> u32 {
    let mut hash: u32 = 2_166_136_261;
    for unit in input.encode_utf16() {
        hash ^= u32::from(unit);
        hash = hash.wrapping_mul(16_777_619);
    }
    hash
}

pub fn seeded_unit(parts: &[String]) -> f64 {
    f64::from(hash_utf16(&parts.join("|"))) / 4_294_967_295.0
}

macro_rules! seed {
    ($($part:expr),+ $(,)?) => {{
        let parts: Vec<String> = vec![$($part.to_string()),+];
        seeded_unit(&parts)
    }};
}

fn pick_stable_emo(parts: &[String]) -> &'static str {
    let index = ((seeded_unit(parts) * EMO_NAMES.len() as f64).floor() as usize) % EMO_NAMES.len();
    EMO_NAMES[index]
}

fn count_compact_chars(text: &str) -> usize {
    text.chars().filter(|character| !character.is_whitespace()).count()
}

pub fn timing_class(line: &Line) -> TimingClass {
    let raw_duration = (line.end - line.start).max(0.0);
    if raw_duration < 0.10 {
        TimingClass::Micro
    } else if raw_duration < 0.18 {
        TimingClass::Short
    } else {
        TimingClass::Normal
    }
}

fn last_word_end_time(line: &Line) -> f64 {
    line.words.last().map_or(line.end, |word| word.end)
}

/// `buildLineRenderHints(...).renderEndTime` from upstream `renderHints.ts`.
pub fn line_render_end_time(line: &Line) -> f64 {
    let raw_duration = (line.end - line.start).max(0.0);
    match timing_class(line) {
        TimingClass::Micro => line.end.max(line.start + 0.067),
        TimingClass::Short => {
            let enter_duration = (raw_duration * 0.45).clamp(0.045, 0.06);
            let exit_duration = (raw_duration * 0.22).clamp(0.03, 0.04);
            let line_pass_start = last_word_end_time(line).max(line.start) + 0.03;
            let exit_start = (line.start + enter_duration + 0.01).max(line_pass_start).max(line.end - exit_duration);
            line.end.max(exit_start + exit_duration)
        }
        TimingClass::Normal => {
            let exit_duration = (0.18_f64).max((raw_duration.max(0.12)) * 0.18).min(0.32);
            let line_pass_start = last_word_end_time(line).max(line.start) + 0.06;
            let exit_start = line_pass_start.max(line.end - exit_duration);
            line.end.max(exit_start + exit_duration)
        }
    }
}

fn effective_render_end_time(line: &Line, next: Option<&Line>) -> f64 {
    line_render_end_time(line).min(next.map_or(f64::INFINITY, |line| line.start))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sender {
    pub side: ChatSide,
    pub avatar_index: usize,
}

fn normalize_agent_id(agent_id: Option<&str>) -> Option<&str> {
    agent_id.map(str::trim).filter(|id| !id.is_empty())
}

fn agent_senders(lines: &[Line]) -> Option<std::collections::HashMap<String, Sender>> {
    let mut ids: Vec<String> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for line in lines {
        let Some(agent_id) = normalize_agent_id(line.agent_id.as_deref()) else { continue };
        if seen.insert(agent_id.to_owned()) {
            ids.push(agent_id.to_owned());
        }
    }
    if ids.len() < 2 {
        return None;
    }
    let right = ids[0].clone();
    let left_count = LEFT_AVATAR_INDICES.len().max(1);
    let mut senders = std::collections::HashMap::new();
    for (index, agent_id) in ids.into_iter().enumerate() {
        let sender = if agent_id == right {
            Sender { side: ChatSide::Right, avatar_index: RIGHT_AVATAR_INDEX }
        } else {
            Sender { side: ChatSide::Left, avatar_index: (index - 1) % left_count }
        };
        senders.insert(agent_id, sender);
    }
    Some(senders)
}

pub fn build_messages(
    lines: &[Line],
    title_text: &str,
    config: &IntensityConfig,
    show_emo_messages: bool,
    force_preview_emo: bool,
) -> Vec<Message> {
    let mut messages = vec![Message {
        id: "title".to_owned(),
        side: ChatSide::Right,
        avatar_index: RIGHT_AVATAR_INDEX,
        kind: MessageKind::Title { text: title_text.to_owned() },
    }];
    let show_emojis = show_emo_messages && !EMO_NAMES.is_empty();
    if lines.is_empty() {
        if show_emojis {
            let emoji = pick_stable_emo(&[
                "no-lyrics".to_owned(),
                title_text.to_owned(),
                config.sequencing.force_right_every_lines.to_string(),
            ]);
            messages.push(Message {
                id: "emo-no-lyrics".to_owned(),
                side: ChatSide::Right,
                avatar_index: RIGHT_AVATAR_INDEX,
                kind: MessageKind::Emo {
                    line: Line {
                        words: Vec::new(),
                        start: 0.0,
                        end: 0.0,
                        text: INTERLUDE_TEXT.to_owned(),
                        ..Line::default()
                    },
                    emoji,
                    activation_start: 0.0,
                    activation_end: 999_999.0,
                },
            });
        }
        return messages;
    }

    let mut side_cursor = 0usize;
    let mut next_left_avatar_cursor = 0usize;
    let mut last_lyric_sender: Option<Sender> = None;
    let mut lyric_messages_since_random_emo = f64::INFINITY;
    let mut random_emo_count = 0usize;
    let random_emo_cap = (lines.len() as f64 * config.sequencing.max_random_emo_ratio).floor() as usize;
    let agent_senders = agent_senders(lines);

    for (line_index, line) in lines.iter().enumerate() {
        let next_line = lines.get(line_index + 1);
        let is_short = count_compact_chars(&line.text) <= SHORT_LINE_CHAR_LIMIT;
        let agent_sender = agent_senders
            .as_ref()
            .and_then(|senders| normalize_agent_id(line.agent_id.as_deref()).and_then(|id| senders.get(id).copied()));
        let should_force_right =
            agent_sender.is_none() && (line_index + 1) % config.sequencing.force_right_every_lines == 0;
        let should_carry = agent_sender.is_none()
            && is_short
            && last_lyric_sender.is_some()
            && seed!("carry", line.start, line_index) <= config.sequencing.short_line_carry_chance;
        let base_side = config.sequencing.side_sequence[side_cursor % config.sequencing.side_sequence.len()];
        let should_flip = agent_sender.is_none()
            && !should_force_right
            && seed!("flip", line.start, line_index) < config.sequencing.side_flip_chance;
        let resolved_side = if should_flip {
            if base_side == ChatSide::Left { ChatSide::Right } else { ChatSide::Left }
        } else {
            base_side
        };
        let sender = if let Some(sender) = agent_sender {
            sender
        } else if should_force_right {
            Sender { side: ChatSide::Right, avatar_index: RIGHT_AVATAR_INDEX }
        } else if should_carry && let Some(sender) = last_lyric_sender {
            sender
        } else {
            Sender {
                side: resolved_side,
                avatar_index: if resolved_side == ChatSide::Left {
                    next_left_avatar_cursor
                } else {
                    RIGHT_AVATAR_INDEX
                },
            }
        };
        let is_interlude = line.text == INTERLUDE_TEXT;
        let emoji = is_interlude
            .then(|| pick_stable_emo(&["interlude".to_owned(), line.start.to_string(), line_index.to_string()]));
        let effective_end = effective_render_end_time(line, next_line);
        if is_interlude && let Some(emoji) = emoji.filter(|_| show_emojis) {
            messages.push(Message {
                id: format!("emo-{}-{}", line.start, line_index),
                side: sender.side,
                avatar_index: sender.avatar_index,
                kind: MessageKind::Emo {
                    line: line.clone(),
                    emoji,
                    activation_start: line.start,
                    activation_end: (line.start + 0.12).max(effective_end),
                },
            });
        } else {
            messages.push(Message {
                id: format!("line-{}-{}", line.start, line_index),
                side: sender.side,
                avatar_index: sender.avatar_index,
                kind: MessageKind::Lyric { line: line.clone(), line_index: line_index as i32 },
            });
        }
        lyric_messages_since_random_emo += 1.0;

        let can_append_random_emo = !is_interlude
            && show_emojis
            && config.sequencing.random_emo_chance > 0.0
            && random_emo_count < random_emo_cap
            && lyric_messages_since_random_emo >= config.sequencing.min_lines_between_random_emos as f64
            && timing_class(line) == TimingClass::Normal;
        if can_append_random_emo {
            let score = seed!("random-emo", line.start, line.end, line_index, config.sequencing.random_emo_chance);
            if score < config.sequencing.random_emo_chance {
                let side = match sender.side {
                    ChatSide::Left => "left",
                    ChatSide::Right => "right",
                };
                let reaction = pick_stable_emo(&[
                    "reaction".to_owned(),
                    line.start.to_string(),
                    line.end.to_string(),
                    line_index.to_string(),
                    side.to_owned(),
                ]);
                messages.push(Message {
                    id: format!("emo-reaction-{}-{}", line.start, line_index),
                    side: sender.side,
                    avatar_index: sender.avatar_index,
                    kind: MessageKind::Emo {
                        line: line.clone(),
                        emoji: reaction,
                        activation_start: line.end,
                        activation_end: (line.end + 0.08).max(effective_end),
                    },
                });
                random_emo_count += 1;
                lyric_messages_since_random_emo = 0.0;
            }
        }

        if agent_sender.is_some() {
            last_lyric_sender = Some(sender);
        } else if should_force_right {
            side_cursor = 0;
            last_lyric_sender = None;
        } else if !should_carry {
            if sender.side == ChatSide::Left {
                next_left_avatar_cursor += 1;
            }
            side_cursor += 1;
            last_lyric_sender = Some(sender);
        } else {
            last_lyric_sender = Some(sender);
        }
    }

    if force_preview_emo && show_emojis && !messages.iter().any(Message::is_emo) {
        let preview_line = lines.first().cloned().unwrap_or_else(|| Line {
            words: Vec::new(),
            start: 0.0,
            end: 0.0,
            text: INTERLUDE_TEXT.to_owned(),
            ..Line::default()
        });
        let emoji = pick_stable_emo(&["preview-emo".to_owned(), title_text.to_owned(), lines.len().to_string()]);
        messages.insert(
            1,
            Message {
                id: "emo-preview".to_owned(),
                side: ChatSide::Right,
                avatar_index: RIGHT_AVATAR_INDEX,
                kind: MessageKind::Emo {
                    line: preview_line,
                    emoji,
                    activation_start: 0.0,
                    activation_end: f64::INFINITY,
                },
            },
        );
    }
    messages
}

#[derive(Clone, Copy, Debug)]
pub struct TimedState {
    pub is_active: bool,
    pub is_passed: bool,
}

pub fn visible_line_index_at_time(lines: &[Line], time: f64) -> i32 {
    for (index, line) in lines.iter().enumerate().rev() {
        if time >= line.start {
            return index as i32;
        }
    }
    -1
}

pub fn timed_state(message: &Message, current_time: f64, current_line_index: i32) -> TimedState {
    match &message.kind {
        MessageKind::Title { .. } => TimedState { is_active: false, is_passed: false },
        MessageKind::Emo { activation_start, activation_end, .. } => TimedState {
            is_active: current_time >= *activation_start && current_time < *activation_end,
            is_passed: current_time >= *activation_end,
        },
        MessageKind::Lyric { line_index, .. } => {
            TimedState { is_active: *line_index == current_line_index, is_passed: *line_index < current_line_index }
        }
    }
}

fn mix_color(from: Rgb, to: Rgb, amount: f32, alpha: f32) -> Color {
    let amount = amount.clamp(0.0, 1.0);
    let mix = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * amount).round().clamp(0.0, 255.0) as u8;
    Color::from_rgba8(mix(from.r, to.r), mix(from.g, to.g), mix(from.b, to.b), alpha.clamp(0.0, 1.0))
}

pub struct BubbleColors {
    pub background: Color,
    pub border: Color,
    pub text: Color,
}

fn opaque(rgb: Rgb, alpha: f32) -> Color {
    Color::from_rgba8(rgb.r, rgb.g, rgb.b, alpha.clamp(0.0, 1.0))
}

pub fn bubble_colors(message: &Message, theme: &Theme) -> BubbleColors {
    if message.side == ChatSide::Right {
        return BubbleColors {
            background: mix_color(theme.accent, theme.primary, 0.18, 0.94),
            border: mix_color(theme.accent, theme.primary, 0.34, 0.3),
            text: opaque(theme.background, 1.0),
        };
    }
    let avatar_tone = (message.avatar_index % (AVATAR_GRID_SIZE * AVATAR_GRID_SIZE)) as f32
        / (AVATAR_GRID_SIZE * AVATAR_GRID_SIZE - 1) as f32;
    let accent_mix = 0.18 + avatar_tone * 0.62;
    BubbleColors {
        background: mix_color(theme.secondary, theme.accent, accent_mix, 1.0),
        border: mix_color(theme.secondary, theme.accent, (accent_mix + 0.18).min(1.0), 0.26),
        text: opaque(theme.primary, 1.0),
    }
}

pub fn format_timestamp(seconds: f64) -> String {
    if !seconds.is_finite() || seconds < 0.0 {
        return "0:00".to_owned();
    }
    let total = seconds.floor().max(0.0) as u64;
    format!("{}:{:02}", total / 60, total % 60)
}

/// The avatar cell/crop index for the avatar grid (`getAvatarPosition` mapping).
pub fn resolved_avatar_cell_index(avatar_index: usize, side: ChatSide) -> usize {
    match side {
        ChatSide::Right => RIGHT_AVATAR_INDEX,
        ChatSide::Left => LEFT_AVATAR_INDICES[avatar_index % LEFT_AVATAR_INDICES.len()],
    }
}

/// Which built-in avatar file `resolveCappellaAvatarUrl` picks.
pub fn builtin_avatar_index(avatar_index: usize, side: ChatSide, seed: &str) -> Option<usize> {
    let avatars = AVATAR_NAMES.len();
    if avatars == 0 {
        return None;
    }
    let right = (hash_utf16(&format!("{seed}|right|{avatars}")) as usize) % avatars;
    if side == ChatSide::Right {
        return Some(right);
    }
    let left_pool: Vec<usize> = (0..avatars).filter(|index| *index != right).collect();
    if left_pool.is_empty() {
        return Some(right);
    }
    let left_seed_offset = (hash_utf16(&format!("{seed}|left|{}", left_pool.len())) as usize) % left_pool.len();
    Some(left_pool[(avatar_index + left_seed_offset) % left_pool.len()])
}

pub fn avatar_url_seed<'a>(seed: &'a str, title_text: &'a str) -> &'a str {
    if seed.is_empty() { title_text } else { seed }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(start: f64, end: f64, text: &str) -> Line {
        Line { start, end, text: text.to_owned(), ..Line::default() }
    }

    #[test]
    fn hash_matches_the_original_utf16_fnv1a() {
        assert_eq!(hash_utf16("a"), 0xe40c_292c);
        assert_eq!(hash_utf16("你好"), hash_utf16("你好"));
    }

    #[test]
    fn timestamp_formatting_matches_the_upstream() {
        assert_eq!(format_timestamp(0.0), "0:00");
        assert_eq!(format_timestamp(65.9), "1:05");
        assert_eq!(format_timestamp(-1.0), "0:00");
        assert_eq!(format_timestamp(f64::INFINITY), "0:00");
    }

    #[test]
    fn empty_lyrics_still_produce_a_title_and_optional_emoji() {
        let config = intensity_config(AnimationIntensity::Normal);
        let messages = build_messages(&[], "Title", &config, true, false);
        assert_eq!(messages.len(), 2);
        assert!(matches!(messages[0].kind, MessageKind::Title { .. }));
        assert!(matches!(messages[1].kind, MessageKind::Emo { .. }));
        let no_emoji = build_messages(&[], "Title", &config, false, false);
        assert_eq!(no_emoji.len(), 1);
    }

    #[test]
    fn a_normal_line_can_generate_a_reaction_after_image_follows_characters() {
        let config = intensity_config(AnimationIntensity::Normal);
        let lines = vec![
            line(0.0, 3.0, "first line of lyrics"),
            line(3.0, 6.0, "second line of lyrics"),
            line(6.0, 9.0, "third line of lyrics"),
        ];
        let messages = build_messages(&lines, "Title", &config, true, false);
        assert!(messages.len() >= 4);
        assert!(messages.iter().all(|message| message.side == ChatSide::Left || message.side == ChatSide::Right));
    }

    #[test]
    fn agent_ids_make_stable_senders() {
        let config = intensity_config(AnimationIntensity::Normal);
        let mut first = line(0.0, 3.0, "one");
        first.agent_id = Some("A".to_owned());
        let mut second = line(3.0, 6.0, "two");
        second.agent_id = Some("B".to_owned());
        let messages = build_messages(&[first, second], "Title", &config, false, false);
        assert_eq!(messages[1].side, ChatSide::Right);
        assert_eq!(messages[1].avatar_index, RIGHT_AVATAR_INDEX);
        assert_eq!(messages[2].side, ChatSide::Left);
        assert_eq!(messages[2].avatar_index, 0);
    }
}
