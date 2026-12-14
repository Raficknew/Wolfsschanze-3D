//! Small one-colour HUD icons from pixel maps (port of `src/art/hudIcons.ts`): `#` the icon's colour, `+` its darker
//! shade, `.` nothing. The HUD picks the colour.

use std::sync::OnceLock;

use wolfs_sim::sim::WeaponId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Icon {
    pub w: usize,
    pub h: usize,
    /// 0 nothing, 1 colour, 2 shade; w * h.
    pub px: Vec<u8>,
}

fn icon(rows: &[&str]) -> Icon {
    let w = rows[0].len();
    let mut px = Vec::with_capacity(w * rows.len());
    for (y, row) in rows.iter().enumerate() {
        assert_eq!(row.len(), w, "icon row {y} is {} wide, not {w}", row.len());
        px.extend(row.bytes().map(|b| match b {
            b'#' => 1,
            b'+' => 2,
            _ => 0,
        }));
    }
    Icon { w, h: rows.len(), px }
}

const KNIFE: [&str; 9] = [
    "................",
    "................",
    ".....#..........",
    "+++++###########",
    "+++++##########.",
    "+++++########...",
    ".....#..........",
    "................",
    "................",
];
const PISTOL: [&str; 9] = [
    "..............",
    ".############.",
    ".#############",
    ".#############",
    ".++++###......",
    ".++++.#.#.....",
    "++++..###.....",
    "++++..........",
    "++++..........",
];
const LMG: [&str; 9] = [
    "..............................",
    "...........#..............#...",
    "++++++...######..........###..",
    "+++++++################...#...",
    "++++++++######################",
    "++++++.+#########.............",
    ".......++.###.................",
    "......++...###................",
    "......++....###...............",
];
const HMG: [&str; 9] = [
    "......................................",
    "...........####...................#...",
    "++......############################..",
    "++++++######.##.##.##.##.##.##.##.####",
    "++++++##############################..",
    "++.....++###.......++.................",
    ".......++............++++++++++++.....",
    "......++..............................",
    "......................................",
];
const DROP: [&str; 7] = ["..#..", "..#..", ".###.", ".###.", "#####", "###+#", ".###."];
const CARTRIDGE: [&str; 8] = [".+.", "+++", "+++", "###", "###", "###", "###", "###"];
const KEY: [&str; 5] = [".###...........", "#####..........", "##.############", "#####.....++.+.", ".###......++.+."];
const DIGITS: [[&str; 5]; 4] = [
    [".#.", "##.", ".#.", ".#.", "###"],
    ["##.", "..#", ".#.", "#..", "###"],
    ["##.", "..#", ".#.", "..#", "##."],
    ["#.#", "#.#", "###", "..#", "..#"],
];

pub struct HudIcons {
    pub knife: Icon,
    pub pistol: Icon,
    pub lmg: Icon,
    pub hmg: Icon,
    /// Health: a long-necked drop (never a cross).
    pub drop: Icon,
    /// Ammo: one cartridge standing up.
    pub cartridge: Icon,
    /// A key on its side, 15 x 5.
    pub key: Icon,
    /// The weapon keys 1 to 4 as 3 x 5 digits, in slot order.
    pub digits: [Icon; 4],
}

impl HudIcons {
    pub fn weapon(&self, w: WeaponId) -> &Icon {
        match w {
            WeaponId::Knife => &self.knife,
            WeaponId::Pistol => &self.pistol,
            WeaponId::Lmg => &self.lmg,
            WeaponId::Hmg => &self.hmg,
        }
    }
}

pub fn icons() -> &'static HudIcons {
    static ICONS: OnceLock<HudIcons> = OnceLock::new();
    ICONS.get_or_init(|| HudIcons {
        knife: icon(&KNIFE),
        pistol: icon(&PISTOL),
        lmg: icon(&LMG),
        hmg: icon(&HMG),
        drop: icon(&DROP),
        cartridge: icon(&CARTRIDGE),
        key: icon(&KEY),
        digits: DIGITS.map(|d| icon(&d)),
    })
}
