use crate::game::GameState;
use crate::pieces::TrayPiece;
use crate::{BOARD_SIZE, SAVE_VERSION, TRAY_SIZE};

/// Snapshot of an in-progress run serialized via OmniBuf (`proto/bento/v1/save.proto`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedRun {
    pub board_grid: [[u8; BOARD_SIZE]; BOARD_SIZE],
    pub tray: [Option<TrayPiece>; TRAY_SIZE],
    pub selected: u8,
    pub cursor_x: i8,
    pub cursor_y: i8,
    pub score: u32,
    pub combo: u16,
    pub streak_grace: u8,
    pub lines_cleared: u32,
    pub max_combo: u16,
    pub pieces_placed: u32,
    pub rng_state: u32,
}

/// Top-level persistent save data stored as an OmniBuf packet inside GBA SRAM.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveData {
    pub version: u8,
    pub high_score: u32,
    pub total_games: u32,
    pub total_lines: u32,
    pub best_combo: u16,
    pub bgm_track: u8,
    pub bgm_muted: bool,
    pub sfx_muted: bool,
    pub active_run: Option<SavedRun>,
}

impl Default for SaveData {
    fn default() -> Self {
        Self {
            version: SAVE_VERSION,
            high_score: 0,
            total_games: 0,
            total_lines: 0,
            best_combo: 0,
            bgm_track: 0,
            bgm_muted: false,
            sfx_muted: false,
            active_run: None,
        }
    }
}

impl SaveData {
    /// Records lifetime statistics after a game ends and clears any active saved run.
    pub fn record_game_over(&mut self, game: &GameState) {
        self.high_score = self.high_score.max(game.high_score).max(game.score);
        self.total_games = self.total_games.saturating_add(1);
        self.total_lines = self.total_lines.saturating_add(game.lines_cleared);
        self.best_combo = self.best_combo.max(game.max_combo);
        self.active_run = None;
    }

    /// Snapshots an active run (or clears `active_run` if `game.game_over` is already true).
    pub fn snapshot_run(&mut self, game: &GameState) {
        self.high_score = self.high_score.max(game.high_score).max(game.score);
        self.best_combo = self.best_combo.max(game.max_combo);
        if game.game_over {
            self.active_run = None;
        } else {
            self.active_run = Some(game.to_saved_run());
        }
    }
}
