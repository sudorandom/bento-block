//! Tilemap and hardware sprite rendering for Bento Block GBA (240x160, 30x20 tiles).
//!
//! Uses per-background tile caches and single-pass row writes so idle frames perform zero
//! VRAM tilemap mutations, keeping CPU load minimal and 18157 Hz audio rock-solid at 60 FPS.

use agb::display::{
    object::Object,
    tile_data::TileData,
    tiled::{RegularBackground, RegularBackgroundSize, TileFormat, TileSetting},
    GraphicsFrame, Priority,
};
use block_core::{piece_def, GameState, SaveData, BOARD_SIZE, TRAY_SIZE};

use crate::assets::{backgrounds, sprites};
use crate::fx::FxState;
use crate::tile_ids::{self, NineSlice};

pub const SCREEN_TILES_W: i32 = 30;
pub const SCREEN_TILES_H: i32 = 20;

const CACHE_LEN: usize = (SCREEN_TILES_W * SCREEN_TILES_H) as usize;
const TILE_BLANK: u16 = 0xFFFE;
const TILE_UNKNOWN: u16 = 0xFFFF;

/// Board top-left tile and pixel coordinates (16x16 tiles = 128x128 px).
pub const BOARD_TILE_X: i32 = 1;
pub const BOARD_TILE_Y: i32 = 2;
pub const BOARD_PX_X: i32 = BOARD_TILE_X * 8;
pub const BOARD_PX_Y: i32 = BOARD_TILE_Y * 8;

/// Sidebar origin (12 tiles wide = 96 px).
const SIDEBAR_X: i32 = 18;
const SIDEBAR_W: i32 = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenMode {
    Title,
    Playing,
    Paused,
    GameOver,
}

/// Thin wrapper around `RegularBackground` that caches the current tile index at each
/// on-screen `(x, y)` cell to skip redundant `VRAM_MANAGER` lookups and dirty screenblock DMAs.
pub struct CachedBg {
    bg: RegularBackground,
    cache: [u16; CACHE_LEN],
}

impl CachedBg {
    fn new(priority: Priority) -> Self {
        Self {
            bg: RegularBackground::new(
                priority,
                RegularBackgroundSize::Background32x32,
                TileFormat::FourBpp,
            ),
            cache: [TILE_BLANK; CACHE_LEN],
        }
    }

    #[inline]
    fn set_scroll_pos(&mut self, pos: (i32, i32)) {
        self.bg.set_scroll_pos(pos);
    }

    #[inline]
    fn show(&self, frame: &mut GraphicsFrame<'_>) {
        self.bg.show(frame);
    }

    fn fill_with(&mut self, data: &TileData) {
        self.bg.fill_with(data);
        self.cache.fill(TILE_UNKNOWN);
    }

    #[inline]
    fn set_tile(&mut self, x: i32, y: i32, tile_index: usize) {
        if !(0..SCREEN_TILES_W).contains(&x) || !(0..SCREEN_TILES_H).contains(&y) {
            return;
        }
        let idx = (y * SCREEN_TILES_W + x) as usize;
        let want = tile_index as u16;
        if self.cache[idx] == want {
            return;
        }
        self.cache[idx] = want;
        self.bg.set_tile(
            (x, y),
            &backgrounds::BG_TILES.tiles,
            backgrounds::BG_TILES.tile_settings[tile_index],
        );
    }

    #[inline]
    fn clear_tile(&mut self, x: i32, y: i32) {
        if !(0..SCREEN_TILES_W).contains(&x) || !(0..SCREEN_TILES_H).contains(&y) {
            return;
        }
        let idx = (y * SCREEN_TILES_W + x) as usize;
        if self.cache[idx] == TILE_BLANK {
            return;
        }
        self.cache[idx] = TILE_BLANK;
        self.bg
            .set_tile((x, y), &backgrounds::BG_TILES.tiles, TileSetting::BLANK);
    }

    #[inline]
    fn write_cell(&mut self, x: i32, y: i32, encoded: u16) {
        if encoded == TILE_BLANK {
            self.clear_tile(x, y);
        } else {
            self.set_tile(x, y, encoded as usize);
        }
    }

    fn clear_all(&mut self) {
        for y in 0..SCREEN_TILES_H {
            for x in 0..SCREEN_TILES_W {
                self.clear_tile(x, y);
            }
        }
    }
}

pub struct Renderer {
    pub bg_back: CachedBg,
    pub bg_board: CachedBg,
    pub bg_ui: CachedBg,
    pub bg_overlay: CachedBg,
}

impl Renderer {
    pub fn new() -> Self {
        Self {
            bg_back: CachedBg::new(Priority::P3),
            bg_board: CachedBg::new(Priority::P2),
            bg_ui: CachedBg::new(Priority::P1),
            bg_overlay: CachedBg::new(Priority::P0),
        }
    }

    pub fn draw_title_static(&mut self) {
        self.bg_back.set_scroll_pos((0, 0));
        self.bg_board.set_scroll_pos((0, 0));
        self.bg_ui.set_scroll_pos((0, 0));
        self.bg_overlay.set_scroll_pos((0, 0));

        self.bg_back.fill_with(&backgrounds::TITLE_BG);
        self.bg_board.clear_all();
        self.bg_ui.clear_all();
        self.bg_overlay.clear_all();
    }

