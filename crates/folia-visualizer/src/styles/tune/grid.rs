// RGBA8 cell grid ported from upstream `tune/grid.ts`.
// R is the character code, G the light (0..255), B the accent strength.

pub fn js_round(value: f64) -> i32 {
    (value + 0.5).floor() as i32
}

pub fn js_sign(value: f64) -> f64 {
    if value > 0.0 {
        1.0
    } else if value < 0.0 {
        -1.0
    } else {
        0.0
    }
}

fn to_i32(value: f64) -> i32 {
    // Math.imul converts its operands with ToInt32.
    value as i32
}

/// Integer spatial noise anchored to the landscape during camera pans.
pub fn noise(x: f64, y: f64) -> f64 {
    let x = to_i32(x);
    let y = to_i32(y);
    let mut n = x.wrapping_mul(374_761_393).wrapping_add(y.wrapping_mul(668_265_263));
    n = (n ^ ((n as u32) >> 13) as i32).wrapping_mul(1_274_126_177);
    let bits = (n ^ ((n as u32) >> 16) as i32) as u32;
    f64::from(bits) / 4_294_967_296.0
}

pub fn terrain(x: f64, seed: f64) -> f64 {
    let i = x.floor();
    let f = x - i;
    let a = noise(i, seed);
    a + (noise(i + 1.0, seed) - a) * f * f * (3.0 - 2.0 * f)
}

#[derive(Clone, Debug)]
pub struct Grid {
    pub cols: i32,
    pub rows: i32,
    pub data: Vec<u8>,
    pub floor: i32,
    pub horizon: i32,
}

impl Grid {
    pub fn new(cols: i32, rows: i32) -> Self {
        let cols = cols.max(1);
        let rows = rows.max(1);
        Self {
            cols,
            rows,
            data: vec![0; (cols * rows * 4) as usize],
            floor: (f64::from(rows) * 0.74).floor() as i32,
            horizon: (f64::from(rows) * 0.56).floor() as i32,
        }
    }

    pub fn put(&mut self, x: i32, y: i32, ch: u8, light: f64, accent: f64) {
        if x < 0 || x >= self.cols || y < 0 || y >= self.rows {
            return;
        }
        let index = ((y * self.cols + x) * 4) as usize;
        let light = (light * 255.0).clamp(0.0, 255.0) as u8;
        let accent = (accent * 255.0).clamp(0.0, 255.0) as u8;
        self.data[index] = ch;
        self.data[index + 1] = light;
        self.data[index + 2] = accent;
        self.data[index + 3] = 255;
    }

    pub fn art(&mut self, x: i32, bottom: i32, lines: &[&str], light: f64) {
        let len = lines.len() as i32;
        for (row, line) in lines.iter().enumerate() {
            let y = bottom + row as i32 + 1 - len;
            for (col, byte) in line.bytes().enumerate() {
                self.put(x + col as i32, y, byte, light, 0.0);
            }
        }
    }

    pub fn wipe(&mut self, previous: &Grid, progress: f64) {
        if previous.cols != self.cols || previous.rows != self.rows {
            return;
        }
        for y in 0..self.rows {
            for x in 0..self.cols {
                if noise((x / 3) as f64, f64::from(y)) * 0.35 + f64::from(y) / f64::from(self.rows) * 0.65 < progress {
                    continue;
                }
                let index = ((y * self.cols + x) * 4) as usize;
                for channel in 0..4 {
                    self.data[index + channel] = previous.data[index + channel];
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_matches_the_upstream_integer_formula() {
        let value = noise(3.0, 7.0);
        assert!((0.0..1.0).contains(&value));
        let n = 3_i32.wrapping_mul(374_761_393).wrapping_add(7_i32.wrapping_mul(668_265_263));
        let n = (n ^ ((n as u32) >> 13) as i32).wrapping_mul(1_274_126_177);
        let expected = f64::from((n ^ ((n as u32) >> 16) as i32) as u32) / 4_294_967_296.0;
        assert_eq!(value, expected);
    }

    #[test]
    fn grid_art_and_format_match_the_original_layout() {
        let mut grid = Grid::new(20, 10);
        assert_eq!(grid.floor, 7);
        assert_eq!(grid.horizon, 5);
        grid.art(2, 4, &["ab", "cd"], 0.5);
        assert_eq!(grid.data[((3 * 20 + 2) * 4) as usize], b'a');
        assert_eq!(grid.data[((4 * 20 + 2) * 4) as usize], b'c');
        assert_eq!(grid.data[((4 * 20 + 3) * 4) as usize], b'd');
        assert_eq!(grid.data[((4 * 20 + 3) * 4 + 1) as usize], 127);
        grid.put(100, 0, b'x', 1.0, 1.0);
    }
}
