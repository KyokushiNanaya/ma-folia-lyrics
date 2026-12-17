// Native CPU rendering of Metaphor's two-pass pipeline (`createMetaphorRuntime.ts`): build the
// additive ink field from glyph cells and planned shapes, run the develop shader over it, and
// present the developed RGBA image full-screen with iced canvas (tiled below the image upload
// threshold, like Tune).

use iced::widget::canvas::{Frame, Image};
use iced::widget::image::{FilterMethod, Handle};
use iced::{Font, Point, Rectangle, Size};

use super::camera::Pose;
use super::develop::{DevelopCache, DevelopParams, develop_into};
use super::field::{FieldParams, GlyphEntry, InkField, render_field};
use super::layout::{Glyph, Layout};
use super::palette::{Palette, RgbF, resolve_keyword_color};
use super::shapes::ShapeInstance;
use super::state::NoteEntry;
use super::text::TextEngine;

/// Cap per tile; 960x540 keeps each RGBA upload under iced's synchronous 2 MiB threshold.
const TILE_WIDTH: usize = 960;
const TILE_HEIGHT: usize = 540;

#[derive(Clone)]
pub struct FrameParams {
    pub palette: Palette,
    pub pose: Pose,
    pub still: bool,
    /// Safe playback time passed to glyph uniforms.
    pub safe_time: f64,
    /// Static-mode-frozen fluid time (cue start while still) for field/develop.
    pub fluid_time: f64,
    pub reveal: f64,
    pub melt: f64,
    pub pop: f64,
    pub flood: f64,
    /// `tuning.flow`.
    pub flow: f64,
    pub halftone: f64,
    pub grain: f64,
    /// Radians; already `30°` in static mode and the shot's angle otherwise.
    pub screen_angle: f64,
    /// `0.37` in static mode and the shot seed otherwise.
    pub seed: f64,
    /// `!still && shot.invert`; swaps paper and ink inside develop.
    pub invert: bool,
    pub pixel_ratio: f32,
    pub see_through: bool,
    pub lyric_font: Font,
    pub note_font: Font,
}

#[derive(Default)]
pub struct PaintBuffers {
    pub field: InkField,
    pub output: Vec<u8>,
    pub develop: DevelopCache,
}

fn to_f32(rgb: RgbF) -> [f32; 3] {
    [rgb[0] as f32, rgb[1] as f32, rgb[2] as f32]
}

fn lyric_entry(engine: &mut TextEngine, glyph: &Glyph, font: Font, palette: &Palette) -> GlyphEntry {
    let cell = engine.cell(font, &glyph.char, true);
    let tint = if glyph.accent {
        glyph
            .tint
            .as_deref()
            .map_or_else(|| to_f32(palette.accent), |color| to_f32(resolve_keyword_color(color, palette)))
    } else {
        [0.0; 3]
    };
    GlyphEntry {
        cell,
        x: glyph.x as f32,
        y: glyph.y as f32,
        size: glyph.size as f32,
        rot: glyph.rot as f32,
        t0: glyph.t0 as f32,
        seed: glyph.seed as f32,
        note: false,
        accent: glyph.accent,
        tint,
    }
}

fn note_entry(engine: &mut TextEngine, note: &NoteEntry, font: Font) -> GlyphEntry {
    let cell = engine.cell(font, &note.char, false);
    GlyphEntry {
        cell,
        x: note.x as f32,
        y: note.y as f32,
        size: note.size as f32,
        rot: note.rot as f32,
        t0: note.t0 as f32,
        seed: note.seed as f32,
        note: true,
        accent: false,
        tint: [0.0; 3],
    }
}

#[derive(Clone, Copy)]
struct Tile {
    x: usize,
    y: usize,
    width: usize,
    height: usize,
}

fn tile_rects(width: usize, height: usize) -> Vec<Tile> {
    let mut tiles = Vec::new();
    let mut y = 0usize;
    while y < height {
        let tile_height = (height - y).min(TILE_HEIGHT);
        let mut x = 0usize;
        while x < width {
            let tile_width = (width - x).min(TILE_WIDTH);
            tiles.push(Tile { x, y, width: tile_width, height: tile_height });
            x += tile_width;
        }
        y += tile_height;
    }
    tiles
}