    pub fn draw_title_menu(&mut self, save: &SaveData, selected: usize, tick: u32) {
        let blink_arrow = (tick / 16).is_multiple_of(2);
        let has_resume = save.active_run.is_some();
        let bgm_val = bgm_value_label(save);

        // Plush wooden-rimmed menu plaque at x=5..=24 (20 tiles wide).
        let plaque_x = 5;
        let plaque_w = 20;
        let plaque_y = 10;
        let plaque_h = if has_resume { 8 } else { 7 };

        // Clear any leftover tiles below the plaque (e.g. switching between 8-row and 7-row menu).
        for y in (plaque_y + plaque_h)..SCREEN_TILES_H {
            if y == 18 {
                continue;
            }
            for x in plaque_x..(plaque_x + plaque_w) {
                self.bg_ui.clear_tile(x, y);
            }
        }

        // Draw outer 9-slice border only (interior rows are written in a single pass below).
        draw_frame_border(
            &mut self.bg_ui,
            plaque_x,
            plaque_y,
            plaque_w,
            plaque_h,
            &tile_ids::MODAL_FRAME,
        );

        if has_resume {
            let saved_score = save.active_run.as_ref().map(|r| r.score).unwrap_or(0);
            draw_pill_row_score(
                &mut self.bg_ui,
                plaque_x,
                plaque_w,
                11,
                "Continue",
                saved_score,
                selected == 0,
                blink_arrow,
            );
            draw_pill_row(
                &mut self.bg_ui,
                plaque_x,
                plaque_w,
                12,
                "New Game",
                None,
                selected == 1,
                blink_arrow,
            );
            draw_pill_row(
                &mut self.bg_ui,
                plaque_x,
                plaque_w,
                13,
                "BGM",
                Some(bgm_val),
                selected == 2,
                blink_arrow,
            );
            draw_pill_row(
                &mut self.bg_ui,
                plaque_x,
                plaque_w,
                14,
                "Controls",
                None,
                selected == 3,
                blink_arrow,
            );
            draw_divider(&mut self.bg_ui, plaque_x, plaque_w, 15);
            draw_modal_stat_row(
                &mut self.bg_ui,
                plaque_x,
                plaque_w,
                16,
                Some(tile_ids::ICON_CROWN_CARD),
                "Best",
                save.high_score,
                false,
            );
        } else {
            draw_pill_row(
                &mut self.bg_ui,
                plaque_x,
                plaque_w,
                11,
                "Play Game",
                None,
                selected == 0,
                blink_arrow,
            );
            draw_pill_row(
                &mut self.bg_ui,
                plaque_x,
                plaque_w,
                12,
                "BGM",
                Some(bgm_val),
                selected == 1,
                blink_arrow,
            );
            draw_pill_row(
                &mut self.bg_ui,
                plaque_x,
                plaque_w,
                13,
                "Controls",
                None,
                selected == 2,
                blink_arrow,
            );
            draw_divider(&mut self.bg_ui, plaque_x, plaque_w, 14);
            draw_modal_stat_row(
                &mut self.bg_ui,
                plaque_x,
                plaque_w,
                15,
                Some(tile_ids::ICON_CROWN_CARD),
                "Best",
                save.high_score,
                false,
            );
        }

        // Crisp shadowed light prompt floating over the mint hills at y = 18 (gentle 75% duty blink).
        const PROMPT: &str = "Press A or Start";
        let show_prompt = (tick / 18) % 4 != 3;
        for (i, &b) in PROMPT.as_bytes().iter().enumerate() {
            let x = 7 + i as i32;
            if show_prompt {
                self.bg_ui.set_tile(x, 18, tile_ids::font_light(b));
            } else {
                self.bg_ui.clear_tile(x, 18);
            }
        }
    }

    pub fn draw_play_static(&mut self) {
        self.bg_back.set_scroll_pos((0, 0));
        self.bg_board.set_scroll_pos((0, 0));
        self.bg_ui.set_scroll_pos((0, 0));
        self.bg_overlay.set_scroll_pos((0, 0));

        self.bg_board.clear_all();
        self.bg_ui.clear_all();
        self.bg_overlay.clear_all();

        // Cozy polka-dot wallpaper across entire 30x20 screen.
        for ty in (0..SCREEN_TILES_H).step_by(2) {
            for tx in (0..SCREEN_TILES_W).step_by(2) {
                draw_2x2(&mut self.bg_back, tx, ty, &tile_ids::WALLPAPER_2X2_TILES);
            }
        }

        // Wooden 9-slice board frame: x=0..=17, y=1..=18 (18x18 tiles).
        draw_nine_slice(&mut self.bg_back, 0, 1, 18, 18, &tile_ids::WOOD_FRAME);

        // Score & Best card: x=18..=29, y=0..=4 (12x5 tiles).
        draw_nine_slice(
            &mut self.bg_back,
            SIDEBAR_X,
            0,
            SIDEBAR_W,
            5,
            &tile_ids::CREAM_CARD,
        );

        // Static HUD labels.
        draw_text(&mut self.bg_ui, 1, 0, "Bento Block", false);
        draw_text(&mut self.bg_ui, SIDEBAR_X + 1, 1, "Score", false);
        self.bg_ui.set_tile(SIDEBAR_X + 1, 3, tile_ids::ICON_CROWN);
    }

