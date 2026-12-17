// How a little doing moves the figure, ported from upstream `tune/tricks.ts`.

use super::grid::js_round;
use super::mood::{Arms, Eyes, Pose};
use super::pet::{Doing, EDGE, TrickId};

fn cycle(c: f64, per: f64, count: i64) -> i64 {
    ((c / per).floor() as i64).rem_euclid(count)
}

pub fn edge_of(d: &Doing) -> bool {
    d.age < EDGE || d.length - d.age < EDGE
}

fn sits(id: TrickId) -> bool {
    id == TrickId::SwingLegs
}

pub fn perform(pose: Pose, doing: Option<Doing>, hands: bool) -> Pose {
    let Some(d) = doing else { return pose };
    let base = Pose { dip: 0, step: 0, ..pose };
    if edge_of(&d) {
        let low = if sits(d.id) && pose.low < 2 { 1 } else { pose.low };
        return Pose { low, air: if low > 0 { 0 } else { pose.air }, ..base };
    }
    let c = d.clock;
    let mut merged = base;
    let mut air_override: Option<i32> = None;
    match d.id {
        TrickId::Stretch => {
            merged.arms = Arms::Up;
            merged.eyes = Eyes::Closed;
            merged.mouth = d.age > d.length * 0.35 && d.age < d.length * 0.7;
        }
        TrickId::Yawn => {
            merged.arms = if hands { Arms::Mouth } else { Arms::Down };
            merged.eyes = Eyes::Closed;
            merged.mouth = c % 2.2 < 1.6;
        }
        TrickId::SwingLegs => {
            merged.low = 2;
            merged.kick = if cycle(c, 0.4, 2) != 0 { 1 } else { -1 };
            merged.gaze = Some([0, 1, 0, -1][cycle(c, 1.6, 4) as usize]);
        }
        TrickId::LookAround => {
            merged.gaze = Some([-1, -1, 0, 1, 1, 0][cycle(c, 0.6, 6) as usize]);
            merged.up = cycle(c, 1.8, 3) == 2;
        }
        TrickId::Scratch => {
            merged.arms = Arms::Head;
            merged.side = cycle(c, 0.15, 2) as i32;
            merged.eyes = if cycle(c, 1.0, 3) == 1 { Eyes::Closed } else { Eyes::Auto };
        }
        TrickId::RubEyes => {
            merged.arms = Arms::Eyes;
            merged.side = cycle(c, 0.2, 2) as i32;
            merged.eyes = Eyes::Closed;
        }
        TrickId::Doze => {
            merged.eyes = Eyes::Closed;
            merged.dip = i32::from((c * 1.4).sin() > 0.2);
            merged.arms = if hands { Arms::Hold } else { Arms::Down };
        }
        TrickId::Read => {
            merged.arms = if hands { Arms::Hold } else { Arms::Down };
            merged.eyes = Eyes::Down;
        }
        TrickId::Drink => {
            let sip = hands && c % 2.6 > 1.5;
            merged.arms = if hands { if sip { Arms::Mouth } else { Arms::Hold } } else { Arms::Down };
            merged.eyes = if sip { Eyes::Closed } else { Eyes::Auto };
        }
        TrickId::Hum => {
            merged.eyes = if cycle(c, 1.2, 3) != 0 { Eyes::Closed } else { Eyes::Auto };
            merged.mouth = cycle(c, 0.5, 2) == 1;
            merged.gaze = Some(if cycle(c, 0.8, 2) != 0 { 1 } else { -1 });
        }
        TrickId::Bubbles => {
            merged.mouth = c % 1.4 < 0.4;
            merged.up = true;
        }
        TrickId::Yoyo => {
            merged.arms = Arms::Out;
            merged.eyes = Eyes::Down;
            merged.side = cycle(c, 0.45, 2) as i32;
        }
        TrickId::Juggle => {
            merged.arms = Arms::Hold;
            merged.up = true;
        }
        TrickId::PaperPlane => {
            if c < 0.9 {
                merged.arms = Arms::Hold;
                merged.eyes = Eyes::Down;
            } else if c < 1.4 {
                merged.arms = Arms::Out;
                merged.gaze = Some(1);
            } else {
                merged.gaze = Some(1);
                merged.up = true;
            }
        }
        TrickId::Butterfly => {
            let hop = c % 1.8 > 1.3;
            merged.gaze = Some(if (c * 2.0 + d.variant * 6.0).sin() > 0.0 { 1 } else { -1 });
            merged.up = true;
            air_override = Some(i32::from(hop));
            merged.arms = if hop { Arms::Up } else { Arms::Down };
        }
        TrickId::KickStone => {
            if c > 0.8 && c < 1.15 {
                merged.kick = 1;
                merged.step = 3;
                merged.gaze = Some(1);
            } else {
                merged.eyes = if c < 0.8 { Eyes::Down } else { Eyes::Auto };
                merged.gaze = Some(1);
            }
        }
        TrickId::Tinker => {
            merged.arms = if c % 1.2 < 0.7 { Arms::Out } else { Arms::Down };
            merged.gaze = Some(1);
        }
        TrickId::Spin => {
            merged.flip = cycle(c, 0.2, 2) == 1;
            air_override = Some(cycle(c, 0.4, 2) as i32);
        }
        TrickId::Umbrella => {
            merged.arms = if hands { Arms::Head } else { Arms::Down };
            merged.side = 0;
            merged.up = true;
        }
        TrickId::Stargaze => merged.up = true,
        TrickId::SmellFlower => {
            merged.arms = Arms::Mouth;
            merged.eyes = if c > 0.6 { Eyes::Closed } else { Eyes::Auto };
        }
        TrickId::PetCat => {
            merged.arms = if c % 1.0 < 0.6 { Arms::Low } else { Arms::Out };
            merged.eyes = Eyes::Down;
            merged.gaze = Some(1);
        }
        TrickId::CatchSnow => {
            merged.arms = Arms::Out;
            merged.up = c % 2.0 < 1.2;
            merged.eyes = if c % 2.0 < 1.2 { Eyes::Auto } else { Eyes::Down };
        }
        TrickId::MoonGaze => merged.up = true,
        TrickId::Kite => {
            merged.arms = Arms::Up;
            merged.up = true;
            merged.gaze = Some(1);
            merged.side = cycle(c, 0.7, 2) as i32;
        }
        TrickId::HeartHands => {
            merged.arms = Arms::Chest;
            merged.eyes = Eyes::Closed;
        }
        TrickId::Sunglasses => {
            merged.gaze = Some(0);
            merged.up = false;
        }
        TrickId::BirdOnHead => {
            merged.up = true;
            merged.gaze = Some(if cycle(c, 1.5, 2) != 0 { 1 } else { 0 });
        }
        TrickId::Fireflies => {
            merged.gaze = Some(js_round((c * 1.3 + d.variant * 6.0).sin()));
            merged.up = (c * 1.3).cos() > 0.0;
        }
        TrickId::Fish => {
            merged.arms = Arms::Hold;
            merged.eyes = if c % 1.6 < 0.8 { Eyes::Down } else { Eyes::Auto };
        }
        TrickId::WaveBye => {
            merged.arms = Arms::Wave;
            merged.side = cycle(c, 0.3, 2) as i32;
        }
    }
    merged.air = pose.air.max(air_override.unwrap_or(0));
    if !hands {
        merged.arms = pose.arms;
    }
    if !sits(d.id) {
        merged.low = pose.low;
    }
    if merged.low > 0 {
        merged.air = 0;
        merged.dip = 0;
    }
    merged
}
