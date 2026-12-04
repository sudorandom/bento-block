//! Exact tile coordinate constants and helpers matching `block_gba/assets/bg_tiles.png`
//! (256x168 px = 32 columns x 21 rows of 8x8 tiles, imported without deduplication)
//! as well as sprite frame indices for `spr_ghost.png`, `spr_fx.png`, and `spr_badges.png`.

#![allow(dead_code)]

pub const ATLAS_COLS: usize = 32;
pub const ATLAS_ROWS: usize = 21;

/// Linear tile index into `bg_tiles.png` (`tile_settings[row * 32 + col]`).
pub const fn tile_idx(col: usize, row: usize) -> usize {
    row * ATLAS_COLS + col
}

/// Four linear tile indices `(tl, tr, bl, br)` for a 2x2 (16x16 px) metasprite
/// whose top-left 8x8 tile is at `(col, row)`.
pub const fn quad_tiles(col: usize, row: usize) -> [usize; 4] {
    [
        tile_idx(col, row),
        tile_idx(col + 1, row),
        tile_idx(col, row + 1),
        tile_idx(col + 1, row + 1),
    ]
}

// =============================================================================
// Rows 0..=1: 16x16 (2x2 tile) Metasprite Origins `(col, row)`
// =============================================================================

pub const BLOCK_COLOR_COUNT: u8 = 7;

/// Top-left `(col, row)` in `bg_tiles.png` for a 16x16 pastel block (`color` in `1..=7`).
/// Out-of-range values clamp safely into `1..=7`.
pub const fn block_2x2_origin(color: u8) -> (usize, usize) {
    let idx = if color == 0 {
        0
    } else if color > BLOCK_COLOR_COUNT {
        (BLOCK_COLOR_COUNT - 1) as usize
    } else {
        (color - 1) as usize
    };
    (idx * 2, 0)
}

/// Four tile indices `(tl, tr, bl, br)` for a 16x16 pastel block (`color` in `1..=7`).
pub const fn block_2x2_tiles(color: u8) -> [usize; 4] {
    let (col, row) = block_2x2_origin(color);
    quad_tiles(col, row)
}

pub const EMPTY_CELL_A_ORIGIN: (usize, usize) = (14, 0);
pub const EMPTY_CELL_B_ORIGIN: (usize, usize) = (16, 0);
pub const GLOW_EMPTY_ORIGIN: (usize, usize) = (18, 0);
pub const GLOW_FILLED_ORIGIN: (usize, usize) = (20, 0);
pub const CLEAR_ANIM_0_ORIGIN: (usize, usize) = (22, 0);
pub const CLEAR_ANIM_1_ORIGIN: (usize, usize) = (24, 0);
pub const CLEAR_ANIM_2_ORIGIN: (usize, usize) = (26, 0);
pub const WALLPAPER_2X2_ORIGIN: (usize, usize) = (28, 0);
pub const SOLID_CREAM_2X2_ORIGIN: (usize, usize) = (30, 0);

pub const EMPTY_CELL_A_TILES: [usize; 4] = quad_tiles(14, 0);
pub const EMPTY_CELL_B_TILES: [usize; 4] = quad_tiles(16, 0);
pub const GLOW_EMPTY_TILES: [usize; 4] = quad_tiles(18, 0);
pub const GLOW_FILLED_TILES: [usize; 4] = quad_tiles(20, 0);
pub const CLEAR_ANIM_TILES: [[usize; 4]; 3] =
    [quad_tiles(22, 0), quad_tiles(24, 0), quad_tiles(26, 0)];
pub const WALLPAPER_2X2_TILES: [usize; 4] = quad_tiles(28, 0);
pub const SOLID_CREAM_2X2_TILES: [usize; 4] = quad_tiles(30, 0);

/// Returns the `(col, row)` origin for line-clear animation frame `0..=2`.
pub const fn clear_anim_origin(frame: usize) -> (usize, usize) {
    match frame {
        0 => CLEAR_ANIM_0_ORIGIN,
        1 => CLEAR_ANIM_1_ORIGIN,
        _ => CLEAR_ANIM_2_ORIGIN,
    }
}

// =============================================================================
// Row 2: Mini 8x8 Tray Blocks & 9-Slice Frames
// =============================================================================

/// Linear tile index for a mini 8x8 pastel block (`color` in `1..=7`) used in the side tray.
pub const fn mini_block(color: u8) -> usize {
    let idx = if color == 0 {
        0
    } else if color > BLOCK_COLOR_COUNT {
        (BLOCK_COLOR_COUNT - 1) as usize
    } else {
        (color - 1) as usize
    };
    tile_idx(idx, 2)
}

pub const MINI_TRAY_EMPTY_DOT: usize = tile_idx(7, 2);

