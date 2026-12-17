// Persona pixel art, ported from upstream `tune/portraits.ts`.

use super::actor::{ActorCanvas, Body, Rgba, rgba};
use super::character::Character;
use super::mood::{Arms, Eyes};
use super::stage::{Act, Stage};

const SKIN: Rgba = rgba(0xffe3d3);
const INK: Rgba = rgba(0x27232b);
const WHITE: Rgba = rgba(0xfff9f5);

fn palette(id: Character, key: u8) -> Option<Rgba> {
    let color = match id {
        Character::Chatgpt => match key {
            b'h' | b'w' => WHITE,
            b'a' => rgba(0xc8a8e6),
            b's' => SKIN,
            b'k' => INK,
            _ => return None,
        },
        Character::Claude => match key {
            b'h' => rgba(0xf58440),
            b'a' => rgba(0xffda66),
            b'w' => rgba(0xfff0d7),
            b's' => SKIN,
            b'k' => INK,
            _ => return None,
        },
        Character::Deepseek => match key {
            b'h' => rgba(0x5076bd),
            b'a' => rgba(0x65c5ef),
            b'w' => WHITE,
            b's' => SKIN,
            b'k' => rgba(0x384d84),
            _ => return None,
        },
        Character::Folia => match key {
            b'h' => rgba(0xd1dcf6),
            b'a' => rgba(0x659fff),
            b'w' => WHITE,
            b's' => SKIN,
            b'k' => rgba(0x383342),
            _ => return None,
        },
        Character::Kimi => match key {
            b'h' => rgba(0xd9d3f7),
            b'a' => rgba(0xa0baf3),
            b'w' => WHITE,
            b's' => SKIN,
            b'k' => rgba(0x292954),
            b'r' => rgba(0xff7064),
            b'y' => rgba(0xffe267),
            b'b' => rgba(0x44dfbf),
            _ => return None,
        },
        Character::Glm => match key {
            b'h' => rgba(0x49455b),
            b'a' => rgba(0x577ec5),
            b'w' => WHITE,
            b's' => SKIN,
            b'k' => rgba(0x242331),
            b'b' => rgba(0xaabbdb),
            _ => return None,
        },
        Character::Gemini => match key {
            b'h' => rgba(0x8980de),
            b'a' => rgba(0x73e2f3),
            b'w' => WHITE,
            b's' => SKIN,
            b'k' => rgba(0x47317a),
            b'p' => rgba(0xef9ad5),
            _ => return None,
        },
        Character::Original => return None,
    };
    Some(color)
}

fn stamp(ctx: &mut ActorCanvas, id: Character, x: i32, top: i32, rows: &[&str], mirror: bool, replace_c: Option<u8>) {
    for (row_index, row) in rows.iter().enumerate() {
        let bytes = row.as_bytes();
        for (col, key) in bytes.iter().enumerate() {
            let key = if *key == b'c' { replace_c.unwrap_or(b'c') } else { *key };
            let Some(color) = palette(id, key) else { continue };
            let dx = if mirror { bytes.len() - col - 1 } else { col };
            ctx.fill_rect(x + dx as i32, top + row_index as i32, 1, 1, color);
        }
    }
}

const HEAD: [&str; 12] = [
    ".....hhhhhh.....",
    "...hhhhhhhhhh...",
    "..hhhhhhhhhhhh..",
    ".hhhhhhhhhhhhhh.",
    ".hhhhhhhhhhhhhh.",
    ".hhhhshhhhshhhh.",
    ".hhhssshhssshhh.",
    ".hhsssssssssshh.",
    ".hhsssssssssshh.",
    ".hhsssssssssshh.",
    ".hhhsssssssshhh.",
    ".hhhhsssssshhhh.",
];

const OUTFIT_CHATGPT: [&str; 6] =
    [".aaawwwaaa.", ".aawwwwwaa.", "...awwwa...", "..wwawaww..", "..wwwwwww..", ".wwwwwwwww."];
const OUTFIT_CLAUDE: [&str; 6] =
    [".wwkkkkkww.", ".wwwkkkwww.", "..wkkwkkw..", "..kkwhwkk..", ".kkwwwwwkk.", ".kwwwwwwwk."];
const OUTFIT_DEEPSEEK: [&str; 6] =
    [".kkwwkwwkk.", ".kkwkkkwkk.", "..kkwwwkk..", "..kwwwwwk..", ".kwwwwwwwk.", ".kkkkkkkkk."];
