use crate::pieces::{piece_def, TrayPiece};
use crate::{BOARD_SIZE, NUM_COLORS};

/// Bitmask of completed rows and columns on the 8x8 board.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ClearMask {
    pub rows: u8,
    pub cols: u8,
}

impl ClearMask {
    /// Total number of cleared lines (rows + columns).
    pub const fn line_count(self) -> u8 {
        (self.rows.count_ones() + self.cols.count_ones()) as u8
    }

    /// Returns `true` when neither any row nor any column is cleared.
    pub const fn is_empty(self) -> bool {
        self.rows == 0 && self.cols == 0
    }

    /// Returns `true` if cell `(x, y)` lies on a clearing row or column.
    pub const fn is_cell_clearing(self, x: usize, y: usize) -> bool {
        let row_hit = y < BOARD_SIZE && ((self.rows >> y) & 1) != 0;
        let col_hit = x < BOARD_SIZE && ((self.cols >> x) & 1) != 0;
        row_hit || col_hit
    }
}

/// 8x8 Block Blast playfield stored in row-major order (`y * 8 + x`).
///
/// Cell values are `0` for empty or `1..=NUM_COLORS` for occupied tiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Board {
    pub cells: [u8; BOARD_SIZE * BOARD_SIZE],
}

impl Default for Board {
    fn default() -> Self {
        Self::new()
    }
}

impl Board {
    /// Creates an empty 8x8 board.
    pub const fn new() -> Self {
        Self {
            cells: [0; BOARD_SIZE * BOARD_SIZE],
        }
    }

    /// Reads cell `(x, y)`, returning `0` if out of bounds.
    pub fn get(&self, x: usize, y: usize) -> u8 {
        if x < BOARD_SIZE && y < BOARD_SIZE {
            self.cells[y * BOARD_SIZE + x]
        } else {
            0
        }
    }

    /// Writes `val` to cell `(x, y)` if in bounds.
    pub fn set(&mut self, x: usize, y: usize, val: u8) {
        if x < BOARD_SIZE && y < BOARD_SIZE {
            self.cells[y * BOARD_SIZE + x] = val;
        }
    }

    /// Checks whether `piece_id` fits at top-left `(x, y)` without going out of bounds or overlapping.
    pub fn can_place(&self, piece_id: u8, x: i8, y: i8) -> bool {
        if x < 0 || y < 0 {
            return false;
        }
        let ux = x as usize;
        let uy = y as usize;
        let def = piece_def(piece_id);
        if ux + (def.width as usize) > BOARD_SIZE || uy + (def.height as usize) > BOARD_SIZE {
            return false;
        }
        for &(cx, cy) in def.cells {
            let gx = ux + (cx as usize);
            let gy = uy + (cy as usize);
            if self.cells[gy * BOARD_SIZE + gx] != 0 {
                return false;
            }
        }
        true
    }

    /// Returns `true` if `piece_id` has at least one valid placement anywhere on the board.
    pub fn has_any_valid_placement(&self, piece_id: u8) -> bool {
        let def = piece_def(piece_id);
        let max_x = BOARD_SIZE - (def.width as usize);
        let max_y = BOARD_SIZE - (def.height as usize);
        for y in 0..=max_y {
            for x in 0..=max_x {
                if self.can_place(piece_id, x as i8, y as i8) {
                    return true;
                }
            }
        }
        false
    }

    /// Computes occupancy bitmasks per row (`bit c` set when `(c, r)` is non-zero).
    fn row_occupancy_bits(&self) -> [u8; BOARD_SIZE] {
        let mut row_bits = [0u8; BOARD_SIZE];
        for (r, bits_slot) in row_bits.iter_mut().enumerate() {
            let base = r * BOARD_SIZE;
            let mut bits = 0u8;
            for c in 0..BOARD_SIZE {
                if self.cells[base + c] != 0 {
                    bits |= 1 << c;
                }
            }
            *bits_slot = bits;
        }
        row_bits
    }

    /// Computes which rows and columns are completely full from row bitmasks.
    fn mask_from_row_bits(row_bits: &[u8; BOARD_SIZE]) -> ClearMask {
        let mut rows = 0u8;
        let mut cols = 0xFFu8;
        for (r, &bits) in row_bits.iter().enumerate() {
            if bits == 0xFF {
                rows |= 1 << r;
            }
            cols &= bits;
        }
        ClearMask { rows, cols }
    }

    /// Simulates placing `piece_id` at `(x, y)` without mutating the board and returns
    /// the resulting [`ClearMask`]. Returns an empty mask if the placement is invalid.
    pub fn predict_clears(&self, piece_id: u8, x: i8, y: i8) -> ClearMask {
        if !self.can_place(piece_id, x, y) {
            return ClearMask::default();
        }
        let mut row_bits = self.row_occupancy_bits();
        let def = piece_def(piece_id);
        let ux = x as usize;
        let uy = y as usize;
        for &(cx, cy) in def.cells {
            let gx = ux + (cx as usize);
            let gy = uy + (cy as usize);
            row_bits[gy] |= 1 << gx;
        }
        Self::mask_from_row_bits(&row_bits)
    }

