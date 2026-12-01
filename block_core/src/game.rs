use crate::board::{sanitize_color, Board, ClearMask};
use crate::opening::build_opening;
use crate::pieces::{
    piece_def, TrayPiece, PIECES, PIECE_ID_1X5, PIECE_ID_3X3, PIECE_ID_5X1, SMALL_RESCUE_IDS,
};
use crate::rng::XorShift32;
use crate::save::SavedRun;
use crate::{BOARD_SIZE, NUM_COLORS, STREAK_GRACE_MOVES, TRAY_SIZE};

const EARLY_GAME_SCORE_THRESHOLD: u32 = 300;
const ALL_CLEAR_BONUS: u32 = 500;
/// Bonus base points per cleared row/column made entirely of one matching food type (multiplied by combo).
pub const PURE_LINE_BONUS: u32 = 200;
/// Bonus base points per cleared row/column containing all 7 food types (multiplied by combo).
pub const RAINBOW_LINE_BONUS: u32 = 200;
const MAX_DEAL_CANDIDATES: usize = 12;
const MAX_DFS_SIM_BUDGET: u8 = 24;
const MAX_BRANCH_PLACEMENTS: usize = 4;

/// Summary of the state changes caused by a successful piece placement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlaceOutcome {
    pub placed_cells: u8,
    pub cleared: ClearMask,
    pub lines_cleared: u8,
    /// Number of cleared rows/columns composed entirely of one matching food/color.
    pub pure_lines: u8,
    /// Number of cleared rows/columns containing all 7 distinct food/color types.
    pub rainbow_lines: u8,
    pub points_gained: u32,
    pub new_combo: u16,
    pub all_clear: bool,
    pub refilled_tray: bool,
    pub game_over: bool,
    pub new_high_score: bool,
}

/// Complete mutable state of a Block Blast session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameState {
    pub board: Board,
    pub tray: [Option<TrayPiece>; TRAY_SIZE],
    pub selected: usize,
    pub cursor_x: i8,
    pub cursor_y: i8,
    pub score: u32,
    pub high_score: u32,
    pub combo: u16,
    pub streak_grace: u8,
    pub lines_cleared: u32,
    pub max_combo: u16,
    pub pieces_placed: u32,
    pub game_over: bool,
    pub rng: XorShift32,
}

impl GameState {
    /// Starts a fresh run with a curated opening board and matching 3-piece tray so
    /// the first line-clearing placement glows immediately on frame 1.
    pub fn new(seed: u32, high_score: u32) -> Self {
        let mut rng = XorShift32::new(seed);
        let opening = build_opening(&mut rng);
        let mut state = Self {
            board: opening.board,
            tray: opening.tray,
            selected: 0,
            cursor_x: opening.cursor_x,
            cursor_y: opening.cursor_y,
            score: 0,
            high_score,
            combo: 0,
            streak_grace: 0,
            lines_cleared: 0,
            max_combo: 0,
            pieces_placed: 0,
            game_over: false,
            rng,
        };
        state.clamp_cursor();
        state.game_over = !state.has_playable_move();
        state
    }

    /// Starts a fresh run on a completely empty 8x8 board with a fair initial 3-piece tray.
    pub fn new_empty(seed: u32, high_score: u32) -> Self {
        let mut state = Self {
            board: Board::new(),
            tray: [None; TRAY_SIZE],
            selected: 0,
            cursor_x: 3,
            cursor_y: 3,
            score: 0,
            high_score,
            combo: 0,
            streak_grace: 0,
            lines_cleared: 0,
            max_combo: 0,
            pieces_placed: 0,
            game_over: false,
            rng: XorShift32::new(seed),
        };
        state.deal_fair_tray();
        state.selected = 0;
        state.cursor_x = 3;
        state.cursor_y = 3;
        state.clamp_cursor();
        state.game_over = !state.has_playable_move();
        state
    }

    /// Returns the currently selected tray piece, if present.
    pub fn active_piece(&self) -> Option<TrayPiece> {
        self.tray.get(self.selected).copied().flatten()
    }

