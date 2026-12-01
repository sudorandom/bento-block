/// Static definition of a polyomino shape normalized to `(0..width, 0..height)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PieceDef {
    pub id: u8,
    pub name: &'static str,
    pub width: u8,
    pub height: u8,
    pub cells: &'static [(u8, u8)],
    pub weight: u8,
}

/// A piece currently sitting in the player's 3-slot tray.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrayPiece {
    pub piece_id: u8,
    pub color: u8,
}

pub const PIECE_ID_1X1: u8 = 0;
pub const PIECE_ID_1X2: u8 = 1;
pub const PIECE_ID_2X1: u8 = 2;
pub const PIECE_ID_1X3: u8 = 3;
pub const PIECE_ID_3X1: u8 = 4;
pub const PIECE_ID_1X4: u8 = 5;
pub const PIECE_ID_4X1: u8 = 6;
pub const PIECE_ID_1X5: u8 = 7;
pub const PIECE_ID_5X1: u8 = 8;
pub const PIECE_ID_2X2: u8 = 9;
pub const PIECE_ID_3X3: u8 = 10;
pub const PIECE_ID_SMALL_L_BL: u8 = 13;
pub const PIECE_ID_SMALL_L_BR: u8 = 14;
pub const PIECE_ID_SMALL_L_TL: u8 = 15;
pub const PIECE_ID_SMALL_L_TR: u8 = 16;
pub const PIECE_ID_T_UP: u8 = 21;
pub const PIECE_ID_T_DOWN: u8 = 22;
pub const PIECE_ID_T_LEFT: u8 = 23;
pub const PIECE_ID_T_RIGHT: u8 = 24;

/// Small rescue piece IDs tried when a nearly full board rejects normal candidate hands.
pub const SMALL_RESCUE_IDS: [u8; 4] = [PIECE_ID_1X1, PIECE_ID_1X2, PIECE_ID_2X1, PIECE_ID_2X2];

