// The character's little doings and lyric-keyword props, ported from upstream `tune/pet.ts`.

use std::collections::HashMap;

use unicode_normalization::UnicodeNormalization;
use unicode_properties::{GeneralCategoryGroup, UnicodeGeneralCategory};
use unicode_script::{Script, UnicodeScript};

use super::stage::Act;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TrickId {
    Stretch,
    Yawn,
    SwingLegs,
    LookAround,
    Scratch,
    RubEyes,
    Doze,
    Read,
    Drink,
    Hum,
    Bubbles,
    Yoyo,
    Juggle,
    PaperPlane,
    Butterfly,
    KickStone,
    Tinker,
    Spin,
    Umbrella,
    Stargaze,
    SmellFlower,
    PetCat,
    CatchSnow,
    MoonGaze,
    Kite,
    HeartHands,
    Sunglasses,
    BirdOnHead,
    Fireflies,
    Fish,
    WaveBye,
}

pub const TRICK_IDS: [TrickId; 31] = [
    TrickId::Stretch,
    TrickId::Yawn,
    TrickId::SwingLegs,
    TrickId::LookAround,
    TrickId::Scratch,
    TrickId::RubEyes,
    TrickId::Doze,
    TrickId::Read,
    TrickId::Drink,
    TrickId::Hum,
    TrickId::Bubbles,
    TrickId::Yoyo,
    TrickId::Juggle,
    TrickId::PaperPlane,
    TrickId::Butterfly,
    TrickId::KickStone,
    TrickId::Tinker,
    TrickId::Spin,
    TrickId::Umbrella,
    TrickId::Stargaze,
    TrickId::SmellFlower,
    TrickId::PetCat,
    TrickId::CatchSnow,
    TrickId::MoonGaze,
    TrickId::Kite,
    TrickId::HeartHands,
    TrickId::Sunglasses,
    TrickId::BirdOnHead,
    TrickId::Fireflies,
    TrickId::Fish,
    TrickId::WaveBye,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    Feet,
    Free,
    Head,
}

#[derive(Clone, Copy, Debug)]
pub struct TrickDef {
    pub need: Need,
    pub seconds: (f64, f64),
    pub cooldown: f64,
    pub weight: f64,
    pub calm: bool,
}

