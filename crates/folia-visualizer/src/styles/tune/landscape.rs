// Outdoor scenes as characters, ported from upstream `tune/landscape.ts`.

use super::grid::{Grid, js_round, noise, terrain};
use super::stage::{Stage, hill_ground};

fn halo(g: &mut Grid, t: f64) {
    let r = (f64::from(g.cols) * 0.21).min(f64::from(g.rows) * 0.174);
    let sky_start = (f64::from(g.horizon) - 1.2 * r).floor() as i32;
    let sky_end = f64::from(g.horizon) + r;
    let mut y = sky_start;
    while f64::from(y) < sky_end {
        for x in 0..g.cols {
            let dx = (f64::from(x) - f64::from(g.cols) / 2.0) / (2.0 * r);
            let d = dx.hypot((f64::from(y) - f64::from(g.horizon)) / r);
            let k = if dx < 0.0 { x + y } else { x - y };
            if d < 0.58 {
                let ch = if noise(f64::from(x) + (t * 2.0).floor(), f64::from(y)) > 0.93 { b'~' } else { b' ' };
                g.put(x, y, ch, 0.24, 0.0);
            } else if d < 1.0 && dx.abs() < 0.8 {
                let ch = if noise(f64::from(x), f64::from(y)) > 0.97 { b'^' } else { b'V' };
                g.put(x, y, ch, 0.85 - 0.4 * d, 0.0);
            } else if d < 1.16 && k.rem_euclid(if d < 1.0 { 3 } else { 4 }) == 0 {
                g.put(x, y, if dx < 0.0 { b'/' } else { b'\\' }, 0.44, 0.0);
            }
        }
        y += 1;
    }
    for i in 0..6 {
        let i_f = f64::from(i);
        let x =
            ((noise(i_f, 22.0) * f64::from(g.cols) + t * (1.5 + i_f * 0.6)) % f64::from(g.cols + 18)).floor() as i32;
        let base = (f64::from(g.horizon) - r * (0.62 + i_f * 0.06)).floor() as i32;
        let length = 5 + (noise(i_f, 21.0) * 13.0).floor() as usize;
        let line = "-".repeat(length);
        g.art(x - 18, base, &[line.as_str()], 0.84);
    }
}

fn tree(g: &mut Grid, x: i32, base: i32, size: i32, pine: bool) {
    if x < -size || x > g.cols + size {
        return;
    }
    let size_f = f64::from(size);
    for i in 0..size {
        let i_f = f64::from(i);
        let w = if pine {
            (i_f * 0.66 - f64::from(i % 3) * 0.4).floor() as i32
        } else {
            (size_f * 0.65 * (std::f64::consts::PI * i_f / size_f).sin()).floor() as i32
        };
        for dx in -w..=w {
            let n = noise(f64::from(dx), i_f);
            if n > 0.1 {
                let index = (n * 4.0).floor() as usize;
                let ch = if pine { b"/\\A^"[index] } else { b"%@#x"[index] };
                g.put(x + dx, base - size + i - 2, ch, 0.65 - i_f / size_f * 0.43, 0.0);
            }
        }
        if i < size / 2 {
            g.put(x, base - i, b'|', 0.43, 0.0);
        }
    }
}

fn camp(g: &mut Grid, s: &Stage) {
    let cabin = (s.world * 0.7).floor() as i32 - s.cam as i32 + 6;
    g.art(
        cabin - 9,
        g.floor,
        &[
            "        /\\____||___",
            "       /%%\\%%%%%%%%\\",
            "      /%%%%\\%%%%%%%%\\",
            "     /______\\________\\",
            "     | .--. | []  [] |",
            "     | | o| |        |",
            "_____|_|__|_|________|",
        ],
        0.65,
    );
    for i in 0..7 {
        g.put(cabin + 5 + js_round((s.t + f64::from(i)).sin()), g.floor - 7 - i, b'~', 0.6 - f64::from(i) / 14.0, 0.0);
    }
    let fire = (s.world * 0.32).floor() as i32 - s.cam as i32 + 18;
    g.art(fire - 4, g.floor, &["  ( ( )", " ( ^ ) )", "  )(( (", "==XXXXX=="], 0.92);
    for k in 0..17 {
        let k_f = f64::from(k);
        let h = (s.t * 4.0 + noise(k_f, 1.0) * 10.0) % 10.0;
        g.put(
            fire + js_round((h + k_f).sin() * 2.0),
            g.floor - 1 - h.floor() as i32,
            if h > 4.0 { b'*' } else { b'^' },
            1.0 - h / 10.0,
            0.0,
        );
    }
    for i in 0..g.cols {
        let i_f = f64::from(i);
        let y = ((noise(i_f, 21.0) * f64::from(g.rows) + s.t * (2.0 + f64::from(i % 4))) % f64::from(g.rows)).floor()
            as i32;
        if f64::from(y) > f64::from(g.rows) * 0.36 {
            let x = ((i_f + 4.0 * (i_f + s.t).sin()) % f64::from(g.cols)).floor() as i32;
            g.put(x, y, if i % 4 != 0 { b'.' } else { b'*' }, 0.83, 0.0);
        }
    }
}