/// Generic 9-slice tile bundle (`tl, t, tr, l, c, r, bl, b, br`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NineSlice {
    pub tl: usize,
    pub t: usize,
    pub tr: usize,
    pub l: usize,
    pub c: usize,
    pub r: usize,
    pub bl: usize,
    pub b: usize,
    pub br: usize,
}

/// Cozy wooden board frame (Row 2, Cols 8..=16).
pub const WOOD_FRAME: NineSlice = NineSlice {
    tl: tile_idx(8, 2),
    t: tile_idx(9, 2),
    tr: tile_idx(10, 2),
    l: tile_idx(11, 2),
    c: tile_idx(12, 2),
    r: tile_idx(13, 2),
    bl: tile_idx(14, 2),
    b: tile_idx(15, 2),
    br: tile_idx(16, 2),
};

/// Warm cream UI card (Row 2, Cols 17..=25).
pub const CREAM_CARD: NineSlice = NineSlice {
    tl: tile_idx(17, 2),
    t: tile_idx(18, 2),
    tr: tile_idx(19, 2),
    l: tile_idx(20, 2),
    c: tile_idx(21, 2),
    r: tile_idx(22, 2),
    bl: tile_idx(23, 2),
    b: tile_idx(24, 2),
    br: tile_idx(25, 2),
};

/// Active tray highlight frame (Row 2 Cols 26..=31 + Row 3 Cols 0..=2).
pub const ACTIVE_TRAY_FRAME: NineSlice = NineSlice {
    tl: tile_idx(26, 2),
    t: tile_idx(27, 2),
    tr: tile_idx(28, 2),
    l: tile_idx(29, 2),
    c: tile_idx(30, 2),
    r: tile_idx(31, 2),
    bl: tile_idx(0, 3),
    b: tile_idx(1, 3),
    br: tile_idx(2, 3),
};

// =============================================================================
// Row 3: Icons, Keycaps & Solid Fills
// =============================================================================

pub const ICON_CROWN: usize = tile_idx(3, 3);
pub const ICON_HEART: usize = tile_idx(4, 3);
pub const ICON_SPARKLE: usize = tile_idx(5, 3);
pub const ICON_STREAK_ON: usize = tile_idx(6, 3);
pub const ICON_STREAK_OFF: usize = tile_idx(7, 3);
pub const ICON_KEY_L: usize = tile_idx(8, 3);
pub const ICON_KEY_R: usize = tile_idx(9, 3);
pub const ICON_SPEAKER_ON: usize = tile_idx(10, 3);
pub const ICON_SPEAKER_OFF: usize = tile_idx(11, 3);
pub const ICON_CURSOR_ARROW: usize = tile_idx(12, 3);

pub const SOLID_CREAM_CARD: usize = tile_idx(13, 3);
pub const SOLID_CARAMEL_PILL: usize = tile_idx(14, 3);
pub const MODAL_SCRIM: usize = tile_idx(15, 3);
pub const SOLID_CORAL_BADGE: usize = tile_idx(16, 3);
pub const SOLID_SAGE_BADGE: usize = tile_idx(17, 3);
pub const SOLID_HONEY_BADGE: usize = tile_idx(18, 3);
pub const SOLID_WALLPAPER_CREAM: usize = tile_idx(19, 3);

/// Guaranteed fully transparent 8x8 tile.
pub const BLANK_TRANSPARENT: usize = tile_idx(31, 10);

// =============================================================================
// Fonts (full printable ASCII 32..=126):
// - Rows 4..=5 / 16: Dark Cocoa Font (transparent background)
// - Rows 6..=7 / 17: Light Cream + Cocoa Shadow Font (transparent background)
// - Rows 8..=9 / 18: Dark Cocoa Font on opaque CREAM_CARD fill
// - Rows 11..=12 / 19: Dark Cocoa Font on warm butter-gold beveled selection pill
// - Rows 14..=15 / 20: Light Cream + Cocoa Shadow Font on warm caramel header ribbon
// =============================================================================

pub const FONT_DARK_BASE: usize = tile_idx(0, 4);
pub const FONT_LIGHT_BASE: usize = tile_idx(0, 6);
pub const FONT_CARD_BASE: usize = tile_idx(0, 8);
pub const FONT_PILL_BASE: usize = tile_idx(0, 11);
pub const FONT_RIBBON_BASE: usize = tile_idx(0, 14);

pub const FONT_DARK_LOWER_BASE: usize = tile_idx(0, 16);
pub const FONT_LIGHT_LOWER_BASE: usize = tile_idx(0, 17);
pub const FONT_CARD_LOWER_BASE: usize = tile_idx(0, 18);
pub const FONT_PILL_LOWER_BASE: usize = tile_idx(0, 19);
pub const FONT_RIBBON_LOWER_BASE: usize = tile_idx(0, 20);

