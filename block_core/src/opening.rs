use crate::board::Board;
use crate::pieces::{
    piece_def, TrayPiece, PIECE_ID_1X2, PIECE_ID_1X3, PIECE_ID_1X4, PIECE_ID_2X1, PIECE_ID_2X2,
    PIECE_ID_3X1, PIECE_ID_4X1, PIECE_ID_SMALL_L_BL, PIECE_ID_SMALL_L_BR, PIECE_ID_SMALL_L_TL,
    PIECE_ID_SMALL_L_TR, PIECE_ID_T_DOWN, PIECE_ID_T_LEFT, PIECE_ID_T_RIGHT, PIECE_ID_T_UP,
};
use crate::rng::XorShift32;
use crate::{BOARD_SIZE, NUM_COLORS, TRAY_SIZE};

/// Handcrafted opening puzzle template designed to teach row & column line clears naturally.
#[derive(Debug, Clone, Copy)]
pub struct OpeningTemplate {
    /// Starter blocks as `(x, y, color_group)` where `color_group` is in `0..5`.
    pub cells: &'static [(u8, u8, u8)],
    /// Opening 3-piece tray `[slot0, slot1, slot2]`.
    pub pieces: [u8; TRAY_SIZE],
    /// Guided placements `(x, y)` for `[slot0, slot1, slot2]`.
    /// `guided_moves[0]` is used as the initial cursor so the first line glows immediately.
    pub guided_moves: [(i8, i8); TRAY_SIZE],
}

/// Concrete randomized opening board, tray, and starting cursor.
#[derive(Debug, Clone, Copy)]
pub struct OpeningSetup {
    pub board: Board,
    pub tray: [Option<TrayPiece>; TRAY_SIZE],
    pub cursor_x: i8,
    pub cursor_y: i8,
    pub guided_moves: [(i8, i8); TRAY_SIZE],
}