pub fn landscape(g: &mut Grid, s: &Stage) {
    let scene = s.scene;
    let flight = scene == 0;
    let snow = scene == 3;
    let scroll = if flight { s.t * f64::from(g.cols) * 0.04 } else { s.cam };
    if flight {
        halo(g, s.t);
    } else {
        let x = (f64::from(g.cols) * 0.79 - s.cam * 0.08).floor() as i32;
        let y = (f64::from(g.rows) * 0.44).floor() as i32;
        g.art(x, y, &[" ,--.", "/@@( ", "|@@( ", " \\@@) ", "  -- "], 0.92);
    }
    for x in 0..g.cols {
        let x_f = f64::from(x);
        let wx = x + scroll.floor() as i32;
        let far = x + (scroll * 0.35).floor() as i32;
        let ground = if scene == 1 { hill_ground(g, f64::from(wx)) } else { g.floor };
        let ridge = (f64::from(g.horizon) + f64::from(g.rows) * if flight { 0.07 } else { 0.02 }
            - f64::from(g.rows)
                * ((if snow { 0.16 } else { 0.08 }) * terrain(f64::from(far) / 26.0, 1.0)
                    + 0.035 * terrain(f64::from(far) / 7.0, 2.0)))
        .floor() as i32;
        let near = (f64::from(g.horizon)
            + f64::from(g.rows) * (0.13 - terrain((x_f + scroll * 0.65) / 18.0, 3.0) * 0.06))
            .floor() as i32;
        for y in ridge..g.rows {
            let y_f = f64::from(y);
            let n = noise(if y >= near { f64::from(wx) } else { f64::from(far) }, y_f);
            if y < near {
                let ch = if y == ridge { b'^' } else { b"xXo=#%/\\|"[(n * 9.0).floor() as usize % 9] };
                let light = (if snow && y - ridge < 3 { 0.78 } else { 0.46 }) - f64::from(y - ridge) * 0.017;
                g.put(x, y, ch, light, 0.0);
            } else if y < ground || flight {
                let ch = if y == near { b'A' } else { b" /\\|,  #"[(n * 7.0).floor() as usize % 8] };
                g.put(x, y, ch, 0.27 + n * 0.22, 0.0);
            } else {
                let glow = if snow {
                    0.5 * (-(f64::from(wx) - s.world * 0.32 - 18.0).hypot(2.0 * f64::from(y - ground)) / 16.0).exp()
                } else {
                    0.0
                };
                let ch = if y == ground { b'_' } else { b"  .,:~"[(n * 6.0).floor() as usize % 6] };
                g.put(x, y, ch, 0.22 + glow + n * 0.25, 0.0);
            }
        }
        if scene == 1 && wx % 7 == 0 {
            g.art(x, ground, &["|------", "|      "], 0.55);
        }
    }
    if flight {
        return;
    }
    for p in [0.04, 0.09, 0.23, 0.44, 0.61, 0.79, 0.95] {
        let x = (p * s.world).floor() as i32;
        let base = if snow { g.floor } else { hill_ground(g, f64::from(x)) };
        let size = (f64::from(g.rows) * (0.15 + noise(f64::from(x), 4.0) * 0.11)).floor() as i32;
        tree(g, x - s.cam as i32, base, size, snow);
    }
    if snow {
        camp(g, s);
    } else {
        let x = (s.world * 0.52).floor() as i32 + 9;
        g.art(
            x - s.cam as i32,
            hill_ground(g, f64::from(x)),
            &[" _ ", "(o)", " | ", " | ", " | ", " | ", " | ", "_|_"],
            0.94,
        );
    }
}