    pub fn draw_play_dynamic(
        &mut self,
        game: &GameState,
        save: &SaveData,
        fx: &FxState,
        track_toast_timer: u8,
    ) {
        let (sx, sy) = fx.shake_offset();
        self.bg_board.set_scroll_pos((sx, sy));
        self.bg_back.set_scroll_pos((sx / 2, sy / 2));

        // 1. Render 8x8 board cells with pre-clear golden glow and clear animations.
        let preview = if !fx.clear_anim.is_active() && !game.game_over {
            game.preview_clears()
        } else {
            block_core::ClearMask::default()
        };
        // Warm ~67% golden duty cycle (16 frames lit, 8 frames pastel) so line-clear previews pop immediately.
        let glow_pulse = (fx.tick / 8) % 3 != 2;

        for gy in 0..BOARD_SIZE {
            for gx in 0..BOARD_SIZE {
                let tx = BOARD_TILE_X + (gx as i32) * 2;
                let ty = BOARD_TILE_Y + (gy as i32) * 2;
                let cell = game.board.get(gx, gy);

                let tiles =
                    if fx.clear_anim.is_active() && fx.clear_anim.mask.is_cell_clearing(gx, gy) {
                        &tile_ids::CLEAR_ANIM_TILES[fx.clear_anim.stage()]
                    } else if !preview.is_empty() && preview.is_cell_clearing(gx, gy) {
                        if cell == 0 {
                            if glow_pulse {
                                &tile_ids::GLOW_EMPTY_TILES
                            } else if (gx + gy) % 2 == 0 {
                                &tile_ids::EMPTY_CELL_A_TILES
                            } else {
                                &tile_ids::EMPTY_CELL_B_TILES
                            }
                        } else if glow_pulse {
                            &tile_ids::GLOW_FILLED_TILES
                        } else {
                            &tile_ids::block_2x2_tiles(cell)
                        }
                    } else if cell != 0 {
                        &tile_ids::block_2x2_tiles(cell)
                    } else if (gx + gy) % 2 == 0 {
                        &tile_ids::EMPTY_CELL_A_TILES
                    } else {
                        &tile_ids::EMPTY_CELL_B_TILES
                    };

                draw_2x2(&mut self.bg_board, tx, ty, tiles);
            }
        }

        // 2. Top header (BENTO BLOCK / FILL A LINE! / live track toast) + combo badge & speaker icon.
        //    Written in one pass via a 15-tile row buffer so unchanged headers perform 0 writes.
        let mut header = [TILE_BLANK; 15];
        if track_toast_timer > 0 {
            put_text_dark(&mut header, 0, bgm_toast_label(save));
        } else if game.lines_cleared == 0 && !game.game_over {
            put_text_dark(&mut header, 0, "Fill a line!");
        } else {
            put_text_dark(&mut header, 0, "Bento Block");
            if game.combo >= 2 {
                let c = game.combo.min(99);
                header[11] = tile_ids::font_dark(b'x') as u16;
                if c >= 10 {
                    header[12] = tile_ids::font_dark(b'0' + (c / 10) as u8) as u16;
                    header[13] = tile_ids::font_dark(b'0' + (c % 10) as u8) as u16;
                } else {
                    header[12] = tile_ids::font_dark(b'0' + c as u8) as u16;
                }
                header[14] = tile_ids::ICON_SPARKLE as u16;
            }
        }
        for (i, &cell) in header.iter().enumerate() {
            self.bg_ui.write_cell(1 + i as i32, 0, cell);
        }
        self.bg_ui.set_tile(
            16,
            0,
            if save.bgm_muted {
                tile_ids::ICON_SPEAKER_OFF
            } else {
                tile_ids::ICON_SPEAKER_ON
            },
        );

        // 3. Score, Best, and Streak Pips on Score Card (single-pass writes).
        for i in 0..3u8 {
            let tile = if i < game.streak_grace && game.combo >= 1 {
                tile_ids::ICON_STREAK_ON
            } else {
                tile_ids::ICON_STREAK_OFF
            };
            self.bg_ui.set_tile(SIDEBAR_X + 8 + i as i32, 1, tile);
        }
        draw_u32_right_padded(
            &mut self.bg_ui,
            SIDEBAR_X + 1,
            SIDEBAR_X + 10,
            2,
            fx.displayed_score,
        );
        draw_u32_right_padded(
            &mut self.bg_ui,
            SIDEBAR_X + 2,
            SIDEBAR_X + 10,
            3,
            game.high_score.max(fx.displayed_score),
        );

        // 4. Three 5-tile-tall Tray Slots (y = 5..=9, 10..=14, 15..=19).
        let arrow_on = (fx.tick / 18).is_multiple_of(2);
        for slot in 0..TRAY_SIZE {
            let y0 = 5 + (slot as i32) * 5;
            let is_selected = slot == game.selected && game.tray[slot].is_some();

            let slice = if is_selected {
                &tile_ids::ACTIVE_TRAY_FRAME
            } else {
                &tile_ids::CREAM_CARD
            };
            draw_nine_slice(&mut self.bg_back, SIDEBAR_X, y0, SIDEBAR_W, 5, slice);

            // Compute all 12x5 mini-block tiles in a single pass so CachedBg skips unchanged cells.
            let mut slot_buf = [TILE_BLANK; (SIDEBAR_W as usize) * 5];
            if let Some(tp) = game.tray[slot] {
                if is_selected && arrow_on {
                    slot_buf[2 * (SIDEBAR_W as usize) + 1] = tile_ids::ICON_CURSOR_ARROW as u16;
                }
                let def = piece_def(tp.piece_id);
                let px = 2 + ((9 - def.width as i32) / 2);
                let py = (5 - def.height as i32) / 2;
                let mini_tile = tile_ids::mini_block(tp.color) as u16;
                for &(cx, cy) in def.cells {
                    let sx_i = (px + cx as i32) as usize;
                    let sy_i = (py + cy as i32) as usize;
                    if sx_i < SIDEBAR_W as usize && sy_i < 5 {
                        slot_buf[sy_i * (SIDEBAR_W as usize) + sx_i] = mini_tile;
                    }
                }
            } else {
                // Soft empty recess dots for placed slots.
                slot_buf[2 * (SIDEBAR_W as usize) + 5] = tile_ids::MINI_TRAY_EMPTY_DOT as u16;
                slot_buf[2 * (SIDEBAR_W as usize) + 6] = tile_ids::MINI_TRAY_EMPTY_DOT as u16;
            }

            for dy in 0..5 {
                for dx in 0..SIDEBAR_W {
                    let v = slot_buf[(dy as usize) * (SIDEBAR_W as usize) + (dx as usize)];
                    self.bg_ui.write_cell(SIDEBAR_X + dx, y0 + dy, v);
                }
            }
        }
    }