    /// Clamps `(cursor_x, cursor_y)` so the active piece always stays within the 8x8 board.
    pub fn clamp_cursor(&mut self) {
        if let Some(piece) = self.active_piece() {
            let def = piece_def(piece.piece_id);
            let max_x = (BOARD_SIZE as i8) - (def.width as i8);
            let max_y = (BOARD_SIZE as i8) - (def.height as i8);
            self.cursor_x = self.cursor_x.clamp(0, max_x);
            self.cursor_y = self.cursor_y.clamp(0, max_y);
        } else {
            let max_coord = (BOARD_SIZE as i8) - 1;
            self.cursor_x = self.cursor_x.clamp(0, max_coord);
            self.cursor_y = self.cursor_y.clamp(0, max_coord);
        }
    }

    /// Moves the ghost cursor by `(dx, dy)` and clamps to piece bounds.
    ///
    /// Returns `true` if the cursor position actually changed.
    pub fn move_cursor(&mut self, dx: i8, dy: i8) -> bool {
        let old_x = self.cursor_x;
        let old_y = self.cursor_y;
        self.cursor_x = self.cursor_x.saturating_add(dx);
        self.cursor_y = self.cursor_y.saturating_add(dy);
        self.clamp_cursor();
        self.cursor_x != old_x || self.cursor_y != old_y
    }

    /// Cycles selection to the next available tray piece in direction `dir` (`> 0` forward, `< 0` backward).
    ///
    /// Clamps the cursor for the newly selected piece and returns `true` if the selected slot changed.
    pub fn cycle_piece(&mut self, dir: i8) -> bool {
        if dir == 0 {
            return false;
        }
        let step = if dir > 0 { 1 } else { TRAY_SIZE - 1 };
        let current = self.selected % TRAY_SIZE;
        for offset in 1..TRAY_SIZE {
            let idx = (current + offset * step) % TRAY_SIZE;
            if self.tray[idx].is_some() {
                self.selected = idx;
                self.clamp_cursor();
                return true;
            }
        }
        false
    }

    /// Directly selects tray slot `slot` if it is in range and contains a piece.
    ///
    /// Returns `true` if selection moved to `slot`.
    pub fn select_slot(&mut self, slot: usize) -> bool {
        if slot >= TRAY_SIZE || self.tray[slot].is_none() {
            return false;
        }
        let changed = self.selected != slot;
        self.selected = slot;
        self.clamp_cursor();
        changed
    }

    /// Returns `true` if the active piece can be legally placed at `(cursor_x, cursor_y)`.
    pub fn can_place_active(&self) -> bool {
        match self.active_piece() {
            Some(piece) => self
                .board
                .can_place(piece.piece_id, self.cursor_x, self.cursor_y),
            None => false,
        }
    }

    /// Returns the lines that would clear if the active piece were placed at `(cursor_x, cursor_y)`.
    pub fn preview_clears(&self) -> ClearMask {
        match self.active_piece() {
            Some(piece) => self
                .board
                .predict_clears(piece.piece_id, self.cursor_x, self.cursor_y),
            None => ClearMask::default(),
        }
    }

    /// Returns `true` if at least one remaining tray piece has a valid placement on the board.
    pub fn has_playable_move(&self) -> bool {
        self.tray
            .iter()
            .flatten()
            .any(|p| self.board.has_any_valid_placement(p.piece_id))
    }

