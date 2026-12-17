// One frame of a scene into the grid, ported from upstream `tune/scenes.ts`.

use super::grid::{Grid, noise, terrain};
use super::landscape::landscape;
use super::mood::Pose;
use super::pet::Doing;
use super::stage::{Stage, stage};

fn at(world: f64, cam: f64, p: f64) -> i32 {
    (world * p).floor() as i32 - cam as i32
}

fn room(g: &mut Grid, s: &Stage) {
    let f = g.floor;
    for x in 0..g.cols {
        let wx = x + s.cam as i32;
        for y in 0..g.rows {
            let beam = (f64::from(wx) - s.world * 0.3 + 12.0).abs();
            let light = 0.17 + 0.47 * (-(beam.hypot(f64::from(y - f + 6) * 2.0)) / 16.0).exp();
            if y > f {
                let seam = ((f64::from(x) - f64::from(g.cols) / 2.0) / (1.0 + f64::from(y - f) / 12.0) + s.cam).floor()
                    as i64
                    % 11
                    == 0;
                let ch = if seam {
                    if x > g.cols / 2 { b'\\' } else { b'/' }
                } else if y % 4 == 0 {
                    b'_'
                } else {
                    b'.'
                };
                g.put(x, y, ch, light, 0.0);
            } else {
                let wall: &[u8] = if y > f - 5 {
                    b"|   "
                } else {
                    match y.rem_euclid(4) {
                        0 => b"|   .   ",
                        1 => b"|  .:.  ",
                        2 => b"|   .   ",
                        _ => b"|       ",
                    }
                };
                let index = wx.rem_euclid(wall.len() as i32) as usize;
                let ch = if y == f || y == f - 5 { b'=' } else { wall[index] };
                g.put(x, y, ch, light, 0.0);
            }
        }
        let wire = (f64::from(g.rows) * 0.38 + 1.6 * (f64::from(wx) / 9.0).sin()).floor() as i32;
        g.put(x, wire, b'-', 0.38, 0.0);
        if wx % 5 == 0 {
            g.put(x, wire + 1, b'*', 0.8 + 0.2 * (f64::from(wx) + s.t).sin(), 0.0);
        }
    }
    let pane_x = at(s.world, s.cam, 0.13);
    for dx in -14_i32..=14 {
        for dy in 0..12_i32 {
            let rain = noise(f64::from(dx), f64::from(dy) - (s.t * 11.0).floor());
            let ch = if dx.rem_euclid(14) == 0 {
                b'|'
            } else if dy.rem_euclid(11) == 0 {
                b'='
            } else if rain > 0.86 {
                b'/'
            } else {
                b' '
            };
            g.put(pane_x + dx, f - 15 + dy, ch, 0.55, 0.0);
        }
    }
    g.art(pane_x - 9, f - 11, &[" .-. ", "(   )", " '-' "], 0.95);
    g.art(pane_x - 9, f - 1, &[".----------------.", "||||||||||||||||||", "'----------------'"], 0.65);
    let desk = at(s.world, s.cam, 0.3);
    g.art(
        desk - 16,
        f,
        &[
            "________________________________",
            "|                   |__________|",
            "|                   |    o     |",
            "|                   |__________|",
            "|                              |",
        ],
        0.65,
    );
    g.art(desk - 15, f - 5, &["  /__\\ ", "   :\\  ", "  .:.\\ ", " .::./ ", "...:|..", "  _|_  "], 0.9);
    g.art(desk + 10, f - 5, &["\\|/", "vYv", "\\_/"], 0.65);
    g.art(desk - 7, f - 12, &["+-------------+", "| [] ~~  *  []|", "|  ~~~  []  ~ |", "+-------------+"], 0.65);
    let deck = at(s.world, s.cam, 0.53) + 8;
    let spin = if s.trick.is_some_and(|trick| trick.id == super::pet::TrickId::Tinker) && (s.spot - 0.53).abs() < 0.01 {
        24.0
    } else {
        6.0
    };
    let spin_index = ((s.t * spin).floor() as i64).rem_euclid(4) as usize;
    let spinner = b"|/-\\"[spin_index] as char;
    let deck_lines = [
        "  ___________  ".to_owned(),
        format!(" |  ( {spinner} )  o | "),
        " |===========| ".to_owned(),
        " |  [_] [_]  | ".to_owned(),
        " |___________| ".to_owned(),
    ];
    let refs: Vec<&str> = deck_lines.iter().map(String::as_str).collect();
    g.art(deck, f, &refs, 0.65);
    for x in [deck - 5, deck + 16] {
        g.art(x, f, &[".--.", "|()|", "|  |", "|()|", "'--'"], 0.65);
    }
    g.art(deck + 2, f - 9, &["+---------+", "|  .-\"-.  |", "| ( (@) ) |", "|  '-.-'  |", "+---------+"], 0.65);
    let k = at(s.world, s.cam, 0.75);
    g.art(
        k - 22,
        f,
        &[" ______ ", "|      |", "|    ==|", "|______|", "|      |", "|    ==|", "|      |", "|      |", "|______|"],
        0.65,
    );
    g.art(
        k - 12,
        f,
        &[
            "=========================",
            "|     |     |     |     |",
            "|   o |  o  |  o  | o   |",
            "|_____|_____|_____|_____|",
        ],
        0.65,
    );
    g.art(k + 6, f - 4, &["  _  ", " (_)_", "|___|D"], 0.65);
    g.art(
        k - 13,
        f - 10,
        &[
            " ________________________ ",
            "|     |     |     |     |",
            "|   o |  o  |  o  | o   |",
            "|_____|_____|_____|_____|",
        ],
        0.65,
    );
    let far_x = at(s.world, s.cam, 0.91);
    g.art(
        far_x - 12,
        f,
        &[
            " ______________________ ",
            "/|  .--.        .--.  |\\",
            "||__'--'________'--'__||",
            "|/%%%%%%%%%%%%%%%%%%%%\\|",
            " ||                  || ",
        ],
        0.65,
    );
    g.art(far_x + 14, f, &[" ___ ", "/___\\", "  |  ", "  |  ", "  |  ", "  |  ", "  |  ", " _|_ "], 0.65);
}

