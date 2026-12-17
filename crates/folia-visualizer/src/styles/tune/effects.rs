// What a little doing puts into the scene, ported from upstream `tune/effects.ts`.

use super::actor::{head_on_sheet, sheet_base};
use super::character::Character;
use super::decorations::{CRESCENT, NOTE, stamp};
use super::grid::{Grid, js_round};
use super::mood::Arms;
use super::pet::{EDGE, TrickId};
use super::props::{TinkerTarget, tinker_target};
use super::stage::{Stage, hill_ground};

const HEART: [&str; 5] = [".#.#.", "#####", "#####", ".###.", "..#.."];
const PLANE: [&str; 4] = ["##...", ".####", "##...", "....."];
const KITE: [&str; 4] = [".#.", "###", "###", ".#."];
const TWINKLE: [&str; 4] = [".#.", "###", ".#.", "..."];
const DOT: [&str; 2] = ["...", ".#."];
const FLAKE: [&str; 2] = ["#", "#"];
const SPECK: [&str; 2] = ["#", "."];
const STARS: [i32; 6] = [-12, -10, 10, -14, 2, -20];
const FAINT: f64 = 0.05;

fn put(g: &mut Grid, x: f64, y: f64, ch: u8, light: f64) {
    if light >= FAINT {
        g.put(js_round(x), js_round(y), ch, light, 1.0);
    }
}

fn art(g: &mut Grid, x: f64, y: f64, rows: &[&str], light: f64) {
    if light >= FAINT {
        stamp(g, js_round(x), js_round(y), rows, light);
    }
}

pub fn draw_effects(g: &mut Grid, s: &Stage, character: Character, beat: f64) {
    let Some(d) = s.trick else { return };
    let ux = f64::from(g.cols.min(2 * g.rows)) / 115.0;
    let uy = ux / 2.0;
    let base = sheet_base(s.act);
    let at = |ax: f64, ay: f64| -> (f64, f64) { (s.x + (ax - 24.0) * ux, s.y - f64::from(base - js_round(ay)) * uy) };
    let (head_top, head_mouth) = head_on_sheet(s, character, beat);
    let persona = character != Character::Original;
    let top = at(24.0, f64::from(head_top)).1;
    let edge = if persona { 37.0 } else { 31.0 };
    let right = at(edge, f64::from(head_top)).0;
    let (out_x, out_y) = at(33.0, f64::from(head_top) + if persona { 13.0 } else { 3.0 });
    let (up_x, up_y) = at(34.0, f64::from(head_top) + if persona { 4.0 } else { -2.0 });
    let c = d.clock;
    let fade = 1.0_f64.min(d.age / EDGE).min((d.length - d.age) / EDGE);
    match d.id {
        TrickId::Doze => {
            for k in 0..3 {
                let ph = (c * 0.45 + f64::from(k) / 3.0) % 1.0;
                put(
                    g,
                    right + ph * 5.0,
                    top - 1.0 - ph * 4.0,
                    if ph < 0.4 { b'z' } else { b'Z' },
                    0.85 * (ph * std::f64::consts::PI).sin() * fade,
                );
            }
        }
        TrickId::Hum => {
            for k in 0..2 {
                let ph = (c * 0.5 + f64::from(k) / 2.0) % 1.0;
                art(
                    g,
                    right + 1.0 + ph * 6.0 + f64::from(k) * 3.0,
                    top - 3.0 - ph * 4.0,
                    &NOTE,
                    0.8 * (ph * std::f64::consts::PI).sin() * fade,
                );
            }
        }
        TrickId::Bubbles => {
            for k in 0..4 {
                let ph = (c * 0.6 + f64::from(k) / 4.0) % 1.0;
                let ch = if ph < 0.3 {
                    b'o'
                } else if ph < 0.88 {
                    b'O'
                } else {
                    b'*'
                };
                let (x, y) = at(edge + ph * 12.0 + (ph * 6.0 + f64::from(k)).sin(), f64::from(head_mouth) - ph * 16.0);
                put(g, x, y, ch, 0.75 * fade);
            }
        }
        TrickId::Scratch | TrickId::LookAround => {
            if d.id == TrickId::Scratch || (c > 1.2 && c < 2.8) {
                put(
                    g,
                    right + 1.0,
                    top - 2.0,
                    b'?',
                    if ((c * 3.0).floor() as i64).rem_euclid(3) != 0 { 0.9 } else { 0.6 } * fade,
                );
            }
        }
        TrickId::PaperPlane => {
            if c < 1.1 {
                return;
            }
            let u = ((c - 1.1) / (d.length - 1.1).max(0.5)).min(1.0);
            let x = out_x + u * f64::from(g.cols) * 0.3;
            let y = out_y - 6.0 * (u * std::f64::consts::PI).sin() + u * 3.0;
            let light = 0.9 * ((1.0 - u) * 4.0).min(1.0);
            art(g, x - 2.0, y - 1.0, &PLANE, light);
        }
        TrickId::Butterfly => {
            let angle = c * 1.6 + d.variant * 6.0;
            let (x, y) = at(24.0 + angle.cos() * 15.0, f64::from(head_top) - 3.0 + (angle * 1.3).sin() * 4.0);
            let open = ((c * 8.0).floor() as i64).rem_euclid(2) != 0;
            put(g, x, y, if open { b'}' } else { b')' }, 0.9 * fade);
            put(g, x + 1.0, y, if open { b'{' } else { b'(' }, 0.9 * fade);
        }
        TrickId::Tinker => tinker(g, s, c, s.pose.arms == Arms::Out, fade),
        TrickId::Umbrella => {
            let (left, rim) = at(13.0, f64::from(head_top) - 4.0);
            let (edge_right, _) = at(35.0, f64::from(head_top) - 4.0);
            let (_, ground) = at(24.0, f64::from(base));
            for k in 0..4 {
                let ph = (c * 1.5 + f64::from(k) / 4.0) % 1.0;
                put(
                    g,
                    if k % 2 != 0 { edge_right } else { left },
                    rim + ph * (ground - rim),
                    if ph < 0.5 { b'\'' } else { b',' },
                    0.85 * fade,
                );
            }
            for k in 0..8 {
                put(
                    g,
                    s.x + (f64::from(k) - 3.5) * 4.0,
                    rim - 7.0 + ((c * 8.0 + f64::from(k) * 1.7) % 6.0),
                    b'/',
                    0.6 * fade,
                );
            }
        }
        TrickId::Stargaze => {
            let mut k = 0;
            while k < STARS.len() {
                let (x, y) = at(24.0 + f64::from(STARS[k]), f64::from(head_top) + f64::from(STARS[k + 1]));
                art(
                    g,
                    x - 1.0,
                    y,
                    if ((c * 2.0 + k as f64).floor() as i64).rem_euclid(3) != 0 { &TWINKLE } else { &DOT },
                    (0.65 + 0.3 * (c * 4.0 + k as f64).sin()) * fade,
                );
                k += 2;
            }
        }
        TrickId::MoonGaze => art(g, s.x + 4.0, top - 9.0, &CRESCENT, 0.85 * fade),
        TrickId::CatchSnow => {
            for k in 0..5 {
                let ph = (c * 0.5 + f64::from(k) * 0.37) % 1.0;
                art(
                    g,
                    out_x + f64::from(k - 2) * 2.0 + (c + f64::from(k)).sin(),
                    out_y - 8.0 + ph * 8.0,
                    if k % 2 != 0 { &FLAKE } else { &SPECK },
                    0.9 * (ph * std::f64::consts::PI).sin() * fade,
                );
            }
        }
        TrickId::Kite => {
            let kx = up_x + 12.0 + (c * 1.2).sin() * 2.0;
            let ky = up_y - 8.0 + (c * 1.7).sin();
            let light = 0.9 * fade;
            art(g, kx - 1.0, ky - 1.0, &KITE, light);
            for i in 0..3 {
                put(
                    g,
                    kx - 2.0 - f64::from(i),
                    ky + 2.0 + f64::from(i) * 0.6,
                    if (((c * 4.0).floor() as i64) + i64::from(i)).rem_euclid(2) != 0 { b'~' } else { b'-' },
                    light * 0.8,
                );
            }
            let steps = js_round(((kx - up_x).hypot(ky - up_y) / 2.0).max(2.0)).max(2);
            for i in 1..steps {
                let t = f64::from(i) / f64::from(steps);
                put(g, up_x + (kx - up_x) * t, up_y + (ky + 1.0 - up_y) * t, b'.', 0.5 * fade);
            }
        }
        TrickId::HeartHands => {
            let ph = ((c - 0.3) / 2.0).clamp(0.0, 1.0);
            art(g, s.x - 2.0, top - 2.0 - ph * 5.0, &HEART, 0.9 * (1.0 - ph * 0.5) * fade);
        }
        TrickId::Fireflies => {
            for k in 0..6 {
                let angle = c * (0.8 + f64::from(k) * 0.15) + f64::from(k);
                let pulse = (c * 4.0 + f64::from(k) * 1.3).sin().max(0.0);
                let (x, y) = at(24.0 + angle.cos() * 19.0, f64::from(head_top) + 10.0 + angle.sin() * 8.0);
                put(g, x, y, if pulse > 0.6 { b'*' } else { b'.' }, (0.35 + 0.6 * pulse) * fade);
            }
        }
        _ => {}
    }
}

