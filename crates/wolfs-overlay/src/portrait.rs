//! The HUD portrait of Roman Mielnik "Dąb" (port of `src/art/portrait.ts`): a head close-up, five damage stages, a
//! wince per stage, a dead frame, and every stage turned a little to each side for the glances. Pixel maps on the
//! shared palette.

use std::sync::OnceLock;

use wolfs_game::feedback::{GAZE_MAX_STAGE, Gaze, PORTRAIT_STAGES, portrait_stage};

use crate::palette::c;

pub const PORTRAIT_W: usize = 22;
pub const PORTRAIT_H: usize = 23;

/// The top row of the eyes, their height, the columns of each eye, the mouth row and the rows of the head.
pub const EYE_Y: usize = 9;
pub const EYE_ROWS: usize = 2;
pub const EYES: [[usize; 2]; 2] = [[6, 8], [13, 15]];
pub const MOUTH_Y: usize = 15;
pub const HEAD_ROWS: usize = 19;

/// A palette-indexed frame, row-major, 0 transparent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sprite {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
}

#[derive(Clone, Debug)]
pub struct PortraitArt {
    pub stages: Vec<Sprite>,
    pub wince: Vec<Sprite>,
    pub dead: Sprite,
    pub gaze_left: Vec<Sprite>,
    pub gaze_right: Vec<Sprite>,
}

fn key(k: char) -> Option<u8> {
    Some(match k {
        '.' => c::CLEAR,
        'H' => c::HAIR_LIGHT,
        'h' => c::WOOD,
        'd' => c::WOOD_DARK,
        'S' => c::SKIN_LIGHT,
        's' => c::SKIN,
        'x' => c::SKIN_SHADOW,
        'X' => c::SKIN_DEEP,
        't' => c::STUBBLE,
        'e' => c::EYE,
        'w' => c::EYE_WHITE,
        'g' => c::METAL_LIGHT,
        'M' => c::MOUTH,
        'o' => c::LEATHER_DARK,
        'j' => c::BELT,
        'J' => c::BELT_LIGHT,
        'k' => c::SMOCK,
        'K' => c::SMOCK_DARK,
        'B' => c::CRIMSON,
        'b' => c::BLOOD,
        'p' => c::BRUISE,
        _ => return None,
    })
}

const BASE: [&str; PORTRAIT_H] = [
    "......dddddddddd......",
    "....ddhhhHHHhhhhdd....",
    "...dhhhHHHHhhhhhhhd...",
    "...dhhHHHhhhhhdhhhd...",
    "...dhHHhhhhhhsdhhhd...",
    "...dhhhhhhsSSSsdhhd...",
    "...dhhhsSSSSSSSsxhd...",
    "...dsSSSSSSSSSSsxxd...",
    "...dsdddddSSdddddxd...",
    "...ssxgegxSSxgegxxx...",
    "...ssxgegxSxxgegxxX...",
    "...sSSSSSSSxSSSSsxX...",
    "....ssSSSsSSxSSsxx....",
    "....xssSxSSSSXSsxX....",
    "....xtsSSSxxSSstxX....",
    "....xtssXXXXXXstxX....",
    "....xttSsSSSSsstxX....",
    ".....xttsSSSSsttX.....",
    "......xtttssttxX......",
    "......oXxxssxxXo......",
    "...jjjKkkkkkkkkKjjj...",
    ".jjjjJjKkkkkkkKjJjjjj.",
    "jjjjjjJjKkkkkKjJjjjjjj",
];

