// Props a little doing holds, ported from upstream `tune/props.ts`.

use super::actor::{ActorCanvas, Body, Rgba, rgba};
use super::grid::js_round;
use super::mood::Arms;
use super::pet::{EDGE, TrickId};
use super::stage::Stage;

fn color(key: u8) -> Option<Rgba> {
    let color = match key {
        b'k' => rgba(0x2b2b33),
        b'w' => rgba(0xfff9f5),
        b'b' => rgba(0x8a5a3a),
        b'c' => rgba(0xf2ebe0),
        b'r' => rgba(0xe0605a),
        b'y' => rgba(0xf6c945),
        b'g' => rgba(0x5fae5a),
        b'p' => rgba(0xf29bc0),
        b'u' => rgba(0x5b8fd6),
        b'o' => rgba(0xe8964a),
        b's' => rgba(0x9a9a9a),
        b'l' => rgba(0xd8ecff),
        _ => return None,
    };
    Some(color)
}

const BOOK: [&str; 5] = ["bbbbb.bbbbb", "bcccckccccb", "bckkcbckkcb", "bcccckccccb", "bbbbbbbbbbb"];
const PAGE: [&str; 3] = ["....c", "...cc", "..ccc"];
const CUP: [&str; 3] = ["ccc.", "cccc", "ccc."];
const PLANE: [&str; 3] = ["w....", "www..", "wwwww"];
const STONE: [&str; 2] = ["ss", "ss"];
const SPROUT: [[&str; 4]; 2] = [["g...g", ".g.g.", "..g..", "..g.."], [".g..g", "..gg.", "..g..", "..g.."]];
const UMBRELLA: [&str; 5] = [
    ".......rrrrrrr.......",
    "....rrrrrrrrrrrrr....",
    ".rrrrrrrrrrrrrrrrrrr.",
    "rrrrrrrrrrrrrrrrrrrrr",
    "k....k....k....k....k",
];
const FLOWER: [&str; 5] = [".p.", "pyp", ".p.", ".g.", ".g."];
const CAT: [[&str; 6]; 2] = [
    [".o...o....", ".ooooo...o", ".okook..o.", ".ooooooo..", "..oooooo..", "..o.o.o.o."],
    [".o...o....", ".ooooo....", ".okook...o", ".oooooooo.", "..oooooo..", "..o.o.o.o."],
];
const SHADES: [&str; 2] = ["kkkkkkkkkkk", ".kkk...kkk."];
const BIRD: [[&str; 4]; 2] = [["..uu..", ".uuku.", "uuuuuy", "..y.y."], ["......", "..uu..", ".uukuy", "uuuuu."]];
const FISH: [[&str; 4]; 2] =
    [["..u....u", ".uuuu.uu", "ukuuuuu.", ".uuuu.uu"], ["..u.....", ".uuuu..u", "ukuuuuuu", ".uuuu..u"]];