    pub fn draw_pause_overlay(&mut self, save: &SaveData, selected: usize, tick: u32) {
        // Plush wooden-caramel modal with header ribbon: x=5..=24 (w=20), y=2..=16 (h=15).
        let mx = 5;
        let mw = 20;
        let my = 2;
        let mh = 15;
        draw_scrim_outside(&mut self.bg_overlay, mx, my, mw, mh);
        draw_ribbon_modal_frame(&mut self.bg_overlay, mx, my, mw, mh, "Paused", false);

        let blink = (tick / 16).is_multiple_of(2);
        let bgm_val = bgm_value_label(save);
        let sfx_val = if save.sfx_muted { "<Off>" } else { "<On>" };

        draw_modal_blank_row(&mut self.bg_overlay, mx, mw, my + 2);
        draw_pill_row(
            &mut self.bg_overlay,
            mx,
            mw,
            my + 3,
            "Resume",
            None,
            selected == 0,
            blink,
        );
        draw_pill_row(
            &mut self.bg_overlay,
            mx,
            mw,
            my + 4,
            "Controls",
            None,
            selected == 1,
            blink,
        );
        draw_divider(&mut self.bg_overlay, mx, mw, my + 5);
        draw_pill_row(
            &mut self.bg_overlay,
            mx,
            mw,
            my + 6,
            "BGM",
            Some(bgm_val),
            selected == 2,
            blink,
        );
        draw_pill_row(
            &mut self.bg_overlay,
            mx,
            mw,
            my + 7,
            "SFX",
            Some(sfx_val),
            selected == 3,
            blink,
        );
        draw_divider(&mut self.bg_overlay, mx, mw, my + 8);
        draw_pill_row(
            &mut self.bg_overlay,
            mx,
            mw,
            my + 9,
            "Restart",
            None,
            selected == 4,
            blink,
        );
        draw_pill_row(
            &mut self.bg_overlay,
            mx,
            mw,
            my + 10,
            "Title Screen",
            None,
            selected == 5,
            blink,
        );
        draw_divider(&mut self.bg_overlay, mx, mw, my + 11);
        draw_modal_pair_row(&mut self.bg_overlay, mx, mw, my + 12, "A: Ok", "B: Back");
        draw_modal_blank_row(&mut self.bg_overlay, mx, mw, my + 13);
    }

    pub fn draw_controls_overlay(&mut self, tick: u32) {
        // Plush wooden-caramel controls modal: x=4..=25 (w=22), y=2..=16 (h=15).
        let mx = 4;
        let mw = 22;
        let my = 2;
        let mh = 15;
        draw_scrim_outside(&mut self.bg_overlay, mx, my, mw, mh);
        draw_ribbon_modal_frame(&mut self.bg_overlay, mx, my, mw, mh, "Controls", false);

        draw_modal_blank_row(&mut self.bg_overlay, mx, mw, my + 2);
        let bindings: [(&str, &str); 5] = [
            ("D-Pad", "Move"),
            ("A", "Drop Piece"),
            ("L/R/B", "Swap Piece"),
            ("Select", "Next BGM"),
            ("Start", "Pause"),
        ];
        for (i, (key, action)) in bindings.iter().enumerate() {
            draw_modal_pair_row(&mut self.bg_overlay, mx, mw, my + 3 + i as i32, key, action);
        }

        draw_divider(&mut self.bg_overlay, mx, mw, my + 8);
        draw_modal_centered_row(&mut self.bg_overlay, mx, mw, my + 9, "Fill rows or cols!");
        draw_modal_centered_row(&mut self.bg_overlay, mx, mw, my + 10, "1 or all 7 = bonus");
        draw_divider(&mut self.bg_overlay, mx, mw, my + 11);

        let blink = (tick / 16).is_multiple_of(2);
        draw_pill_row(
            &mut self.bg_overlay,
            mx,
            mw,
            my + 12,
            "Back",
            None,
            true,
            blink,
        );
        draw_modal_blank_row(&mut self.bg_overlay, mx, mw, my + 13);
    }