const OUTFIT_FOLIA: [&str; 6] =
    [".wwaawaaww.", ".wwaaaaaww.", "...wawaw...", "..waawaaw..", "..wwwwwww..", ".wwwwwwwww."];
const OUTFIT_KIMI: [&str; 6] =
    [".wwkkwkkww.", ".wwwkkkwww.", "...kwawk...", "..kkkwkkk..", ".kkkwwwkkk.", "kkkwwwwwkkk"];
const OUTFIT_GLM: [&str; 6] =
    [".wwkkwkkww.", ".wwwkkkwww.", "..kkkakkk..", "..kkkwkkk..", ".kkkwwwkkk.", ".kkwwwwwkk."];
const OUTFIT_GEMINI: [&str; 6] =
    [".kkkwswkkk.", ".kkkwwwkkk.", "..kkkakkk..", "..kkahakk..", ".kkhhahhkk.", ".kwwwwwwwk."];

const WINGS: [&str; 6] = [".....aa", "...aaaa", ".aaaaaa", "aaaaaa.", "aa..a..", "a......"];
const FOLIA_LOCKS: [&str; 7] = ["hhhhh", "hhhhh", "hhhhh", "hhhhh", ".hhhh", ".hhhh", "..hh."];
const SILVER_LOCKS: [&str; 7] = ["..hhh", ".hhhh", ".hahh", "hhahh", "haah.", ".aa..", "..a.."];
const DARK_LOCKS: [&str; 7] = ["hhhh", "hhhk", "hhhk", "hahk", "hahk", "ahh.", ".h.."];
const TAIL: [&str; 7] = [".....hh..", "...hhhhh.", "..hhhhhhh", "hhhhhhhww", ".hhhhwww.", "....www..", "....w...."];
const LOCKS: [&str; 6] = ["..hhh", ".hhhh", "hhhhh", "hhhhh", "h.hh.", "..h.."];

const RAISED_W0: [&str; 8] = ["...ss.", "...ss.", "...ss.", "..cc..", "..cc..", ".cc...", "cc....", "c....."];
const RAISED_W1: [&str; 8] = [".....ss", ".....ss", "....ss.", "...cc..", "..cc...", ".cc....", "cc.....", "c......"];
const RAISED_POINT: [&str; 8] =
    [".......ss", "......ss.", ".....ss..", "....cc...", "...cc....", "..cc.....", ".cc......", "cc......."];
const TO_MOUTH: [&str; 4] = ["ss..", "ss..", ".cc.", "..cc"];
const TO_EYE: [&str; 7] = ["ss..", "ss..", ".c..", ".cc.", "..c.", "..cc", "...c"];
const TO_HEAD: [&str; 15] =
    ["ss.", "ss.", ".c.", ".c.", ".c.", ".c.", ".c.", ".c.", ".c.", ".c.", ".c.", ".c.", ".c.", "cc.", "cc."];
const HELD: [&str; 2] = ["ss....ss", "ss....ss"];
const TOGETHER: [&str; 2] = [".ssss.", "ssssss"];
const OUTWARD: [&str; 2] = ["cccss", "...ss"];
const DOWNWARD: [&str; 4] = ["cc...", ".cc..", "..ss.", "..ss."];

struct Arm {
    x: i32,
    y: i32,
    art: &'static [&'static str],
    mirror: bool,
}

struct ArmPlan {
    list: Vec<Arm>,
    left: bool,
    right: bool,
    hand: [i32; 2],
}

