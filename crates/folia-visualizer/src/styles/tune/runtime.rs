// The faithful Tune runtime: 30 fps scene grid, character mood/pet clocks, Pixi-equivalent
// background/banner layers and the upstream refresh/swap/seek behaviour.

use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

use folia_core::{AnimationIntensity, Theme};
use iced::widget::canvas::{Frame, Image};
use iced::widget::image::{FilterMethod, Handle};
use iced::{Point, Rectangle, Size};

use super::actor::paint_actor;
use super::character::Character;
use super::decorations::{accents, decorate};
use super::effects::draw_effects;
use super::grid::Grid;
use super::keywords::Tones;
use super::lyrics::{
    LyricEntry, LyricPlan, PixelFont, PreparedLine, clear_lyrics, layout_lyrics, plan_lyrics, prepare_lyrics,
};
use super::mood::{Cue, Hearing, MoodFrame, MoodKind, MoodState, Pose, REST, lyric_cues};
use super::pet::{Doing, LineCue, PetInput, PetState};
use super::render::{
    AsciiAtlas, BackgroundJob, Palette, build_ascii_atlas, paint_banner, palette_from_theme, render_background,
};
use super::scenes::draw_scene;
use super::stage::{Act, Stage, act_at};
use super::tricks::perform;
use super::{SceneChoice, TuneTuning, scene_id};
use crate::Scene;

const SCENE_FPS: f64 = 30.0;
const TUNE_WEIGHT: u16 = 500;
const FONT_ASSET: &str = "fusion-pixel-10px.fpx";

struct BannerTexture {
    width: u32,
    height: u32,
    handle: Handle,
}

struct BackgroundTile {
    handle: Handle,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
}

struct BackgroundImage {
    tiles: Vec<BackgroundTile>,
    width: u32,
    height: u32,
}

const TILE_WIDTH: u32 = 960;
const TILE_HEIGHT: u32 = 540;

pub struct Runtime {
    initialized: bool,
    last_wall: Option<Instant>,
    since: f64,
    elapsed: f64,
    walk: f64,
    holding: bool,
    force_frame: bool,
    was_paused: bool,
    was_static: bool,
    paused_now: f64,

    key: String,
    cols: i32,
    rows: i32,
    top: i32,
    grid: Option<Grid>,
    back: Option<Grid>,
    plan: Option<LyricPlan>,

    font: Option<Rc<PixelFont>>,
    atlas: Option<AsciiAtlas>,
    assets_checked: bool,

    song_key: u64,
    seed_text: String,
    prepared: Vec<PreparedLine>,
    cues: Vec<Cue>,

    character: Character,
    scene_choice: SceneChoice,
    keyword_colors: bool,
    theme: Option<Theme>,
    palette: Palette,
    tones: Option<Tones>,
    banner_tones_key: String,

    scene: usize,
    previous: usize,
    changed: Option<Instant>,
    mood: MoodState,
    pet: PetState,
    pet_now: f64,

    background: Option<BackgroundImage>,
    banners: HashMap<usize, BannerTexture>,
}

impl Default for Runtime {
    fn default() -> Self {
        Self {
            initialized: false,
            last_wall: None,
            since: f64::INFINITY,
            elapsed: 0.0,
            walk: 0.0,
            holding: false,
            force_frame: true,
            was_paused: false,
            was_static: false,
            paused_now: f64::NAN,
            key: String::new(),
            cols: 1,
            rows: 1,
            top: 0,
            grid: None,
            back: None,
            plan: None,
            font: None,
            atlas: None,
            assets_checked: false,
            song_key: 0,
            seed_text: String::new(),
            prepared: Vec::new(),
            cues: Vec::new(),
            character: Character::Original,
            scene_choice: SceneChoice::Auto,
            keyword_colors: true,
            theme: None,
            palette: Palette { paper: [0.0; 3], ink: [1.0; 3], light: false },
            tones: None,
            banner_tones_key: String::new(),
            scene: usize::MAX,
            previous: 0,
            changed: None,
            mood: MoodState::new(),
            pet: PetState::new(0),
            pet_now: 0.0,
            background: None,
            banners: HashMap::new(),
        }
    }
}