/// Six varied opening layouts. Every layout guarantees:
/// - No pre-filled rows or columns on frame 1.
/// - Mixed pastel colors in every almost-complete line (colors do not need to match).
/// - Move 1 completes a line right at the starting cursor (golden pre-clear glow visible on frame 1).
/// - Move 2 completes a perpendicular line (row -> col or col -> row) for an immediate 2x combo.
/// - Move 3 completes a 3rd line with a fun follow-up shape without granting a free All-Clear.
pub const OPENING_TEMPLATES: &[OpeningTemplate] = &[
    // 0: Center Cross — 3x1 clears Row 3, 1x3 clears Col 4, 2x2 clears Row 6.
    OpeningTemplate {
        cells: &[
            // Col 4 upper pillar
            (4, 0, 0),
            (4, 1, 0),
            // Row 3 left & right bars (gap at x = 3..=5)
            (0, 3, 1),
            (1, 3, 1),
            (2, 3, 1),
            (6, 3, 2),
            (7, 3, 2),
            // Col 4 lower pillar
            (4, 5, 3),
            (4, 6, 3),
            (4, 7, 3),
            // Row 6 + tidy bottom-left cluster (after Col 4 clears, 2x2 fits at (4, 6))
            (0, 6, 4),
            (1, 6, 4),
            (2, 6, 4),
            (3, 6, 2),
            (6, 6, 0),
            (7, 6, 0),
            (0, 7, 4),
            (1, 7, 4),
        ],
        pieces: [PIECE_ID_3X1, PIECE_ID_1X3, PIECE_ID_2X2],
        guided_moves: [(3, 3), (4, 2), (4, 6)],
    },
    // 1: Bento Window — 2x1 clears Row 2, 1x3 clears Col 2, Small L BL clears Row 5.
    OpeningTemplate {
        cells: &[
            // Col 2 top cap
            (2, 0, 0),
            // Row 2 left & right bars (gap at x = 3..=4)
            (0, 2, 1),
            (1, 2, 1),
            (2, 2, 0),
            (5, 2, 2),
            (6, 2, 2),
            (7, 2, 2),
            // Col 2 lower pillar
            (2, 4, 3),
            (2, 5, 3),
            (2, 6, 3),
            (2, 7, 3),
            // Row 5 (after Col 2 clears, Small L BL fits at (2, 4))
            (0, 5, 4),
            (1, 5, 4),
            (4, 5, 0),
            (5, 5, 0),
            (6, 5, 1),
            (7, 5, 1),
            // Tidy bottom-right pair so Move 3 leaves a warm starter cluster
            (5, 7, 2),
            (6, 7, 2),
        ],
        pieces: [PIECE_ID_2X1, PIECE_ID_1X3, PIECE_ID_SMALL_L_BL],
        guided_moves: [(3, 2), (2, 1), (2, 4)],
    },
    // 2: Column First — 1x3 clears Col 3, 3x1 clears Row 4, 2x2 clears Col 6.
    OpeningTemplate {
        cells: &[
            // Col 3 top & bottom pillars (gap at y = 2..=4)
            (3, 0, 0),
            (3, 1, 0),
            (3, 5, 1),
            (3, 6, 1),
            (3, 7, 2),
            // Row 4 left & right bars (gap at x = 2..=4)
            (0, 4, 3),
            (1, 4, 3),
            (5, 4, 4),
            (6, 4, 2),
            (7, 4, 4),
            // Col 6 pillar (after Row 4 clears (5,4) and (6,4), 2x2 fits at (5, 3))
            (6, 0, 1),
            (6, 1, 1),
            (6, 2, 2),
            (6, 5, 0),
            (6, 6, 0),
            (6, 7, 0),
            // Tidy bottom-right corner pair
            (7, 6, 3),
            (7, 7, 3),
        ],
        pieces: [PIECE_ID_1X3, PIECE_ID_3X1, PIECE_ID_2X2],
        guided_moves: [(3, 2), (2, 4), (5, 3)],
    },
    // 3: Corner Pocket — 2x2 clears Row 4, 1x2 clears Col 2, 4x1 clears Row 1.
    OpeningTemplate {
        cells: &[
            // Col 2 upper & lower blocks (after Row 4 clears (2,4), 1x2 fits at (2, 4))
            (2, 0, 0),
            (2, 1, 0),
            (2, 2, 3),
            (2, 3, 3),
            (2, 4, 3),
            (2, 6, 1),
            (2, 7, 1),
            // Row 1 (after Col 2 clears (2,1), 4x1 fits at (2, 1))
            (0, 1, 1),
            (1, 1, 1),
            (6, 1, 2),
            (7, 1, 2),
            // Row 4 (2x2 fits at (3, 4), leaving (3,5)-(4,5))
            (0, 4, 4),
            (1, 4, 4),
            (5, 4, 0),
            (6, 4, 0),
            (7, 4, 0),
            // Tidy bottom-right pair
            (6, 7, 4),
            (7, 7, 4),
        ],
        pieces: [PIECE_ID_2X2, PIECE_ID_1X2, PIECE_ID_4X1],
        guided_moves: [(3, 4), (2, 4), (2, 1)],
    },
    // 4: L-Corner Bento — Small L TL clears Row 3, 1x4 clears Col 5, 2x1 clears Row 6.
    OpeningTemplate {
        cells: &[
            // Col 5 upper cap
            (5, 0, 0),
            (5, 1, 0),
            // Row 3 (Small L TL fits at (2, 3), leaving (2, 4))
            (0, 3, 1),
            (1, 3, 1),
            (4, 3, 2),
            (5, 3, 2),
            (6, 3, 3),
            (7, 3, 3),
            // Row 6 + Col 5 lower cap (after Col 5 clears (5,6), 2x1 fits at (4, 6))
            (0, 6, 4),
            (1, 6, 4),
            (2, 6, 0),
            (3, 6, 0),
            (5, 6, 1),
            (6, 6, 2),
            (7, 6, 2),
            (5, 7, 1),
            // Tidy bottom-right pair
            (6, 7, 3),
            (7, 7, 3),
        ],
        pieces: [PIECE_ID_SMALL_L_TL, PIECE_ID_1X4, PIECE_ID_2X1],
        guided_moves: [(2, 3), (5, 2), (4, 6)],
    },
    // 5: T-Piece Cascade — 1x2 clears Col 4, T Up clears Row 3, 1x3 clears Col 1.
    OpeningTemplate {
        cells: &[
            // Col 1 blocks (after Row 3 clears (1,3), 1x3 fits at (1, 2))
            (1, 0, 0),
            (1, 1, 0),
            (1, 3, 3),
            (1, 5, 2),
            (1, 6, 2),
            (1, 7, 1),
            // Col 4 blocks (1x2 fits at (4, 3), also clearing (4,2) for T Up!)
            (4, 0, 1),
            (4, 1, 1),
            (4, 2, 2),
            (4, 5, 4),
            (4, 6, 4),
            (4, 7, 0),
            // Row 3 left & right bars (gap at x = 3..=5 for T Up at (3, 2))
            (0, 3, 3),
            (2, 3, 4),
            (6, 3, 0),
            (7, 3, 0),
            // Tidy bottom corner accents
            (0, 7, 1),
            (7, 7, 3),
        ],
        pieces: [PIECE_ID_1X2, PIECE_ID_T_UP, PIECE_ID_1X3],
        guided_moves: [(4, 3), (3, 2), (1, 2)],
    },
];