pub fn draw_scene(g: &mut Grid, scene: usize, t: f64, walk: f64, pose: Option<Pose>, trick: Option<Doing>) -> Stage {
    let pose = pose.unwrap_or(super::mood::REST);
    let s = stage(g, scene, t, walk, pose, trick);
    g.data.fill(0);
    if scene == 2 {
        room(g, &s);
    } else {
        let horizon_end = g.horizon + 6;
        for x in 0..g.cols {
            let wx = x + (s.cam * 0.12).floor() as i32;
            let cloud = terrain((f64::from(wx) + t * 2.0) / 13.0, 9.0);
            for y in 0..horizon_end {
                let n = noise(f64::from(wx), f64::from(y));
                let v = f64::from(y) / f64::from(g.rows);
                if n > 0.984 {
                    g.put(
                        x,
                        y,
                        if n > 0.997 { b'*' } else { b'.' },
                        0.63 + 0.26 * (t * 2.0 + f64::from(wx)).sin(),
                        0.0,
                    );
                } else if scene == 3 && v > 0.32 && v < 0.41 + cloud * 0.09 {
                    g.put(x, y, b"|:."[((n * 3.0).floor() as usize) % 3], cloud * 0.53, 0.0);
                } else if v > 0.4 && (v - 0.49 + cloud * 0.06).abs() < 0.023 && n < cloud {
                    g.put(x, y, b"~-="[((n * 3.0).floor() as usize) % 3], 0.41, 0.0);
                } else if n < v * 0.72 {
                    g.put(x, y, if n < 0.1 { b'.' } else { b':' }, v * 0.6, 0.0);
                }
            }
        }
        landscape(g, &s);
    }
    for y in 0..g.rows {
        let fade = if f64::from(y) < f64::from(g.rows) * 0.36 {
            0.28
        } else {
            0.25_f64.max(1.0 - 0.0_f64.max(f64::from(y) / f64::from(g.rows) - 0.8) * 5.0)
        };
        if fade == 1.0 {
            continue;
        }
        for x in 0..g.cols {
            let index = ((y * g.cols + x) * 4 + 1) as usize;
            g.data[index] = (f64::from(g.data[index]) * fade) as u8;
        }
    }
    s
}
