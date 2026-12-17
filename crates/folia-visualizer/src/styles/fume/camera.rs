// The Fume camera (`fumeCamera.ts`, `fumeCameraStep.ts`): focus points inside blocks, retarget
// durations, the overview shot and its flight bridge, the per-frame spring, the idle wall-clock
// float, and the background parallax view.

use folia_core::{AnimationIntensity, Line};
use folia_lyrics::{RenderHints, Transition};

use super::TrackingMode;
use super::layout::{Article, Block, RenderLine, Viewport};
use super::math::{clamp, ease_in_out_cubic, ease_out_cubic, mix, quadratic_bezier};
use super::reveal::{resolve_printed_grapheme_count, resolve_printed_grapheme_progress};

pub const CAMERA_SCALE_MIN: f64 = 0.22;
pub const CAMERA_SCALE_MAX: f64 = 2.24;
pub const OVERVIEW_CAMERA_SOURCE: i32 = -2;
const FUME_CAMERA_TELEPORT_TRIGGER_SCREENS: f64 = 2.75;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CameraView {
    pub x: f64,
    pub y: f64,
    pub scale: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CameraTarget {
    pub x: f64,
    pub y: f64,
    pub velocity_x: f64,
    pub velocity_y: f64,
    pub focus_x: f64,
    pub focus_y: f64,
    pub scale: f64,
    pub velocity_scale: f64,
    pub focus_scale: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BridgeMode {
    None,
    Direct,
    Overview,
}

#[derive(Clone, Copy, Debug)]
struct CameraRetarget {
    source_line_index: i32,
    started_at: f64,
    duration: f64,
    from_x: f64,
    from_y: f64,
    from_scale: f64,
    bridge_mode: BridgeMode,
    bridge_waypoint_x: f64,
    bridge_waypoint_y: f64,
    bridge_waypoint_scale: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct CameraState {
    camera: CameraTarget,
    retarget: CameraRetarget,
    initialized: bool,
}

pub fn create_camera_state() -> CameraState {
    CameraState {
        initialized: false,
        retarget: CameraRetarget {
            source_line_index: -1,
            started_at: 0.0,
            duration: 0.18,
            from_x: 0.0,
            from_y: 0.0,
            from_scale: 1.0,
            bridge_mode: BridgeMode::None,
            bridge_waypoint_x: 0.0,
            bridge_waypoint_y: 0.0,
            bridge_waypoint_scale: 1.0,
        },
        camera: CameraTarget {
            x: 0.0,
            y: 0.0,
            velocity_x: 0.0,
            velocity_y: 0.0,
            focus_x: 0.0,
            focus_y: 0.0,
            scale: 1.0,
            velocity_scale: 0.0,
            focus_scale: 1.0,
        },
    }
}

impl Default for CameraState {
    fn default() -> Self {
        create_camera_state()
    }
}

impl CameraState {
    pub fn camera(&self) -> CameraTarget {
        self.camera
    }
}

/// `syncFumeCameraToArticle`: places a fresh camera on a new article, or keeps a running one inside
/// the article's bounds.
pub fn sync_camera_to_article(state: &mut CameraState, article: Option<&Article>) {
    if let Some(article) = article {
        if !state.initialized {
            let center_x = article.width * 0.5;
            let center_y = article.height * 0.5;
            state.camera = CameraTarget {
                x: center_x,
                y: center_y,
                velocity_x: 0.0,
                velocity_y: 0.0,
                focus_x: center_x,
                focus_y: center_y,
                scale: 1.18,
                velocity_scale: 0.0,
                focus_scale: 1.18,
            };
            state.initialized = true;
        } else {
            state.camera.x = clamp(state.camera.x, 0.0, article.width);
            state.camera.y = clamp(state.camera.y, 0.0, article.height);
            state.camera.focus_x = clamp(state.camera.focus_x, 0.0, article.width);
            state.camera.focus_y = clamp(state.camera.focus_y, 0.0, article.height);
            state.camera.scale = clamp(state.camera.scale, CAMERA_SCALE_MIN, CAMERA_SCALE_MAX);
            state.camera.focus_scale = clamp(state.camera.focus_scale, CAMERA_SCALE_MIN, CAMERA_SCALE_MAX);
        }
    } else {
        state.initialized = false;
    }
}

fn line_offset_x(line: &RenderLine, offset: f64) -> f64 {
    if offset <= line.start as f64 {
        0.0
    } else if offset >= line.end as f64 {
        line.width
    } else {
        let local = (offset - line.start as f64).floor() as usize;
        line.glyph_x.get(local).copied().unwrap_or(line.width)
    }
}

fn resolve_glyph_advance(line: &RenderLine, grapheme_index: usize) -> f64 {
    let current = line.glyph_x.get(grapheme_index).copied().unwrap_or(0.0);
    let next = if grapheme_index + 1 < line.graphemes.len() {
        line.glyph_x.get(grapheme_index + 1).copied().unwrap_or(line.width)
    } else {
        line.width
    };
    (next - current).max(0.0)
}

/// `resolveSteppedBlockFocusPoint`: the focus follows whole printed glyphs.
pub fn resolve_stepped_block_focus_point(block: &Block, printed_count: f64) -> (f64, f64) {
    if block.render_lines.is_empty() {
        return (block.x + block.width * 0.5, block.y + block.height * 0.5);
    }
    let effective_offset = clamp(printed_count, 0.0, block.graphemes.len() as f64);
    let target_line = block
        .render_lines
        .iter()
        .find(|line| effective_offset <= line.end as f64)
        .unwrap_or_else(|| &block.render_lines[block.render_lines.len() - 1]);
    let local_offset = clamp(effective_offset, target_line.start as f64, target_line.end as f64);
    let progress_width = line_offset_x(target_line, local_offset);
    let min_x = block.x + target_line.left;
    let max_x = min_x + target_line.width;
    (clamp(min_x + progress_width, min_x, max_x), block.y + target_line.top + block.line_height * 0.5)
}

/// `resolveSmoothBlockFocusPoint`: the focus moves continuously across printed glyph progress.
pub fn resolve_smooth_block_focus_point(block: &Block, printed_progress: f64) -> (f64, f64) {
    let Some(last_line) = block.render_lines.last() else {
        return (block.x + block.width * 0.5, block.y + block.height * 0.5);
    };
    let effective_offset = clamp(printed_progress, 0.0, block.graphemes.len() as f64);
    let find_line_index = |offset: f64| -> usize {
        block.render_lines.iter().position(|line| offset <= line.end as f64).unwrap_or(block.render_lines.len() - 1)
    };
    let resolve_point_on_line = |line_index: usize, offset: f64| -> (f64, f64) {
        let target_line = block.render_lines.get(line_index).unwrap_or(last_line);
        let clamped_offset = clamp(offset, target_line.start as f64, target_line.end as f64);
        let base_offset = clamped_offset.floor();
        let fractional_offset = clamped_offset - base_offset;
        let base_width = line_offset_x(target_line, base_offset);
        let local_glyph_index = base_offset - target_line.start as f64;
        let glyph_advance = if local_glyph_index >= 0.0 && (local_glyph_index as usize) < target_line.graphemes.len() {
            resolve_glyph_advance(target_line, local_glyph_index as usize)
        } else {
            0.0
        };
        let min_x = block.x + target_line.left;
        let max_x = min_x + target_line.width;
        (
            clamp(min_x + base_width + glyph_advance * fractional_offset, min_x, max_x),
            block.y + target_line.top + block.line_height * 0.5,
        )
    };
    let target_line_index = find_line_index(effective_offset);
    let mut point = resolve_point_on_line(target_line_index, effective_offset);
    let Some(current_line) = block.render_lines.get(target_line_index) else {
        return point;
    };
    let cross_line_blend_window = 0.7;
    if target_line_index > 0
        && effective_offset < current_line.start as f64 + cross_line_blend_window
        && let Some(previous_line) = block.render_lines.get(target_line_index - 1)
    {
        let blend = ease_in_out_cubic(clamp(
            1.0 - ((effective_offset - previous_line.end as f64) / cross_line_blend_window),
            0.0,
            1.0,
        ));
        let previous_point = resolve_point_on_line(target_line_index - 1, previous_line.end as f64);
        point = (mix(point.0, previous_point.0, blend), mix(point.1, previous_point.1, blend));
    } else if target_line_index + 1 < block.render_lines.len()
        && effective_offset > current_line.end as f64 - cross_line_blend_window
        && let Some(next_line) = block.render_lines.get(target_line_index + 1)
    {
        let blend = ease_in_out_cubic(clamp(
            (effective_offset - (current_line.end as f64 - cross_line_blend_window)) / cross_line_blend_window,
            0.0,
            1.0,
        ));
        let next_point = resolve_point_on_line(target_line_index + 1, next_line.start as f64);
        point = (mix(point.0, next_point.0, blend), mix(point.1, next_point.1, blend));
    }
    point
}

/// `resolveBlockEntryFocusPoint`.
pub fn resolve_block_entry_focus_point(block: &Block) -> (f64, f64) {
    let Some(first_line) = block.render_lines.first() else {
        return (block.x + block.width * 0.5, block.y + block.height * 0.5);
    };
    (block.x + first_line.left, block.y + first_line.top + block.line_height * 0.5)
}

/// `resolveCameraScaleForBlock`.
pub fn resolve_camera_scale_for_block(block: &Block, viewport: Viewport) -> f64 {
    let min_viewport_side = viewport.width.min(viewport.height).max(1.0);
    let target_line_height = clamp(min_viewport_side * 0.115, 64.0, 124.0);
    clamp(target_line_height / block.line_height.max(1.0), 0.88, 2.2)
}

/// `resolveCameraRetargetDuration`.
pub fn resolve_camera_retarget_duration(line: &Line) -> f64 {
    let hints = RenderHints::of(line);
    let raw_duration = (line.end - line.start).max(0.0);
    let phases = hints.phases(line);
    match hints.transition {
        Transition::None => clamp(raw_duration.max(0.08) * 0.34, 0.04, 0.075),
        Transition::Fast => clamp(phases.enter * 0.5 + phases.exit * 0.12, 0.055, 0.095),
        Transition::Normal => clamp(phases.enter * 0.44 + phases.hold * 0.22, 0.075, 0.13),
    }
}

/// `resolveOverviewRetargetDuration`.
pub fn resolve_overview_retarget_duration(viewport: Viewport) -> f64 {
    clamp(viewport.width.min(viewport.height) / 1500.0, 0.38, 0.58)
}

#[derive(Clone, Copy, Debug)]
pub struct FlightBridge {
    pub waypoint_x: f64,
    pub waypoint_y: f64,
    pub waypoint_scale: f64,
    pub duration: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct FlightBridgeInput {
    pub from_x: f64,
    pub from_y: f64,
    pub from_scale: f64,
    pub target_x: f64,
    pub target_y: f64,
    pub target_scale: f64,
    pub overview_camera: Option<CameraView>,
    pub viewport: Viewport,
}

/// `resolveOverviewFlightBridge`: a lofted detour through the overview when a retarget would teleport.
pub fn resolve_overview_flight_bridge(input: &FlightBridgeInput) -> Option<FlightBridge> {
    let overview_camera = input.overview_camera?;
    let safe_scale = input.from_scale.max(input.target_scale).max(overview_camera.scale).max(0.001);
    let min_viewport_side = input.viewport.width.min(input.viewport.height).max(1.0);
    let delta_x = input.from_x - input.target_x;
    let delta_y = input.from_y - input.target_y;
    let world_distance = delta_x.hypot(delta_y);
    let screen_distance = world_distance * safe_scale;
    if world_distance <= 0.0 || screen_distance < min_viewport_side * FUME_CAMERA_TELEPORT_TRIGGER_SCREENS {
        return None;
    }
    let loft_strength =
        clamp((screen_distance / min_viewport_side - FUME_CAMERA_TELEPORT_TRIGGER_SCREENS) / 3.4, 0.0, 1.0);
    let midpoint_x = mix(input.from_x, input.target_x, 0.5);
    let midpoint_y = mix(input.from_y, input.target_y, 0.5);
    let waypoint_center_bias = mix(0.18, 0.42, loft_strength);
    let waypoint_x = mix(midpoint_x, overview_camera.x, waypoint_center_bias);
    let waypoint_y = mix(midpoint_y, overview_camera.y, waypoint_center_bias);
    let endpoint_scale = input.from_scale.max(input.target_scale).max(0.001);
    let lofted_scale = endpoint_scale * mix(0.62, 0.4, loft_strength);
    let overview_limited_scale = overview_camera.scale * mix(1.85, 1.55, loft_strength);
    let waypoint_scale = clamp(
        lofted_scale.max(overview_limited_scale),
        CAMERA_SCALE_MIN,
        (endpoint_scale * 0.92).max(CAMERA_SCALE_MIN),
    );
    // The original also weighs the two legs of the flight into a waypoint phase, but its camera
    // step never reads that phase back: the detour itself is the quadratic Bézier below.
    let duration = clamp(0.26 + (screen_distance / (min_viewport_side * 5.5)) * 0.28, 0.3, 0.68);
    Some(FlightBridge { waypoint_x, waypoint_y, waypoint_scale, duration })
}

/// `resolveArticleOverviewCamera`.
pub fn resolve_article_overview_camera(article: &Article, viewport: Viewport) -> CameraView {
    if article.blocks.is_empty() {
        let fit_scale = (viewport.width / article.width.max(1.0)).min(viewport.height / article.height.max(1.0));
        return CameraView {
            x: article.width * 0.5,
            y: article.height * 0.5,
            scale: clamp(fit_scale * 0.92, CAMERA_SCALE_MIN, 0.72),
        };
    }
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for block in &article.blocks {
        min_x = min_x.min(block.x);
        min_y = min_y.min(block.y);
        max_x = max_x.max(block.x + block.width);
        max_y = max_y.max(block.y + block.height);
    }
    let padding_x = clamp(viewport.width * 0.2, 120.0, 280.0);
    let padding_y = clamp(viewport.height * 0.2, 96.0, 220.0);
    let framed_width = (max_x - min_x + padding_x * 2.0).max(1.0);
    let framed_height = (max_y - min_y + padding_y * 2.0).max(1.0);
    let fit_scale = (viewport.width / framed_width).min(viewport.height / framed_height);
    CameraView { x: (min_x + max_x) * 0.5, y: (min_y + max_y) * 0.5, scale: clamp(fit_scale, CAMERA_SCALE_MIN, 0.72) }
}

/// `resolveFocusBlock`.
pub fn resolve_focus_block(article: &Article, current_line_index: i32, current_time: f64) -> Option<&Block> {
    if current_line_index >= 0
        && let Some(Some(block_index)) = article.block_by_source_line.get(current_line_index as usize)
        && let Some(block) = article.blocks.get(*block_index)
    {
        return Some(block);
    }
    let chronological_last = article.chronological.last().and_then(|index| article.blocks.get(*index));
    if let Some(block) = chronological_last
        && current_time >= article.last_chronological_render_end_time
    {
        return Some(block);
    }
    for &block_index in article.chronological.iter().rev() {
        let Some(block) = article.blocks.get(block_index) else { continue };
        let printed_count =
            resolve_printed_grapheme_count(&block.line, &block.word_ranges, block.graphemes.len(), current_time);
        if printed_count > 0 {
            return Some(block);
        }
    }
    article.chronological.first().and_then(|index| article.blocks.get(*index))
}

#[derive(Clone, Copy)]
pub struct CameraStepInput<'a> {
    pub article: &'a Article,
    /// Playback time, seconds.
    pub time: f64,
    /// Wall clock, milliseconds (drives the idle float).
    pub now: f64,
    /// Frame time, seconds.
    pub dt: f64,
    pub line_index: i32,
    pub viewport: Viewport,
    pub overview_camera: Option<CameraView>,
    pub overview_start_time: f64,
    pub camera_speed: f64,
    pub camera_tracking_mode: TrackingMode,
    pub static_mode: bool,
    pub animation_intensity: AnimationIntensity,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct CameraStepResult {
    #[allow(dead_code)]
    pub should_show_overview: bool,
    /// 0..1 while the overview shot flies in: passed text restores its standard style.
    pub overview_text_restore_progress: f64,
}

/// `stepFumeCamera`: pick the target (focus block, overview shot or page centre), add the idle
/// float, then either fly the retarget bridge or run the spring towards it.
pub fn step_camera(state: &mut CameraState, input: &CameraStepInput<'_>) -> CameraStepResult {
    let article = input.article;
    let time = input.time;
    let focus_block = resolve_focus_block(article, input.line_index, time);
    let should_show_overview = input.overview_camera.is_some() && time >= input.overview_start_time;
    let mut target_x = article.width * 0.5;
    let mut target_y = article.height * 0.5;
    let mut target_scale = 1.18;
    let mut entry_focus_point: Option<(f64, f64)> = None;
    let mut did_retarget_this_frame = false;

    if should_show_overview && let Some(overview) = input.overview_camera {
        target_x = overview.x;
        target_y = overview.y;
        target_scale = overview.scale;
        if state.retarget.source_line_index != OVERVIEW_CAMERA_SOURCE {
            state.retarget = CameraRetarget {
                source_line_index: OVERVIEW_CAMERA_SOURCE,
                started_at: time,
                duration: clamp(resolve_overview_retarget_duration(input.viewport) / input.camera_speed, 0.12, 1.2),
                from_x: state.camera.x,
                from_y: state.camera.y,
                from_scale: state.camera.scale,
                bridge_mode: BridgeMode::None,
                bridge_waypoint_x: 0.0,
                bridge_waypoint_y: 0.0,
                bridge_waypoint_scale: 1.0,
            };
            did_retarget_this_frame = true;
        }
    } else if let Some(focus) = focus_block {
        let (focus_x, focus_y) = match input.camera_tracking_mode {
            TrackingMode::Stepped => {
                let printed =
                    resolve_printed_grapheme_count(&focus.line, &focus.word_ranges, focus.graphemes.len(), time);
                resolve_stepped_block_focus_point(focus, printed as f64)
            }
            TrackingMode::Smooth => {
                let progress =
                    resolve_printed_grapheme_progress(&focus.line, &focus.word_ranges, focus.graphemes.len(), time);
                resolve_smooth_block_focus_point(focus, progress)
            }
        };
        entry_focus_point = Some(resolve_block_entry_focus_point(focus));
        target_x = focus_x;
        target_y = focus_y;
        target_scale = resolve_camera_scale_for_block(focus, input.viewport);
        if state.retarget.source_line_index != focus.source_line_index as i32 {
            state.retarget = CameraRetarget {
                source_line_index: focus.source_line_index as i32,
                started_at: time,
                duration: clamp(resolve_camera_retarget_duration(&focus.line) / input.camera_speed, 0.03, 0.3),
                from_x: state.camera.x,
                from_y: state.camera.y,
                from_scale: state.camera.scale,
                bridge_mode: BridgeMode::None,
                bridge_waypoint_x: 0.0,
                bridge_waypoint_y: 0.0,
                bridge_waypoint_scale: 1.0,
            };
            did_retarget_this_frame = true;
        }
    } else if state.retarget.source_line_index != -1 {
        state.retarget = CameraRetarget {
            source_line_index: -1,
            started_at: time,
            duration: clamp(0.18 / input.camera_speed, 0.05, 0.4),
            from_x: state.camera.x,
            from_y: state.camera.y,
            from_scale: state.camera.scale,
            bridge_mode: BridgeMode::None,
            bridge_waypoint_x: 0.0,
            bridge_waypoint_y: 0.0,
            bridge_waypoint_scale: 1.0,
        };
        did_retarget_this_frame = true;
    }

    let retarget_elapsed = (time - state.retarget.started_at).max(0.0);
    let overview_text_restore_progress =
        if should_show_overview && state.retarget.source_line_index == OVERVIEW_CAMERA_SOURCE {
            ease_in_out_cubic(clamp(retarget_elapsed / state.retarget.duration.max(0.001), 0.0, 1.0))
        } else {
            0.0
        };
    let retarget_phase = clamp(retarget_elapsed / state.retarget.duration.max(0.001), 0.0, 1.0);
    let retarget_boost = 1.0 - ease_out_cubic(retarget_phase);
    let entry_focus_bias = retarget_boost.powf(0.58);

    if let Some(entry) = entry_focus_point {
        target_x = mix(target_x, entry.0, entry_focus_bias);
        target_y = mix(target_y, entry.1, entry_focus_bias);
    }

    if !input.static_mode {
        let (distance, duration, scale_amplitude) = match input.animation_intensity {
            AnimationIntensity::Chaotic => (24.0, 5.8, 0.014),
            AnimationIntensity::Calm => (14.0, 8.5, 0.008),
            AnimationIntensity::Normal => (18.0, 7.0, 0.011),
        };
        let float_phase = (input.now / 1000.0 / duration) * std::f64::consts::PI * 2.0;
        let overview_attenuation = if should_show_overview { 0.36 } else { 1.0 };
        let screen_float_x = (float_phase * 0.74 + 0.8).sin() * distance * 0.34;
        let screen_float_y =
            ((float_phase).sin() * distance + (float_phase * 0.5 + 1.1).sin() * distance * 0.22) * overview_attenuation;
        let world_float_divisor = target_scale.max(0.001);
        target_x -= screen_float_x / world_float_divisor;
        target_y -= screen_float_y / world_float_divisor;
        target_scale = clamp(
            target_scale * (1.0 + (float_phase + 0.9).sin() * scale_amplitude * overview_attenuation),
            CAMERA_SCALE_MIN,
            CAMERA_SCALE_MAX,
        );
    }

    if did_retarget_this_frame {
        let bridge_scale = state.camera.scale.max(target_scale).max(0.001);
        let screen_delta_x = (target_x - state.retarget.from_x).abs() * bridge_scale;
        let screen_delta_y = (target_y - state.retarget.from_y).abs() * bridge_scale;
        let screen_distance = screen_delta_x.hypot(screen_delta_y);
        state.retarget.bridge_mode = if screen_distance >= input.viewport.width.min(input.viewport.height) * 0.42 {
            BridgeMode::Direct
        } else {
            BridgeMode::None
        };
        state.retarget.bridge_waypoint_x = target_x;
        state.retarget.bridge_waypoint_y = target_y;
        state.retarget.bridge_waypoint_scale = target_scale;

        if state.retarget.source_line_index >= 0
            && let Some(bridge) = resolve_overview_flight_bridge(&FlightBridgeInput {
                from_x: state.retarget.from_x,
                from_y: state.retarget.from_y,
                from_scale: state.retarget.from_scale,
                target_x,
                target_y,
                target_scale,
                overview_camera: input.overview_camera,
                viewport: input.viewport,
            })
        {
            state.retarget.bridge_mode = BridgeMode::Overview;
            state.retarget.bridge_waypoint_x = bridge.waypoint_x;
            state.retarget.bridge_waypoint_y = bridge.waypoint_y;
            state.retarget.bridge_waypoint_scale = bridge.waypoint_scale;
            state.retarget.duration =
                state.retarget.duration.max(clamp(bridge.duration / input.camera_speed, 0.16, 0.9));
        }
    }

    let camera_distance = (target_x - state.camera.x).hypot(target_y - state.camera.y);
    let should_use_bridge = state.retarget.bridge_mode != BridgeMode::None && retarget_phase < 1.0;
    let dt = input.dt;

    if should_use_bridge {
        let (bridged_x, bridged_y, bridged_scale) = if state.retarget.bridge_mode == BridgeMode::Overview {
            let bridge_phase = ease_out_cubic(retarget_phase);
            (
                quadratic_bezier(state.retarget.from_x, state.retarget.bridge_waypoint_x, target_x, bridge_phase),
                quadratic_bezier(state.retarget.from_y, state.retarget.bridge_waypoint_y, target_y, bridge_phase),
                quadratic_bezier(
                    state.retarget.from_scale,
                    state.retarget.bridge_waypoint_scale,
                    target_scale,
                    bridge_phase,
                ),
            )
        } else {
            let bridge_phase = ease_in_out_cubic(retarget_phase);
            (
                mix(state.retarget.from_x, target_x, bridge_phase),
                mix(state.retarget.from_y, target_y, bridge_phase),
                mix(state.retarget.from_scale, target_scale, bridge_phase),
            )
        };
        let bridge_catch_up_rate = if state.retarget.bridge_mode == BridgeMode::Overview {
            mix(12.5, 22.0, 1.0 - retarget_phase)
        } else {
            mix(10.5, 17.5, 1.0 - retarget_phase)
        };
        let bridge_catch_up = 1.0 - (-dt * bridge_catch_up_rate).exp();
        state.camera.focus_x = bridged_x;
        state.camera.focus_y = bridged_y;
        state.camera.focus_scale = bridged_scale;
        state.camera.x += (bridged_x - state.camera.x) * bridge_catch_up;
        state.camera.y += (bridged_y - state.camera.y) * bridge_catch_up;
        state.camera.scale += (bridged_scale - state.camera.scale) * bridge_catch_up;
        state.camera.scale = clamp(state.camera.scale, CAMERA_SCALE_MIN, CAMERA_SCALE_MAX);
        state.camera.velocity_x *= 0.72;
        state.camera.velocity_y *= 0.72;
        state.camera.velocity_scale *= 0.68;
    } else {
        let boosted_catch_up_rate = clamp(4.8 / state.retarget.duration.max(0.05), 20.0, 54.0);
        let target_catch_up = 1.0 - (-dt * mix(11.2, boosted_catch_up_rate, retarget_boost)).exp();
        state.camera.focus_x += (target_x - state.camera.focus_x) * target_catch_up;
        state.camera.focus_y += (target_y - state.camera.focus_y) * target_catch_up;
        state.camera.focus_scale +=
            (target_scale - state.camera.focus_scale) * (1.0 - (-dt * mix(5.4, 12.8, retarget_boost)).exp());

        let spring_strength = mix(
            208.0,
            clamp(15.8 / (state.retarget.duration * state.retarget.duration).max(0.0064), 260.0, 780.0),
            retarget_boost,
        );
        let damping = mix(24.0, clamp(spring_strength.sqrt() * 1.36, 24.0, 40.0), retarget_boost);
        let accel_x = (state.camera.focus_x - state.camera.x) * spring_strength - state.camera.velocity_x * damping;
        let accel_y = (state.camera.focus_y - state.camera.y) * spring_strength - state.camera.velocity_y * damping;
        state.camera.velocity_x += accel_x * dt;
        state.camera.velocity_y += accel_y * dt;
        let max_velocity = mix(
            1320.0,
            clamp(camera_distance / (state.retarget.duration * 0.28).max(0.028), 2600.0, 8800.0),
            retarget_boost,
        );
        state.camera.velocity_x = clamp(state.camera.velocity_x, -max_velocity, max_velocity);
        state.camera.velocity_y = clamp(state.camera.velocity_y, -max_velocity, max_velocity);
        state.camera.x += state.camera.velocity_x * dt;
        state.camera.y += state.camera.velocity_y * dt;

        let scale_spring_strength = mix(54.0, 108.0, retarget_boost);
        let scale_damping = mix(13.5, 21.0, retarget_boost);
        let accel_scale = (state.camera.focus_scale - state.camera.scale) * scale_spring_strength
            - state.camera.velocity_scale * scale_damping;
        state.camera.velocity_scale += accel_scale * dt;
        state.camera.velocity_scale = clamp(state.camera.velocity_scale, -1.6, 1.6);
        state.camera.scale += state.camera.velocity_scale * dt;
        state.camera.scale = clamp(state.camera.scale, CAMERA_SCALE_MIN, CAMERA_SCALE_MAX);
    }

    CameraStepResult { should_show_overview, overview_text_restore_progress }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BackgroundView {
    pub background_center_x: f64,
    pub background_center_y: f64,
    pub background_camera_x: f64,
    pub background_camera_y: f64,
    pub background_scale: f64,
}

/// `resolveFumeBackgroundView`: the background trails the camera (parallax), sits a little lower,
/// and zooms less.
pub fn resolve_background_view(
    background_width: f64,
    background_height: f64,
    camera: &CameraTarget,
    viewport: Viewport,
) -> BackgroundView {
    let screen_scale = camera.scale;
    let background_center_x = background_width * 0.5;
    let background_center_y = background_height * 0.5;
    let background_vertical_offset = clamp(viewport.height * 0.22 / screen_scale.max(0.001), 48.0, 180.0);
    let background_camera_x = mix(background_center_x, camera.x, 0.9);
    let background_camera_y = mix(background_center_y, camera.y, 0.74) - background_vertical_offset;
    let background_scale = clamp(screen_scale * 0.94, CAMERA_SCALE_MIN, CAMERA_SCALE_MAX);
    BackgroundView {
        background_center_x,
        background_center_y,
        background_camera_x,
        background_camera_y,
        background_scale,
    }
}

/// `isFumeBlockOnScreen`: whether a block's world rect lands within `overscan` px of the viewport.
pub fn is_block_on_screen(block: &Block, camera: &CameraTarget, viewport: Viewport) -> bool {
    let overscan = 180.0;
    let screen_scale = camera.scale;
    let screen_left = viewport.width * 0.5 + (block.x - camera.x) * screen_scale;
    let screen_top = viewport.height * 0.5 + (block.y - camera.y) * screen_scale;
    let screen_right = screen_left + block.width * screen_scale;
    let screen_bottom = screen_top + block.height * screen_scale;
    !(screen_right < -overscan
        || screen_left > viewport.width + overscan
        || screen_bottom < -overscan
        || screen_top > viewport.height + overscan)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::styles::fume::layout::{PaperBounds, RenderLine};
    use crate::styles::fume::reveal::Variant;
    use folia_core::Line;

    fn block() -> Block {
        Block {
            source_line_index: 0,
            line: Line { start: 0.0, end: 2.0, text: "alpha".to_owned(), ..Line::default() },
            variant: Variant::Body,
            x: 100.0,
            y: 100.0,
            width: 200.0,
            height: 40.0,
            font_px: 20.0,
            line_height: 20.0,
            graphemes: vec!["a".to_owned(); 5],
            word_ranges: Vec::new(),
            word_range_index_by_offset: Vec::new(),
            color_range_index_by_offset: Vec::new(),
            render_lines: Vec::new(),
        }
    }

    fn block_with_line() -> Block {
        let mut block = block();
        block.render_lines = vec![RenderLine {
            text: "alpha".to_owned(),
            start: 0,
            end: 5,
            graphemes: vec!["a".to_owned(); 5],
            glyph_x: vec![0.0, 10.0, 20.0, 30.0, 40.0],
            glyph_advance: vec![10.0; 5],
            left: 4.0,
            top: 2.0,
            width: 50.0,
        }];
        block
    }

    fn article(block: Block) -> Article {
        Article {
            width: 1000.0,
            height: 800.0,
            paper_bounds: PaperBounds { left: 100.0, top: 100.0, right: 900.0, bottom: 700.0 },
            blocks: vec![block],
            block_by_source_line: vec![Some(0)],
            chronological: vec![0],
            first_renderable_start_time: 0.0,
            last_chronological_render_end_time: 2.0,
        }
    }

    fn viewport() -> Viewport {
        Viewport { width: 1280.0, height: 720.0 }
    }

    #[test]
    fn fresh_camera_sits_at_the_article_center() {
        let mut state = create_camera_state();
        let article = article(block());
        sync_camera_to_article(&mut state, Some(&article));
        let camera = state.camera();
        assert_eq!((camera.x, camera.y, camera.scale), (500.0, 400.0, 1.18));
        assert_eq!((camera.focus_x, camera.focus_y, camera.focus_scale), (500.0, 400.0, 1.18));
        assert_eq!(state.retarget.source_line_index, -1);
    }

    #[test]
    fn syncing_clamps_a_running_camera_inside_a_new_article() {
        let mut state = create_camera_state();
        let small = article(block());
        sync_camera_to_article(&mut state, Some(&small));
        state.camera.x = 5000.0;
        state.camera.y = -50.0;
        state.camera.scale = 99.0;
        state.camera.focus_scale = 0.0;
        sync_camera_to_article(&mut state, Some(&small));
        let camera = state.camera();
        assert_eq!(camera.x, 1000.0);
        assert_eq!(camera.y, 0.0);
        assert_eq!(camera.scale, CAMERA_SCALE_MAX);
        assert_eq!(camera.focus_scale, CAMERA_SCALE_MIN);
        sync_camera_to_article(&mut state, None);
    }

    #[test]
    fn stepped_and_smooth_focus_follow_the_printed_glyphs() {
        let line_block = block_with_line();
        let (x, y) = resolve_stepped_block_focus_point(&line_block, 3.0);
        assert!((x - (100.0 + 4.0 + 30.0)).abs() < 1e-9);
        assert!((y - (100.0 + 2.0 + 10.0)).abs() < 1e-9);
        let (x, y) = resolve_smooth_block_focus_point(&line_block, 2.5);
        assert!((x - (100.0 + 4.0 + 20.0 + 5.0)).abs() < 1e-9);
        assert!((y - (100.0 + 2.0 + 10.0)).abs() < 1e-9);
        let (x, _) = resolve_smooth_block_focus_point(&line_block, 99.0);
        assert!((x - (100.0 + 4.0 + 50.0)).abs() < 1e-9);
        assert_eq!(resolve_block_entry_focus_point(&line_block), (104.0, 112.0));
        let empty = block();
        assert_eq!(resolve_block_entry_focus_point(&empty), (200.0, 120.0));
    }

    #[test]
    fn focus_block_resolves_by_line_index_and_falls_back_chronologically() {
        let article = article(block());
        assert_eq!(resolve_focus_block(&article, 0, 0.0).map(|b| b.source_line_index), Some(0));
        assert_eq!(resolve_focus_block(&article, -1, 0.5).map(|b| b.source_line_index), Some(0));
        assert_eq!(resolve_focus_block(&article, -1, 5.0).map(|b| b.source_line_index), Some(0));
        let empty = Article { blocks: Vec::new(), chronological: Vec::new(), ..article };
        assert!(resolve_focus_block(&empty, 0, 0.0).is_none());
    }

    #[test]
    fn camera_scale_and_retarget_duration_are_clamped() {
        let block = block();
        assert_eq!(resolve_camera_scale_for_block(&block, viewport()), 2.2);
        let mut tall = block;
        tall.line_height = 200.0;
        assert_eq!(resolve_camera_scale_for_block(&tall, viewport()), 0.88);
        let normal = Line { start: 0.0, end: 2.0, text: "alpha".to_owned(), ..Line::default() };
        let duration = resolve_camera_retarget_duration(&normal);
        assert!((0.075..=0.13).contains(&duration));
        let micro = Line { start: 0.0, end: 0.05, text: "a".to_owned(), ..Line::default() };
        let duration = resolve_camera_retarget_duration(&micro);
        assert!((0.04..=0.075).contains(&duration));
        assert!((0.38..=0.58).contains(&resolve_overview_retarget_duration(viewport())));
    }

    #[test]
    fn overview_camera_frames_all_blocks() {
        let article = article(block());
        let overview = resolve_article_overview_camera(&article, viewport());
        assert_eq!((overview.x, overview.y), (200.0, 120.0));
        assert!((CAMERA_SCALE_MIN..=0.72).contains(&overview.scale));
        let empty = Article { blocks: Vec::new(), chronological: Vec::new(), ..article };
        let overview = resolve_article_overview_camera(&empty, viewport());
        assert_eq!((overview.x, overview.y), (500.0, 400.0));
    }

    #[test]
    fn flight_bridge_only_triggers_for_long_teleports() {
        let long = FlightBridgeInput {
            from_x: 0.0,
            from_y: 0.0,
            from_scale: 1.0,
            target_x: 3000.0,
            target_y: 0.0,
            target_scale: 1.0,
            overview_camera: Some(CameraView { x: 500.0, y: 400.0, scale: 0.3 }),
            viewport: viewport(),
        };
        let bridge = resolve_overview_flight_bridge(&long);
        assert!(bridge.is_some());
        let Some(bridge) = bridge else { return };
        assert!((0.3..=0.68).contains(&bridge.duration));
        assert!((CAMERA_SCALE_MIN..=1.0).contains(&bridge.waypoint_scale));
        let short = FlightBridgeInput { target_x: 100.0, ..long };
        assert!(resolve_overview_flight_bridge(&short).is_none());
        let no_overview = FlightBridgeInput { overview_camera: None, ..long };
        assert!(resolve_overview_flight_bridge(&no_overview).is_none());
    }

    #[test]
    fn background_view_parallaxes_and_lowers_the_camera() {
        let camera = CameraTarget { x: 600.0, y: 400.0, scale: 1.5, ..CameraTarget::default() };
        let view = resolve_background_view(1000.0, 800.0, &camera, viewport());
        assert_eq!((view.background_center_x, view.background_center_y), (500.0, 400.0));
        assert!((view.background_camera_x - (500.0 + (600.0 - 500.0) * 0.9)).abs() < 1e-9);
        assert!(view.background_camera_y < 400.0);
        assert!((view.background_scale - 1.41).abs() < 1e-9);
        let far = CameraTarget { scale: 0.01, ..camera };
        let view = resolve_background_view(1000.0, 800.0, &far, viewport());
        assert_eq!(view.background_scale, CAMERA_SCALE_MIN);
    }

    #[test]
    fn block_screen_test_has_an_overscan_margin() {
        let block = block();
        let camera = CameraTarget { x: 200.0, y: 120.0, scale: 1.0, ..CameraTarget::default() };
        assert!(is_block_on_screen(&block, &camera, viewport()));
        let far = CameraTarget { x: 5000.0, y: 120.0, scale: 1.0, ..CameraTarget::default() };
        assert!(!is_block_on_screen(&block, &far, viewport()));
    }

    #[test]
    fn camera_step_moves_towards_the_focused_block() {
        let article = article(block());
        let mut state = create_camera_state();
        sync_camera_to_article(&mut state, Some(&article));
        let mut input = CameraStepInput {
            article: &article,
            time: 0.5,
            now: 1000.0,
            dt: 1.0 / 60.0,
            line_index: 0,
            viewport: viewport(),
            overview_camera: None,
            overview_start_time: f64::INFINITY,
            camera_speed: 1.0,
            camera_tracking_mode: TrackingMode::Smooth,
            static_mode: true,
            animation_intensity: AnimationIntensity::Normal,
        };
        for _ in 0..900 {
            step_camera(&mut state, &input);
            input.time += 1.0 / 60.0;
        }
        let camera = state.camera();
        assert!((camera.x - 200.0).abs() < 0.5, "camera x was {}", camera.x);
        assert!((camera.y - 120.0).abs() < 0.5, "camera y was {}", camera.y);
        assert!((camera.scale - 2.2).abs() < 0.01, "camera scale was {}", camera.scale);
        assert_eq!(state.retarget.source_line_index, 0);
    }

    #[test]
    fn idle_float_moves_the_target_only_outside_static_mode() {
        let article = article(block());
        let base = CameraStepInput {
            article: &article,
            time: 0.5,
            now: 1000.0,
            dt: 1.0 / 60.0,
            line_index: 0,
            viewport: viewport(),
            overview_camera: None,
            overview_start_time: f64::INFINITY,
            camera_speed: 1.0,
            camera_tracking_mode: TrackingMode::Smooth,
            static_mode: true,
            animation_intensity: AnimationIntensity::Normal,
        };
        let mut first = create_camera_state();
        sync_camera_to_article(&mut first, Some(&article));
        let mut second = create_camera_state();
        sync_camera_to_article(&mut second, Some(&article));
        let mut early = base;
        early.now = 1000.0;
        let mut late = base;
        late.now = 9000.0;
        step_camera(&mut first, &early);
        step_camera(&mut second, &late);
        assert_eq!(first.camera().x.to_bits(), second.camera().x.to_bits());
        let mut floating_first = create_camera_state();
        sync_camera_to_article(&mut floating_first, Some(&article));
        let mut floating_second = create_camera_state();
        sync_camera_to_article(&mut floating_second, Some(&article));
        let mut early = base;
        early.static_mode = false;
        early.now = 1000.0;
        let mut late = base;
        late.static_mode = false;
        late.now = 9000.0;
        for _ in 0..2 {
            step_camera(&mut floating_first, &early);
            step_camera(&mut floating_second, &late);
            early.time += 0.2;
            late.time += 0.2;
        }
        assert_ne!(floating_first.camera().x.to_bits(), floating_second.camera().x.to_bits());
    }

    #[test]
    fn overview_retarget_takes_over_at_the_overview_start_time() {
        let article = article(block());
        let mut state = create_camera_state();
        sync_camera_to_article(&mut state, Some(&article));
        let overview = CameraView { x: 500.0, y: 400.0, scale: 0.4 };
        let input = CameraStepInput {
            article: &article,
            time: 2.0,
            now: 1000.0,
            dt: 1.0 / 60.0,
            line_index: 0,
            viewport: viewport(),
            overview_camera: Some(overview),
            overview_start_time: 1.0,
            camera_speed: 1.0,
            camera_tracking_mode: TrackingMode::Smooth,
            static_mode: false,
            animation_intensity: AnimationIntensity::Normal,
        };
        let result = step_camera(&mut state, &input);
        assert!(result.should_show_overview);
        assert_eq!(state.retarget.source_line_index, OVERVIEW_CAMERA_SOURCE);
        assert!((0.0..=1.0).contains(&result.overview_text_restore_progress));
        let early = CameraStepInput { time: 0.5, ..input };
        let mut state = create_camera_state();
        sync_camera_to_article(&mut state, Some(&article));
        let result = step_camera(&mut state, &early);
        assert!(!result.should_show_overview);
        assert_eq!(result.overview_text_restore_progress, 0.0);
    }
}