fn font_candidates() -> Vec<PathBuf> {
    let mut paths = vec![PathBuf::from("assets").join("tune").join(FONT_ASSET)];
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        paths.push(dir.join("assets").join("tune").join(FONT_ASSET));
        if let Some(parent) = dir.parent() {
            paths.push(parent.join("assets").join("tune").join(FONT_ASSET));
        }
    }
    paths.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/tune").join(FONT_ASSET));
    paths
}

fn load_pixel_font() -> Option<Rc<PixelFont>> {
    for path in font_candidates() {
        if let Ok(bytes) = std::fs::read(&path)
            && let Some(font) = PixelFont::parse(&bytes)
        {
            return Some(Rc::new(font));
        }
    }
    None
}

fn mix_hash(mut hash: u64, value: u64) -> u64 {
    hash ^= value;
    hash = hash.wrapping_mul(0x100_0000_01b3);
    hash.rotate_left(11)
}

fn song_key(scene: &Scene<'_>) -> u64 {
    let mut hash = mix_hash(0xcbf2_9ce4_8422_2325, u64::from(crate::seed::hash(scene.seed)));
    hash = mix_hash(hash, scene.lyrics.lines.len() as u64);
    for line in &scene.lyrics.lines {
        hash = mix_hash(hash, u64::from(crate::seed::hash(&line.text)));
        hash = mix_hash(hash, line.start.to_bits());
        hash = mix_hash(hash, line.end.to_bits());
        for word in &line.words {
            hash = mix_hash(hash, u64::from(crate::seed::hash(&word.text)));
            hash = mix_hash(hash, word.start.to_bits());
            hash = mix_hash(hash, word.end.to_bits());
        }
    }
    hash
}

impl Runtime {
    fn ensure_assets(&mut self) -> bool {
        if !self.assets_checked {
            self.assets_checked = true;
            self.font = load_pixel_font();
            self.atlas = build_ascii_atlas(TUNE_WEIGHT);
        }
        self.font.is_some() && self.atlas.is_some()
    }

    fn pick(&mut self, next: usize) {
        if next == self.scene {
            return;
        }
        if self.scene != usize::MAX {
            self.previous = self.scene;
            self.changed = Some(Instant::now());
        }
        self.scene = next;
    }

    fn build_plan(&mut self) {
        let top = self.top;
        let next = match (self.grid.as_ref(), self.font.as_ref()) {
            (Some(grid), Some(font)) => Some(plan_lyrics(&self.prepared, grid, font.height(), top)),
            _ => None,
        };
        self.plan = next;
        self.banners.clear();
    }

    fn update_theme_and_tones(&mut self, scene: &Scene<'_>, tuning: &TuneTuning, force: &mut bool) {
        let theme_changed = self.theme.as_ref() != Some(scene.theme) || self.keyword_colors != tuning.keyword_colors;
        if theme_changed {
            self.theme = Some(scene.theme.clone());
            self.keyword_colors = tuning.keyword_colors;
            self.palette = palette_from_theme(scene.theme);
            let (paper, ink) = (scene.theme.background, scene.theme.primary);
            let tones = Tones::new(scene.theme, &scene.lyrics.lines, paper, ink, tuning.keyword_colors);
            if self.tones.as_ref().is_none_or(|old| old.key != tones.key) {
                self.tones = Some(tones);
            }
            *force = true;
        }
    }

    fn update_tuning(&mut self, scene: &Scene<'_>, tuning: &TuneTuning, force: &mut bool) {
        if tuning.character != self.character {
            self.character = tuning.character;
            *force = true;
        }
        if tuning.scene != self.scene_choice {
            self.scene_choice = tuning.scene;
            let next = scene_id(scene.seed, self.scene_choice);
            self.pick(next);
            *force = true;
        }
        if tuning.keyword_colors != self.keyword_colors {
            *force = true;
        }
    }