/// A run of pixels: the keys of `run` from (x, y) rightwards.
type Span = (usize, usize, &'static str);

/// A change of expression (`face`), then marks on top of it (`px`).
struct Patch {
    face: &'static [Span],
    px: &'static [Span],
}

/// Wounds add up: each stage keeps the ones before it.
const WOUNDS: [Patch; 5] = [
    Patch { face: &[], px: &[] },
    // 79-60: a scratch across his right cheek.
    Patch { face: &[], px: &[(5, 11, "b"), (6, 12, "B"), (7, 13, "B")] },
    // 59-40: a cut over his left brow, and a bruise under that eye.
    Patch { face: &[], px: &[(14, 6, "B"), (14, 7, "B"), (15, 7, "b"), (13, 11, "ppp"), (15, 12, "p")] },
    // 39-20: the cut runs down the face, the eye swells shut, the nose bleeds.
    Patch {
        face: &[],
        px: &[(12, 9, "peeep"), (12, 10, "ppppp"), (16, 11, "B"), (15, 12, "B"), (15, 13, "b"), (10, 14, "B"), (10, 15, "b")],
    },
    // 19-1: blood from the hairline down the other side and over the chin, teeth gritted.
    Patch {
        face: &[(8, 15, "ewwwwe")],
        px: &[
            (8, 5, "b"),
            (8, 6, "B"),
            (7, 7, "B"),
            (6, 8, "B"),
            (5, 9, "B"),
            (5, 10, "B"),
            (5, 11, "b"),
            (6, 11, "b"),
            (11, 16, "B"),
            (11, 17, "B"),
            (10, 18, "b"),
            (14, 14, "B"),
            (14, 15, "b"),
        ],
    },
];

/// Pain: brows pinched, eyes screwed shut, teeth bared, mouth corners down. Applied over a stage, under its blood.
const WINCE: Patch = Patch {
    face: &[
        (10, 7, "xx"),
        (5, 8, "sddddXXdddds"),
        (5, 9, "sxxdd"),
        (12, 9, "ddxxs"),
        (5, 10, "xXeex"),
        (12, 10, "xeeXx"),
        (6, 11, "xXx"),
        (13, 11, "xXx"),
        (8, 15, "ewwwwe"),
        (7, 16, "esXXXXse"),
    ],
    px: &[],
};

/// Lids closed in sunken sockets, the jaw hanging open.
const DEAD: Patch = Patch {
    face: &[(5, 9, "xsssx"), (12, 9, "xsssx"), (5, 10, "XeeeX"), (12, 10, "XeeeX"), (8, 15, "XMMMMX"), (9, 16, "MMMM")],
    px: &[],
};

/// The ears: rows, and columns in the frame looking ahead (his right ear on screen-left).
const EAR_ROWS: [usize; 3] = [9, 10, 11];
const EAR_X: [usize; 2] = [3, PORTRAIT_W - 4];

type Rows = Vec<Vec<char>>;

fn put(rows: &mut Rows, spans: &[Span]) {
    for &(x, y, run) in spans {
        for (i, ch) in run.chars().enumerate() {
            rows[y][x + i] = ch;
        }
    }
}

fn sprite(rows: &Rows) -> Sprite {
    let mut px = Vec::with_capacity(PORTRAIT_W * PORTRAIT_H);
    for (y, row) in rows.iter().enumerate() {
        assert_eq!(row.len(), PORTRAIT_W, "portrait row {y} is {} wide", row.len());
        for &k in row {
            px.push(key(k).unwrap_or_else(|| panic!("portrait row {y}: unknown key {k:?}")));
        }
    }
    Sprite { w: PORTRAIT_W, h: PORTRAIT_H, px }
}

/// The rows of a stage looking ahead: the base, an optional expression, then every wound up to that stage.
fn stage_rows(stage: usize, expression: Option<&Patch>) -> Rows {
    let mut rows: Rows = BASE.iter().map(|r| r.chars().collect()).collect();
    for w in &WOUNDS[..=stage] {
        put(&mut rows, w.face);
    }
    if let Some(e) = expression {
        put(&mut rows, e.face);
    }
    for w in &WOUNDS[..=stage] {
        put(&mut rows, w.px);
    }
    rows
}

/// The head turned a little to one side (-1 screen-left, 1 screen-right): inside the outline every head row moves one
/// pixel that way, the ear on that side hides and the other widens inwards, both irises move to that side and widen.
fn turn(ahead: &Rows, side: i32) -> Rows {
    let mut rows: Rows = ahead
        .iter()
        .enumerate()
        .map(|(y, row)| {
            if y >= HEAD_ROWS {
                return row.clone();
            }
            let n = row.len() as i64;
            let a = row.iter().position(|&ch| ch != '.').map_or(-1, |i| i as i64);
            let b = n - 1 - row.iter().rev().position(|&ch| ch != '.').map_or(-1, |i| i as i64);
            if b - a < 3 {
                return row.clone();
            }
            let (a, b) = ((a + 1) as usize, b as usize);
            let inside = &row[a..b];
            let moved: Vec<char> = if side < 0 {
                inside[1..].iter().copied().chain(std::iter::once(inside[inside.len() - 1])).collect()
            } else {
                std::iter::once(inside[0]).chain(inside[..inside.len() - 1].iter().copied()).collect()
            };
            let mut out = row[..a].to_vec();
            out.extend(moved);
            out.extend_from_slice(&row[b..]);
            out
        })
        .collect();
    let (hidden, shown) = if side < 0 { (EAR_X[0], EAR_X[1]) } else { (EAR_X[1], EAR_X[0]) };
    for y in EAR_ROWS {
        let ear = rows[y][shown];
        rows[y][hidden] = '.';
        rows[y][(shown as i32 + side) as usize] = ear;
    }
    let (from, to) = (['g', 'e', 'g'], if side < 0 { ['e', 'e', 'g'] } else { ['g', 'e', 'e'] });
    for row in rows.iter_mut().skip(EYE_Y).take(EYE_ROWS) {
        // replaceAll, left to right, non-overlapping.
        let mut i = 0;
        while i + 3 <= row.len() {
            if row[i..i + 3] == from {
                row[i..i + 3].copy_from_slice(&to);
                i += 3;
            } else {
                i += 1;
            }
        }
    }
    rows
}

pub fn build_portrait() -> PortraitArt {
    let mut art = PortraitArt { stages: vec![], wince: vec![], dead: Sprite { w: 0, h: 0, px: vec![] }, gaze_left: vec![], gaze_right: vec![] };
    for s in 0..PORTRAIT_STAGES as usize {
        let rows = stage_rows(s, None);
        art.stages.push(sprite(&rows));
        art.wince.push(sprite(&stage_rows(s, Some(&WINCE))));
        art.gaze_left.push(sprite(&turn(&rows, -1)));
        art.gaze_right.push(sprite(&turn(&rows, 1)));
    }
    let mut dead = stage_rows(PORTRAIT_STAGES as usize - 1, Some(&DEAD));
    for row in dead.iter_mut().take(HEAD_ROWS) {
        for ch in row.iter_mut() {
            *ch = match *ch {
                'S' => 's',
                's' => 'x',
                'x' => 'X',
                't' => 'x',
                k => k,
            };
        }
    }
    art.dead = sprite(&dead);
    art
}

/// The portrait art, built once.
pub fn portrait() -> &'static PortraitArt {
    static ART: OnceLock<PortraitArt> = OnceLock::new();
    ART.get_or_init(build_portrait)
}

/// The frame to show: dead at no health, otherwise the stage for the health, wincing or not; `gaze` turns the head
/// only up to stage GAZE_MAX_STAGE and never in a wince.
pub fn portrait_frame(art: &PortraitArt, health: i32, wince: bool, gaze: Gaze) -> &Sprite {
    if health <= 0 {
        return &art.dead;
    }
    let stage = portrait_stage(health);
    let s = stage as usize;
    if wince {
        return &art.wince[s];
    }
    if gaze != 0 && stage <= GAZE_MAX_STAGE {
        return if gaze < 0 { &art.gaze_left[s] } else { &art.gaze_right[s] };
    }
    &art.stages[s]
}