pub fn def(id: TrickId) -> TrickDef {
    let seconds = |a, b| (a, b);
    let calm = |weight, calm| (weight, calm);
    let (need, seconds, cooldown, (weight, is_calm)) = match id {
        TrickId::Stretch => (Need::Feet, seconds(2.4, 3.4), 40.0, calm(1.0, true)),
        TrickId::Yawn => (Need::Head, seconds(2.0, 2.8), 45.0, calm(1.0, true)),
        TrickId::SwingLegs => (Need::Free, seconds(5.0, 8.0), 50.0, calm(1.0, true)),
        TrickId::LookAround => (Need::Head, seconds(3.0, 5.0), 25.0, calm(1.2, true)),
        TrickId::Scratch => (Need::Free, seconds(2.0, 3.0), 30.0, calm(1.0, false)),
        TrickId::RubEyes => (Need::Free, seconds(1.8, 2.6), 40.0, calm(0.8, false)),
        TrickId::Doze => (Need::Head, seconds(5.0, 8.0), 60.0, calm(0.8, true)),
        TrickId::Read => (Need::Free, seconds(6.0, 9.0), 50.0, calm(1.0, true)),
        TrickId::Drink => (Need::Free, seconds(4.0, 6.0), 40.0, calm(1.0, true)),
        TrickId::Hum => (Need::Head, seconds(4.0, 6.0), 30.0, calm(1.0, false)),
        TrickId::Bubbles => (Need::Head, seconds(4.0, 6.0), 35.0, calm(0.8, false)),
        TrickId::Yoyo => (Need::Feet, seconds(4.0, 6.0), 40.0, calm(0.8, false)),
        TrickId::Juggle => (Need::Feet, seconds(4.0, 6.0), 40.0, calm(0.8, false)),
        TrickId::PaperPlane => (Need::Feet, seconds(4.5, 5.2), 50.0, calm(0.8, false)),
        TrickId::Butterfly => (Need::Feet, seconds(5.0, 7.0), 50.0, calm(0.8, false)),
        TrickId::KickStone => (Need::Feet, seconds(3.0, 3.6), 35.0, calm(0.8, false)),
        TrickId::Tinker => (Need::Feet, seconds(3.0, 4.5), 40.0, calm(0.9, false)),
        TrickId::Spin => (Need::Feet, seconds(1.6, 2.4), 30.0, calm(0.7, false)),
        TrickId::Umbrella => (Need::Free, seconds(5.0, 7.0), 60.0, calm(0.0, true)),
        TrickId::Stargaze => (Need::Head, seconds(4.0, 6.0), 60.0, calm(0.0, true)),
        TrickId::SmellFlower => (Need::Free, seconds(3.0, 4.0), 60.0, calm(0.0, true)),
        TrickId::PetCat => (Need::Free, seconds(5.0, 7.0), 60.0, calm(0.0, false)),
        TrickId::CatchSnow => (Need::Free, seconds(4.0, 6.0), 60.0, calm(0.0, false)),
        TrickId::MoonGaze => (Need::Head, seconds(4.0, 6.0), 60.0, calm(0.0, true)),
        TrickId::Kite => (Need::Feet, seconds(6.0, 8.0), 60.0, calm(0.0, false)),
        TrickId::HeartHands => (Need::Free, seconds(2.5, 3.5), 60.0, calm(0.0, false)),
        TrickId::Sunglasses => (Need::Head, seconds(4.0, 6.0), 60.0, calm(0.0, true)),
        TrickId::BirdOnHead => (Need::Head, seconds(5.0, 7.0), 60.0, calm(0.0, false)),
        TrickId::Fireflies => (Need::Head, seconds(5.0, 7.0), 60.0, calm(0.0, false)),
        TrickId::Fish => (Need::Free, seconds(3.5, 4.5), 60.0, calm(0.0, false)),
        TrickId::WaveBye => (Need::Free, seconds(2.5, 3.5), 60.0, calm(0.0, false)),
    };
    TrickDef { need, seconds, cooldown, weight, calm: is_calm }
}

fn preference(character: &str, id: TrickId) -> Option<f64> {
    match (character, id) {
        ("claude", TrickId::Read) => Some(3.0),
        ("claude", TrickId::Scratch) => Some(3.0),
        ("chatgpt", TrickId::PaperPlane) => Some(3.0),
        ("deepseek", TrickId::Bubbles) => Some(3.0),
        ("gemini", TrickId::Spin) => Some(3.0),
        ("gemini", TrickId::Stargaze) => Some(2.0),
        ("folia", TrickId::Hum) => Some(3.0),
        ("original", TrickId::KickStone) => Some(3.0),
        ("original", TrickId::Yoyo) => Some(3.0),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct KeywordDef {
    pub trick: TrickId,
    pub words: &'static [&'static str],
    pub except: &'static [&'static str],
}

