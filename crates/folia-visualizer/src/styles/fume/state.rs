// Fume's per-widget state and frame pipeline (`VisualizerFume.tsx` + `useFumeCanvasStage.ts`):
// the cached article layout, the background scene, the persistent camera, the wall-clock frame
// delta and the paint pass (background, then every on-screen block static or live).

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use folia_core::Line;
use folia_lyrics::RenderHints;
use iced::Size;
use iced::widget::canvas::Frame;

use super::Tuning;
use super::background::{BackgroundScene, Parallax, build_background_scene, draw_background};
use super::camera::{
    CameraState, CameraStepInput, CameraView, is_block_on_screen, resolve_article_overview_camera,
    resolve_background_view, step_camera, sync_camera_to_article,
};
use super::layout::{Article, LayoutInput, Viewport, build_article_layout};
use super::math::clamp;
use super::paint::{LiveParams, View, paint_block_if_static, paint_live_block};
use super::reveal::{Variant, resolve_block_timing, resolve_fume_glow_bases, resolve_fume_passed_fade_duration};
use super::text::{TextEngine, resolve_fonts};
use crate::Scene;

pub struct FumeState {
    initialized: bool,
    article_key: u64,
    article: Option<Article>,
    background_key: u64,
    background: BackgroundScene,
    overview_camera: Option<CameraView>,
    camera: CameraState,
    text: TextEngine,
    last_frame_wall: Option<f64>,
    idle_bg_time: f64,
    overview_text_restore_progress: f64,
    has_printed_content: bool,
    entrance_start_time: Option<f64>,
}

impl Default for FumeState {
    fn default() -> Self {
        Self {
            initialized: false,
            article_key: 0,
            article: None,
            background_key: 0,
            background: BackgroundScene::default(),
            overview_camera: None,
            camera: CameraState::default(),
            text: TextEngine::new(),
            last_frame_wall: None,
            idle_bg_time: 0.0,
            overview_text_restore_progress: 0.0,
            has_printed_content: false,
            entrance_start_time: None,
        }
    }
}

/// The motion wrapper in the original starts at 0.985 and eases out to 1 over 0.45 s once the first
/// block starts printing; this maps a stage view through that scale about the viewport centre.
fn with_entrance(view: View, viewport: Viewport, scale: f64) -> View {
    if (scale - 1.0).abs() <= f64::EPSILON {
        return view;
    }
    let center_x = viewport.width * 0.5;
    let center_y = viewport.height * 0.5;
    View {
        scale: view.scale * scale,
        offset_x: center_x + (view.offset_x - center_x) * scale,
        offset_y: center_y + (view.offset_y - center_y) * scale,
    }
}

/// Geometry-affecting layout inputs, so a tuning change that only affects glow colour does not
/// rebuild the article or resync the camera.
fn layout_key(scene: &Scene<'_>, viewport: Viewport, tuning: &Tuning) -> u64 {
    let mut hasher = DefaultHasher::new();
    viewport.width.round().to_bits().hash(&mut hasher);
    viewport.height.round().to_bits().hash(&mut hasher);
    scene.typography.fingerprint().hash(&mut hasher);
    scene.theme.name.hash(&mut hasher);
    scene.font_scale.to_bits().hash(&mut hasher);
    tuning.hero_scale.to_bits().hash(&mut hasher);
    scene.lyrics.lines.len().hash(&mut hasher);
    for line in &scene.lyrics.lines {
        line.start.to_bits().hash(&mut hasher);
        line.end.to_bits().hash(&mut hasher);
        line.text.hash(&mut hasher);
        line.words.len().hash(&mut hasher);
        line.is_chorus.hash(&mut hasher);
    }
    hasher.finish()
}

fn background_key(scene: &Scene<'_>, viewport: Viewport, article_key: u64) -> u64 {
    let mut hasher = DefaultHasher::new();
    article_key.hash(&mut hasher);
    scene.seed.hash(&mut hasher);
    scene.theme.name.hash(&mut hasher);
    viewport.width.to_bits().hash(&mut hasher);
    viewport.height.to_bits().hash(&mut hasher);
    hasher.finish()
}

