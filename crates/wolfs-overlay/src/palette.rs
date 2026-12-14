//! The shared sprite palette (port of `src/art/palette.ts`); the overlay uses the portrait's entries and a few accents.

use crate::canvas::Rgb;

/// Colours 0..255; index 0 is transparent.
pub const PALETTE: [Rgb; 42] = [
    [0, 0, 0], // 0 transparent
    [14, 16, 20], // 1 outline (darkest)
    [112, 122, 116], // 2 uniform light
    [78, 88, 84], // 3 uniform mid
    [50, 58, 58], // 4 uniform dark
    [26, 34, 32], // 5 helmet dark
    [44, 56, 52], // 6 helmet mid
    [100, 118, 108], // 7 helmet highlight (dull)
    [222, 164, 126], // 8 skin light (warm, ruddy)
    [184, 118, 88], // 9 skin mid
    [124, 70, 56], // 10 skin shadow
    [70, 42, 28], // 11 belt / leather
    [102, 68, 42], // 12 leather highlight
    [196, 176, 92], // 13 buckle brass
    [26, 26, 30], // 14 boots
    [64, 64, 74], // 15 boots highlight
    [40, 42, 50], // 16 gun metal dark
    [98, 104, 116], // 17 gun metal mid
    [178, 186, 198], // 18 gun metal light
    [66, 40, 24], // 19 wood dark
    [112, 70, 40], // 20 wood mid
    [255, 244, 170], // 21 muzzle flash core
    [255, 196, 72], // 22 muzzle flash mid
    [255, 128, 32], // 23 muzzle flash edge
    [20, 14, 16], // 24 eye / brow / mouth line
    [96, 44, 44], // 25 open mouth
    [92, 18, 18], // 26 dried blood
    [30, 36, 38], // 27 uniform deep (lines between overlapping body parts)
    [74, 38, 34], // 28 skin in the helmet's shadow
    [240, 236, 222], // 29 eye glint
    [150, 132, 92], // 30 camouflage smock light (soldier)
    [110, 96, 64], // 31 smock mid
    [72, 62, 42], // 32 smock dark
    [134, 138, 148], // 33 greatcoat light (boss; mid and dark reuse 17 and 15)
    [148, 40, 36], // 34 crimson (boss lapels and cap band)
    [200, 155, 45], // 35 brass (brass key; the accent of the brass door texture)
    [122, 88, 26], // 36 brass shadow
    [95, 105, 125], // 37 iron (iron key; the accent of the iron door texture)
    [44, 27, 19], // 38 leather in shadow (folds of the hero's jacket sleeve)
    [134, 86, 48], // 39 chestnut hair in the light (the hero's portrait; mid and dark reuse 20 and 19)
    [150, 104, 86], // 40 stubble (skin greyed by a day's beard)
    [104, 62, 84], // 41 bruise
];

/// Named palette indices.
pub mod c {
    pub const CLEAR: u8 = 0;
    pub const OUTLINE: u8 = 1;
    pub const UNIFORM_LIGHT: u8 = 2;
    pub const UNIFORM: u8 = 3;
    pub const UNIFORM_DARK: u8 = 4;
    pub const HELMET_DARK: u8 = 5;
    pub const HELMET: u8 = 6;
    pub const HELMET_LIGHT: u8 = 7;
    pub const SKIN_LIGHT: u8 = 8;
    pub const SKIN: u8 = 9;
    pub const SKIN_SHADOW: u8 = 10;
    pub const BELT: u8 = 11;
    pub const BELT_LIGHT: u8 = 12;
    pub const BUCKLE: u8 = 13;
    pub const BOOTS: u8 = 14;
    pub const BOOTS_LIGHT: u8 = 15;
    pub const METAL_DARK: u8 = 16;
    pub const METAL: u8 = 17;
    pub const METAL_LIGHT: u8 = 18;
    pub const WOOD_DARK: u8 = 19;
    pub const WOOD: u8 = 20;
    pub const FLASH_CORE: u8 = 21;
    pub const FLASH_MID: u8 = 22;
    pub const FLASH_EDGE: u8 = 23;
    pub const EYE: u8 = 24;
    pub const MOUTH: u8 = 25;
    pub const BLOOD: u8 = 26;
    pub const UNIFORM_DEEP: u8 = 27;
    pub const SKIN_DEEP: u8 = 28;
    pub const EYE_WHITE: u8 = 29;
    pub const SMOCK_LIGHT: u8 = 30;
    pub const SMOCK: u8 = 31;
    pub const SMOCK_DARK: u8 = 32;
    pub const COAT_LIGHT: u8 = 33;
    pub const CRIMSON: u8 = 34;
    pub const BRASS: u8 = 35;
    pub const BRASS_DARK: u8 = 36;
    pub const IRON: u8 = 37;
    pub const LEATHER_DARK: u8 = 38;
    pub const HAIR_LIGHT: u8 = 39;
    pub const STUBBLE: u8 = 40;
    pub const BRUISE: u8 = 41;
}