    /// Places `piece` at `(x, y)`, clears any completed rows and columns simultaneously,
    /// and returns `(placed_cells, cleared_mask, pure_lines, rainbow_lines, is_all_clear)`.
    ///
    /// - `pure_lines` counts cleared rows/columns made entirely of 1 matching food type.
    /// - `rainbow_lines` counts cleared rows/columns containing all `NUM_COLORS` (7) food types.
    ///
    /// Returns `None` without mutating the board if the placement is invalid.
    pub fn place_and_clear(
        &mut self,
        piece: TrayPiece,
        x: i8,
        y: i8,
    ) -> Option<(u8, ClearMask, u8, u8, bool)> {
        if !self.can_place(piece.piece_id, x, y) {
            return None;
        }
        let def = piece_def(piece.piece_id);
        let color = sanitize_color(piece.color);
        let ux = x as usize;
        let uy = y as usize;

        for &(cx, cy) in def.cells {
            let gx = ux + (cx as usize);
            let gy = uy + (cy as usize);
            self.cells[gy * BOARD_SIZE + gx] = color;
        }

        let row_bits = self.row_occupancy_bits();
        let cleared = Self::mask_from_row_bits(&row_bits);
        let mut pure_lines: u8 = 0;
        let mut rainbow_lines: u8 = 0;

        if !cleared.is_empty() {
            const ALL_FOODS_MASK: u8 = (1u8 << NUM_COLORS) - 1;

            // Classify each completed row and column before clearing.
            for r in 0..BOARD_SIZE {
                if ((cleared.rows >> r) & 1) != 0 {
                    let base = r * BOARD_SIZE;
                    let mut seen = 0u8;
                    for c in 0..BOARD_SIZE {
                        let v = self.cells[base + c];
                        if (1..=NUM_COLORS).contains(&v) {
                            seen |= 1u8 << (v - 1);
                        }
                    }
                    if seen.count_ones() == 1 {
                        pure_lines += 1;
                    } else if seen == ALL_FOODS_MASK {
                        rainbow_lines += 1;
                    }
                }
            }
            for c in 0..BOARD_SIZE {
                if ((cleared.cols >> c) & 1) != 0 {
                    let mut seen = 0u8;
                    for r in 0..BOARD_SIZE {
                        let v = self.cells[r * BOARD_SIZE + c];
                        if (1..=NUM_COLORS).contains(&v) {
                            seen |= 1u8 << (v - 1);
                        }
                    }
                    if seen.count_ones() == 1 {
                        pure_lines += 1;
                    } else if seen == ALL_FOODS_MASK {
                        rainbow_lines += 1;
                    }
                }
            }

            for r in 0..BOARD_SIZE {
                let row_clearing = ((cleared.rows >> r) & 1) != 0;
                let base = r * BOARD_SIZE;
                if row_clearing {
                    for c in 0..BOARD_SIZE {
                        self.cells[base + c] = 0;
                    }
                } else if cleared.cols != 0 {
                    for c in 0..BOARD_SIZE {
                        if ((cleared.cols >> c) & 1) != 0 {
                            self.cells[base + c] = 0;
                        }
                    }
                }
            }
        }

        let all_clear = !cleared.is_empty() && self.is_empty();
        Some((
            def.cells.len() as u8,
            cleared,
            pure_lines,
            rainbow_lines,
            all_clear,
        ))
    }

    /// Returns `true` if every cell on the board is empty (`0`).
    pub fn is_empty(&self) -> bool {
        self.cells.iter().all(|&c| c == 0)
    }

    /// Returns the number of non-empty cells on the board.
    pub fn occupied_count(&self) -> u8 {
        self.cells.iter().filter(|&&c| c != 0).count() as u8
    }

    /// Converts the flat row-major board into an 8x8 `[row][col]` array.
    pub fn to_grid(&self) -> [[u8; BOARD_SIZE]; BOARD_SIZE] {
        let mut grid = [[0u8; BOARD_SIZE]; BOARD_SIZE];
        for (r, row) in grid.iter_mut().enumerate() {
            let base = r * BOARD_SIZE;
            row.copy_from_slice(&self.cells[base..base + BOARD_SIZE]);
        }
        grid
    }

    /// Constructs a [`Board`] from an 8x8 `[row][col]` array.
    pub fn from_grid(grid: &[[u8; BOARD_SIZE]; BOARD_SIZE]) -> Self {
        let mut cells = [0u8; BOARD_SIZE * BOARD_SIZE];
        for (r, row) in grid.iter().enumerate() {
            let base = r * BOARD_SIZE;
            cells[base..base + BOARD_SIZE].copy_from_slice(row);
        }
        Self { cells }
    }
}

/// Maps any piece color into `1..=NUM_COLORS` so placed tiles are never empty (`0`).
pub(crate) fn sanitize_color(color: u8) -> u8 {
    if color == 0 {
        1
    } else {
        ((color - 1) % NUM_COLORS) + 1
    }
}
