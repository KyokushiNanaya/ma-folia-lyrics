// Each persona's scenery accents, ported from upstream `tune/decorations.ts`.

use super::character::Character;
use super::grid::{Grid, js_round, noise};
use super::stage::Stage;

const MUSIC: [&str; 8] =
    ["..#######", "..#######", "..#.....#", "..#.....#", "..#.....#", "..#...###", "###...###", "###......"];
pub const NOTE: [&str; 6] = ["..##.", "..#.#", "..#..", "..#..", "###..", "###.."];
pub const CRESCENT: [&str; 9] = [
    "...####..",
    "..###....",
    ".###.....",
    "###......",
    "###......",
    "###.....#",
    ".###...##",
    "..######.",
    "...####..",
];
const PRISM: [&str; 4] = ["...#...", "..#.#..", ".#...#.", "#######"];
const BELL: [&str; 9] = [
    "....#....",
    "...###...",
    "..#...#..",
    ".#.....#.",
    ".#.....#.",
    ".#.....#.",
    "#.......#",
    "#########",
    "...###...",
];
const SLEEP: [&str; 5] = ["#####", "...#.", "..#..", ".#...", "#####"];
const CRYSTAL: [&str; 6] = ["..#..", ".#.#.", "#...#", "#.#.#", ".#.#.", "..#.."];
const KNOT: [&str; 12] = [
    "....###....",
    "...#...#...",
    "..####..##.",
    ".#....##..#",
    "#..##..#..#",
    "#.#..#..##.",
    ".##..#..#.#",
    "#..#..##..#",
    "#..##....#.",
    ".##..####..",
    "...#...#...",
    "....###....",
];
const FLOWER: [&str; 9] = [
    "....#....",
    ".#..#..#.",
    "..#...#..",
    "....#....",
    "##.###.##",
    "....#....",
    "..#...#..",
    ".#..#..#.",
    "....#....",
];
const BOOK: [&str; 9] = [
    ".###...###.",
    "#...#.#...#",
    "#....#....#",
    "#.##.#.##.#",
    "#....#....#",
    "#.##.#.##.#",
    "#....#....#",
    ".####.####.",
    ".....#.....",
];
const WHALE: [&str; 9] = [
    "...#.#........",
    "..#.#.#.......",
    "....#.........",
    "...#####...#.#",
    ".########..###",
    "###.######..#.",
    "###########.#.",
    ".##.....####..",
    "..#####.......",
];
const BUBBLE: [&str; 4] = [".##.", "#..#", "#..#", ".##."];
pub const STAR: [&str; 9] = [
    "....#....",
    "....#....",
    "...###...",
    "..#####..",
    "#########",
    "..#####..",
    "...###...",
    "....#....",
    "....#....",
];
const PAIR: [&str; 6] = ["..#......", ".###.....", "#####....", ".###..#..", "..#..###.", "......#.."];

pub fn accents(character: Character) -> [f32; 3] {
    match character {
        Character::Original => [1.0, 1.0, 1.0],
        Character::Kimi => [0.77, 0.76, 1.0],
        Character::Glm => [0.57, 0.75, 0.94],
        Character::Folia => [0.44, 0.7, 1.0],
        Character::Chatgpt => [0.82, 0.74, 1.0],
        Character::Claude => [1.0, 0.59, 0.29],
        Character::Deepseek => [0.36, 0.79, 1.0],
        Character::Gemini => [0.94, 0.53, 1.0],
    }
}

pub fn stamp(g: &mut Grid, x: i32, y: i32, art: &[&str], light: f64) {
    let len = art.len() as f64;
    for row in (0..art.len()).step_by(2) {
        let top = art[row].as_bytes();
        let bottom = art.get(row + 1).map(|line| line.as_bytes());
        for (col, top_key) in top.iter().enumerate() {
            let block =
                u8::from(*top_key == b'#') + 2 * u8::from(bottom.is_some_and(|bottom| bottom.get(col) == Some(&b'#')));
            if block > 0 {
                g.put(x + col as i32, y + (row / 2) as i32, 252 + block, light, 1.0 - (row as f64 / len) * 0.5);
            }
        }
    }
}

fn motifs(character: Character) -> (&'static [&'static str], &'static [&'static str]) {
    match character {
        Character::Folia => (&MUSIC, &NOTE),
        Character::Chatgpt => (&KNOT, &CRYSTAL),
        Character::Claude => (&BOOK, &FLOWER),
        Character::Deepseek => (&WHALE, &BUBBLE),
        Character::Gemini => (&STAR, &PAIR),
        Character::Kimi => (&CRESCENT, &PRISM),
        Character::Glm => (&BELL, &SLEEP),
        Character::Original => (&MUSIC, &NOTE),
    }
}

pub fn decorate(g: &mut Grid, s: &Stage, character: Character) {
    if character == Character::Original {
        return;
    }
    let (large, small) = motifs(character);
    let t = s.t;
    let drift = if s.scene == 0 { t * 1.7 } else { s.cam * 0.15 };
    let high = (f64::from(g.rows) * 0.37).ceil() as i32;
    for i in 0..2 {
        let x = js_round(f64::from(g.cols) * if i != 0 { 0.85 } else { 0.15 } - large[0].len() as f64 / 2.0);
        let y = high + js_round(1.0 + (t * 0.85 + f64::from(i) * 3.0).sin());
        if s.scene == 2 {
            for row in high..y + 3 {
                g.put(x + 4, row, b'|', 0.58, 1.0);
            }
        }
        stamp(g, x, y + if s.scene == 2 { 3 } else { 0 }, if i != 0 { small } else { large }, 0.76);
    }
    let count = (f64::from(g.cols) / 26.0).ceil() as i32;
    let cols = f64::from(g.cols);
    for i in 0..count {
        let raw = ((f64::from(i) + 0.5) / f64::from(count) * cols - (drift % cols) + cols) % cols;
        let x = raw.floor() as i32;
        let rise = (noise(f64::from(i), 45.0) + t * 0.06) % 1.0;
        let y = (f64::from(g.rows) * (0.79 - 0.26 * rise)).floor() as i32;
        if (f64::from(x) - s.x).abs() < cols * 0.12 + 6.0 {
            continue;
        }
        let pulse = 0.5 + 0.16 * (t * 2.0 + f64::from(i)).sin();
        if character == Character::Claude && s.scene != 0 {
            let bottom = g.floor + 1;
            for j in 0..3 {
                g.put(x + 4, bottom - j, b'|', 0.45, 1.0);
            }
            stamp(g, x, bottom - 7, &FLOWER, pulse);
        } else if character == Character::Folia {
            let bounce = js_round(2.0 * (t * 3.0 + f64::from(i)).sin());
            stamp(
                g,
                x,
                (f64::from(g.rows) * (0.56 + noise(f64::from(i), 2.0) * 0.1)).floor() as i32 + bounce,
                if i % 3 != 0 { &NOTE } else { &MUSIC },
                pulse,
            );
        } else if character == Character::Glm {
            stamp(g, x, y, &SLEEP, (rise * std::f64::consts::PI).sin() * 0.65);
        } else if character == Character::Deepseek {
            stamp(g, x, y, &BUBBLE, (rise * std::f64::consts::PI).sin() * 0.65);
        } else {
            stamp(
                g,
                x,
                js_round(f64::from(g.rows) * (0.55 + noise(f64::from(i), 2.0) * 0.11) + (t + f64::from(i)).sin()),
                small,
                pulse,
            );
        }
    }
}