    /// Places the active piece at `(cursor_x, cursor_y)`, applies clears/scoring/combo,
    /// refills the tray when empty, selects the next playable slot, and checks for game over.
    pub fn place_active(&mut self) -> Option<PlaceOutcome> {
        if self.game_over {
            return None;
        }
        let piece = self.active_piece()?;
        let (placed_cells, cleared, pure_lines, rainbow_lines, all_clear) = self
            .board
            .place_and_clear(piece, self.cursor_x, self.cursor_y)?;

        let cleared_lines = cleared.line_count();
        let line_base_points = base_line_clear_points(cleared_lines)
            .saturating_add((pure_lines as u32).saturating_mul(PURE_LINE_BONUS))
            .saturating_add((rainbow_lines as u32).saturating_mul(RAINBOW_LINE_BONUS));

        let line_points = if cleared_lines > 0 {
            self.combo = self.combo.saturating_add(1);
            self.streak_grace = STREAK_GRACE_MOVES;
            line_base_points.saturating_mul(self.combo as u32)
        } else {
            if self.streak_grace > 0 {
                self.streak_grace -= 1;
                if self.streak_grace == 0 {
                    self.combo = 0;
                }
            } else {
                self.combo = 0;
            }
            0
        };

        let all_clear_points = if all_clear { ALL_CLEAR_BONUS } else { 0 };
        let points_gained = (placed_cells as u32)
            .saturating_add(line_points)
            .saturating_add(all_clear_points);

        let prev_high = self.high_score;
        self.score = self.score.saturating_add(points_gained);
        let new_high_score = self.score > prev_high;
        if new_high_score {
            self.high_score = self.score;
        }

        self.lines_cleared = self.lines_cleared.saturating_add(cleared_lines as u32);
        if self.combo > self.max_combo {
            self.max_combo = self.combo;
        }
        self.pieces_placed = self.pieces_placed.saturating_add(1);

        // Remove placed piece from tray.
        self.tray[self.selected] = None;

        // Refill tray when all 3 slots are spent.
        let refilled_tray = self.tray.iter().all(|slot| slot.is_none());
        if refilled_tray {
            self.deal_fair_tray();
            self.auto_select_next(0);
        } else {
            let start = (self.selected + 1) % TRAY_SIZE;
            self.auto_select_next(start);
        }
        self.clamp_cursor();

        self.game_over = !self.has_playable_move();

        Some(PlaceOutcome {
            placed_cells,
            cleared,
            lines_cleared: cleared_lines,
            pure_lines,
            rainbow_lines,
            points_gained,
            new_combo: self.combo,
            all_clear,
            refilled_tray,
            game_over: self.game_over,
            new_high_score,
        })
    }

    /// Exports the current session into a serializable [`SavedRun`].
    pub fn to_saved_run(&self) -> SavedRun {
        SavedRun {
            board_grid: self.board.to_grid(),
            tray: self.tray,
            selected: self.selected as u8,
            cursor_x: self.cursor_x,
            cursor_y: self.cursor_y,
            score: self.score,
            combo: self.combo,
            streak_grace: self.streak_grace,
            lines_cleared: self.lines_cleared,
            max_combo: self.max_combo,
            pieces_placed: self.pieces_placed,
            rng_state: self.rng.0,
        }
    }

    /// Restores a [`GameState`] from a [`SavedRun`], defensively sanitizing all indices,
    /// colors, cursor coordinates, and empty trays so corrupt or older saves cannot panic.
    pub fn from_saved_run(run: &SavedRun, high_score: u32) -> Self {
        let mut board = Board::from_grid(&run.board_grid);
        for cell in board.cells.iter_mut() {
            if *cell != 0 {
                *cell = sanitize_color(*cell);
            }
        }

        let mut tray = [None; TRAY_SIZE];
        for (dst, src) in tray.iter_mut().zip(run.tray.iter()) {
            *dst = src.map(|tp| TrayPiece {
                piece_id: ((tp.piece_id as usize) % PIECES.len()) as u8,
                color: sanitize_color(tp.color),
            });
        }

        let mut state = Self {
            board,
            tray,
            selected: (run.selected as usize).min(TRAY_SIZE - 1),
            cursor_x: run.cursor_x,
            cursor_y: run.cursor_y,
            score: run.score,
            high_score: high_score.max(run.score),
            combo: run.combo,
            streak_grace: run.streak_grace.min(STREAK_GRACE_MOVES),
            lines_cleared: run.lines_cleared,
            max_combo: run.max_combo.max(run.combo),
            pieces_placed: run.pieces_placed,
            game_over: false,
            rng: XorShift32::new(run.rng_state),
        };

        if state.tray.iter().all(|s| s.is_none()) {
            state.deal_fair_tray();
            state.auto_select_next(0);
        } else if state.tray[state.selected].is_none() {
            state.auto_select_next(0);
        }

        state.clamp_cursor();
        state.game_over = !state.has_playable_move();
        state
    }

    /// Selects the next occupied tray slot starting at `start_idx`, preferring one that fits.
    fn auto_select_next(&mut self, start_idx: usize) {
        let mut first_occupied = None;
        for offset in 0..TRAY_SIZE {
            let idx = (start_idx + offset) % TRAY_SIZE;
            if let Some(piece) = self.tray[idx] {
                if first_occupied.is_none() {
                    first_occupied = Some(idx);
                }
                if self.board.has_any_valid_placement(piece.piece_id) {
                    self.selected = idx;
                    return;
                }
            }
        }
        if let Some(idx) = first_occupied {
            self.selected = idx;
        }
    }