    fn swap_song(&mut self, scene: &Scene<'_>, now: f64, force: &mut bool) {
        self.song_key = song_key(scene);
        self.seed_text = scene.seed.to_owned();
        let Some(font) = self.font.clone() else { return };
        self.prepared = prepare_lyrics(&scene.lyrics.lines, &font);
        self.cues = lyric_cues(&scene.lyrics.lines);
        let pet_seed = crate::seed::hash(&format!("{}:pet", scene.seed));
        self.pet.reset(pet_seed);
        self.mood.reset();
        self.pet_now = now;
        self.tones = None;
        self.banners.clear();
        self.build_plan();
        if let Some(theme) = self.theme.clone() {
            let (paper, ink) = (theme.background, theme.primary);
            self.tones = Some(Tones::new(&theme, &scene.lyrics.lines, paper, ink, self.keyword_colors));
        }
        *force = true;
    }

    fn feel(
        &mut self,
        scene: &Scene<'_>,
        tuning: &TuneTuning,
        now: f64,
        dt: f64,
        active: i32,
    ) -> (Pose, f64, Option<Doing>) {
        let calm = scene.theme.intensity == AnimationIntensity::Calm;
        let (act, left) = act_at(self.scene, self.walk);
        let moved = if scene.static_mode {
            MoodFrame { pose: REST, beat: 0.0, hold: false, kind: MoodKind::Idle }
        } else {
            self.mood.step(
                &Hearing {
                    now,
                    dt: if scene.paused { 0.0 } else { dt },
                    power: 0.0,
                    bass: 0.0,
                    signal: false,
                    beats: None,
                    heard: now,
                    lift: 1.0,
                    calm,
                },
                &self.cues,
                act,
            )
        };
        if now < self.pet_now - 0.5 || now > self.pet_now + 3.0 {
            self.pet.seek();
        }
        self.pet_now = now;
        let hands = act.is_free();
        let line = if active >= 0 {
            scene
                .lyrics
                .lines
                .get(active as usize)
                .filter(|line| now >= line.start && now < line.end)
                .map(|line| LineCue { index: active as usize, text: line.text.as_str() })
        } else {
            None
        };
        let busy = moved.pose.air > 0
            || ((hands || act == Act::Guitar) && moved.kind == MoodKind::Jump)
            || (hands && (moved.kind == MoodKind::Wave || moved.pose.arms == super::mood::Arms::Point));
        let trick = self.pet.step(&PetInput {
            dt: if scene.paused { 0.0 } else { dt },
            act,
            left,
            standing: moved.kind != MoodKind::Sit,
            busy,
            calm,
            still: scene.static_mode,
            character: tuning.character.id(),
            line,
        });
        self.holding = moved.hold;
        let pose = perform(moved.pose, trick, hands);
        (pose, moved.beat, trick)
    }