pub const KEYWORDS: [KeywordDef; 18] = [
    KeywordDef { trick: TrickId::Umbrella, words: &["雨", "rain", "raining", "rainy", "mưa", "hujan"], except: &[] },
    KeywordDef {
        trick: TrickId::Stargaze,
        words: &["星", "star", "stars", "starry", "ngôi sao", "những vì sao", "bầu trời sao", "bintang"],
        except: &["星期", "明星", "歌星", "球星", "影星", "火星文"],
    },
    KeywordDef {
        trick: TrickId::SmellFlower,
        words: &["花", "flower", "flowers", "blossom", "hoa", "bunga"],
        except: &[
            "花了",
            "花钱",
            "花錢",
            "花费",
            "花費",
            "花时间",
            "花時間",
            "花心",
            "花样",
            "花樣",
            "天花板",
            "花火",
            "烟花",
            "煙花",
            "火花",
            "花光",
        ],
    },
    KeywordDef {
        trick: TrickId::PetCat, words: &["猫", "貓", "cat", "cats", "kitty", "mèo", "kucing"], except: &[]
    },
    KeywordDef { trick: TrickId::CatchSnow, words: &["雪", "snow", "snowflake", "tuyết", "salju"], except: &[] },
    KeywordDef {
        trick: TrickId::MoonGaze,
        words: &[
            "月",
            "moon",
            "moonlight",
            "trăng",
            "rembulan",
            "sinar bulan",
            "cahaya bulan",
            "terang bulan",
            "bulan purnama",
        ],
        except: &[
            "岁月",
            "歲月",
            "月曜",
            "个月",
            "個月",
            "月份",
            "每月",
            "毎月",
            "今月",
            "先月",
            "来月",
            "年月",
            "正月",
            "ヶ月",
            "か月",
            "月日",
            "一月",
            "二月",
            "三月",
            "四月",
            "五月",
            "六月",
            "七月",
            "八月",
            "九月",
            "十月",
            "十一月",
            "十二月",
            "0月",
            "1月",
            "2月",
            "3月",
            "4月",
            "5月",
            "6月",
            "7月",
            "8月",
            "9月",
        ],
    },
    KeywordDef {
        trick: TrickId::Kite,
        words: &["风", "風", "wind", "gió", "angin"],
        except: &[
            "风格", "風格", "作风", "作風", "风险", "風險", "风光", "風光", "风景", "風景", "风度", "風度", "风俗",
            "風俗", "風呂", "風邪", "风邪",
        ],
    },
    KeywordDef {
        trick: TrickId::HeartHands,
        words: &["爱", "愛", "心", "好き", "love", "heart", "yêu", "cinta"],
        except: &[
            "小心", "中心", "点心", "點心", "心理", "核心", "重心", "伤心", "傷心", "担心", "擔心", "心碎", "死心",
            "关心", "關心", "心痛", "灰心",
        ],
    },
    KeywordDef {
        trick: TrickId::Sunglasses,
        words: &["太阳", "太陽", "阳光", "陽光", "sun", "sunshine", "mặt trời", "matahari"],
        except: &[],
    },
    KeywordDef { trick: TrickId::BirdOnHead, words: &["鸟", "鳥", "bird", "birds", "chim", "burung"], except: &[] },
    KeywordDef {
        trick: TrickId::Doze,
        words: &["梦", "夢", "ゆめ", "dream", "dreams", "dreaming", "mơ", "mimpi"],
        except: &[],
    },
    KeywordDef { trick: TrickId::Yawn, words: &["夜", "night", "midnight", "đêm", "malam"], except: &[] },
    KeywordDef {
        trick: TrickId::Drink,
        words: &["茶", "咖啡", "コーヒー", "coffee", "tea", "trà", "cà phê", "kopi", "teh"],
        except: &[],
    },
    KeywordDef {
        trick: TrickId::Read,
        words: &["书", "書", "book", "books", "sách", "buku"],
        except: &["書く", "書い", "書か", "書き", "書け", "書こ", "秘书", "秘書", "书记", "書記", "书法", "書法"],
    },
    KeywordDef {
        trick: TrickId::Spin,
        words: &["跳舞", "舞", "踊", "dance", "dancing", "nhảy múa", "khiêu vũ", "menari", "dansa"],
        except: &["舞台", "鼓舞"],
    },
    KeywordDef {
        trick: TrickId::WaveBye,
        words: &["再见", "再見", "さよなら", "さようなら", "goodbye", "bye", "farewell", "tạm biệt", "selamat tinggal"],
        except: &[],
    },
    KeywordDef {
        trick: TrickId::Fireflies,
        words: &["光", "ひかり", "light", "glow", "ánh sáng", "cahaya"],
        except: &[
            "时光", "時光", "目光", "光是", "光阴", "光陰", "风光", "風光", "光临", "光臨", "光头", "光頭", "曝光",
            "眼光", "光棍", "观光", "觀光", "光荣", "光榮",
        ],
    },
    KeywordDef {
        trick: TrickId::Fish,
        words: &["海", "sea", "ocean", "biển", "laut"],
        except: &["脑海", "腦海", "人海", "上海", "海报", "海報", "海誓山盟"],
    },
];

#[derive(Clone, Debug)]
pub struct KeywordHit {
    pub trick: TrickId,
    #[allow(dead_code)]
    pub word: &'static str,
}

fn is_cjk(c: char) -> bool {
    matches!(c.script(), Script::Han | Script::Hiragana | Script::Katakana)
}