/// Row 10: Opaque cream-card icons and caramel header ribbon top caps.
pub const ICON_CROWN_CARD: usize = tile_idx(0, 10);
pub const ICON_CURSOR_ARROW_CARD: usize = tile_idx(1, 10);
pub const RIBBON_TOP_L: usize = tile_idx(2, 10);
pub const RIBBON_TOP_C: usize = tile_idx(3, 10);
pub const RIBBON_TOP_R: usize = tile_idx(4, 10);

/// Row 13: Selection pill caps, dividers, ribbon borders, and plush modal frame.
pub const PILL_L: usize = tile_idx(0, 13);
pub const PILL_R: usize = tile_idx(1, 13);
pub const PILL_ARROW: usize = tile_idx(2, 13);
pub const PILL_CROWN: usize = tile_idx(3, 13);
pub const DIV_L: usize = tile_idx(4, 13);
pub const DIV_C: usize = tile_idx(5, 13);
pub const DIV_R: usize = tile_idx(6, 13);
pub const RIBBON_L: usize = tile_idx(7, 13);
pub const RIBBON_R: usize = tile_idx(8, 13);
pub const RIBBON_SPARKLE: usize = tile_idx(9, 13);
pub const RIBBON_CROWN: usize = tile_idx(10, 13);

/// Plush double-beveled wooden-caramel modal plaque frame (Row 13, Cols 11..=19).
pub const MODAL_FRAME: NineSlice = NineSlice {
    tl: tile_idx(11, 13),
    t: tile_idx(12, 13),
    tr: tile_idx(13, 13),
    l: tile_idx(14, 13),
    c: tile_idx(15, 13),
    r: tile_idx(16, 13),
    bl: tile_idx(17, 13),
    b: tile_idx(18, 13),
    br: tile_idx(19, 13),
};

const fn font_tile(upper_base: usize, lower_base: usize, ch: u8) -> usize {
    if ch >= 32 && ch <= 95 {
        upper_base + (ch - 32) as usize
    } else if ch >= 96 && ch <= 126 {
        lower_base + (ch - 96) as usize
    } else {
        upper_base // Space
    }
}

/// Linear tile index for the dark cocoa 8x8 bitmap font (transparent background).
pub const fn font_dark(ch: u8) -> usize {
    font_tile(FONT_DARK_BASE, FONT_DARK_LOWER_BASE, ch)
}

/// Linear tile index for the light cream + cocoa drop-shadow 8x8 bitmap font.
pub const fn font_light(ch: u8) -> usize {
    font_tile(FONT_LIGHT_BASE, FONT_LIGHT_LOWER_BASE, ch)
}

/// Linear tile index for the dark cocoa 8x8 bitmap font on opaque cream-card fill.
pub const fn font_card(ch: u8) -> usize {
    font_tile(FONT_CARD_BASE, FONT_CARD_LOWER_BASE, ch)
}

/// Linear tile index for the dark cocoa 8x8 bitmap font on warm butter-gold selection pill.
pub const fn font_pill(ch: u8) -> usize {
    font_tile(FONT_PILL_BASE, FONT_PILL_LOWER_BASE, ch)
}

/// Linear tile index for the cream-white + cocoa shadow 8x8 font on caramel header ribbon.
pub const fn font_ribbon(ch: u8) -> usize {
    font_tile(FONT_RIBBON_BASE, FONT_RIBBON_LOWER_BASE, ch)
}

// =============================================================================
// Sprite Frame Indices (matching spr_ghost.png, spr_fx.png, spr_badges.png)
// =============================================================================

/// `spr_ghost.png` (144x16, 16x16 frames)
pub const fn spr_ghost_color_frame(color: u8) -> usize {
    if color == 0 {
        0
    } else if color > BLOCK_COLOR_COUNT {
        (BLOCK_COLOR_COUNT - 1) as usize
    } else {
        (color - 1) as usize
    }
}
pub const SPR_GHOST_INVALID_FRAME: usize = 7;
pub const SPR_GHOST_CURSOR_FRAME: usize = 8;

/// `spr_fx.png` (64x8, 8x8 frames)
pub const SPR_FX_SPARKLE_0: usize = 0;
pub const SPR_FX_SPARKLE_1: usize = 1;
pub const SPR_FX_SPARKLE_2: usize = 2;
pub const SPR_FX_SPARKLE_3: usize = 3;
pub const SPR_FX_CONFETTI_HEART: usize = 4;
pub const SPR_FX_CONFETTI_DIAMOND: usize = 5;
pub const SPR_FX_CONFETTI_STAR: usize = 6;
pub const SPR_FX_MINI_CROWN: usize = 7;

/// `spr_badges.png` (192x16, 32x16 frames)
pub const SPR_BADGE_NICE: usize = 0;
pub const SPR_BADGE_GREAT: usize = 1;
pub const SPR_BADGE_SUPER: usize = 2;
pub const SPR_BADGE_CLEAR: usize = 3;
pub const SPR_BADGE_COMBO: usize = 4;
pub const SPR_BADGE_BEST: usize = 5;