    /// Draws one display frame. Returns false when the runtime assets are unavailable so the
    /// caller can draw the plain-text fallback.
    pub fn render(&mut self, scene: &Scene<'_>, frame: &mut Frame, size: Size) -> bool {
        if !self.ensure_assets() {
            return false;
        }
        let tuning = TuneTuning::read(&scene.tuning);
        let now_wall = Instant::now();
        let mut force = !self.initialized || self.force_frame;
        self.force_frame = false;
        let w = f64::from(size.width.max(1.0));
        let h = f64::from(size.height.max(1.0));
        let weight = TUNE_WEIGHT;
        let scale = f64::from(scene.font_scale).clamp(0.65, 1.35);
        let cell = (w / 380.0).max(h / 360.0).max(w.min(h) * scale / 120.0);
        let cols = ((w / cell).round().max(1.0)) as i32;
        let rows = ((h / (2.0 * cell)).round().max(1.0)) as i32;
        let top = 0;
        let key = format!("{cols}/{rows}/{weight}/{top}");
        self.update_theme_and_tones(scene, &tuning, &mut force);
        self.update_tuning(scene, &tuning, &mut force);
        if key != self.key {
            self.key = key;
            self.cols = cols;
            self.rows = rows;
            self.top = top;
            self.grid = Some(Grid::new(cols, rows));
            self.back = Some(Grid::new(cols, rows));
            self.build_plan();
            self.background = None;
            force = true;
        }
        let now = scene.time.max(0.0);
        let key_now = song_key(scene);
        if key_now != self.song_key || !self.initialized {
            self.swap_song(scene, now, &mut force);
            if self.scene == usize::MAX {
                self.scene = scene_id(scene.seed, tuning.scene);
            } else {
                let next = scene_id(scene.seed, tuning.scene);
                self.pick(next);
            }
        }
        // Pick also when the seed stayed the same but the scene choice changed.
        let next_scene = scene_id(scene.seed, self.scene_choice);
        self.pick(next_scene);

        let active = scene.lyrics.line_at(now).map_or(-1, |index| index as i32);
        let layout: Vec<LyricEntry> =
            self.plan.as_ref().map(|plan| layout_lyrics(plan, self.cols, now, active)).unwrap_or_default();

        let paused_changed = scene.paused != self.was_paused || scene.static_mode != self.was_static;
        if paused_changed {
            force = true;
        }
        self.was_paused = scene.paused;
        self.was_static = scene.static_mode;
        if scene.paused && (now - self.paused_now).abs() > 1e-6 {
            force = true;
        }
        self.paused_now = now;

        let delta = self.last_wall.map_or(0.0, |last| now_wall.saturating_duration_since(last).as_secs_f64().min(0.25));
        self.last_wall = Some(now_wall);

        let mut scene_too = false;
        let mut dt = 0.0;
        if scene.paused {
            scene_too = force || paused_changed;
        } else {
            self.since += delta;
            let due = self.since >= 1.0 / SCENE_FPS - 0.004 || force;
            if due {
                dt = if self.since.is_infinite() { 0.0 } else { self.since };
                if !scene.static_mode {
                    self.elapsed += dt;
                    if !self.holding {
                        self.walk += dt;
                    }
                }
                self.since = 0.0;
                scene_too = true;
            }
        }
        self.initialized = true;

        if scene_too {
            if scene.paused || scene.static_mode {
                self.changed = None;
            }
            let progress = self
                .changed
                .map_or(f64::INFINITY, |changed| now_wall.saturating_duration_since(changed).as_secs_f64() / 0.8);
            let (pose, beat, trick) = self.feel(scene, &tuning, now, dt, active);
            let Some(grid) = self.grid.as_mut() else { return false };
            let mut actor_stage: Stage = draw_scene(grid, self.scene, self.elapsed, self.walk, Some(pose), trick);
            decorate(grid, &actor_stage, self.character);
            draw_effects(grid, &actor_stage, self.character, beat);
            if progress < 1.0
                && let (Some(grid), Some(back)) = (self.grid.as_mut(), self.back.as_mut())
            {
                let old = draw_scene(back, self.previous, self.elapsed, self.walk, Some(REST), None);
                decorate(back, &old, self.character);
                grid.wipe(back, progress);
                if progress < 0.5 {
                    actor_stage = old;
                }
            }
            if let (Some(grid), Some(plan)) = (self.grid.as_mut(), self.plan.as_ref()) {
                let pad = 1 + (plan.speed / SCENE_FPS).ceil() as i32;
                clear_lyrics(grid, &layout, plan, plan.height, pad);
            }
            let outline = if self.palette.light {
                Some([
                    (self.palette.ink[0] * 255.0).round().clamp(0.0, 255.0) as u8,
                    (self.palette.ink[1] * 255.0).round().clamp(0.0, 255.0) as u8,
                    (self.palette.ink[2] * 255.0).round().clamp(0.0, 255.0) as u8,
                ])
            } else {
                None
            };
            let actor_paint = paint_actor(&actor_stage, beat, self.character, outline);
            let width_px = size.width.max(1.0).round() as u32;
            let height_px = size.height.max(1.0).round() as u32;
            if let (Some(grid), Some(atlas)) = (self.grid.as_ref(), self.atlas.as_ref()) {
                let pixels = render_background(&BackgroundJob {
                    grid,
                    width: width_px,
                    height: height_px,
                    palette: self.palette,
                    accent: accents(self.character),
                    prism: self.character == Character::Gemini,
                    atlas,
                    actor: Some((&actor_paint, &actor_stage)),
                });
                let mut tiles = Vec::new();
                let mut ty = 0;
                while ty < height_px {
                    let th = (height_px - ty).min(TILE_HEIGHT);
                    let mut tx = 0;
                    while tx < width_px {
                        let tw = (width_px - tx).min(TILE_WIDTH);
                        let mut tile_pixels = Vec::with_capacity((tw * th * 4) as usize);
                        for row in 0..th {
                            let start = (((ty + row) * width_px + tx) * 4) as usize;
                            tile_pixels.extend_from_slice(&pixels[start..start + (tw * 4) as usize]);
                        }
                        tiles.push(BackgroundTile {
                            handle: Handle::from_rgba(tw, th, tile_pixels),
                            x: tx,
                            y: ty,
                            width: tw,
                            height: th,
                        });
                        tx += TILE_WIDTH;
                    }
                    ty += TILE_HEIGHT;
                }
                self.background = Some(BackgroundImage { tiles, width: width_px, height: height_px });
            }
        }

        if let Some(background) = &self.background {
            let scale_x = size.width / background.width as f32;
            let scale_y = size.height / background.height as f32;
            for tile in &background.tiles {
                let rect = Rectangle::new(
                    Point::new(tile.x as f32 * scale_x, tile.y as f32 * scale_y),
                    Size::new(tile.width as f32 * scale_x, tile.height as f32 * scale_y),
                );
                let mut image = Image::new(tile.handle.clone());
                image.filter_method = FilterMethod::Nearest;
                frame.draw_image(rect, image);
            }
        }
        self.draw_lyrics(layout, size, frame);
        true
    }

