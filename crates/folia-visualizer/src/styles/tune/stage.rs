// The character's script through a scene and where it stands at a moment.
// Port of upstream `tune/stage.ts`.

use super::grid::{Grid, js_round, js_sign, terrain};
use super::mood::Pose;
use super::pet::Doing;

pub const WALK_SPEED: f64 = 0.09;
pub const GAIT_STRIDE: f64 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Walk,
    Type,
    Listen,
    Tea,
    Guitar,
    Look,
    Warm,
    Fly,
}

impl Act {
    pub fn is_free(self) -> bool {
        matches!(self, Self::Listen | Self::Look)
    }
}

#[derive(Clone, Copy)]
pub struct Stop {
    pub x: f64,
    pub act: Act,
    pub stay: f64,
}

const HILLS: [Stop; 4] = [
    Stop { x: 0.2, act: Act::Guitar, stay: 14.0 },
    Stop { x: 0.52, act: Act::Look, stay: 9.0 },
    Stop { x: 0.68, act: Act::Listen, stay: 10.0 },
    Stop { x: 0.84, act: Act::Guitar, stay: 12.0 },
];
const ROOM: [Stop; 5] = [
    Stop { x: 0.3, act: Act::Type, stay: 12.0 },
    Stop { x: 0.53, act: Act::Listen, stay: 11.0 },
    Stop { x: 0.75, act: Act::Tea, stay: 7.0 },
    Stop { x: 0.91, act: Act::Guitar, stay: 12.0 },
    Stop { x: 0.13, act: Act::Look, stay: 9.0 },
];
const SNOW: [Stop; 4] = [
    Stop { x: 0.32, act: Act::Warm, stay: 14.0 },
    Stop { x: 0.5, act: Act::Listen, stay: 9.0 },
    Stop { x: 0.7, act: Act::Look, stay: 9.0 },
    Stop { x: 0.12, act: Act::Look, stay: 8.0 },
];

fn stops(scene: usize) -> &'static [Stop] {
    match scene {
        1 => &HILLS,
        2 => &ROOM,
        3 => &SNOW,
        _ => &[],
    }
}

#[derive(Clone, Copy)]
pub struct ActorAt {
    pub x: f64,
    pub act: Act,
    pub dir: f64,
    pub time: f64,
    pub left: f64,
}

fn actor_at(stops: &[Stop], world: f64, t: f64) -> ActorAt {
    let walk = |i: usize| (stops[(i + 1) % stops.len()].x - stops[i].x) * world / WALK_SPEED;
    let duration: f64 = stops.iter().enumerate().map(|(i, stop)| stop.stay + walk(i).abs()).sum();
    let mut time = t.rem_euclid(duration);
    for (i, stop) in stops.iter().enumerate() {
        if time < stop.stay {
            return ActorAt { x: stop.x * world, act: stop.act, dir: 0.0, time, left: stop.stay - time };
        }
        time -= stop.stay;
        let leg = walk(i);
        let dir = js_sign(leg);
        if time < leg.abs() {
            return ActorAt {
                x: stop.x * world + dir * WALK_SPEED * time,
                act: Act::Walk,
                dir,
                time,
                left: leg.abs() - time,
            };
        }
        time -= leg.abs();
    }
    ActorAt { x: stops[0].x * world, act: stops[0].act, dir: 0.0, time: 0.0, left: stops[0].stay }
}

pub fn hill_ground(g: &Grid, x: f64) -> i32 {
    (f64::from(g.floor) + f64::from(g.rows) * (0.04 - 0.1 * terrain(x / (f64::from(g.cols) * 0.45) + 0.3, 5.0))).floor()
        as i32
}

#[derive(Clone)]
pub struct Stage {
    pub scene: usize,
    pub t: f64,
    pub gait: i32,
    pub world: f64,
    pub cam: f64,
    pub x: f64,
    pub y: f64,
    pub act: Act,
    pub dir: f64,
    pub time: f64,
    pub spot: f64,
    pub pose: Pose,
    pub trick: Option<Doing>,
}

pub fn stage(g: &Grid, scene: usize, t: f64, walk: f64, pose: Pose, trick: Option<Doing>) -> Stage {
    let stops = stops(scene);
    if stops.is_empty() {
        return Stage {
            scene,
            t,
            gait: 0,
            world: f64::from(g.cols),
            cam: 0.0,
            x: f64::from(g.cols) * (0.5 + (t * 0.21).sin() * 0.12),
            y: f64::from(g.horizon) + (t * 0.33).sin() * f64::from(g.rows) * 0.018,
            act: Act::Fly,
            dir: 0.0,
            time: t,
            spot: 0.0,
            pose,
            trick,
        };
    }
    let world_factor = if scene == 3 { 2.6 } else { 3.0 };
    let actor = actor_at(stops, world_factor, walk);
    let mut avg = 0.0;
    for i in 0..8 {
        avg += actor_at(stops, world_factor, walk - 0.2 * f64::from(i)).x / 8.0;
    }
    let view = (avg - 0.5).clamp(0.0, world_factor - 1.0) * f64::from(g.cols);
    let cam = view.floor();
    let x = js_round(actor.x * f64::from(g.cols) - view) as f64 + cam;
    let walked = actor.time * WALK_SPEED * f64::from(g.cols) * 115.0 / f64::from(g.cols.min(2 * g.rows));
    let stride = ((walked / GAIT_STRIDE).floor() as i64 % 4) as i32;
    let gait = if actor.act == Act::Walk { if pose.halt { stride & !1 } else { stride } } else { 0 };
    let mut y = if scene == 1 { hill_ground(g, x) } else { g.floor } as f64;
    if actor.act == Act::Type {
        y -= 4.0;
    }
    if scene == 2 && actor.act == Act::Guitar {
        y -= 3.0;
    }
    Stage {
        scene,
        t,
        gait,
        world: f64::from(g.cols) * world_factor,
        cam,
        x: x - cam,
        y: y + 0.85,
        act: actor.act,
        dir: actor.dir,
        time: actor.time,
        spot: actor.x / world_factor,
        pose,
        trick,
    }
}

pub fn act_at(scene: usize, walk: f64) -> (Act, f64) {
    let stops = stops(scene);
    if stops.is_empty() {
        return (Act::Fly, f64::INFINITY);
    }
    let actor = actor_at(stops, if scene == 3 { 2.6 } else { 3.0 }, walk);
    (actor.act, actor.left)
}
