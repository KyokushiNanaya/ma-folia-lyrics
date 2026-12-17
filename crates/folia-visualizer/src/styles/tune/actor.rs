// The listening character as 48 × 48 pixel art, ported from upstream `tune/actor.ts`.

use super::character::Character;
use super::grid::js_round;
use super::mood::{Arms, Eyes};
use super::portraits;
use super::props::paint_props;
use super::stage::{Act, Stage};

pub type Rgba = [u8; 4];

pub const fn rgba(hex: u32) -> Rgba {
    [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255]
}

pub const ORANGE: Rgba = rgba(0xd77757);
pub const SHADE: Rgba = rgba(0xb25d40);
pub const DARK: Rgba = rgba(0x383838);
pub const CREAM: Rgba = rgba(0xf2ebe0);
pub const GRAY: Rgba = rgba(0x999999);
pub const BROWN: Rgba = rgba(0x8a5a3a);
pub const INK_BLACK: Rgba = rgba(0x1c1c1c);

pub const SHEET: i32 = 48;

#[derive(Clone, Debug)]
pub struct ActorCanvas {
    pub pixels: Vec<u8>,
    offset_y: i32,
    flip: bool,
    clip_bottom: Option<i32>,
}

impl ActorCanvas {
    pub fn new() -> Self {
        Self { pixels: vec![0; (SHEET * SHEET * 4) as usize], offset_y: 0, flip: false, clip_bottom: None }
    }

    pub fn save_transform(&mut self, offset_y: i32, flip: bool) {
        self.offset_y = offset_y;
        self.flip = flip;
        self.clip_bottom = None;
    }

    pub fn reset_transform(&mut self) {
        self.offset_y = 0;
        self.flip = false;
        self.clip_bottom = None;
    }

    pub fn set_clip_bottom(&mut self, clip: Option<i32>) {
        self.clip_bottom = clip;
    }

    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: Rgba) {
        if w <= 0 || h <= 0 {
            return;
        }
        for local_y in y..y + h {
            if let Some(clip) = self.clip_bottom
                && local_y >= clip
            {
                continue;
            }
            let device_y = local_y + self.offset_y;
            if !(0..SHEET).contains(&device_y) {
                continue;
            }
            for local_x in x..x + w {
                let device_x = if self.flip { SHEET - local_x - 1 } else { local_x };
                if !(0..SHEET).contains(&device_x) {
                    continue;
                }
                let index = ((device_y * SHEET + device_x) * 4) as usize;
                self.pixels[index..index + 4].copy_from_slice(&color);
            }
        }
    }

    pub fn stamp(&mut self, x: i32, y: i32, rows: &[&str], color: impl Fn(u8) -> Option<Rgba>) {
        for (row_index, row) in rows.iter().enumerate() {
            for (col, key) in row.bytes().enumerate() {
                if let Some(color) = color(key) {
                    self.fill_rect(x + col as i32, y + row_index as i32, 1, 1, color);
                }
            }
        }
    }

    fn paint_outline(&mut self, outline: [u8; 3]) {
        let solid: Vec<bool> = self.pixels.chunks_exact(4).map(|pixel| pixel[3] > 0).collect();
        let is_solid =
            |x: i32, y: i32| -> bool { x >= 0 && y >= 0 && x < SHEET && y < SHEET && solid[(y * SHEET + x) as usize] };
        for y in 0..SHEET {
            for x in 0..SHEET {
                if !is_solid(x, y)
                    && (is_solid(x - 1, y) || is_solid(x + 1, y) || is_solid(x, y - 1) || is_solid(x, y + 1))
                {
                    let index = ((y * SHEET + x) * 4) as usize;
                    self.pixels[index] = outline[0];
                    self.pixels[index + 1] = outline[1];
                    self.pixels[index + 2] = outline[2];
                    self.pixels[index + 3] = 102;
                }
            }
        }
    }
}