    pub fn draw_gameover_overlay(
        &mut self,
        game: &GameState,
        is_new_best: bool,
        selected: usize,
        tick: u32,
    ) {
        // Plush wooden-caramel modal with header ribbon: x=4..=25 (w=22), y=2..=17 (h=16).
        let mx = 4;
        let mw = 22;
        let my = 2;
        let mh = 16;
        draw_scrim_outside(&mut self.bg_overlay, mx, my, mw, mh);

        let title = if is_new_best {
            "New Record!"
        } else {
            "Game Over"
        };
        draw_ribbon_modal_frame(&mut self.bg_overlay, mx, my, mw, mh, title, is_new_best);

        draw_modal_blank_row(&mut self.bg_overlay, mx, mw, my + 2);
        draw_modal_stat_row(
            &mut self.bg_overlay,
            mx,
            mw,
            my + 3,
            None,
            "Score",
            game.score,
            false,
        );
        draw_modal_stat_row(
            &mut self.bg_overlay,
            mx,
            mw,
            my + 4,
            Some(tile_ids::ICON_CROWN_CARD),
            "Best",
            game.high_score,
            false,
        );
        draw_modal_stat_row(
            &mut self.bg_overlay,
            mx,
            mw,
            my + 5,
            None,
            "Lines",
            game.lines_cleared,
            false,
        );
        draw_modal_stat_row(
            &mut self.bg_overlay,
            mx,
            mw,
            my + 6,
            None,
            "Max Combo",
            game.max_combo as u32,
            true,
        );
        draw_modal_blank_row(&mut self.bg_overlay, mx, mw, my + 7);
        draw_divider(&mut self.bg_overlay, mx, mw, my + 8);
        draw_modal_blank_row(&mut self.bg_overlay, mx, mw, my + 9);

        let blink = (tick / 16).is_multiple_of(2);
        draw_pill_row(
            &mut self.bg_overlay,
            mx,
            mw,
            my + 10,
            "Play Again",
            None,
            selected == 0,
            blink,
        );
        draw_modal_blank_row(&mut self.bg_overlay, mx, mw, my + 11);
        draw_pill_row(
            &mut self.bg_overlay,
            mx,
            mw,
            my + 12,
            "Title Screen",
            None,
            selected == 1,
            blink,
        );
        draw_modal_blank_row(&mut self.bg_overlay, mx, mw, my + 13);
        draw_modal_blank_row(&mut self.bg_overlay, mx, mw, my + 14);
    }

    pub fn show(
        &self,
        frame: &mut GraphicsFrame<'_>,
        mode: ScreenMode,
        show_overlay: bool,
        game: &GameState,
        fx: &FxState,
    ) {
        self.bg_back.show(frame);
        if mode != ScreenMode::Title {
            self.bg_board.show(frame);
        }
        self.bg_ui.show(frame);
        if show_overlay || mode == ScreenMode::Paused || mode == ScreenMode::GameOver {
            self.bg_overlay.show(frame);
        }

        // Hardware OAM Sprites:
        // Objects submitted earlier appear ABOVE later objects at equal priority.
        if mode == ScreenMode::Title {
            for p in fx.particles.iter() {
                if !p.active {
                    continue;
                }
                let mut obj = Object::new(sprites::SPR_FX.sprite(p.sprite_frame()));
                obj.set_pos((p.x >> 8, p.y >> 8)).set_priority(Priority::P2);
                obj.show(frame);
            }
            return;
        }

        // 1. Popup celebratory badge (topmost gameplay sprite).
        if fx.badge.active && mode == ScreenMode::Playing {
            let mut obj = Object::new(sprites::SPR_BADGES.sprite(fx.badge.frame_idx));
            obj.set_pos((fx.badge.x, fx.badge.y_fp >> 8))
                .set_priority(Priority::P1);
            obj.show(frame);
        }

        // 2. Sparkle & confetti particles.
        for p in fx.particles.iter() {
            if !p.active {
                continue;
            }
            let mut obj = Object::new(sprites::SPR_FX.sprite(p.sprite_frame()));
            obj.set_pos((p.x >> 8, p.y >> 8)).set_priority(Priority::P1);
            obj.show(frame);
        }

        // 3. Direct Ghost Cursor floating right over the 8x8 board!
        if mode == ScreenMode::Playing && !game.game_over {
            if let Some(tp) = game.active_piece() {
                let def = piece_def(tp.piece_id);
                let valid = game.can_place_active();
                let bob_y = if (fx.tick / 20).is_multiple_of(2) {
                    0
                } else {
                    -1
                };
                let wobble_x = fx.wobble_offset_x();
                let (sx, sy) = fx.shake_offset();

                let ghost_frame = if valid {
                    tile_ids::spr_ghost_color_frame(tp.color)
                } else {
                    tile_ids::SPR_GHOST_INVALID_FRAME
                };
                let ghost_sprite = sprites::SPR_GHOST.sprite(ghost_frame);
                let cursor_sprite = sprites::SPR_GHOST.sprite(tile_ids::SPR_GHOST_CURSOR_FRAME);

                // Draw animated golden cursor corners on the piece's anchor cell.
                if let Some(&(first_x, first_y)) = def.cells.first() {
                    let ax =
                        BOARD_PX_X + (game.cursor_x as i32 + first_x as i32) * 16 + wobble_x - sx;
                    let ay = BOARD_PX_Y + (game.cursor_y as i32 + first_y as i32) * 16 + bob_y - sy;
                    let mut bracket = Object::new(cursor_sprite);
                    bracket.set_pos((ax, ay)).set_priority(Priority::P1);
                    bracket.show(frame);
                }

                // Draw every cell of the active ghost piece.
                for &(cx, cy) in def.cells {
                    let px = BOARD_PX_X + (game.cursor_x as i32 + cx as i32) * 16 + wobble_x - sx;
                    let py = BOARD_PX_Y + (game.cursor_y as i32 + cy as i32) * 16 + bob_y - sy;
                    let mut obj = Object::new(ghost_sprite);
                    obj.set_pos((px, py)).set_priority(Priority::P1);
                    obj.show(frame);
                }
            }
        }
    }
}