fn arms_for(arms: Arms, side: i32, chin: i32, top: i32) -> ArmPlan {
    match arms {
        Arms::Wave => ArmPlan {
            list: vec![Arm { x: 30, y: chin - 8, art: if side != 0 { &RAISED_W1 } else { &RAISED_W0 }, mirror: false }],
            left: true,
            right: false,
            hand: [33 + side * 2, chin - 8],
        },
        Arms::Point => ArmPlan {
            list: vec![Arm { x: 30, y: chin - 8, art: &RAISED_POINT, mirror: false }],
            left: true,
            right: false,
            hand: [37, chin - 8],
        },
        Arms::Up => ArmPlan {
            list: vec![
                Arm { x: 30, y: chin - 8, art: &RAISED_W0, mirror: false },
                Arm { x: 13, y: chin - 8, art: &RAISED_W0, mirror: true },
            ],
            left: false,
            right: false,
            hand: [33, chin - 8],
        },
        Arms::Mouth => ArmPlan {
            list: vec![Arm { x: 25, y: chin - 2, art: &TO_MOUTH, mirror: false }],
            left: true,
            right: false,
            hand: [25, chin - 2],
        },
        Arms::Eyes => ArmPlan {
            list: vec![
                Arm { x: 26, y: chin - 5 + side, art: &TO_EYE, mirror: false },
                Arm { x: 18, y: chin - 4 - side, art: &TO_EYE, mirror: true },
            ],
            left: false,
            right: false,
            hand: [26, chin - 5],
        },
        Arms::Head => ArmPlan {
            list: vec![Arm { x: 29 + side, y: top - 1, art: &TO_HEAD, mirror: false }],
            left: true,
            right: false,
            hand: [29 + side, top - 1],
        },
        Arms::Hold => ArmPlan {
            list: vec![Arm { x: 20, y: chin + 2, art: &HELD, mirror: false }],
            left: false,
            right: false,
            hand: [26, chin + 2],
        },
        Arms::Chest => ArmPlan {
            list: vec![Arm { x: 21, y: chin + 1, art: &TOGETHER, mirror: false }],
            left: false,
            right: false,
            hand: [24, chin + 1],
        },
        Arms::Out => ArmPlan {
            list: vec![Arm { x: 28, y: chin + 1, art: &OUTWARD, mirror: false }],
            left: true,
            right: false,
            hand: [31, chin + 1],
        },
        Arms::Low => ArmPlan {
            list: vec![Arm { x: 28, y: chin + 1, art: &DOWNWARD, mirror: false }],
            left: true,
            right: false,
            hand: [30, chin + 3],
        },
        Arms::Down => ArmPlan { list: Vec::new(), left: true, right: true, hand: [28, chin + 1] },
    }
}

pub fn paint_persona(ctx: &mut ActorCanvas, id: Character, s: &Stage, y: i32, closed: bool, gait: i32) -> Body {
    let sitting = s.pose.low == 2 && (s.act == Act::Listen || s.act == Act::Look);
    if !sitting {
        return paint_figure(ctx, id, s, y, closed, gait, false);
    }
    ctx.set_clip_bottom(Some(22));
    let body = paint_figure(ctx, id, s, y + 1, closed, gait, true);
    ctx.set_clip_bottom(None);
    body
}