#[allow(clippy::too_many_arguments)]
pub fn paint(
    frame: &mut Frame,
    size: Size,
    engine: &mut TextEngine,
    layout: &Layout,
    notes: &[NoteEntry],
    instances: &[ShapeInstance],
    params: &FrameParams,
    buffers: &mut PaintBuffers,
) {
    let width = f64::from(size.width.max(1.0));
    let height = f64::from(size.height.max(1.0));
    let ratio = if params.pixel_ratio.is_finite() && params.pixel_ratio > 1e-6 { params.pixel_ratio } else { 1.0 };
    let pixel_width = ((width * f64::from(ratio)).round().max(1.0)) as usize;
    let pixel_height = ((height * f64::from(ratio)).round().max(1.0)) as usize;
    let accent = to_f32(params.palette.accent);
    let flow = params.flow as f32;

    let field_params = FieldParams {
        pose: params.pose,
        camera_aspect: (width / height) as f32,
        width: pixel_width,
        height: pixel_height,
        fluid_time: params.fluid_time,
        flow,
        glyph_time: params.safe_time as f32,
        glyph_reveal: params.reveal as f32,
        glyph_melt: params.melt as f32,
        glyph_pop: params.pop as f32,
        accent,
    };

    let mut glyphs = Vec::with_capacity(layout.glyphs.len().saturating_add(notes.len()));
    for glyph in &layout.glyphs {
        glyphs.push(lyric_entry(engine, glyph, params.lyric_font, &params.palette));
    }
    for note in notes {
        glyphs.push(note_entry(engine, note, params.note_font));
    }
    render_field(&mut buffers.field, &field_params, &glyphs, instances);

    let flow_warp = if params.still { params.flow * 0.5 } else { params.flow };
    let develop_params = DevelopParams {
        res: [pixel_width as f32, pixel_height as f32],
        pixel_ratio: ratio,
        time: params.fluid_time as f32,
        flow: flow_warp as f32,
        grain: params.grain as f32,
        dot: (7.0 * params.halftone) as f32,
        angle: params.screen_angle as f32,
        flood: params.flood as f32,
        invert: if params.invert { 1.0 } else { 0.0 },
        seed: params.seed as f32,
        see_through: if params.see_through { 1.0 } else { 0.0 },
        paper: to_f32(params.palette.paper),
        ink: to_f32(params.palette.ink),
        accent,
        tone: to_f32(params.palette.tone),
    };
    let output_len = pixel_width.saturating_mul(pixel_height).saturating_mul(4);
    if buffers.output.len() < output_len {
        buffers.output.resize(output_len, 0);
    }
    develop_into(&buffers.field, &develop_params, &mut buffers.develop, &mut buffers.output[..output_len]);

    let scale_x = size.width / pixel_width as f32;
    let scale_y = size.height / pixel_height as f32;
    for tile in tile_rects(pixel_width, pixel_height) {
        let mut tile_pixels = Vec::with_capacity(tile.width * tile.height * 4);
        for row in 0..tile.height {
            let start = ((tile.y + row) * pixel_width + tile.x) * 4;
            let end = start + tile.width * 4;
            if let Some(slice) = buffers.output.get(start..end) {
                tile_pixels.extend_from_slice(slice);
            }
        }
        let handle = Handle::from_rgba(tile.width as u32, tile.height as u32, tile_pixels);
        let mut image = Image::new(handle);
        image.filter_method = FilterMethod::Linear;
        let rect = Rectangle::new(
            Point::new(tile.x as f32 * scale_x, tile.y as f32 * scale_y),
            Size::new(tile.width as f32 * scale_x, tile.height as f32 * scale_y),
        );
        frame.draw_image(rect, image);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_cover_the_output_without_exceeding_the_upload_cap() {
        let tiles = tile_rects(1920, 1080);
        assert_eq!(tiles.len(), 4);
        let mut covered = 0usize;
        for tile in &tiles {
            assert!(tile.width <= TILE_WIDTH && tile.height <= TILE_HEIGHT);
            assert!(tile.x + tile.width <= 1920 && tile.y + tile.height <= 1080);
            covered += tile.width * tile.height;
        }
        assert_eq!(covered, 1920 * 1080);
        let odd = tile_rects(961, 541);
        let area: usize = odd.iter().map(|tile| tile.width * tile.height).sum();
        assert_eq!(area, 961 * 541);
        assert!(odd.iter().all(|tile| tile.width <= TILE_WIDTH && tile.height <= TILE_HEIGHT));
    }

    #[test]
    fn palette_conversion_keeps_channel_order() {
        let rgb = to_f32([0.25, 0.5, 0.75]);
        assert_eq!(rgb, [0.25, 0.5, 0.75]);
    }
}