// =============================================================================
// Low-level Single-Pass Tile Helpers
// =============================================================================

fn draw_2x2(bg: &mut CachedBg, x: i32, y: i32, tiles: &[usize; 4]) {
    bg.set_tile(x, y, tiles[0]);
    bg.set_tile(x + 1, y, tiles[1]);
    bg.set_tile(x, y + 1, tiles[2]);
    bg.set_tile(x + 1, y + 1, tiles[3]);
}

fn draw_nine_slice(bg: &mut CachedBg, x: i32, y: i32, w: i32, h: i32, slice: &NineSlice) {
    for dy in 0..h {
        for dx in 0..w {
            let tile = match (dx == 0, dx == w - 1, dy == 0, dy == h - 1) {
                (true, _, true, _) => slice.tl,
                (_, true, true, _) => slice.tr,
                (true, _, _, true) => slice.bl,
                (_, true, _, true) => slice.br,
                (_, _, true, _) => slice.t,
                (_, _, _, true) => slice.b,
                (true, _, _, _) => slice.l,
                (_, true, _, _) => slice.r,
                _ => slice.c,
            };
            bg.set_tile(x + dx, y + dy, tile);
        }
    }
}

/// Draws only the outer 1-tile border of a 9-slice frame so interior rows are written once.
fn draw_frame_border(bg: &mut CachedBg, x: i32, y: i32, w: i32, h: i32, slice: &NineSlice) {
    bg.set_tile(x, y, slice.tl);
    for dx in 1..(w - 1) {
        bg.set_tile(x + dx, y, slice.t);
    }
    bg.set_tile(x + w - 1, y, slice.tr);

    for dy in 1..(h - 1) {
        bg.set_tile(x, y + dy, slice.l);
        bg.set_tile(x + w - 1, y + dy, slice.r);
    }

    bg.set_tile(x, y + h - 1, slice.bl);
    for dx in 1..(w - 1) {
        bg.set_tile(x + dx, y + h - 1, slice.b);
    }
    bg.set_tile(x + w - 1, y + h - 1, slice.br);
}

/// Draws the modal scrim only outside `(mx..mx+mw, my..my+mh)` so modal tiles are never ping-ponged.
fn draw_scrim_outside(bg: &mut CachedBg, mx: i32, my: i32, mw: i32, mh: i32) {
    for y in 0..SCREEN_TILES_H {
        let in_y = y >= my && y < my + mh;
        for x in 0..SCREEN_TILES_W {
            if in_y && x >= mx && x < mx + mw {
                continue;
            }
            bg.set_tile(x, y, tile_ids::MODAL_SCRIM);
        }
    }
}

fn draw_text(bg: &mut CachedBg, x: i32, y: i32, text: &str, light: bool) {
    for (i, &b) in text.as_bytes().iter().enumerate() {
        let tile = if light {
            tile_ids::font_light(b)
        } else {
            tile_ids::font_dark(b)
        };
        bg.set_tile(x + i as i32, y, tile);
    }
}

fn put_text_dark(buf: &mut [u16], start: usize, text: &str) {
    for (i, &b) in text.as_bytes().iter().enumerate() {
        if start + i < buf.len() {
            buf[start + i] = tile_ids::font_dark(b) as u16;
        }
    }
}