    /// Deals a new 3-piece tray using the Smart Fair Bag algorithm.
    fn deal_fair_tray(&mut self) {
        let early_game = self.score < EARLY_GAME_SCORE_THRESHOLD;
        let colors = pick_three_distinct_colors(&mut self.rng);

        let mut best_fallback_ids = [0u8; TRAY_SIZE];
        let mut best_fit_count: u8 = 0;
        let mut last_ids = [0u8; TRAY_SIZE];

        for _ in 0..MAX_DEAL_CANDIDATES {
            let ids = roll_candidate_ids(&mut self.rng, early_game);
            last_ids = ids;

            let fit_count = (self.board.has_any_valid_placement(ids[0]) as u8)
                + (self.board.has_any_valid_placement(ids[1]) as u8)
                + (self.board.has_any_valid_placement(ids[2]) as u8);

            if fit_count > best_fit_count {
                best_fit_count = fit_count;
                best_fallback_ids = ids;
            }

            if fit_count >= 1 && can_place_all_three(&self.board, ids) {
                self.set_tray_from_ids(ids, colors);
                return;
            }
        }

        if best_fit_count >= 1 {
            self.set_tray_from_ids(best_fallback_ids, colors);
            return;
        }

        // Rescue attempt: inject a small fitting piece if the board is not completely deadlocked.
        let mut fitting_small = [0u8; SMALL_RESCUE_IDS.len()];
        let mut fitting_count = 0usize;
        for &small_id in &SMALL_RESCUE_IDS {
            if self.board.has_any_valid_placement(small_id) {
                fitting_small[fitting_count] = small_id;
                fitting_count += 1;
            }
        }

        if fitting_count > 0 {
            let chosen = fitting_small[self.rng.next_range(fitting_count as u32) as usize];
            last_ids[0] = chosen;
            if last_ids[0] == last_ids[1] && last_ids[1] == last_ids[2] {
                last_ids[2] = ((chosen as usize + 1) % PIECES.len()) as u8;
            }
        }

        self.set_tray_from_ids(last_ids, colors);
    }

    fn set_tray_from_ids(&mut self, ids: [u8; TRAY_SIZE], colors: [u8; TRAY_SIZE]) {
        for i in 0..TRAY_SIZE {
            self.tray[i] = Some(TrayPiece {
                piece_id: ids[i],
                color: colors[i],
            });
        }
    }
}

/// Superlinear base score curve for simultaneous line clears:
/// 0 -> 0, 1 -> 100, 2 -> 300, 3 -> 600, 4 -> 1000, 5 -> 1500, ...
pub const fn base_line_clear_points(lines: u8) -> u32 {
    let n = lines as u32;
    (n * (n + 1) / 2) * 100
}

fn pick_three_distinct_colors(rng: &mut XorShift32) -> [u8; TRAY_SIZE] {
    let mut pool = [1u8, 2, 3, 4, 5, 6, 7];
    let n = NUM_COLORS as usize;
    for i in 0..TRAY_SIZE {
        let j = i + (rng.next_range((n - i) as u32) as usize);
        pool.swap(i, j);
    }
    [pool[0], pool[1], pool[2]]
}

fn effective_weight(piece_id: u8, base_weight: u8, early_game: bool) -> u32 {
    if early_game
        && (piece_id == PIECE_ID_3X3 || piece_id == PIECE_ID_1X5 || piece_id == PIECE_ID_5X1)
    {
        (base_weight / 2).max(1) as u32
    } else {
        base_weight.max(1) as u32
    }
}

fn roll_piece_id(rng: &mut XorShift32, early_game: bool) -> u8 {
    let mut total: u32 = 0;
    for p in PIECES {
        total += effective_weight(p.id, p.weight, early_game);
    }
    let mut target = rng.next_range(total);
    for p in PIECES {
        let w = effective_weight(p.id, p.weight, early_game);
        if target < w {
            return p.id;
        }
        target -= w;
    }
    PIECES[0].id
}