/// Builds a randomized welcoming opening state by picking a template, optional H/V mirroring,
/// and shuffled pastel colors.
pub fn build_opening(rng: &mut XorShift32) -> OpeningSetup {
    let idx = rng.next_range(OPENING_TEMPLATES.len() as u32) as usize;
    let flip_x = (rng.next_u32() & 1) != 0;
    let flip_y = (rng.next_u32() & 1) != 0;
    build_opening_variant(idx, flip_x, flip_y, rng)
}

/// Deterministic builder for a specific `(template_idx, flip_x, flip_y)` combination,
/// using `rng` only to assign distinct pastel colors.
pub fn build_opening_variant(
    template_idx: usize,
    flip_x: bool,
    flip_y: bool,
    rng: &mut XorShift32,
) -> OpeningSetup {
    let tpl = &OPENING_TEMPLATES[template_idx % OPENING_TEMPLATES.len()];

    // Shuffle all 7 pastel colors so board clusters and tray pieces stay vibrant and varied.
    let mut palette = [1u8, 2, 3, 4, 5, 6, 7];
    let n = NUM_COLORS as usize;
    for i in 0..n {
        let j = i + (rng.next_range((n - i) as u32) as usize);
        palette.swap(i, j);
    }

    let mut board = Board::new();
    for &(cx, cy, group) in tpl.cells {
        let gx = if flip_x {
            (BOARD_SIZE as u8 - 1) - cx
        } else {
            cx
        };
        let gy = if flip_y {
            (BOARD_SIZE as u8 - 1) - cy
        } else {
            cy
        };
        let color = palette[(group as usize) % n];
        board.set(gx as usize, gy as usize, color);
    }

    // Pick 3 distinct tray colors (offset into shuffled palette for lively contrast).
    let tray_colors = [palette[4], palette[5], palette[6]];

    let mut tray = [None; TRAY_SIZE];
    let mut guided_moves = [(0i8, 0i8); TRAY_SIZE];

    for i in 0..TRAY_SIZE {
        let mut pid = tpl.pieces[i];
        if flip_x {
            pid = flip_piece_h(pid);
        }
        if flip_y {
            pid = flip_piece_v(pid);
        }
        let def = piece_def(pid);
        let (mx, my) = tpl.guided_moves[i];
        let fx = if flip_x {
            (BOARD_SIZE as i8) - (def.width as i8) - mx
        } else {
            mx
        };
        let fy = if flip_y {
            (BOARD_SIZE as i8) - (def.height as i8) - my
        } else {
            my
        };

        tray[i] = Some(TrayPiece {
            piece_id: pid,
            color: tray_colors[i],
        });
        guided_moves[i] = (fx, fy);
    }

    OpeningSetup {
        board,
        tray,
        cursor_x: guided_moves[0].0,
        cursor_y: guided_moves[0].1,
        guided_moves,
    }
}

/// Returns the horizontally mirrored piece ID for pieces used in opening templates.
pub const fn flip_piece_h(piece_id: u8) -> u8 {
    match piece_id {
        PIECE_ID_SMALL_L_BL => PIECE_ID_SMALL_L_BR,
        PIECE_ID_SMALL_L_BR => PIECE_ID_SMALL_L_BL,
        PIECE_ID_SMALL_L_TL => PIECE_ID_SMALL_L_TR,
        PIECE_ID_SMALL_L_TR => PIECE_ID_SMALL_L_TL,
        PIECE_ID_T_LEFT => PIECE_ID_T_RIGHT,
        PIECE_ID_T_RIGHT => PIECE_ID_T_LEFT,
        other => other,
    }
}

/// Returns the vertically mirrored piece ID for pieces used in opening templates.
pub const fn flip_piece_v(piece_id: u8) -> u8 {
    match piece_id {
        PIECE_ID_SMALL_L_BL => PIECE_ID_SMALL_L_TL,
        PIECE_ID_SMALL_L_TL => PIECE_ID_SMALL_L_BL,
        PIECE_ID_SMALL_L_BR => PIECE_ID_SMALL_L_TR,
        PIECE_ID_SMALL_L_TR => PIECE_ID_SMALL_L_BR,
        PIECE_ID_T_UP => PIECE_ID_T_DOWN,
        PIECE_ID_T_DOWN => PIECE_ID_T_UP,
        other => other,
    }
}