/// Draws the ribbon cap, title bar, left/right borders, and bottom border of a ribbon modal
/// without touching interior rows `y+2..y+h-1` (which each row helper writes in a single pass).
fn draw_ribbon_modal_frame(
    bg: &mut CachedBg,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    title: &str,
    use_crowns: bool,
) {
    // Row 0 (y): Caramel ribbon rounded top cap.
    bg.set_tile(x, y, tile_ids::RIBBON_TOP_L);
    for dx in 1..(w - 1) {
        bg.set_tile(x + dx, y, tile_ids::RIBBON_TOP_C);
    }
    bg.set_tile(x + w - 1, y, tile_ids::RIBBON_TOP_R);

    // Row 1 (y + 1): Caramel ribbon title bar written in a single pass.
    bg.set_tile(x, y + 1, tile_ids::RIBBON_L);
    let inner_w = (w - 2) as usize;
    let mut row = [tile_ids::font_ribbon(b' ') as u16; 28];
    let accent = if use_crowns {
        tile_ids::RIBBON_CROWN
    } else {
        tile_ids::RIBBON_SPARKLE
    } as u16;
    if inner_w >= 2 {
        row[1] = accent;
        row[inner_w - 2] = accent;
    }
    let title_off = (inner_w.saturating_sub(title.len())) / 2;
    for (i, &b) in title.as_bytes().iter().enumerate() {
        if title_off + i < inner_w {
            row[title_off + i] = tile_ids::font_ribbon(b) as u16;
        }
    }
    for (i, &t) in row.iter().enumerate().take(inner_w) {
        bg.set_tile(x + 1 + i as i32, y + 1, t as usize);
    }
    bg.set_tile(x + w - 1, y + 1, tile_ids::RIBBON_R);

    // Left/right wooden modal borders for interior rows.
    for dy in 2..(h - 1) {
        bg.set_tile(x, y + dy, tile_ids::MODAL_FRAME.l);
        bg.set_tile(x + w - 1, y + dy, tile_ids::MODAL_FRAME.r);
    }

    // Bottom row (y + h - 1): Rounded bottom border.
    bg.set_tile(x, y + h - 1, tile_ids::MODAL_FRAME.bl);
    for dx in 1..(w - 1) {
        bg.set_tile(x + dx, y + h - 1, tile_ids::MODAL_FRAME.b);
    }
    bg.set_tile(x + w - 1, y + h - 1, tile_ids::MODAL_FRAME.br);
}

fn draw_modal_blank_row(bg: &mut CachedBg, mx: i32, mw: i32, y: i32) {
    for x in (mx + 1)..(mx + mw - 1) {
        bg.set_tile(x, y, tile_ids::MODAL_FRAME.c);
    }
}

fn draw_modal_pair_row(bg: &mut CachedBg, mx: i32, mw: i32, y: i32, left: &str, right: &str) {
    let inner_w = (mw - 2) as usize;
    let mut row = [tile_ids::MODAL_FRAME.c as u16; 28];
    for (i, &b) in left.as_bytes().iter().enumerate() {
        if 1 + i < inner_w {
            row[1 + i] = tile_ids::font_card(b) as u16;
        }
    }
    let right_start = inner_w.saturating_sub(1 + right.len());
    for (i, &b) in right.as_bytes().iter().enumerate() {
        if right_start + i < inner_w {
            row[right_start + i] = tile_ids::font_card(b) as u16;
        }
    }
    for (i, &t) in row.iter().enumerate().take(inner_w) {
        bg.set_tile(mx + 1 + i as i32, y, t as usize);
    }
}