fn stamp(ctx: &mut ActorCanvas, x: i32, y: i32, rows: &[&str]) {
    ctx.stamp(x, y, rows, color);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TinkerTarget {
    Deck,
    Lamp,
    Cabin,
    Sprout,
}

pub fn tinker_target(s: &Stage) -> TinkerTarget {
    let near = |spot: f64| (s.spot - spot).abs() < 0.01;
    if s.scene == 2 && near(0.53) {
        return TinkerTarget::Deck;
    }
    if s.scene == 1 && near(0.52) {
        return TinkerTarget::Lamp;
    }
    if s.scene == 3 && near(0.7) {
        return TinkerTarget::Cabin;
    }
    TinkerTarget::Sprout
}

fn dot(ctx: &mut ActorCanvas, x: i32, y: i32, color: Rgba, w: i32, h: i32) {
    ctx.fill_rect(x, y, w, h, color);
}

pub fn paint_props(ctx: &mut ActorCanvas, s: &Stage, body: Body) {
    let Some(d) = s.trick else { return };
    let on = d.age >= EDGE && d.length - d.age >= EDGE;
    let c = d.clock;
    let [hx, hy] = body.hand;
    let [mx, my] = body.held;
    match d.id {
        TrickId::Read | TrickId::Doze => {
            if !on || s.pose.arms != Arms::Hold {
                return;
            }
            stamp(ctx, mx - 5, (my - 1).min(body.ground - BOOK.len() as i32 - 1), &BOOK);
            if d.id == TrickId::Read && c % 3.0 > 2.6 {
                stamp(ctx, mx - 4, my - 4, &PAGE);
            }
        }
        TrickId::Drink => {
            if !on || s.pose.arms == Arms::Down {
                return;
            }
            if s.pose.arms == Arms::Mouth {
                stamp(ctx, hx - 1, hy - 1, &CUP);
            } else {
                stamp(ctx, mx - 2, my - 1, &CUP);
            }
        }
        TrickId::Yoyo => {
            if !on {
                return;
            }
            let length = (3 + js_round(6.0 * (c * 3.0).sin().abs())).min((body.ground - 3 - hy).max(2));
            for i in 1..length {
                dot(ctx, hx + 1, hy + 1 + i, rgba(0xf2ebe0), 1, 1);
            }
            dot(ctx, hx, hy + length, rgba(0xe0605a), 3, 2);
        }
        TrickId::Juggle => {
            if !on {
                return;
            }
            for offset in [0.0_f64, 0.5_f64] {
                let u = (c * 0.9 + offset).rem_euclid(1.0);
                let x = js_round(mx as f64 - 5.0 + 10.0 * if u < 0.5 { u * 2.0 } else { 2.0 - u * 2.0 });
                let y = js_round(my as f64 - 2.0 - f64::from(my - body.top + 5) * (u * std::f64::consts::PI).sin());
                let key = if offset != 0.0 { rgba(0xf6c945) } else { rgba(0xe0605a) };
                dot(ctx, x, y, key, 2, 2);
            }
        }
        TrickId::PaperPlane => {
            if on && c < 0.9 {
                stamp(ctx, mx - 2, my - 2, &PLANE);
            }
        }
        TrickId::KickStone => {
            if c < 1.0 {
                stamp(ctx, 33, body.ground - 2, &STONE);
                return;
            }
            let x = js_round(33.0 + (c - 1.0) * 22.0);
            let hop = js_round(3.0 * ((c - 1.0) * 6.0).sin().max(0.0) * (-(c - 1.0)).exp());
            if x < 47 {
                stamp(ctx, x, body.ground - 2 - hop, &STONE);
            }
        }
        TrickId::Tinker => {
            if tinker_target(s) == TinkerTarget::Sprout && d.age > 0.1 {
                let poked = i32::from(s.pose.arms == Arms::Out);
                let index = usize::from(poked != 0 && ((c * 8.0).floor() as i64).rem_euclid(2) != 0);
                stamp(ctx, 34 + poked, body.ground - 4, &SPROUT[index]);
            }
        }
        TrickId::Umbrella => {
            if !on {
                return;
            }
            stamp(ctx, 14, body.top - 8, &UMBRELLA);
            for y in body.top - 4..hy {
                dot(ctx, hx + 1, y, rgba(0x2b2b33), 1, 1);
            }
        }
        TrickId::SmellFlower => {
            if on {
                stamp(ctx, hx - 2, hy - 4, &FLOWER);
            }
        }
        TrickId::PetCat => {
            let purr = ((c * 3.0).floor() as i64).rem_euclid(2) as usize;
            let enter = (d.age / 0.6).min(1.0);
            let leave = ((d.length - d.age) / 0.6).min(1.0);
            let x = js_round(33.0 + (1.0 - enter.min(leave)) * 14.0);
            if x < 46 {
                stamp(ctx, x, body.ground - 6, &CAT[purr]);
            }
        }
        TrickId::CatchSnow => {
            if on && c % 2.0 > 1.2 {
                dot(ctx, hx + 1, hy - 1, rgba(0xd8ecff), 1, 1);
            }
        }
        TrickId::Kite => {
            if !on {
                return;
            }
            let mut i = 1;
            while i < 12 {
                dot(ctx, hx + 1 + i, hy - js_round(f64::from(i) * 0.9), rgba(0xf2ebe0), 1, 1);
                i += 2;
            }
        }
        TrickId::Sunglasses => {
            if !on {
                return;
            }
            stamp(ctx, 19, body.eyes, &SHADES);
            if c % 2.5 < 0.25 {
                dot(ctx, 21, body.eyes, rgba(0xfff9f5), 1, 1);
            }
        }
        TrickId::BirdOnHead => {
            let arrive = (d.age / 0.5).min(1.0);
            let leave = ((d.length - d.age) / 0.5).min(1.0);
            let away = js_round((1.0 - arrive.min(leave)) * 14.0);
            let hop = i32::from(((c * 2.5).floor() as i64).rem_euclid(3) == 0);
            let index = usize::from(((c * 5.0).floor() as i64).rem_euclid(2) != 0 && away != 0);
            stamp(ctx, 22 + away, body.top - 4 - hop - away, &BIRD[index]);
        }
        TrickId::Fish if on => {
            let index = ((c * 6.0).floor() as i64).rem_euclid(2) as usize;
            stamp(ctx, mx - 4, my - 2, &FISH[index]);
        }
        _ => {}
    }
}
