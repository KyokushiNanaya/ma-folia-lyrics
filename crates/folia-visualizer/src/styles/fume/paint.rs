// iced canvas painting of Fume's text: static (waiting / passed) blocks and the glyph-by-glyph
// live block (`fumeCanvasText.ts`). Canvas text shadows have no iced equivalent, so a glow is
// drawn as a small ring of low-alpha copies of the text around the fill; the shadow's blur,
// colour and alpha still come from the original formulas.

use folia_core::{Rgb, Theme};
use iced::alignment::Vertical;
use iced::border::Radius;
use iced::widget::canvas::{Frame, Path, Text};
use iced::widget::text::{LineHeight, Shaping};
use iced::{Color, Font, Point, Rectangle, Size};

use super::layout::Block;
use super::math::{
    clamp, ease_in_out_cubic, ease_out_cubic, is_cjk, mix, mix_rgb, resolve_delayed_glow_envelope, round_shadow_blur,
};
use super::reveal::{
    BlockTiming, HoldStyle, PassedStyle, StaticState, Variant, resolve_active_color, resolve_passed_dim_amount,
    resolve_passed_text_style, resolve_printed_grapheme_count, resolve_visual_progress_with_cutoff,
};
use super::text::FumeFonts;

/// Maps world coordinates to the stage the canvas draws in: `stage = offset + world * scale`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct View {
    pub scale: f64,
    pub offset_x: f64,
    pub offset_y: f64,
}