fn is_latin_boundary_char(c: char) -> bool {
    c.script() == Script::Latin
        || matches!(c.general_category_group(), GeneralCategoryGroup::Number | GeneralCategoryGroup::Mark)
}

fn cjk_match(text: &str, word: &str, except: &[&str]) -> Option<usize> {
    let mut left = text.to_owned();
    for common in except.iter().filter(|common| common.contains(word)) {
        let blanks = "\0".repeat(common.chars().count());
        left = left.replace(common, &blanks);
    }
    left.find(word)
}

fn latin_match(text: &str, word: &str) -> Option<usize> {
    let hay = text.to_lowercase();
    let needle = word.to_lowercase();
    if needle.is_empty() {
        return None;
    }
    let mut start = 0usize;
    while let Some(found) = hay[start..].find(&needle) {
        let at = start + found;
        let prev = hay[..at].chars().next_back();
        let next = hay[at + needle.len()..].chars().next();
        if !prev.is_some_and(is_latin_boundary_char) && !next.is_some_and(is_latin_boundary_char) {
            return Some(at);
        }
        start = at + hay[at..].chars().next().map_or(1, char::len_utf8);
        if start >= hay.len() {
            break;
        }
    }
    None
}

/// Every keyword in the line, one per doing, in order of appearance.
pub fn keywords_in(text: &str) -> Vec<KeywordHit> {
    let normalized: String = text.nfc().collect();
    let mut found: Vec<(TrickId, &'static str, usize)> = Vec::new();
    for def in &KEYWORDS {
        let mut best: Option<usize> = None;
        for &word in def.words {
            let at = if is_cjk(word.chars().next().unwrap_or(' ')) {
                cjk_match(&normalized, word, def.except)
            } else {
                latin_match(&normalized, word)
            };
            if let Some(at) = at
                && best.is_none_or(|current| at < current)
            {
                best = Some(at);
                found.retain(|(trick, _, _)| *trick != def.trick);
                found.push((def.trick, word, at));
            }
        }
    }
    found.sort_by_key(|(_, _, at)| *at);
    found.into_iter().map(|(trick, word, _)| KeywordHit { trick, word }).collect()
}

pub fn weight_of(id: TrickId, character: &str) -> f64 {
    let prefer = preference(character, id);
    let trick = def(id);
    let weight = if trick.weight > 0.0 {
        trick.weight
    } else if prefer.is_some() {
        0.5
    } else {
        0.0
    };
    weight * prefer.unwrap_or(1.0)
}

pub fn cooldown_of(id: TrickId, character: &str) -> f64 {
    def(id).cooldown / preference(character, id).unwrap_or(1.0).max(1.0)
}

#[derive(Clone, Copy, Debug)]
pub struct Doing {
    pub id: TrickId,
    pub age: f64,
    pub clock: f64,
    pub length: f64,
    pub keyword: bool,
    pub variant: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct LineCue<'a> {
    pub index: usize,
    pub text: &'a str,
}

#[derive(Clone, Copy)]
pub struct PetInput<'a> {
    pub dt: f64,
    pub act: Act,
    pub left: f64,
    pub standing: bool,
    pub busy: bool,
    pub calm: bool,
    pub still: bool,
    pub character: &'a str,
    pub line: Option<LineCue<'a>>,
}

pub const EDGE: f64 = 0.3;
const FIRST_GAP: f64 = 3.0;
const GAP: (f64, f64) = (4.0, 10.0);
const CALM_GAP: (f64, f64) = (8.0, 16.0);
const KEYWORD_GAP: f64 = 25.0;
const KEYWORD_AGAIN: f64 = 90.0;
const RECENT: usize = 3;

struct Rand {
    a: u32,
}

impl Rand {
    fn new(seed: u32) -> Self {
        Self { a: seed }
    }

    fn next(&mut self) -> f64 {
        self.a = self.a.wrapping_add(0x6d2b_79f5);
        let mut t = self.a;
        t = (t ^ (t >> 15)).wrapping_mul(1 | t);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t));
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
}

pub fn allows(need: Need, act: Act, standing: bool) -> bool {
    if act == Act::Walk {
        return false;
    }
    if need == Need::Head {
        return true;
    }
    if !act.is_free() {
        return false;
    }
    need == Need::Free || standing
}