fn paint_figure(
    ctx: &mut ActorCanvas,
    id: Character,
    s: &Stage,
    y: i32,
    closed: bool,
    gait: i32,
    sitting: bool,
) -> Body {
    let pose = s.pose;
    let act = s.act;
    let fly = act == Act::Fly;
    let listening = id == Character::Folia
        && (fly || act == Act::Listen || act == Act::Look)
        && pose.arms == Arms::Down
        && s.trick.is_none();
    let chin = y + if fly { 5 } else { 3 };
    let top = chin - HEAD.len() as i32;
    let sway = super::grid::js_round((s.t * 2.0).sin());
    let sleeve_char = if matches!(id, Character::Deepseek | Character::Gemini) { b'k' } else { b'w' };
    let sleeve_row = if sleeve_char == b'k' { "kk" } else { "ww" };
    let arms = arms_for(if fly { Arms::Down } else { pose.arms }, pose.side, chin, top);
    let body = Body { top, eyes: top + 7, mouth: top + 10, ground: 22, hand: arms.hand, held: [24, chin + 2] };

    if !fly {
        for right in [false, true] {
            if id == Character::Kimi {
                stamp(ctx, id, (if right { 29 } else { 14 }) + sway, chin - 2, &SILVER_LOCKS, right, None);
            } else if id == Character::Glm {
                stamp(ctx, id, if right { 29 } else { 15 }, chin - 2, &DARK_LOCKS, right, None);
            } else if id == Character::Folia {
                stamp(ctx, id, if right { 28 } else { 15 }, chin - 2, &FOLIA_LOCKS, right, None);
            } else {
                stamp(ctx, id, (if right { 29 } else { 14 }) + sway, chin - 2, &LOCKS, right, None);
            }
            if id == Character::Chatgpt {
                stamp(ctx, id, if right { 28 } else { 13 }, chin + 1, &WINGS, right, None);
            }
            if sitting {
                if pose.kick == if right { 1 } else { -1 } {
                    ctx.fill_rect(if right { 29 } else { 16 }, 20, 3, 1, WHITE);
                } else {
                    ctx.fill_rect(if right { 28 } else { 17 }, 21, 3, 1, WHITE);
                }
            } else if act != Act::Type && act != Act::Warm {
                let lift = i32::from(gait == if right { 3 } else { 1 });
                let spread = if gait % 2 == 0 && act == Act::Walk { if right { 1 } else { -1 } } else { 0 };
                ctx.fill_rect((if right { 25 } else { 21 }) + spread, chin + 5, 2, 22 - chin - 5 - lift, WHITE);
            }
        }
        if id == Character::Glm {
            stamp(ctx, id, 29, chin - 1 + sway, &TAIL, false, None);
        }
        if id == Character::Deepseek {
            stamp(
                ctx,
                id,
                28,
                chin + 1 + sway,
                &["..hh..hh", "...hhhh.", "....hh..", "...hh...", "hhhh...."],
                false,
                None,
            );
        }
        if id == Character::Gemini {
            stamp(ctx, id, 28, chin + 2 + sway, &["......h", ".....hh", "h..hhhh", "hhhhhh.", ".hhhh.."], false, None);
        }
        let outfit: &[&str; 6] = match id {
            Character::Chatgpt => &OUTFIT_CHATGPT,
            Character::Claude => &OUTFIT_CLAUDE,
            Character::Deepseek => &OUTFIT_DEEPSEEK,
            Character::Folia => &OUTFIT_FOLIA,
            Character::Kimi => &OUTFIT_KIMI,
            Character::Glm => &OUTFIT_GLM,
            _ => &OUTFIT_GEMINI,
        };
        stamp(ctx, id, 19, chin, outfit, false, None);
        let typing = ((s.t * 9.0).floor() as i64).rem_euclid(2) as i32;
        let left = if act == Act::Type { typing } else { i32::from(gait == 3) };
        let right = if act == Act::Type { 1 - typing } else { i32::from(gait == 1) };
        if !listening {
            if arms.left {
                stamp(ctx, id, 19, chin + 1 - left, &[sleeve_row, "ss"], false, Some(sleeve_char));
            }
            if arms.right {
                stamp(ctx, id, 28, chin + 1 - right, &[sleeve_row, "ss"], false, Some(sleeve_char));
            }
        }
    }
    stamp(ctx, id, 16, top, &HEAD, false, None);
    match id {
        Character::Chatgpt => {
            for right in [false, true] {
                stamp(
                    ctx,
                    id,
                    if right { 27 } else { 17 },
                    top - 3,
                    &[".hh.", "hh..", "hh..", "hhh.", ".hhh"],
                    right,
                    None,
                );
                stamp(ctx, id, if right { 30 } else { 14 }, top + 7, &["sss", ".ss"], right, None);
            }
            stamp(ctx, id, 22, top - 2, &[".hh", "hh."], false, None);
            stamp(ctx, id, 27, top + 2, &[".aaa.", "aawwa", "awawa", "awwaa", ".aaa.", "..a..", "..a.."], false, None);
        }
        Character::Claude => {
            stamp(ctx, id, 29, top + 3, &["kkk.", "kkk.", "kkww", ".k.w", "...w"], false, None);
            stamp(ctx, id, 27, top, &["a.a.a", ".aaa.", "aahaa", ".aaa.", "a.a.a"], false, None);
        }
        Character::Deepseek => {
            stamp(ctx, id, 18, top - 3, &["..hhh.", ".h...h", ".h....", "..h..."], false, None);
            stamp(
                ctx,
                id,
                17,
                top - 1,
                &["....ww.ww.....", "..wwwwwwwwww..", ".wwwhhhhhhhww.", "wwhhhhhhhhhhww", "whhhhhhhhhhhhw"],
                false,
                None,
            );
            stamp(ctx, id, 29, top + 2, &["a..a", "aaaa", "a..a"], false, None);
            for right in [false, true] {
                stamp(ctx, id, if right { 31 } else { 13 }, top + 7, &["..h", ".hh", "www"], right, None);
            }
        }
        Character::Kimi => {
            stamp(
                ctx,
                id,
                17,
                top - 2,
                &["....ww.ww.....", "..wwwwwwwww...", ".wwaaaaaaaaww.", "wwahhhhhhhhaww", "wahhhhhhhhhhha"],
                false,
                None,
            );
            stamp(ctx, id, 28, top + 3, &["kk..kk", "kkwwkk", ".kkkk.", ".k..k.", "k...kk"], false, None);
            stamp(
                ctx,
                id,
                26,
                top - 1,
                &["...w......", "..wkw..rrr", ".wkkkw.yyy", "wkkkkkwbbb", "wwwwwww..."],
                false,
                None,
            );
            stamp(ctx, id, 31, top + 5, &["a", "a", "a", "ww", "ww"], false, None);
        }
        Character::Glm => {
            for right in [false, true] {
                stamp(
                    ctx,
                    id,
                    if right { 29 } else { 12 },
                    top,
                    &["....hhh", "..hhhhh", "hhhhhhh", ".hwwwhh", "...wwhh"],
                    right,
                    None,
                );
            }
            stamp(
                ctx,
                id,
                18,
                top - 2,
                &[
                    "...ww..ww...",
                    ".wwwwwwwwww.",
                    "wwkkkkkkkkww",
                    "wkkkkkkkkkkw",
                    "wkbkkbbkkbkw",
                    ".kkbbkkbbkk.",
                    "..www..www..",
                ],
                false,
                None,
            );
            stamp(ctx, id, 30, top + 3, &["aw.", "a.w", "a..", "a..", "bb.", "bw.", "b.."], false, None);
        }
        Character::Folia => {
            stamp(ctx, id, 23, top - 3, &["hh.", ".hh", ".h."], false, None);
            for right in [false, true] {
                stamp(ctx, id, if right { 27 } else { 17 }, top - 2, &["w...", "www.", "wwww", ".www"], right, None);
                stamp(
                    ctx,
                    id,
                    if right { 29 } else { 14 },
                    top + 4,
                    &["..hkh", ".hhkh", ".hkhh", ".hkkk", "hhkkk", "hhkkk", ".hkkh", ".hhhh"],
                    right,
                    None,
                );
                if listening {
                    stamp(
                        ctx,
                        id,
                        if right { 27 } else { 16 },
                        top + 9,
                        &[".s...", ".ss..", "..ss.", "...sw", "...ww"],
                        right,
                        None,
                    );
                }
            }
            stamp(
                ctx,
                id,
                17,
                top,
                &["....hhhhhh....", "..kkkkkkkkkk..", ".kkhhhhhhhhkk.", "kkhhhhhhhhhhkk", "khhhhhhhhhhhhk"],
                false,
                None,
            );
            stamp(ctx, id, 28, top + 3, &["aaa", "a..", "aaa", "a..", "a.."], false, None);
            if listening {
                stamp(ctx, id, 20, top + 8, &["kkk..kkk"], false, None);
                return body;
            }
        }
        _ => {
            for right in [false, true] {
                stamp(
                    ctx,
                    id,
                    if right { 27 } else { 17 },
                    top - 2,
                    &["ph..", "pph.", "ppph", "pphh", "phhh"],
                    right,
                    None,
                );
            }
            stamp(ctx, id, 22, top - 3, &[".hhh", "hh..", "h..."], false, None);
            stamp(ctx, id, 27, top + 2, &["..a..", "..a..", "aaaaa", "..a..", "..a.."], false, None);
            for right in [false, true] {
                stamp(ctx, id, if right { 30 } else { 15 }, top + 5, &[".hh", "hhh", "hhh", ".hh"], right, None);
            }
        }
    }
    for arm in &arms.list {
        stamp(ctx, id, arm.x, arm.y, arm.art, arm.mirror, Some(sleeve_char));
    }
    let glance = pose.gaze.unwrap_or_else(|| {
        if act == Act::Look && !pose.up {
            [0, -1, 0, 1][((s.time / 1.2).floor() as i64).rem_euclid(4) as usize]
        } else {
            s.dir as i32
        }
    });
    let up = if pose.up {
        1
    } else if pose.eyes == Eyes::Down {
        -1
    } else {
        0
    };
    for right in [false, true] {
        let color = if id == Character::Gemini { if right { rgba(0xf6bb10) } else { rgba(0xca3889) } } else { INK };
        ctx.fill_rect(
            (if right { 26 } else { 21 }) + glance,
            top + (if closed { 9 } else { 7 }) - up,
            if closed { 2 } else { 1 },
            if closed { 1 } else { 3 },
            color,
        );
    }
    if pose.mouth {
        ctx.fill_rect(23, top + 10, 2, 2, INK);
    }
    body
}