/// `overviewStartTime`: half-way through the last renderable line's render window, or never.
fn overview_start_time(lines: &[Line]) -> f64 {
    match lines.iter().rev().find(|line| !line.text.trim().is_empty()) {
        Some(line) => {
            let render_end = RenderHints::of(line).render_end;
            line.start + (render_end - line.start).max(0.0) * 0.5
        }
        None => f64::INFINITY,
    }
}

impl FumeState {
    pub fn render(&mut self, scene: &Scene<'_>, frame: &mut Frame, size: Size) {
        let tuning = Tuning::read(&scene.tuning);
        let viewport = Viewport { width: f64::from(size.width), height: f64::from(size.height) };
        let now = crate::clock::wall_ms();
        let paused = scene.paused;

        // The original rAF loop clamps the frame delta and restarts at 1/60 s after a pause
        // (its effect tears down the loop and resets `lastFrameAt`). While paused it schedules no
        // frames, so the picture stays frozen; we skip the camera step instead of stepping once.
        let dt = if paused {
            self.last_frame_wall = None;
            0.0
        } else {
            let frame_dt = match self.last_frame_wall {
                Some(last) => clamp((now - last) / 1000.0, 1.0 / 240.0, 0.05),
                None => 1.0 / 60.0,
            };
            self.last_frame_wall = Some(now);
            frame_dt
        };

        let fonts = resolve_fonts(scene.typography);
        let key = layout_key(scene, viewport, &tuning);
        if !self.initialized || key != self.article_key {
            self.initialized = true;
            self.article_key = key;
            let article = if viewport.width > 0.0 && viewport.height > 0.0 && !scene.lyrics.lines.is_empty() {
                let input = LayoutInput {
                    theme_name: scene.theme.name.as_ref(),
                    body_font: fonts.shape(Variant::Body),
                    hero_font: fonts.shape(Variant::Hero),
                    lyrics_font_scale: f64::from(scene.font_scale),
                    hero_scale: tuning.hero_scale,
                };
                build_article_layout(&scene.lyrics.lines, viewport, &input, &mut self.text)
            } else {
                None
            };
            self.overview_camera = article.as_ref().map(|article| resolve_article_overview_camera(article, viewport));
            sync_camera_to_article(&mut self.camera, article.as_ref());
            self.has_printed_content = false;
            self.entrance_start_time = None;
            self.article = article;
        }

        let bg_key = background_key(scene, viewport, self.article_key);
        if bg_key != self.background_key {
            self.background_key = bg_key;
            let world = match self.article.as_ref() {
                Some(article) => (article.width, article.height),
                None => ((viewport.width * 1.8).max(viewport.width), (viewport.height * 1.8).max(viewport.height)),
            };
            let seed = format!("{}:{}", scene.seed, scene.theme.name);
            let paper_bounds = self.article.as_ref().map(|article| &article.paper_bounds);
            self.background = build_background_scene(viewport, world, paper_bounds, &seed);
        }

        if self.article.is_none() {
            if !scene.static_mode {
                if !paused {
                    self.idle_bg_time = scene.time + now * 0.00018;
                }
                let view = View {
                    scale: 1.0,
                    offset_x: viewport.width * 0.5 - self.background.width * 0.5,
                    offset_y: viewport.height * 0.5 - self.background.height * 0.5,
                };
                draw_background(
                    frame,
                    &self.background,
                    scene.theme,
                    self.idle_bg_time,
                    scene.audio,
                    None,
                    tuning.shape_opacity * 2.0,
                    &view,
                );
            }
            return;
        }
        let Some(article) = self.article.as_ref() else { return };

        let overview_start = overview_start_time(&scene.lyrics.lines);
        let line_index = scene.lyrics.line_at(scene.time).map_or(-1, |index| index as i32);
        if !paused {
            let result = step_camera(
                &mut self.camera,
                &CameraStepInput {
                    article,
                    time: scene.time,
                    now,
                    dt,
                    line_index,
                    viewport,
                    overview_camera: self.overview_camera,
                    overview_start_time: overview_start,
                    camera_speed: tuning.speed,
                    camera_tracking_mode: tuning.tracking,
                    static_mode: scene.static_mode,
                    animation_intensity: scene.theme.intensity,
                },
            );
            self.overview_text_restore_progress = result.overview_text_restore_progress;
        }
        let overview_text_restore_progress = self.overview_text_restore_progress;
        let camera = self.camera.camera();
        if !self.has_printed_content && scene.time >= article.first_renderable_start_time {
            self.has_printed_content = true;
            self.entrance_start_time = Some(scene.time);
        }
        let entrance_scale = if self.has_printed_content {
            match self.entrance_start_time {
                Some(start) => crate::tween(0.985, 1.0, scene.time - start, 0.45, crate::Ease::OUT),
                None => 1.0,
            }
        } else {
            0.985
        };

        if !scene.static_mode {
            let background_view =
                resolve_background_view(self.background.width, self.background.height, &camera, viewport);
            let view = with_entrance(
                View {
                    scale: background_view.background_scale,
                    offset_x: viewport.width * 0.5
                        - background_view.background_camera_x * background_view.background_scale,
                    offset_y: viewport.height * 0.5
                        - background_view.background_camera_y * background_view.background_scale,
                },
                viewport,
                entrance_scale,
            );
            let parallax = Parallax {
                camera_x: background_view.background_camera_x,
                camera_y: background_view.background_camera_y,
                origin_x: background_view.background_center_x,
                origin_y: background_view.background_center_y,
                strength: 0.72,
            };
            draw_background(
                frame,
                &self.background,
                scene.theme,
                scene.time,
                scene.audio,
                Some(&parallax),
                tuning.shape_opacity * 2.0,
                &view,
            );
        }

        let text_view = with_entrance(
            View {
                scale: camera.scale,
                offset_x: viewport.width * 0.5 - camera.x * camera.scale,
                offset_y: viewport.height * 0.5 - camera.y * camera.scale,
            },
            viewport,
            entrance_scale,
        );
        let (active_glow_boost, passed_glow_base) = resolve_fume_glow_bases(scene.theme.intensity, tuning.glow);
        let passed_fade_duration = resolve_fume_passed_fade_duration(&scene.lyrics.lines, tuning.hold);
        for block in &article.blocks {
            if !is_block_on_screen(block, &camera, viewport) {
                continue;
            }
            let next_line_start = scene.lyrics.lines.get(block.source_line_index + 1).map(|line| line.start);
            let timing = resolve_block_timing(block, scene.time, next_line_start, tuning.hold);
            if paint_block_if_static(
                frame,
                block,
                &timing,
                &fonts,
                &text_view,
                scene.theme,
                passed_glow_base,
                passed_fade_duration,
                overview_text_restore_progress,
                scene.time,
            ) {
                continue;
            }
            let params = LiveParams {
                time: scene.time,
                theme: scene.theme,
                glow_intensity: tuning.glow,
                active_glow_boost,
                passed_glow_base,
                show_print_stamp: !tuning.hide_print,
            };
            paint_live_block(frame, block, &timing, &params, &fonts, &text_view);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use folia_core::Word;

    fn line(text: &str, start: f64, end: f64, words: &[(&str, f64, f64)]) -> Line {
        Line {
            words: words
                .iter()
                .map(|(text, start, end)| Word { text: (*text).to_owned(), start: *start, end: *end })
                .collect(),
            start,
            end,
            text: text.to_owned(),
            ..Line::default()
        }
    }

    #[test]
    fn entrance_scale_maps_the_view_about_the_viewport_center() {
        let view = View { scale: 2.0, offset_x: 10.0, offset_y: 20.0 };
        let viewport = Viewport { width: 100.0, height: 200.0 };
        let scaled = with_entrance(view, viewport, 0.5);
        assert_eq!(scaled.scale, 1.0);
        assert_eq!(scaled.offset_x, 30.0);
        assert_eq!(scaled.offset_y, 60.0);
        assert_eq!(with_entrance(view, viewport, 1.0), view);
    }

    #[test]
    fn overview_starts_halfway_through_the_last_renderable_line() {
        let lines = vec![line("first", 0.0, 1.0, &[]), line("   ", 1.0, 2.0, &[]), line("last", 2.0, 4.0, &[])];
        let start = overview_start_time(&lines);
        let render_end = RenderHints::of(&lines[2]).render_end;
        assert!((start - (2.0 + (render_end - 2.0) * 0.5)).abs() < 1e-12);
        assert!(overview_start_time(&[line("   ", 0.0, 1.0, &[])]).is_infinite());
        assert!(overview_start_time(&[]).is_infinite());
    }
}