struct Pending {
    tricks: Vec<TrickId>,
    line: usize,
}

pub struct PetState {
    rand: Rand,
    clock: f64,
    doing: Option<Doing>,
    wait: f64,
    ended_at: HashMap<TrickId, f64>,
    keyword_at: HashMap<TrickId, f64>,
    last_keyword: f64,
    recent: Vec<TrickId>,
    line_seen: i64,
    pending: Option<Pending>,
    forced: Option<TrickId>,
}

impl PetState {
    pub fn new(seed: u32) -> Self {
        let mut state = Self {
            rand: Rand::new(seed),
            clock: 0.0,
            doing: None,
            wait: FIRST_GAP,
            ended_at: HashMap::new(),
            keyword_at: HashMap::new(),
            last_keyword: f64::NEG_INFINITY,
            recent: Vec::new(),
            line_seen: -1,
            pending: None,
            forced: None,
        };
        state.reset(seed);
        state
    }

    pub fn reset(&mut self, seed: u32) {
        self.rand = Rand::new(seed);
        self.clock = 0.0;
        self.doing = None;
        self.wait = FIRST_GAP;
        self.ended_at.clear();
        self.keyword_at.clear();
        self.last_keyword = f64::NEG_INFINITY;
        self.recent.clear();
        self.line_seen = -1;
        self.pending = None;
        self.forced = None;
    }

    fn between(&mut self, range: (f64, f64), calm: bool) -> f64 {
        (range.0 + (range.1 - range.0) * self.rand.next()) * if calm { 1.5 } else { 1.0 }
    }

    fn fits(&self, id: TrickId, input: &PetInput<'_>, keyword: bool) -> bool {
        let trick = def(id);
        if input.calm && !trick.calm {
            return false;
        }
        if !allows(trick.need, input.act, input.standing) {
            return false;
        }
        if !keyword
            && self.clock - self.ended_at.get(&id).copied().unwrap_or(f64::NEG_INFINITY)
                < cooldown_of(id, input.character)
        {
            return false;
        }
        input.left > trick.seconds.0 * if input.calm { 1.5 } else { 1.0 } + EDGE
    }

    fn start(&mut self, id: TrickId, input: &PetInput<'_>, keyword: bool) -> Doing {
        let length = self.between(def(id).seconds, input.calm).min(input.left - EDGE);
        self.recent.retain(|other| *other != id);
        self.recent.push(id);
        if self.recent.len() > RECENT {
            let excess = self.recent.len() - RECENT;
            self.recent.drain(0..excess);
        }
        Doing { id, age: 0.0, clock: 0.0, length, keyword, variant: self.rand.next() }
    }

    fn finish(&mut self, calm: bool) {
        let Some(doing) = self.doing.take() else { return };
        self.ended_at.insert(doing.id, self.clock);
        self.wait = self.between(if calm { CALM_GAP } else { GAP }, false);
    }

    fn pick_idle(&mut self, input: &PetInput<'_>) -> Option<TrickId> {
        let usable: Vec<TrickId> = TRICK_IDS
            .iter()
            .copied()
            .filter(|id| self.fits(*id, input, false) && weight_of(*id, input.character) > 0.0)
            .collect();
        let fresh: Vec<TrickId> = usable.iter().copied().filter(|id| !self.recent.contains(id)).collect();
        let last = self.recent.last().copied();
        let candidates: Vec<TrickId> =
            if !fresh.is_empty() { fresh } else { usable.iter().copied().filter(|id| Some(*id) != last).collect() };
        let weighted: Vec<(TrickId, f64)> =
            candidates.into_iter().map(|id| (id, weight_of(id, input.character))).collect();
        let total: f64 = weighted.iter().map(|(_, weight)| weight).sum();
        if total <= 0.0 {
            return None;
        }
        let mut roll = self.rand.next() * total;
        for (id, weight) in &weighted {
            roll -= weight;
            if roll <= 0.0 {
                return Some(*id);
            }
        }
        weighted.last().map(|(id, _)| *id)
    }