fn tinker(g: &mut Grid, s: &Stage, age: f64, poking: bool, fade: f64) {
    fn put_grid(g: &mut Grid, x: i32, y: i32, ch: u8, light: f64) {
        if light >= FAINT {
            g.put(x, y, ch, light, 1.0);
        }
    }
    let floor = g.floor;
    match tinker_target(s) {
        TinkerTarget::Lamp => {
            let x = (s.world * 0.52).floor() as i32 + 9;
            put_grid(
                g,
                x - s.cam as i32 + 1,
                hill_ground(g, f64::from(x)) - 6,
                if poking && ((age * 8.0).floor() as i64).rem_euclid(2) != 0 { b'O' } else { b'*' },
                0.7 + 0.3 * fade,
            );
        }
        TinkerTarget::Cabin => {
            let cabin = (s.world * 0.7).floor() as i32 - s.cam as i32 + 6;
            let light = if poking { 1.0 } else { 0.7 };
            for x in [cabin + 5, cabin + 9] {
                put_grid(g, x, floor - 2, b'#', light * fade);
                put_grid(g, x + 1, floor - 2, b'#', light * fade);
            }
            for k in 0..3 {
                let ph = (age * 0.7 + f64::from(k) / 3.0) % 1.0;
                put_grid(
                    g,
                    cabin + 6 + js_round(ph * 3.0),
                    floor - 9 - js_round(ph * 6.0),
                    b'O',
                    0.6 * (ph * std::f64::consts::PI).sin() * fade,
                );
            }
        }
        TinkerTarget::Deck => {
            let deck = (s.world * 0.53).floor() as i32 - s.cam as i32 + 8;
            for k in 0..2 {
                let ph = (age * 0.6 + f64::from(k) / 2.0) % 1.0;
                let light = 0.8 * (ph * std::f64::consts::PI).sin() * fade;
                if light >= FAINT {
                    stamp(g, deck + 8 + k * 4, js_round(f64::from(g.floor) - 6.0 - ph * 5.0), &NOTE, light);
                }
            }
        }
        TinkerTarget::Sprout => {}
    }
}