fn roll_candidate_ids(rng: &mut XorShift32, early_game: bool) -> [u8; TRAY_SIZE] {
    let id0 = roll_piece_id(rng, early_game);
    let id1 = roll_piece_id(rng, early_game);
    let mut id2 = roll_piece_id(rng, early_game);
    while id0 == id1 && id1 == id2 {
        id2 = roll_piece_id(rng, early_game);
    }
    [id0, id1, id2]
}

/// Bounded DFS checking whether all 3 pieces can be placed in at least one order,
/// simulating line clears between placements.
fn can_place_all_three(board: &Board, ids: [u8; TRAY_SIZE]) -> bool {
    const PERMS: [[usize; 3]; 6] = [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ];

    let mut budget = MAX_DFS_SIM_BUDGET;

    for perm in PERMS {
        let p0 = ids[perm[0]];
        let p1 = ids[perm[1]];
        let p2 = ids[perm[2]];

        let (pts0, len0) = sample_placements(board, p0);
        if len0 == 0 {
            continue;
        }

        for &(x0, y0) in &pts0[..len0] {
            if budget == 0 {
                return false;
            }
            budget -= 1;

            let mut b1 = *board;
            if b1
                .place_and_clear(
                    TrayPiece {
                        piece_id: p0,
                        color: 1,
                    },
                    x0,
                    y0,
                )
                .is_none()
            {
                continue;
            }

            let (pts1, len1) = sample_placements(&b1, p1);
            for &(x1, y1) in &pts1[..len1] {
                if budget == 0 {
                    return false;
                }
                budget -= 1;

                let mut b2 = b1;
                if b2
                    .place_and_clear(
                        TrayPiece {
                            piece_id: p1,
                            color: 1,
                        },
                        x1,
                        y1,
                    )
                    .is_none()
                {
                    continue;
                }

                if b2.has_any_valid_placement(p2) {
                    return true;
                }
            }
        }
    }

    false
}

/// Samples up to [`MAX_BRANCH_PLACEMENTS`] diverse valid placements for `piece_id` on `board`,
/// prioritizing line-clearing placements first and otherwise spreading across the board.
fn sample_placements(board: &Board, piece_id: u8) -> ([(i8, i8); MAX_BRANCH_PLACEMENTS], usize) {
    let def = piece_def(piece_id);
    let max_x = BOARD_SIZE - (def.width as usize);
    let max_y = BOARD_SIZE - (def.height as usize);
    let check_clears = board.occupied_count() >= 3;

    let mut best_clear: Option<((i8, i8), u8)> = None;
    let mut first: Option<(i8, i8)> = None;
    let mut second: Option<(i8, i8)> = None;
    let mut mid: Option<(i8, i8)> = None;
    let mut last: Option<(i8, i8)> = None;
    let mut valid_count: usize = 0;

    for y in 0..=max_y {
        for x in 0..=max_x {
            let ix = x as i8;
            let iy = y as i8;
            if !board.can_place(piece_id, ix, iy) {
                continue;
            }

            valid_count += 1;
            if first.is_none() {
                first = Some((ix, iy));
            } else if second.is_none() {
                second = Some((ix, iy));
            } else if valid_count == 5 || (valid_count & 7) == 0 {
                mid = Some((ix, iy));
            }
            last = Some((ix, iy));

            if check_clears {
                let lines = board.predict_clears(piece_id, ix, iy).line_count();
                if lines > 0 {
                    let better = match best_clear {
                        Some((_, prev)) => lines > prev,
                        None => true,
                    };
                    if better {
                        best_clear = Some(((ix, iy), lines));
                    }
                }
            }
        }
    }

    let mut out = [(0i8, 0i8); MAX_BRANCH_PLACEMENTS];
    let mut len = 0usize;

    let mut push_unique = |pt: (i8, i8)| {
        if len >= MAX_BRANCH_PLACEMENTS {
            return;
        }
        if out[..len].contains(&pt) {
            return;
        }
        out[len] = pt;
        len += 1;
    };

    if let Some((pt, _)) = best_clear {
        push_unique(pt);
    }
    if let Some(pt) = first {
        push_unique(pt);
    }
    if let Some(pt) = last {
        push_unique(pt);
    }
    if let Some(pt) = mid {
        push_unique(pt);
    }
    if let Some(pt) = second {
        push_unique(pt);
    }

    (out, len)
}