    fn draw_lyrics(&mut self, layout: Vec<LyricEntry>, size: Size, frame: &mut Frame) {
        let Some(plan) = self.plan.as_ref() else { return };
        let Some(tones) = self.tones.as_ref() else { return };
        if tones.key != self.banner_tones_key {
            self.banner_tones_key = tones.key.clone();
            self.banners.clear();
        }
        for entry in &layout {
            if !self.banners.contains_key(&entry.item)
                && let Some(item) = plan.items.get(entry.item)
            {
                let (width, height, pixels) = paint_banner(item, plan.height, tones);
                let handle = Handle::from_rgba(width, height, pixels);
                self.banners.insert(entry.item, BannerTexture { width, height, handle });
            }
        }
        let cell_width = size.width / self.cols as f32;
        let cell_height = size.height / self.rows as f32;
        let scale_x = cell_width / 4.0;
        let scale_y = cell_height / 2.0 / 4.0;
        for entry in &layout {
            let Some(item) = plan.items.get(entry.item) else { continue };
            let Some(texture) = self.banners.get(&entry.item) else { continue };
            let x = (entry.left * f64::from(cell_width)) as f32;
            let y = item.y as f32 * cell_height;
            let width = texture.width as f32 * scale_x;
            let height = texture.height as f32 * scale_y;
            let _ = (width, height);
            let split = if entry.lit < 0 {
                0.0
            } else if entry.lit as usize >= item.letters.len() {
                item.width + 1.0
            } else {
                item.letters.get(entry.lit as usize).map_or(0.0, |letter| letter.offset)
            };
            let full_width = (item.width + 1.0) as f32 * cell_width;
            let full_height = plan.height as f32 * cell_height;
            let full_rect = Rectangle::new(Point::new(x, y), Size::new(full_width, full_height));
            if split > 0.0 {
                let clip = Rectangle::new(Point::new(x, y), Size::new(split as f32 * cell_width, full_height));
                frame.with_clip(clip, |inner| {
                    let mut image = Image::new(texture.handle.clone());
                    image.filter_method = FilterMethod::Nearest;
                    image.opacity = 1.0;
                    inner.draw_image(full_rect, image);
                });
            }
            if split < item.width + 1.0 {
                let start_x = x + split as f32 * cell_width;
                let clip = Rectangle::new(Point::new(start_x, y), Size::new(x + full_width - start_x, full_height));
                frame.with_clip(clip, |inner| {
                    let mut image = Image::new(texture.handle.clone());
                    image.filter_method = FilterMethod::Nearest;
                    image.opacity = entry.light as f32;
                    inner.draw_image(full_rect, image);
                });
            }
        }
    }
}