/// Curated catalog of classic Block Blast polyominoes (all normalized to `width <= 5`, `height <= 5`).
pub const PIECES: &[PieceDef] = &[
    // 0: 1x1 dot
    PieceDef {
        id: 0,
        name: "1x1 Dot",
        width: 1,
        height: 1,
        cells: &[(0, 0)],
        weight: 5,
    },
    // 1-2: 1x2, 2x1 dominoes
    PieceDef {
        id: 1,
        name: "1x2 Domino",
        width: 1,
        height: 2,
        cells: &[(0, 0), (0, 1)],
        weight: 8,
    },
    PieceDef {
        id: 2,
        name: "2x1 Domino",
        width: 2,
        height: 1,
        cells: &[(0, 0), (1, 0)],
        weight: 8,
    },
    // 3-4: 1x3, 3x1 triominoes
    PieceDef {
        id: 3,
        name: "1x3 Line",
        width: 1,
        height: 3,
        cells: &[(0, 0), (0, 1), (0, 2)],
        weight: 9,
    },
    PieceDef {
        id: 4,
        name: "3x1 Line",
        width: 3,
        height: 1,
        cells: &[(0, 0), (1, 0), (2, 0)],
        weight: 9,
    },
    // 5-6: 1x4, 4x1 tetromino lines
    PieceDef {
        id: 5,
        name: "1x4 Line",
        width: 1,
        height: 4,
        cells: &[(0, 0), (0, 1), (0, 2), (0, 3)],
        weight: 6,
    },
    PieceDef {
        id: 6,
        name: "4x1 Line",
        width: 4,
        height: 1,
        cells: &[(0, 0), (1, 0), (2, 0), (3, 0)],
        weight: 6,
    },
    // 7-8: 1x5, 5x1 pentomino lines
    PieceDef {
        id: 7,
        name: "1x5 Line",
        width: 1,
        height: 5,
        cells: &[(0, 0), (0, 1), (0, 2), (0, 3), (0, 4)],
        weight: 4,
    },
    PieceDef {
        id: 8,
        name: "5x1 Line",
        width: 5,
        height: 1,
        cells: &[(0, 0), (1, 0), (2, 0), (3, 0), (4, 0)],
        weight: 4,
    },
    // 9: 2x2 square
    PieceDef {
        id: 9,
        name: "2x2 Square",
        width: 2,
        height: 2,
        cells: &[(0, 0), (1, 0), (0, 1), (1, 1)],
        weight: 10,
    },
    // 10: 3x3 big square
    PieceDef {
        id: 10,
        name: "3x3 Square",
        width: 3,
        height: 3,
        cells: &[
            (0, 0),
            (1, 0),
            (2, 0),
            (0, 1),
            (1, 1),
            (2, 1),
            (0, 2),
            (1, 2),
            (2, 2),
        ],
        weight: 4,
    },
    // 11-12: 2x3, 3x2 rectangles
    PieceDef {
        id: 11,
        name: "2x3 Rect",
        width: 2,
        height: 3,
        cells: &[(0, 0), (1, 0), (0, 1), (1, 1), (0, 2), (1, 2)],
        weight: 5,
    },
    PieceDef {
        id: 12,
        name: "3x2 Rect",
        width: 3,
        height: 2,
        cells: &[(0, 0), (1, 0), (2, 0), (0, 1), (1, 1), (2, 1)],
        weight: 5,
    },
    // 13-16: 4 small 2x2 L-corners (3 cells each)
    PieceDef {
        id: 13,
        name: "Small L BL",
        width: 2,
        height: 2,
        cells: &[(0, 0), (0, 1), (1, 1)],
        weight: 7,
    },
    PieceDef {
        id: 14,
        name: "Small L BR",
        width: 2,
        height: 2,
        cells: &[(1, 0), (0, 1), (1, 1)],
        weight: 7,
    },
    PieceDef {
        id: 15,
        name: "Small L TL",
        width: 2,
        height: 2,
        cells: &[(0, 0), (1, 0), (0, 1)],
        weight: 7,
    },
    PieceDef {
        id: 16,
        name: "Small L TR",
        width: 2,
        height: 2,
        cells: &[(0, 0), (1, 0), (1, 1)],
        weight: 7,
    },
    // 17-20: 4 big 3x3 L-corners (5 cells each)
    PieceDef {
        id: 17,
        name: "Big L BL",
        width: 3,
        height: 3,
        cells: &[(0, 0), (0, 1), (0, 2), (1, 2), (2, 2)],
        weight: 4,
    },
    PieceDef {
        id: 18,
        name: "Big L BR",
        width: 3,
        height: 3,
        cells: &[(2, 0), (2, 1), (0, 2), (1, 2), (2, 2)],
        weight: 4,
    },
    PieceDef {
        id: 19,
        name: "Big L TL",
        width: 3,
        height: 3,
        cells: &[(0, 0), (1, 0), (2, 0), (0, 1), (0, 2)],
        weight: 4,
    },
    PieceDef {
        id: 20,
        name: "Big L TR",
        width: 3,
        height: 3,
        cells: &[(0, 0), (1, 0), (2, 0), (2, 1), (2, 2)],
        weight: 4,
    },
    // 21-24: 4 T-tetrominoes (4 cells each)
    PieceDef {
        id: 21,
        name: "T Up",
        width: 3,
        height: 2,
        cells: &[(1, 0), (0, 1), (1, 1), (2, 1)],
        weight: 5,
    },
    PieceDef {
        id: 22,
        name: "T Down",
        width: 3,
        height: 2,
        cells: &[(0, 0), (1, 0), (2, 0), (1, 1)],
        weight: 5,
    },
    PieceDef {
        id: 23,
        name: "T Left",
        width: 2,
        height: 3,
        cells: &[(1, 0), (0, 1), (1, 1), (1, 2)],
        weight: 5,
    },
    PieceDef {
        id: 24,
        name: "T Right",
        width: 2,
        height: 3,
        cells: &[(0, 0), (0, 1), (1, 1), (0, 2)],
        weight: 5,
    },
    // 25-26: 2 horizontal S/Z-tetrominoes (4 cells each)
    PieceDef {
        id: 25,
        name: "S Horiz",
        width: 3,
        height: 2,
        cells: &[(1, 0), (2, 0), (0, 1), (1, 1)],
        weight: 4,
    },
    PieceDef {
        id: 26,
        name: "Z Horiz",
        width: 3,
        height: 2,
        cells: &[(0, 0), (1, 0), (1, 1), (2, 1)],
        weight: 4,
    },
];

/// Returns the [`PieceDef`] for `id`, wrapping safely via modulo if out of range.
pub fn piece_def(id: u8) -> &'static PieceDef {
    &PIECES[(id as usize) % PIECES.len()]
}