impl Default for ActorCanvas {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Body {
    pub top: i32,
    pub eyes: i32,
    #[allow(dead_code)]
    pub mouth: i32,
    pub ground: i32,
    pub hand: [i32; 2],
    pub held: [i32; 2],
}

pub fn figure_y(s: &Stage, beat: f64) -> i32 {
    let gait = if s.act == Act::Walk { s.gait } else { s.pose.step };
    let rise = gait % 2;
    let bob = i32::from(beat % 1.0 < 0.3);
    let free = s.act == Act::Listen || s.act == Act::Look;
    match s.act {
        Act::Fly => 9 + js_round((s.t * 1.7).sin() * 1.4) + s.pose.dip,
        Act::Type => 5 + bob,
        Act::Warm => 14 + bob,
        _ => {
            12 - rise - if s.act == Act::Guitar { bob } else { 0 }
                + if free || s.act == Act::Tea { s.pose.dip } else { 0 }
                + if free { s.pose.low } else { 0 }
        }
    }
}

pub fn sheet_base(act: Act) -> i32 {
    16 + match act {
        Act::Fly => 16,
        Act::Type => 18,
        Act::Warm => 26,
        _ => 22,
    }
}

pub fn head_on_sheet(s: &Stage, character: Character, beat: f64) -> (i32, i32) {
    let y = figure_y(s, beat);
    let lift = 16 - s.pose.air;
    if character == Character::Original {
        return (lift + y - if s.scene == 3 { 6 } else { 0 }, lift + y + 5);
    }
    let sits = i32::from(s.pose.low == 2 && (s.act == Act::Listen || s.act == Act::Look));
    let chin = y + sits + if s.act == Act::Fly { 5 } else { 3 };
    (lift + chin - 12, lift + chin - 2)
}

pub struct ActorPaint {
    pub pixels: Vec<u8>,
    pub anchor: i32,
}

pub fn paint_actor(s: &Stage, beat: f64, character: Character, outline: Option<[u8; 3]>) -> ActorPaint {
    let mut ctx = ActorCanvas::new();
    ctx.save_transform(16 - s.pose.air, s.pose.flip);
    let (anchor, body) = paint_pose(&mut ctx, s, beat, character);
    if let Some(body) = body
        && s.trick.is_some()
    {
        paint_props(&mut ctx, s, body);
    }
    ctx.reset_transform();
    if let Some(outline) = outline {
        ctx.paint_outline(outline);
    }
    ActorPaint { pixels: ctx.pixels, anchor: 16 + anchor }
}

struct Hands {
    right: [i32; 2],
    left: [i32; 2],
    links: Vec<[i32; 2]>,
    front: bool,
}

fn original_hands(y: i32, arms: Arms, side: i32, raised: i32, gait: i32, typing: i32) -> Hands {
    let left = [16, y + 4 - i32::from(gait == 3) - typing];
    match arms {
        Arms::Wave => Hands { right: [30 + side, y - 2], left, links: vec![[30, y]], front: false },
        Arms::Point => Hands { right: [31, y - 2], left, links: vec![[30, y]], front: false },
        Arms::Up => Hands { right: [31, y - 2], left: [15, y - 2], links: vec![[30, y], [17, y]], front: false },
        Arms::Mouth => Hands { right: [26, y + 4], left, links: Vec::new(), front: true },
        Arms::Eyes => Hands { right: [30, y + 1 - side], left: [16, y + side], links: Vec::new(), front: false },
        Arms::Head => Hands { right: [29 + side, y - 2], left, links: vec![[29 + side, y]], front: false },
        Arms::Hold => Hands { right: [27, y + 5], left: [19, y + 5], links: Vec::new(), front: true },
        Arms::Chest => Hands { right: [25, y + 4], left: [21, y + 4], links: Vec::new(), front: true },
        Arms::Out => Hands { right: [32, y + 3], left, links: vec![[30, y + 4], [31, y + 4]], front: false },
        Arms::Low => Hands { right: [31, y + 7], left, links: vec![[30, y + 6]], front: false },
        Arms::Down => Hands { right: [30, y + 4 - raised], left, links: Vec::new(), front: false },
    }
}

macro_rules! rect {
    ($ctx:expr, $x:expr, $y:expr, $w:expr, $h:expr) => {
        $ctx.fill_rect($x, $y, $w, $h, ORANGE)
    };
    ($ctx:expr, $x:expr, $y:expr, $w:expr, $h:expr, $color:expr) => {
        $ctx.fill_rect($x, $y, $w, $h, $color)
    };
}

fn paint_pose(ctx: &mut ActorCanvas, s: &Stage, beat: f64, character: Character) -> (i32, Option<Body>) {
    let act = s.act;
    let pose = s.pose;
    let gait = if act == Act::Walk { s.gait } else { pose.step };
    let bob = i32::from(beat % 1.0 < 0.3);
    let fly = act == Act::Fly;
    let typing = act == Act::Type;
    let warm = act == Act::Warm;
    let sip = act == Act::Tea && s.time % 3.0 > 2.0;
    let y = figure_y(s, beat);
    let glance = pose.gaze.unwrap_or_else(|| {
        if act == Act::Look && !pose.up {
            [0, -1, 0, 1][((s.time / 1.2).floor() as i64).rem_euclid(4) as usize]
        } else {
            s.dir as i32
        }
    });
    let look_up = if pose.up {
        1
    } else if pose.eyes == Eyes::Down {
        -1
    } else {
        0
    };
    let shut = s.t % 4.3 > 4.15 || sip || pose.eyes == Eyes::Closed;
    let eyes = if shut { 1 } else { 2 };
    let key = ((s.t * 9.0).floor() as i64).rem_euclid(3);
    let raised = if sip {
        3
    } else if warm {
        2
    } else if (typing && key == 1) || gait == 1 {
        1
    } else {
        0
    };
    let body: Body = if character == Character::Original {
        rect!(ctx, 18, y, 12, 8);
        let hands = original_hands(y, pose.arms, pose.side, raised, gait, i32::from(typing && key == 0));
        for link in &hands.links {
            rect!(ctx, link[0], link[1], 1, 1, ORANGE);
        }
        rect!(ctx, hands.left[0], hands.left[1], 2, 2, if hands.front { SHADE } else { ORANGE });
        rect!(ctx, hands.right[0], hands.right[1], 2, 2, if hands.front { SHADE } else { ORANGE });
        for x in [20, 27] {
            rect!(ctx, x + glance, y + 4 - eyes - look_up, 1, eyes, INK_BLACK);
        }
        if pose.mouth {
            rect!(ctx, 23, y + 5, 2, 2, INK_BLACK);
        }
        Body { top: y, eyes: y + 2, mouth: y + 5, ground: 22, hand: hands.right, held: [24, y + 5] }
    } else {
        portraits::paint_persona(ctx, character, s, y, shut, gait)
    };
    if fly && character == Character::Original {
        rect!(ctx, 18, y, 12, 1, DARK);
        for x in [19, 26] {
            rect!(ctx, x, y - 2, 3, 2, GRAY);
            rect!(ctx, x, y - 2, 1, 1, CREAM);
        }
    }
    if fly {
        for i in 0..6 {
            rect!(ctx, 4, y - 1 + i, 2 + i / 2, 1, CREAM);
        }
        rect!(ctx, 4, y, 1, 5, CREAM);
        rect!(ctx, 6, y + 5, 36, 6, CREAM);
        rect!(ctx, 8, y + 8, 32, 1, CREAM);
        rect!(ctx, 42, y + 6, 2, 4, BROWN);
        rect!(ctx, 16, y + 11, 18, 2, rgba(0xcbc1b2));
        rect!(ctx, 16, y + 12, 18, 1, DARK);
        let spin = ((s.t * 12.0).floor() as i64).rem_euclid(2) as i32;
        rect!(ctx, 44, y + 2 + spin * 4, 1, 12 - spin * 8, GRAY);
        return (16, Some(body));
    }
    if character == Character::Original && s.scene == 2 {
        rect!(ctx, 17, y - 1, 14, 1, DARK);
        for x in [16, 30] {
            rect!(ctx, x, y + 1, 2, 3, GRAY);
        }
    } else if character == Character::Original && s.scene == 3 {
        rect!(ctx, 19, y - 3, 10, 2, CREAM);
        rect!(ctx, 20, y - 4, 8, 1, CREAM);
        rect!(ctx, 18, y - 1, 12, 1, GRAY);
        rect!(ctx, 23, y - 6, 2, 2, CREAM);
    }
    let body = if character == Character::Original && s.scene == 3 { Body { top: y - 6, ..body } } else { body };
    if typing {
        rect!(ctx, 18, 13, 12, 5, GRAY);
        rect!(ctx, 18, 13, 12, 1, CREAM);
        rect!(ctx, 23, 15, 3, 1, ORANGE);
        rect!(ctx, 24, 14, 1, 3, ORANGE);
        return (18, Some(body));
    }
    if character == Character::Original {
        for (i, x) in [19, 21, 26, 28].into_iter().enumerate() {
            let lift = i32::from(gait == 1 + 2 * (i as i32 % 2));
            let length = (if warm { 24 } else { 22 }) - y - 8 - lift;
            if length > 0 {
                rect!(ctx, x, y + 8, 1, length, ORANGE);
            }
        }
        if pose.kick != 0 && pose.low == 2 {
            rect!(ctx, if pose.kick < 0 { 16 } else { 30 }, 21, 2, 1, ORANGE);
        }
    }
    if act == Act::Tea || warm {
        let mug = (if sip { 29 } else { 32 }) - if character == Character::Original { 0 } else { 3 };
        let top = y + if character == Character::Original {
            2 - i32::from(sip)
        } else if sip {
            -1
        } else {
            4
        };
        rect!(ctx, mug, top, 2, 3, CREAM);
        rect!(ctx, mug + 2, top + 1, 1, 1, CREAM);
    }
    if warm {
        rect!(ctx, 9, 24, 30, 2, BROWN);
        rect!(ctx, 9, 24, 30, 1, CREAM);
        return (26, Some(body));
    }
    if act == Act::Guitar {
        let shift = if character == Character::Original { 0 } else { -2 };
        let guitar = [
            "..................hh",
            "...............nnnh.",
            "..bbb.......nnn.....",
            ".bbbbbb..nnn........",
            "bbpkpbbnn...........",
            "bbbppbbb............",
            ".bbbbbb.............",
        ];
        for (i, line) in guitar.iter().enumerate() {
            for (j, c) in line.bytes().enumerate() {
                if c == b'.' {
                    continue;
                }
                let color = match c {
                    b'b' => CREAM,
                    b'n' => BROWN,
                    b'p' => ORANGE,
                    _ => DARK,
                };
                rect!(ctx, 16 + j as i32 + shift, y + 4 + i as i32 + shift, 1, 1, color);
            }
        }
        rect!(
            ctx,
            18 + shift,
            y + 7 + bob + shift,
            2,
            1,
            if character == Character::Original { ORANGE } else { rgba(0xffe3d3) }
        );
    }
    (22, Some(body))
}
