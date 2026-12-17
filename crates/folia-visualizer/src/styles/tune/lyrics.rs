// Pixel lyrics, line wrapping, lane planning and banner placement, ported from upstream
// `tune/lyrics.ts` and `tune/lyricLayer.ts`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping, SwashCache, SwashContent};
use folia_core::{Line, Word};
use unicode_normalization::UnicodeNormalization;
use unicode_properties::{GeneralCategory, GeneralCategoryGroup, UnicodeGeneralCategory};

use super::grid::{Grid, js_round};

#[derive(Clone, Copy, Debug)]
pub struct Pixel {
    pub x: i32,
    pub row: i32,
    pub block: u8,
}

#[derive(Debug)]
pub struct Glyph {
    pub width: i32,
    pub pixels: Vec<Pixel>,
}

pub struct PixelFont {
    rows: usize,
    #[allow(dead_code)]
    baseline: u8,
    count: usize,
    codepoints: Vec<u32>,
    advances: Vec<u8>,
    data: Vec<u8>,
    cache: RefCell<HashMap<u32, Rc<Glyph>>>,
    fallback: RefCell<Option<SystemFallback>>,
}

struct SystemFallback {
    font_system: FontSystem,
    cache: SwashCache,
}

impl SystemFallback {
    fn rasterize(&mut self, ch: char, rows: usize, baseline: u8) -> Option<(i32, Vec<u16>)> {
        if rows > 32 {
            return None;
        }
        let baseline_px = f32::from(baseline);
        let metrics = Metrics::new(baseline_px, f32::from(baseline).max(rows as f32));
        let mut buffer = Buffer::new(&mut self.font_system, metrics);
        buffer.set_size(&mut self.font_system, Some(64.0), Some(rows as f32 + 32.0));
        let attrs = Attrs::new().family(Family::SansSerif);
        buffer.set_text(&mut self.font_system, &ch.to_string(), &attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(&mut self.font_system, false);
        let mut masks = vec![0u16; rows];
        let mut any = false;
        let mut line_width = 0.0_f32;
        for run in buffer.layout_runs() {
            line_width = line_width.max(run.line_w);
            for glyph in run.glyphs {
                let physical = glyph.physical((0.0, baseline_px - run.line_y), 1.0);
                let Some(image) = self.cache.get_image_uncached(&mut self.font_system, physical.cache_key) else {
                    continue;
                };
                if !matches!(image.content, SwashContent::Mask) {
                    continue;
                }
                let left = physical.x + image.placement.left;
                let top = baseline_px as i32 - image.placement.top;
                for gy in 0..image.placement.height as i32 {
                    let y = top + gy;
                    if y < 0 || y >= rows as i32 {
                        continue;
                    }
                    for gx in 0..image.placement.width as i32 {
                        let x = left + gx;
                        if !(0..16).contains(&x) {
                            continue;
                        }
                        let index = (gy as u32 * image.placement.width + gx as u32) as usize;
                        if image.data.get(index).copied().unwrap_or(0) > 110 {
                            masks[y as usize] |= 0x8000_u16 >> x;
                            any = true;
                        }
                    }
                }
            }
        }
        if any { Some((js_round(f64::from(line_width)).clamp(1, 16) + 1, masks)) } else { None }
    }
}

impl PixelFont {
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < 12 || bytes.get(0..4) != Some(b"FPX1".as_slice()) {
            return None;
        }
        let rows = *bytes.get(4)? as usize;
        let baseline = *bytes.get(5)?;
        let count = u32::from_le_bytes(bytes.get(8..12)?.try_into().ok()?) as usize;
        let minimum = 12usize.checked_add(count.checked_mul(5 + rows * 2)?)?;
        if bytes.len() < minimum {
            return None;
        }
        let mut codepoints = Vec::with_capacity(count);
        for index in 0..count {
            let at = 12 + index * 4;
            codepoints.push(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
        }
        let adv_start = 12 + count * 4;
        let advances = bytes.get(adv_start..adv_start + count)?.to_vec();
        Some(Self {
            rows,
            baseline,
            count,
            codepoints,
            advances,
            data: bytes.to_vec(),
            cache: RefCell::new(HashMap::new()),
            fallback: RefCell::new(None),
        })
    }