fn draw_modal_centered_row(bg: &mut CachedBg, mx: i32, mw: i32, y: i32, text: &str) {
    let inner_w = (mw - 2) as usize;
    let mut row = [tile_ids::MODAL_FRAME.c as u16; 28];
    let start = inner_w.saturating_sub(text.len()) / 2;
    for (i, &b) in text.as_bytes().iter().enumerate() {
        if start + i < inner_w {
            row[start + i] = tile_ids::font_card(b) as u16;
        }
    }
    for (i, &t) in row.iter().enumerate().take(inner_w) {
        bg.set_tile(mx + 1 + i as i32, y, t as usize);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_modal_stat_row(
    bg: &mut CachedBg,
    mx: i32,
    mw: i32,
    y: i32,
    icon: Option<usize>,
    label: &str,
    val: u32,
    prefix_x: bool,
) {
    let inner_w = (mw - 2) as usize;
    let mut row = [tile_ids::MODAL_FRAME.c as u16; 28];

    let label_off = if let Some(icon_tile) = icon {
        if 1 < inner_w {
            row[1] = icon_tile as u16;
        }
        3
    } else {
        2
    };
    for (i, &b) in label.as_bytes().iter().enumerate() {
        if label_off + i < inner_w {
            row[label_off + i] = tile_ids::font_card(b) as u16;
        }
    }

    let (digits, len) = format_u32_digits(val);
    let right_idx = inner_w.saturating_sub(2);
    for (i, &ch) in digits.iter().enumerate().take(len) {
        if right_idx >= i {
            row[right_idx - i] = tile_ids::font_card(ch) as u16;
        }
    }
    if prefix_x && right_idx >= len {
        row[right_idx - len] = tile_ids::font_card(b'x') as u16;
    }

    for (i, &t) in row.iter().enumerate().take(inner_w) {
        bg.set_tile(mx + 1 + i as i32, y, t as usize);
    }
}

fn draw_divider(bg: &mut CachedBg, plaque_x: i32, plaque_w: i32, y: i32) {
    bg.set_tile(plaque_x, y, tile_ids::DIV_L);
    for dx in 1..(plaque_w - 1) {
        bg.set_tile(plaque_x + dx, y, tile_ids::DIV_C);
    }
    bg.set_tile(plaque_x + plaque_w - 1, y, tile_ids::DIV_R);
}

#[allow(clippy::too_many_arguments)]
fn draw_pill_row(
    bg: &mut CachedBg,
    plaque_x: i32,
    plaque_w: i32,
    y: i32,
    label: &str,
    right_val: Option<&str>,
    selected: bool,
    blink_arrow: bool,
) {
    let inner_w = (plaque_w - 2) as usize;
    let mut row = [0u16; 28];

    if selected {
        row[0] = tile_ids::PILL_L as u16;
        for slot in row.iter_mut().take(inner_w - 1).skip(1) {
            *slot = tile_ids::font_pill(b' ') as u16;
        }
        row[inner_w - 1] = tile_ids::PILL_R as u16;

        if blink_arrow && 1 < inner_w {
            row[1] = tile_ids::PILL_ARROW as u16;
        }
        for (i, &b) in label.as_bytes().iter().enumerate() {
            if 3 + i < inner_w {
                row[3 + i] = tile_ids::font_pill(b) as u16;
            }
        }
        if let Some(val) = right_val {
            let start = inner_w.saturating_sub(1 + val.len());
            for (i, &b) in val.as_bytes().iter().enumerate() {
                if start + i < inner_w {
                    row[start + i] = tile_ids::font_pill(b) as u16;
                }
            }
        }
    } else {
        for slot in row.iter_mut().take(inner_w) {
            *slot = tile_ids::SOLID_CREAM_CARD as u16;
        }
        for (i, &b) in label.as_bytes().iter().enumerate() {
            if 3 + i < inner_w {
                row[3 + i] = tile_ids::font_card(b) as u16;
            }
        }
        if let Some(val) = right_val {
            let start = inner_w.saturating_sub(1 + val.len());
            for (i, &b) in val.as_bytes().iter().enumerate() {
                if start + i < inner_w {
                    row[start + i] = tile_ids::font_card(b) as u16;
                }
            }
        }
    }

    for (i, &t) in row.iter().enumerate().take(inner_w) {
        bg.set_tile(plaque_x + 1 + i as i32, y, t as usize);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_pill_row_score(
    bg: &mut CachedBg,
    plaque_x: i32,
    plaque_w: i32,
    y: i32,
    label: &str,
    score: u32,
    selected: bool,
    blink_arrow: bool,
) {
    let inner_w = (plaque_w - 2) as usize;
    let mut row = [0u16; 28];

    if selected {
        row[0] = tile_ids::PILL_L as u16;
        for slot in row.iter_mut().take(inner_w - 1).skip(1) {
            *slot = tile_ids::font_pill(b' ') as u16;
        }
        row[inner_w - 1] = tile_ids::PILL_R as u16;

        if blink_arrow && 1 < inner_w {
            row[1] = tile_ids::PILL_ARROW as u16;
        }
        for (i, &b) in label.as_bytes().iter().enumerate() {
            if 3 + i < inner_w {
                row[3 + i] = tile_ids::font_pill(b) as u16;
            }
        }
    } else {
        for slot in row.iter_mut().take(inner_w) {
            *slot = tile_ids::SOLID_CREAM_CARD as u16;
        }
        for (i, &b) in label.as_bytes().iter().enumerate() {
            if 3 + i < inner_w {
                row[3 + i] = tile_ids::font_card(b) as u16;
            }
        }
    }

    let (digits, len) = format_u32_digits(score);
    let right_idx = inner_w.saturating_sub(2);
    for (i, &ch) in digits.iter().enumerate().take(len) {
        if right_idx >= i {
            row[right_idx - i] = if selected {
                tile_ids::font_pill(ch) as u16
            } else {
                tile_ids::font_card(ch) as u16
            };
        }
    }

    for (i, &t) in row.iter().enumerate().take(inner_w) {
        bg.set_tile(plaque_x + 1 + i as i32, y, t as usize);
    }
}

fn format_u32_digits(mut val: u32) -> ([u8; 10], usize) {
    let mut buf = [b'0'; 10];
    let mut len = 0usize;
    if val == 0 {
        len = 1;
    } else {
        while val > 0 && len < buf.len() {
            buf[len] = b'0' + (val % 10) as u8;
            val /= 10;
            len += 1;
        }
    }
    (buf, len)
}

fn bgm_value_label(save: &SaveData) -> &'static str {
    if save.bgm_muted {
        return "<Off>";
    }
    match save.bgm_track % block_core::BGM_TRACK_COUNT {
        0 => "<Sunbeam>",
        1 => "<Matcha>",
        2 => "<Moonlit>",
        _ => "<Pebble>",
    }
}

fn bgm_toast_label(save: &SaveData) -> &'static str {
    if save.bgm_muted {
        return "BGM: Off       ";
    }
    match save.bgm_track % block_core::BGM_TRACK_COUNT {
        0 => "BGM: Sunbeam   ",
        1 => "BGM: Matcha    ",
        2 => "BGM: Moonlit   ",
        _ => "BGM: Pebble    ",
    }
}

fn draw_u32_right_padded(bg: &mut CachedBg, left_x: i32, right_x: i32, y: i32, val: u32) {
    let (buf, len) = format_u32_digits(val);
    let first_digit_x = right_x - (len as i32) + 1;
    for x in left_x..first_digit_x {
        bg.clear_tile(x, y);
    }
    for (i, &ch) in buf.iter().enumerate().take(len) {
        let x = right_x - i as i32;
        if x >= left_x {
            bg.set_tile(x, y, tile_ids::font_dark(ch));
        }
    }
}