impl View {
    pub fn point(&self, world_x: f64, world_y: f64) -> Point {
        Point::new((self.offset_x + world_x * self.scale) as f32, (self.offset_y + world_y * self.scale) as f32)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Ink {
    rgb: Rgb,
    alpha: f64,
}

impl Ink {
    fn new(rgb: Rgb, alpha: f64) -> Self {
        Self { rgb, alpha: clamp(alpha, 0.0, 1.0) }
    }

    fn color(self) -> Color {
        crate::color(self.rgb, self.alpha.clamp(0.0, 1.0) as f32)
    }
}

fn mix_ink(from: Rgb, to: Rgb, amount: f64, alpha: f64) -> Ink {
    Ink::new(mix_rgb(from, to, amount), alpha)
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct RunStyle {
    fill: Ink,
    shadow_blur: f64,
    shadow: Ink,
}

#[derive(Clone, Copy, Debug)]
struct Glow {
    rgb: Rgb,
    alpha: f64,
    /// The canvas shadow blur / drop-shadow radius, in stage pixels (neither follows the CTM).
    blur: f64,
}

#[allow(clippy::too_many_arguments)]
fn fill_text_raw(
    frame: &mut Frame,
    content: &str,
    position: Point,
    size_px: f32,
    line_height_px: f32,
    font: Font,
    color: Color,
) {
    if content.trim().is_empty() || color.a <= 0.0 || size_px <= 0.01 || line_height_px <= 0.01 {
        return;
    }
    frame.fill_text(Text {
        content: content.to_owned(),
        position,
        max_width: f32::INFINITY,
        color,
        size: size_px.into(),
        line_height: LineHeight::Absolute(line_height_px.into()),
        font,
        align_x: iced::widget::text::Alignment::Left,
        align_y: Vertical::Center,
        shaping: Shaping::Advanced,
    });
}

#[allow(clippy::too_many_arguments)]
fn paint_text(
    frame: &mut Frame,
    content: &str,
    view: &View,
    world_x: f64,
    world_y: f64,
    font_px: f64,
    line_height_world: f64,
    font: Font,
    ink: Ink,
    glow: Option<Glow>,
) {
    if content.trim().is_empty() {
        return;
    }
    let size_px = (font_px * view.scale) as f32;
    let line_height_px = (line_height_world * view.scale) as f32;
    if size_px <= 0.01 || line_height_px <= 0.01 {
        return;
    }
    let position = view.point(world_x, world_y);
    if let Some(glow) = glow
        && glow.alpha > 0.002
        && glow.blur > 0.01
    {
        let alpha = clamp(glow.alpha, 0.0, 1.0) as f32;
        let radius = (glow.blur * 0.5) as f32;
        fill_text_raw(frame, content, position, size_px, line_height_px, font, crate::color(glow.rgb, alpha * 0.35));
        for step in 0..8 {
            let angle = step as f32 * std::f32::consts::TAU / 8.0;
            let offset = iced::Vector::new(angle.cos() * radius, angle.sin() * radius);
            fill_text_raw(
                frame,
                content,
                Point::new(position.x + offset.x, position.y + offset.y),
                size_px,
                line_height_px,
                font,
                crate::color(glow.rgb, alpha * 0.18),
            );
        }
    }
    if ink.alpha > 0.002 {
        fill_text_raw(frame, content, position, size_px, line_height_px, font, ink.color());
    }
}

/// Paints a waiting or passed block from its cached-look formula (`createStaticBlockSnapshot` +
/// `resolveFumeStaticLayers`), drawing the snapshot live.
#[allow(clippy::too_many_arguments)]
pub fn paint_static_block(
    frame: &mut Frame,
    block: &Block,
    fonts: &FumeFonts,
    view: &View,
    look: PassedStyle,
    layer_alpha: f64,
    passed_glow_base: f64,
    theme: &Theme,
) {
    let layer_alpha = clamp(layer_alpha, 0.0, 1.0);
    if layer_alpha <= 0.002 {
        return;
    }
    let baseline_offset = block.line_height * if is_cjk(&block.line.text) { 0.52 } else { 0.5 };
    let shadow_blur = (2.0 + block.font_px * 0.1) * 0.65 * passed_glow_base * look.glow_multiplier;
    let fill = Ink::new(theme.primary, look.opacity * layer_alpha);
    let shadow_alpha = look.shadow_alpha_base * layer_alpha;
    let glow = if shadow_alpha > 0.002 && shadow_blur > 0.01 {
        Some(Glow { rgb: theme.primary, alpha: shadow_alpha, blur: shadow_blur })
    } else {
        None
    };
    let font = fonts.font(block.variant);
    for line in &block.render_lines {
        paint_text(
            frame,
            &line.text,
            view,
            block.x + line.left,
            block.y + line.top + baseline_offset,
            block.font_px,
            block.line_height,
            font,
            fill,
            glow,
        );
    }
}

pub struct LiveParams<'a> {
    pub time: f64,
    pub theme: &'a Theme,
    pub glow_intensity: f64,
    pub active_glow_boost: f64,
    pub passed_glow_base: f64,
    pub show_print_stamp: bool,
}

#[allow(clippy::too_many_arguments)]
fn draw_print_stamp(
    frame: &mut Frame,
    view: &View,
    world_left: f64,
    world_top: f64,
    world_width: f64,
    world_height: f64,
    fill: Ink,
    shadow: Ink,
    shadow_blur: f64,
) {
    let width = (world_width * view.scale) as f32;
    let height = (world_height * view.scale) as f32;
    if width <= 0.0 || height <= 0.0 {
        return;
    }
    let top_left = view.point(world_left, world_top);
    if shadow.alpha > 0.002 && shadow_blur > 0.01 {
        // Canvas shadows do not follow the CTM: the blur is in stage pixels.
        let blur = shadow_blur as f32;
        let layers = 6;
        for layer in (0..layers).rev() {
            let expand = blur * layer as f32 / layers as f32;
            let rect = Rectangle::new(
                Point::new(top_left.x - expand, top_left.y - expand),
                Size::new(width + expand * 2.0, height + expand * 2.0),
            );
            let path = Path::rounded_rectangle(rect.position(), rect.size(), Radius::from(expand));
            frame.fill(&path, crate::color(shadow.rgb, (shadow.alpha * 0.22) as f32));
        }
    }
    let rect = Rectangle::new(top_left, Size::new(width, height));
    frame.fill(&Path::rectangle(rect.position(), rect.size()), fill.color());
}

/// Draws a printing (or colour-trail) block glyph by glyph, in the original's style branches.
pub fn paint_live_block(
    frame: &mut Frame,
    block: &Block,
    timing: &BlockTiming,
    params: &LiveParams<'_>,
    fonts: &FumeFonts,
    view: &View,
) {
    let theme = params.theme;
    let hero = block.variant == Variant::Hero;
    let time = params.time;
    let printed_count = resolve_printed_grapheme_count(&block.line, &block.word_ranges, block.graphemes.len(), time);
    let total_grapheme_count = block.graphemes.len();
    let font = fonts.font(block.variant);
    let baseline_offset = timing.baseline_offset;

    let is_line_active = (block.line.start..=timing.line_pass_cutoff_time).contains(&time);
    if is_line_active {
        let line_progress = resolve_visual_progress_with_cutoff(
            block.line.start,
            timing.line_duration,
            time,
            timing.line_pass_cutoff_time,
        );
        let line_glow_envelope = resolve_delayed_glow_envelope(line_progress, 0.8);
        let line_glow_alpha = ((if hero { 0.16 } else { 0.12 }) + line_glow_envelope * (if hero { 0.26 } else { 0.2 }))
            * params.glow_intensity;
        let line_glow_blur = ((if hero { 12.0 } else { 8.0 })
            + line_glow_envelope * block.font_px * (if hero { 0.7 } else { 0.52 }))
            * params.glow_intensity;
        let line_glow_blur = round_shadow_blur(line_glow_blur);
        let line_glow_ink = Ink::new(theme.accent, line_glow_alpha);
        if line_glow_alpha > 0.002 {
            let glow = Some(Glow {
                rgb: theme.accent,
                alpha: Ink::new(theme.accent, line_glow_alpha * 1.35).alpha,
                blur: line_glow_blur,
            });
            for line in &block.render_lines {
                paint_text(
                    frame,
                    &line.text,
                    view,
                    block.x + line.left,
                    block.y + line.top + baseline_offset,
                    block.font_px,
                    block.line_height,
                    font,
                    line_glow_ink,
                    glow,
                );
            }
        }
    }

    for line in &block.render_lines {
        let base_x = block.x + line.left;
        let base_y = block.y + line.top + baseline_offset;
        let mut run: Option<(usize, RunStyle)> = None;
        let flush = |frame: &mut Frame, run: &mut Option<(usize, RunStyle)>, run_end: usize| {
            let Some((run_start, style)) = run.take() else { return };
            if run_end <= run_start {
                return;
            }
            let Some(text) = line.graphemes.get(run_start..run_end) else { return };
            let content: String = text.iter().map(|part| part.as_str()).collect();
            if content.trim().is_empty() {
                return;
            }
            let Some(&glyph_x) = line.glyph_x.get(run_start) else { return };
            let glow = if style.shadow.alpha > 0.002 && style.shadow_blur > 0.01 {
                Some(Glow { rgb: style.shadow.rgb, alpha: style.shadow.alpha, blur: style.shadow_blur })
            } else {
                None
            };
            paint_text(
                frame,
                &content,
                view,
                base_x + glyph_x,
                base_y,
                block.font_px,
                block.line_height,
                font,
                style.fill,
                glow,
            );
        };

        for (local, grapheme_item) in line.graphemes.iter().enumerate() {
            let global_offset = line.start + local;
            let grapheme = grapheme_item.as_str();
            let range_index = block.word_range_index_by_offset.get(global_offset).copied().unwrap_or(-1);
            let range = if range_index >= 0 { block.word_ranges.get(range_index as usize) } else { None };
            let color_range_index = block.color_range_index_by_offset.get(global_offset).copied().unwrap_or(-1);
            let color_range =
                if color_range_index >= 0 { block.word_ranges.get(color_range_index as usize) } else { range };
            let is_printed = timing.has_reveal_completed || global_offset < printed_count;
            let is_frontier = printed_count > 0
                && global_offset == printed_count
                && printed_count < total_grapheme_count
                && !timing.has_reveal_completed
                && !timing.has_pass_cutoff_reached;
            let mut alpha = if is_printed {
                timing.active_opacity
            } else if is_frontier {
                0.82
            } else {
                timing.waiting_opacity
            };
            let mut shadow_blur = 0.0_f64;
            let mut shadow = Ink::new(theme.primary, 0.0);
            let mut fill = Ink::new(theme.primary, alpha);

            if let Some(range) = range {
                let word_duration = (range.word.end - range.word.start).max(0.08);
                let word_progress = clamp((time - range.word.start) / word_duration, 0.0, 1.0);
                let glyph_count = range.end.saturating_sub(range.start).max(1) as f64;
                let glyph_index_in_range = global_offset.saturating_sub(range.start) as f64;
                let glyph_start_time = range.word.start + (glyph_index_in_range / glyph_count) * word_duration;
                let glyph_end_time = range.word.start + ((glyph_index_in_range + 1.0) / glyph_count) * word_duration;
                let glyph_duration = (glyph_end_time - glyph_start_time).max(0.001);
                let glyph_progress = clamp(word_progress * glyph_count - glyph_index_in_range + 0.16, 0.0, 1.0);
                let eased_glyph_progress = ease_out_cubic(glyph_progress);
                let active_color = resolve_active_color(&color_range.unwrap_or(range).word.text, theme);
                let glyph_trail_start = glyph_start_time + glyph_duration * 0.18;
                let color_trail_phase = resolve_visual_progress_with_cutoff(
                    glyph_trail_start,
                    timing.color_trail_duration,
                    time,
                    timing.line_pass_cutoff_time,
                );
                let color_trail_progress = color_trail_phase.powf(1.35);
                let trail_fill =
                    |progress: f64, alpha: f64| mix_ink(active_color, theme.primary, 0.18 + progress * 0.82, alpha);
                let trail_shadow_blur = |progress: f64| {
                    (2.0 + block.font_px * 0.1)
                        * (1.0 - progress * 0.35)
                        * params.passed_glow_base
                        * timing.transition_passed_style.glow_multiplier
                };
                let trail_shadow = |progress: f64| {
                    Ink::new(
                        mix_rgb(active_color, theme.primary, 0.55 + progress * 0.45),
                        timing.transition_passed_style.shadow_alpha_base
                            + (1.0 - progress) * timing.transition_passed_style.shadow_alpha_trail,
                    )
                };
                if timing.has_pass_cutoff_reached {
                    alpha = mix(timing.active_opacity, timing.transition_passed_style.opacity, color_trail_progress);
                    fill = trail_fill(color_trail_progress, alpha);
                    shadow_blur = trail_shadow_blur(color_trail_progress);
                    shadow = trail_shadow(color_trail_progress);
                } else if time < range.word.start {
                    alpha = timing.waiting_opacity;
                    fill = Ink::new(theme.primary, alpha);
                } else if time <= glyph_trail_start {
                    alpha = mix(timing.waiting_opacity, timing.active_opacity, eased_glyph_progress);
                    fill = mix_ink(theme.primary, active_color, 0.22 + eased_glyph_progress * 0.78, alpha);
                    shadow_blur = (4.0 + block.font_px * 0.22) * eased_glyph_progress * params.active_glow_boost;
                    shadow = Ink::new(active_color, 0.4 + eased_glyph_progress * 0.44);
                } else {
                    alpha = mix(timing.active_opacity, timing.transition_passed_style.opacity, color_trail_progress);
                    fill = trail_fill(color_trail_progress, alpha);
                    shadow_blur = trail_shadow_blur(color_trail_progress);
                    shadow = trail_shadow(color_trail_progress);
                }

                if params.show_print_stamp && !grapheme.trim().is_empty() {
                    let glyph_window_duration = (word_duration / glyph_count).max(0.04);
                    let activation_lead_duration = clamp(
                        (glyph_window_duration * 0.86).min(timing.line_duration * 0.16),
                        0.055,
                        if hero { 0.2 } else { 0.16 },
                    );
                    let activation_release_duration = activation_lead_duration * 0.42;
                    let activation_window_start = glyph_trail_start - activation_lead_duration;
                    let activation_window_end = glyph_trail_start + activation_release_duration;
                    let glyph_advance = line.glyph_advance.get(local).copied().unwrap_or(0.0);
                    let stamp_progress = resolve_visual_progress_with_cutoff(
                        activation_window_start,
                        activation_window_end - activation_window_start,
                        time,
                        timing.line_pass_cutoff_time,
                    );
                    if stamp_progress > 0.0 && stamp_progress < 1.0 {
                        let glyph_trail_phase = resolve_visual_progress_with_cutoff(
                            glyph_trail_start,
                            (activation_window_end - glyph_trail_start).max(0.001),
                            time,
                            timing.line_pass_cutoff_time,
                        );
                        let is_dropping = glyph_trail_phase <= 0.0;
                        let drop_progress = if is_dropping {
                            ease_out_cubic(resolve_visual_progress_with_cutoff(
                                activation_window_start,
                                (glyph_trail_start - activation_window_start).max(0.001),
                                time,
                                timing.line_pass_cutoff_time,
                            ))
                        } else {
                            1.0
                        };
                        let fade_progress = if is_dropping { 0.0 } else { ease_in_out_cubic(glyph_trail_phase) };
                        let block_pulse = if is_dropping {
                            mix(0.18, 1.0, drop_progress.powf(0.78))
                        } else {
                            (1.0 - fade_progress).powf(1.2)
                        };
                        let glyph_visual_width = (glyph_advance * 0.88).max(if is_cjk(grapheme) {
                            block.font_px * 0.56
                        } else {
                            block.font_px * 0.38
                        });
                        let block_center_x =
                            base_x + line.glyph_x.get(local).copied().unwrap_or(0.0) + glyph_advance * 0.5;
                        let drop_distance = block.line_height * if hero { 0.24 } else { 0.2 };
                        let activation_block_alpha = block_pulse * if hero { 0.82 } else { 0.72 };
                        let activation_block_width =
                            glyph_visual_width + block.font_px * if hero { 0.18 } else { 0.12 };
                        let activation_block_height = block.font_px * if hero { 0.72 } else { 0.62 };
                        let activation_block_y = base_y - block.font_px * 0.38 - mix(drop_distance, 0.0, drop_progress);
                        let activation_block_blur =
                            (8.0 + block.font_px * 0.24) * block_pulse * params.active_glow_boost;
                        if activation_block_width > 0.0 {
                            let block_left = block_center_x - activation_block_width * 0.5;
                            draw_print_stamp(
                                frame,
                                view,
                                block_left,
                                activation_block_y - activation_block_height * 0.5,
                                activation_block_width,
                                activation_block_height,
                                Ink::new(active_color, activation_block_alpha),
                                Ink::new(active_color, 0.56 * block_pulse),
                                activation_block_blur,
                            );
                        }
                    }
                }
            }

            if alpha <= 0.002 {
                flush(frame, &mut run, local);
                continue;
            }
            let style = RunStyle { fill, shadow_blur: round_shadow_blur(shadow_blur), shadow };
            match run {
                None => run = Some((local, style)),
                Some((_, current)) if current != style => {
                    flush(frame, &mut run, local);
                    run = Some((local, style));
                }
                Some(_) => {}
            }
        }
        flush(frame, &mut run, line.graphemes.len());
    }
}

/// Paints a passed block, including the dimmed cross-fade between its standard and dimmed looks.
#[allow(clippy::too_many_arguments)]
pub fn paint_passed_block(
    frame: &mut Frame,
    block: &Block,
    timing: &BlockTiming,
    fonts: &FumeFonts,
    view: &View,
    theme: &Theme,
    passed_glow_base: f64,
    passed_fade_duration: f64,
    overview_text_restore_progress: f64,
    time: f64,
) {
    if timing.effective_text_hold_style == HoldStyle::Dimmed {
        let passed_at = timing.line_end_time + timing.color_trail_duration;
        let base_dim_amount = resolve_passed_dim_amount(time, passed_at, passed_fade_duration);
        let dim_amount = base_dim_amount * (1.0 - overview_text_restore_progress);
        let standard = resolve_passed_text_style(block.variant, HoldStyle::Standard);
        if dim_amount <= 0.0 {
            paint_static_block(frame, block, fonts, view, standard, 1.0, passed_glow_base, theme);
        } else if dim_amount < 1.0 {
            paint_static_block(frame, block, fonts, view, standard, 1.0 - dim_amount, passed_glow_base, theme);
            paint_static_block(frame, block, fonts, view, timing.passed_style, dim_amount, passed_glow_base, theme);
        } else {
            paint_static_block(frame, block, fonts, view, timing.passed_style, 1.0, passed_glow_base, theme);
        }
    } else {
        paint_static_block(frame, block, fonts, view, timing.passed_style, 1.0, passed_glow_base, theme);
    }
}

/// Paints a waiting block (the original's waiting snapshot).
#[allow(clippy::too_many_arguments)]
pub fn paint_waiting_block(
    frame: &mut Frame,
    block: &Block,
    timing: &BlockTiming,
    fonts: &FumeFonts,
    view: &View,
    theme: &Theme,
) {
    let look = PassedStyle {
        opacity: timing.waiting_opacity,
        glow_multiplier: 0.0,
        shadow_alpha_base: 0.0,
        shadow_alpha_trail: 0.0,
    };
    paint_static_block(frame, block, fonts, view, look, 1.0, 0.0, theme);
}

/// Paints a block according to its current static state; returns true when it was paintable
/// statically (the caller draws the live block otherwise).
pub fn paint_block_if_static(
    frame: &mut Frame,
    block: &Block,
    timing: &BlockTiming,
    fonts: &FumeFonts,
    view: &View,
    theme: &Theme,
    passed_glow_base: f64,
    passed_fade_duration: f64,
    overview_text_restore_progress: f64,
    time: f64,
) -> bool {
    match timing.static_state {
        Some(StaticState::Waiting) => {
            paint_waiting_block(frame, block, timing, fonts, view, theme);
            true
        }
        Some(StaticState::Passed) => {
            paint_passed_block(
                frame,
                block,
                timing,
                fonts,
                view,
                theme,
                passed_glow_base,
                passed_fade_duration,
                overview_text_restore_progress,
                time,
            );
            true
        }
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn view_maps_world_through_scale_and_offset() {
        let view = View { scale: 2.0, offset_x: 100.0, offset_y: 50.0 };
        let point = view.point(10.0, 20.0);
        assert!((point.x - 120.0).abs() < 1e-4);
        assert!((point.y - 90.0).abs() < 1e-4);
    }

    #[test]
    fn ink_clamps_alpha_and_mixes_rounded_channels() {
        let ink = Ink::new(Rgb::hex(0xff0000), 2.0);
        assert_eq!(ink.alpha, 1.0);
        let mixed = mix_ink(Rgb::hex(0x000000), Rgb::hex(0xffffff), 0.5, 0.5);
        assert_eq!(mixed.rgb, Rgb { r: 128, g: 128, b: 128 });
        assert_eq!(mixed.alpha, 0.5);
        assert_eq!(Ink::new(Rgb::hex(0x000000), -1.0).alpha, 0.0);
    }
}