    pub fn height(&self) -> i32 {
        self.rows.div_ceil(2) as i32
    }

    #[allow(dead_code)]
    pub fn rows(&self) -> usize {
        self.rows
    }

    #[allow(dead_code)]
    pub fn baseline(&self) -> u8 {
        self.baseline
    }

    fn bitmap(&self, glyph_index: usize, y: usize) -> u16 {
        if y >= self.rows {
            return 0;
        }
        let at = 12 + self.count * 5 + (glyph_index * self.rows + y) * 2;
        self.data.get(at..at + 2).and_then(|slice| slice.try_into().ok()).map_or(0, u16::from_le_bytes)
    }

    pub fn glyph(&self, ch: char) -> Rc<Glyph> {
        let code = ch as u32;
        if let Some(cached) = self.cache.borrow().get(&code) {
            return cached.clone();
        }
        let mut lo = 0usize;
        let mut hi = self.count;
        while lo < hi {
            let mid = (lo + hi) / 2;
            if self.codepoints[mid] < code {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        let found = lo < self.count && self.codepoints[lo] == code;
        let blank = !found
            && (ch.is_whitespace()
                || matches!(ch.general_category_group(), GeneralCategoryGroup::Mark)
                || ch.general_category() == GeneralCategory::Format);
        let mut drawn: Option<(i32, Vec<u16>)> = None;
        if !found && !blank {
            let mut slot = self.fallback.borrow_mut();
            if slot.is_none() {
                *slot = Some(SystemFallback { font_system: FontSystem::new(), cache: SwashCache::new() });
            }
            if let Some(fallback) = slot.as_mut() {
                drawn = fallback.rasterize(ch, self.rows, self.baseline);
            }
        }
        let width = if found {
            i32::from(self.advances[lo])
        } else if blank {
            if ch.is_whitespace() { 4 } else { 0 }
        } else if let Some((drawn_width, _)) = &drawn {
            *drawn_width
        } else {
            10
        };
        let bits = |y: usize| -> u16 {
            if found {
                return self.bitmap(lo, y);
            }
            if let Some((_, masks)) = &drawn {
                return masks.get(y).copied().unwrap_or(0);
            }
            if blank {
                return 0;
            }
            if y < 3 || y > self.rows - 3 {
                0
            } else if y == 3 || y == self.rows - 3 {
                0xff00
            } else {
                0x8100
            }
        };
        let mut pixels = Vec::new();
        let mut y = 0;
        while y < self.rows {
            let top = bits(y);
            let bottom = bits(y + 1);
            for x in 0..width {
                if x >= 16 {
                    break;
                }
                let mask = 0x8000_u16 >> x;
                let block = u8::from(top & mask != 0) + 2 * u8::from(bottom & mask != 0);
                if block > 0 {
                    pixels.push(Pixel { x, row: (y / 2) as i32, block: 252 + block });
                }
            }
            y += 2;
        }
        let glyph = Rc::new(Glyph { width, pixels });
        self.cache.borrow_mut().insert(code, glyph.clone());
        glyph
    }
}

#[derive(Clone, Debug)]
pub struct Letter {
    pub char: char,
    pub offset: f64,
    pub glyph: Rc<Glyph>,
    pub start_time: f64,
    pub at: Option<usize>,
}

#[derive(Clone, Debug)]
pub struct PreparedLine {
    pub index: usize,
    pub start: f64,
    pub end: f64,
    pub width: f64,
    pub letters: Vec<Letter>,
}

#[derive(Clone, Copy, Debug)]
struct GraphemeTiming {
    start_time: f64,
    end_time: f64,
}

fn split_graphemes(text: &str) -> Vec<String> {
    folia_lyrics::graphemes(text).into_iter().filter_map(|range| text.get(range).map(str::to_owned)).collect()
}

fn even_timings(text: &str, start: f64, end: f64) -> Vec<GraphemeTiming> {
    let graphemes = split_graphemes(text);
    if graphemes.is_empty() {
        return Vec::new();
    }
    let count = graphemes.len() as f64;
    let duration = (end - start).max(0.0);
    let unit = duration / count;
    (0..graphemes.len())
        .map(|index| GraphemeTiming {
            start_time: start + unit * index as f64,
            end_time: if index + 1 == graphemes.len() { end } else { start + unit * (index + 1) as f64 },
        })
        .collect()
}

fn find_sequence(source: &[String], target: &[String], from: usize) -> Option<usize> {
    if target.is_empty() {
        return Some(from);
    }
    if target.len() > source.len() {
        return None;
    }
    (from..=source.len() - target.len()).find(|&index| source[index..index + target.len()] == *target)
}

fn word_graphemes(word: &Word) -> Vec<String> {
    split_graphemes(&word.text)
}

fn line_grapheme_timings(line: &Line) -> Vec<GraphemeTiming> {
    let line_graphemes = split_graphemes(&line.text);
    if line_graphemes.is_empty() {
        return Vec::new();
    }
    if line.words.is_empty() {
        return even_timings(&line.text, line.start, line.end);
    }
    let mut timeline: Vec<Option<GraphemeTiming>> = vec![None; line_graphemes.len()];
    let mut cursor = 0usize;
    let mut last_resolved = line.start;
    for word in &line.words {
        let graphemes = word_graphemes(word);
        if graphemes.is_empty() {
            continue;
        }
        let matched = find_sequence(&line_graphemes, &graphemes, cursor);
        let start = matched.unwrap_or(cursor);
        let end = (start + graphemes.len()).min(line_graphemes.len());
        for gap in cursor..start.min(timeline.len()) {
            timeline[gap] = Some(GraphemeTiming { start_time: word.start, end_time: word.start });
        }
        let timings = even_timings(&word.text, word.start, word.end);
        for local in 0..end.saturating_sub(start) {
            let timing = timings.get(local).copied().or_else(|| {
                graphemes.get(local).and_then(|grapheme| even_timings(grapheme, word.start, word.end).first().copied())
            });
            let Some(timing) = timing else { continue };
            if start + local < timeline.len() {
                timeline[start + local] = Some(timing);
            }
            last_resolved = last_resolved.max(timing.end_time);
        }
        cursor = cursor.max(end);
    }
    for slot in &mut timeline {
        if slot.is_none() {
            *slot = Some(GraphemeTiming { start_time: last_resolved, end_time: last_resolved });
        }
    }
    timeline.into_iter().flatten().collect()
}

pub fn prepare_lyrics(lines: &[Line], font: &PixelFont) -> Vec<PreparedLine> {
    let mut prepared = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        if line.text.chars().all(|c| matches!(c, '.' | '…' | '。') || c.is_whitespace()) {
            continue;
        }
        let timings = line_grapheme_timings(line);
        let graphemes = split_graphemes(&line.text);
        let mut letters = Vec::new();
        let mut width = 0.0_f64;
        let mut cursor = 0usize;
        for (grapheme_index, char) in graphemes.iter().enumerate() {
            let start_time = timings.get(grapheme_index).map_or(line.start, |timing| timing.start_time);
            let found = line.text.get(cursor..).and_then(|rest| rest.find(char.as_str())).map(|at| cursor + at);
            if let Some(at) = found {
                cursor = at + char.len();
            }
            let normalized: String = char.nfc().collect();
            for glyph_char in normalized.chars() {
                let glyph = font.glyph(glyph_char);
                let offset = width;
                width += f64::from(glyph.width);
                letters.push(Letter { char: glyph_char, offset, glyph, start_time, at: found });
            }
        }
        prepared.push(PreparedLine { index, start: line.start, end: line.end, width, letters });
    }
    prepared
}

fn is_space(ch: char) -> bool {
    ch.is_whitespace()
}

fn is_closing(ch: char) -> bool {
    matches!(
        ch,
        '，' | '。'
            | '、'
            | '！'
            | '？'
            | '：'
            | '；'
            | ','
            | '.'
            | '!'
            | '?'
            | ':'
            | ';'
            | ')'
            | ']'
            | '}'
            | '）'
            | '】'
            | '」'
            | '』'
            | '》'
            | '〉'
            | '…'
            | '~'
            | '〜'
            | 'ー'
            | 'っ'
            | 'ッ'
    )
}

fn is_opening(ch: char) -> bool {
    matches!(ch, '(' | '[' | '{' | '（' | '【' | '「' | '『' | '《' | '〈')
}

fn wide(ch: char) -> bool {
    ch as u32 >= 0x2e80
}

fn breakable(letters: &[Letter], i: usize) -> bool {
    let before = letters[i - 1].char;
    let after = letters[i].char;
    if is_space(after) || is_closing(after) || is_opening(before) {
        return false;
    }
    is_space(before) || wide(before) || wide(after)
}

pub fn wrap_line(line: &PreparedLine, max: f64) -> Vec<PreparedLine> {
    if line.width <= max || line.letters.len() < 2 || max < 1.0 {
        return vec![line.clone()];
    }
    let mut cuts: Vec<usize> = Vec::new();
    let mut from = 0usize;
    while from < line.letters.len() - 1 && line.width - line.letters[from].offset > max {
        let rest = line.width - line.letters[from].offset;
        let ideal = line.letters[from].offset + rest / (rest / max).ceil();
        let mut best: Option<usize> = None;
        for i in from + 1..line.letters.len() {
            let offset = line.letters[i].offset;
            if offset - line.letters[from].offset > max {
                break;
            }
            if breakable(&line.letters, i)
                && best.is_none_or(|best| (offset - ideal).abs() < (line.letters[best].offset - ideal).abs())
            {
                best = Some(i);
            }
        }
        let mut best = best.unwrap_or_else(|| {
            let mut fallback = from + 1;
            while fallback + 1 < line.letters.len()
                && line.letters[fallback + 1].offset - line.letters[from].offset <= max
            {
                fallback += 1;
            }
            fallback
        });
        if best <= from {
            best = from + 1;
        }
        cuts.push(best);
        from = best;
    }
    let mut bounds = vec![0usize];
    bounds.extend(cuts);
    bounds.push(line.letters.len());
    let mut parts = Vec::new();
    for k in 0..bounds.len() - 1 {
        let mut start = bounds[k];
        let mut end = bounds[k + 1];
        while start < end && is_space(line.letters[start].char) {
            start += 1;
        }
        while end > start && is_space(line.letters[end - 1].char) {
            end -= 1;
        }
        if start == end {
            continue;
        }
        let left = line.letters[start].offset;
        let letters: Vec<Letter> = line.letters[start..end]
            .iter()
            .map(|letter| Letter { offset: letter.offset - left, ..letter.clone() })
            .collect();
        let Some(last) = letters.last() else { continue };
        parts.push(PreparedLine {
            index: line.index,
            start: if k > 0 { letters[0].start_time } else { line.start },
            end: if end < line.letters.len() { line.letters[end].start_time } else { line.end },
            width: last.offset + f64::from(last.glyph.width),
            letters,
        });
    }
    parts
}

#[derive(Clone, Debug)]
pub struct Banner {
    pub index: usize,
    pub start: f64,
    pub end: f64,
    pub width: f64,
    pub letters: Vec<Letter>,
    pub spawn: f64,
    pub y: i32,
    pub lane: usize,
    pub exit: f64,
}

#[derive(Clone, Debug)]
pub struct LyricPlan {
    pub items: Vec<Banner>,
    pub by_index: HashMap<usize, Vec<usize>>,
    pub speed: f64,
    pub height: i32,
    pub lanes: usize,
}

const CATCH_UP: f64 = 0.6;
const GLIDE: f64 = 0.75;
const GAP: f64 = 4.0;

fn margin_of(cols: i32) -> i32 {
    js_round(f64::from(cols) * 0.04).max(2)
}

fn smooth(k: f64) -> f64 {
    k * k * (3.0 - 2.0 * k)
}

fn late_of(item: &Banner, cols: f64, speed: f64) -> f64 {
    let margin = f64::from(margin_of(cols as i32));
    0.0_f64.max(cols - (item.start - item.spawn) * speed - margin.max(cols - item.width - margin))
}

fn caught_up(item: &Banner, now: f64, cols: f64, speed: f64) -> f64 {
    let late = late_of(item, cols, speed);
    let glide = CATCH_UP.max(late / cols * GLIDE);
    late * smooth(((now - item.start + glide) / glide).clamp(0.0, 1.0))
}

fn sung_count(item: &Banner, now: f64) -> usize {
    let mut count = 0;
    while count < item.letters.len() && item.letters[count].start_time <= now {
        count += 1;
    }
    count
}

pub fn sung_left(item: &Banner, now: f64, cols: f64, speed: f64) -> f64 {
    let drift = cols - (now - item.spawn) * speed - caught_up(item, now, cols, speed);
    let duration = (item.end - item.start).max(0.001);
    let progress = ((now - item.start) / (duration * 0.9)).clamp(0.0, 1.0);
    let target =
        if item.width > cols * 0.3 { cols * 0.7 - (item.width - cols * 0.3) * progress } else { f64::INFINITY };
    let count = sung_count(item, now);
    if item.letters.is_empty() {
        return drift;
    }
    let letter = if count > 0 && count <= item.letters.len() { &item.letters[count - 1] } else { &item.letters[0] };
    let right = cols - letter.offset - f64::from(letter.glyph.width);
    (-letter.offset).max(drift.min(target).min(right))
}

fn left_of(item: &Banner, now: f64, cols: f64, speed: f64) -> f64 {
    if now < item.start {
        return cols - (now - item.spawn) * speed - caught_up(item, now, cols, speed);
    }
    if now < item.end {
        return sung_left(item, now, cols, speed);
    }
    item.exit - (now - item.end) * speed
}

pub fn plan_lyrics(song: &[PreparedLine], grid: &Grid, height: i32, top: i32) -> LyricPlan {
    let cols = grid.cols;
    let rows = grid.rows;
    let margin = margin_of(cols);
    let first = ((f64::from(rows) * 0.06).ceil() as i32).max(top);
    let band = ((f64::from(rows) * 0.35).floor() as i32 - first).max(0);
    let lanes = ((f64::from(band) + 2.0) / (f64::from(height) + 2.0)).floor().clamp(1.0, 3.0) as usize;
    let pitch = (height + 1).max((f64::from(band) / lanes as f64).floor() as i32);
    let mut available = vec![f64::NEG_INFINITY; lanes];
    let banners: Vec<PreparedLine> =
        song.iter().flat_map(|line| wrap_line(line, f64::from(cols - 2 * margin))).collect();
    let total: f64 = banners.iter().map(|line| line.width + 8.0).sum();
    let span = if banners.is_empty() { 8.0 } else { banners[banners.len() - 1].start - banners[0].start + 8.0 };
    let speed = (f64::from(cols) * 3.0 / 13.0).min((f64::from(cols) / 13.0).max(total * 1.15 / span / lanes as f64));
    let mut items: Vec<Banner> = Vec::with_capacity(banners.len());
    for line in banners {
        let lead = (0.3 * f64::from(cols)).max((line.width + f64::from(margin)).min(f64::from(cols)));
        let desired = line.start - lead / speed;
        let lane = available.iter().enumerate().min_by(|a, b| a.1.total_cmp(b.1)).map_or(0, |(index, _)| index);
        let spawn = desired.max(available[lane]);
        let y = first + lane as i32 * pitch + ((pitch - height) / 2).max(0);
        let mut item = Banner {
            index: line.index,
            start: line.start,
            end: line.end,
            width: line.width,
            letters: line.letters,
            spawn,
            y,
            lane,
            exit: 0.0,
        };
        let after = spawn + (item.width + 8.0) / speed;
        available[lane] = after.min((after - late_of(&item, f64::from(cols), speed) / speed).max(item.start));
        item.exit = sung_left(&item, item.end, f64::from(cols), speed);
        items.push(item);
    }
    let mut by_index: HashMap<usize, Vec<usize>> = HashMap::new();
    for (index, item) in items.iter().enumerate() {
        by_index.entry(item.index).or_default().push(index);
    }
    LyricPlan { items, by_index, speed, height, lanes }
}

#[derive(Clone, Debug)]
pub struct LyricEntry {
    pub item: usize,
    pub left: f64,
    pub lit: i32,
    pub light: f64,
}

pub fn layout_lyrics(plan: &LyricPlan, cols: i32, now: f64, active: i32) -> Vec<LyricEntry> {
    let cols_f = f64::from(cols);
    let parts = plan.by_index.get(&(active.max(0) as usize));
    let mut current: Option<usize> = None;
    if active >= 0
        && let Some(parts) = parts
    {
        for &part in parts {
            if current.is_none() || plan.items[part].start <= now {
                current = Some(part);
            }
        }
    }
    let mut lanes: Vec<Vec<(usize, f64)>> = vec![Vec::new(); plan.lanes];
    for (index, item) in plan.items.iter().enumerate() {
        let left = left_of(item, now, cols_f, plan.speed);
        if left > 2.0 * cols_f || left + item.width < -cols_f {
            continue;
        }
        lanes[item.lane].push((index, left));
    }
    let mut layout = Vec::new();
    for lane in &mut lanes {
        if lane.len() >= 2 {
            for i in (0..lane.len() - 1).rev() {
                if lane[i + 1].1 < cols_f {
                    let limit = lane[i + 1].1 - plan.items[lane[i].0].width - GAP;
                    if limit < lane[i].1 {
                        lane[i].1 = limit;
                    }
                }
            }
        }
        for &(index, left) in lane.iter() {
            let item = &plan.items[index];
            if left >= cols_f || left + item.width < 0.0 {
                continue;
            }
            let sung = active >= 0 && item.index == active as usize;
            let lit = if sung && item.start <= now { sung_count(item, now) as i32 } else { -1 };
            let light = if sung { 0.5 } else { 0.3 };
            let entry = LyricEntry { item: index, left, lit, light };
            if current == Some(index) {
                layout.insert(0, entry);
            } else {
                layout.push(entry);
            }
        }
    }
    layout
}

pub fn clear_lyrics(grid: &mut Grid, layout: &[LyricEntry], plan: &LyricPlan, height: i32, pad: i32) {
    for entry in layout {
        let item = &plan.items[entry.item];
        for row in item.y - 1..item.y + height + 1 {
            if row < 0 || row >= grid.rows {
                continue;
            }
            let start = row * grid.cols + (entry.left.floor() as i32 - pad).max(0);
            let end = row * grid.cols + ((entry.left + item.width).ceil() as i32 + pad).min(grid.cols);
            if end > start {
                let from = (start * 4) as usize;
                let to = (end * 4) as usize;
                if let Some(slice) = grid.data.get_mut(from..to) {
                    slice.fill(0);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pixel_font_parses_the_bundled_asset() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/tune/fusion-pixel-10px.fpx");
        let bytes = std::fs::read(path);
        let Ok(bytes) = bytes else { return };
        let font = PixelFont::parse(&bytes);
        assert!(font.is_some(), "font must parse");
        let Some(font) = font else { return };
        assert_eq!(font.height() as usize, font.rows().div_ceil(2));
        assert!(font.glyph('あ').width > 0);
        assert!(font.glyph('A').pixels.iter().all(|pixel| pixel.block >= 253));
    }

    #[test]
    fn even_timeline_matches_the_upstream_even_split() {
        let timings = even_timings("abc", 1.0, 4.0);
        assert_eq!(timings.len(), 3);
        assert!((timings[0].start_time - 1.0).abs() < 1e-9);
        assert!((timings[2].end_time - 4.0).abs() < 1e-9);
        assert!((timings[1].start_time - 2.0).abs() < 1e-9);
    }
}