    fn put_away(&mut self) {
        if let Some(doing) = self.doing.as_mut()
            && doing.length - doing.age > EDGE
        {
            doing.length = doing.age + EDGE;
        }
    }

    pub fn seek(&mut self) {
        self.put_away();
        self.line_seen = -1;
        self.pending = None;
    }

    #[allow(dead_code)]
    pub fn force(&mut self, id: TrickId) {
        self.put_away();
        self.forced = Some(id);
    }

    pub fn step(&mut self, input: &PetInput<'_>) -> Option<Doing> {
        if input.still {
            if let Some(doing) = self.doing.take() {
                self.ended_at.insert(doing.id, self.clock);
            }
            return None;
        }
        let dt = input.dt.clamp(0.0, 0.25);
        self.clock += dt;
        if let Some(line) = input.line
            && line.index as i64 != self.line_seen
        {
            self.line_seen = line.index as i64;
            let tricks: Vec<TrickId> = if self.clock - self.last_keyword < KEYWORD_GAP {
                Vec::new()
            } else {
                keywords_in(line.text)
                    .into_iter()
                    .map(|hit| hit.trick)
                    .filter(|trick| {
                        self.clock - self.keyword_at.get(trick).copied().unwrap_or(f64::NEG_INFINITY) >= KEYWORD_AGAIN
                    })
                    .collect()
            };
            self.pending = if tricks.is_empty() { None } else { Some(Pending { tricks, line: line.index }) };
        }
        if let Some(pending) = &self.pending
            && input.line.map(|line| line.index) != Some(pending.line)
        {
            self.pending = None;
        }
        if let Some(mut doing) = self.doing {
            doing.age += dt;
            doing.clock += dt * if input.calm { 0.5 } else { 1.0 };
            self.doing = Some(doing);
            let trick = def(doing.id);
            let ending = input.busy || !allows(trick.need, input.act, input.standing) || (input.calm && !trick.calm);
            if ending {
                self.put_away();
            }
            if self.doing.is_some_and(|doing| doing.age >= doing.length) {
                self.finish(input.calm);
            }
        }
        if input.busy {
            return self.doing;
        }
        if let Some(forced) = self.forced
            && self.doing.is_none()
            && allows(def(forced).need, input.act, input.standing)
        {
            let mut extended = *input;
            extended.left = input.left.max(10.0);
            self.doing = Some(self.start(forced, &extended, false));
            self.forced = None;
        }
        let ready = self.pending.as_ref().and_then(|pending| {
            if self.doing.is_none_or(|doing| !doing.keyword) {
                pending.tricks.iter().copied().find(|trick| self.fits(*trick, input, true))
            } else {
                None
            }
        });
        if let Some(ready) = ready {
            self.put_away();
            if self.doing.is_none() {
                self.doing = Some(self.start(ready, input, true));
                self.keyword_at.insert(ready, self.clock);
                self.last_keyword = self.clock;
                self.pending = None;
            }
        }
        if self.doing.is_none() {
            self.wait -= dt;
            if self.wait <= 0.0 {
                if let Some(id) = self.pick_idle(input) {
                    self.doing = Some(self.start(id, input, false));
                } else {
                    self.wait = 1.0;
                }
            }
        }
        self.doing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyword_matching_matches_the_original_examples() {
        let hits = keywords_in("雨の夜、星を見上げて");
        assert!(hits.iter().any(|hit| hit.trick == TrickId::Umbrella));
        assert!(hits.iter().any(|hit| hit.trick == TrickId::Stargaze));
        let hits = keywords_in("学习是快乐的，不是星期天");
        assert!(hits.iter().all(|hit| hit.trick != TrickId::Stargaze));
        let hits = keywords_in("I want to say goodbye to the rain");
        assert!(hits.iter().any(|hit| hit.trick == TrickId::WaveBye));
        assert!(hits.iter().any(|hit| hit.trick == TrickId::Umbrella));
    }

    #[test]
    fn weight_and_cooldown_follow_preferences() {
        assert!((weight_of(TrickId::Read, "claude") - 3.0).abs() < 1e-9);
        assert_eq!(weight_of(TrickId::Kite, "original"), 0.0);
        assert_eq!(cooldown_of(TrickId::Read, "claude"), 50.0 / 3.0);
    }
}
