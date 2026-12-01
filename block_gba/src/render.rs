//! Tilemap and hardware sprite rendering for Tile Bloom GBA (240x160, 30x20 tiles).

use agb::display::{
    object::Object,
    tiled::{RegularBackground, RegularBackgroundSize, TileFormat, TileSetting},
    GraphicsFrame, Priority,
};
use block_core::{piece_def, GameState, SaveData, BOARD_SIZE, TRAY_SIZE};

use crate::assets::{backgrounds, sprites};
use crate::fx::FxState;
use crate::tile_ids::{self, NineSlice};

pub const SCREEN_TILES_W: i32 = 30;
pub const SCREEN_TILES_H: i32 = 20;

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

pub struct Renderer {
    pub bg_back: RegularBackground,
    pub bg_board: RegularBackground,
    pub bg_ui: RegularBackground,
    pub bg_overlay: RegularBackground,
}

impl Renderer {
    pub fn new() -> Self {
        Self {
            bg_back: RegularBackground::new(
                Priority::P3,
                RegularBackgroundSize::Background32x32,
                TileFormat::FourBpp,
            ),
            bg_board: RegularBackground::new(
                Priority::P2,
                RegularBackgroundSize::Background32x32,
                TileFormat::FourBpp,
            ),
            bg_ui: RegularBackground::new(
                Priority::P1,
                RegularBackgroundSize::Background32x32,
                TileFormat::FourBpp,
            ),
            bg_overlay: RegularBackground::new(
                Priority::P0,
                RegularBackgroundSize::Background32x32,
                TileFormat::FourBpp,
            ),
        }
    }

    pub fn draw_title_static(&mut self) {
        self.bg_back.set_scroll_pos((0, 0));
        self.bg_board.set_scroll_pos((0, 0));
        self.bg_ui.set_scroll_pos((0, 0));
        self.bg_overlay.set_scroll_pos((0, 0));

        self.bg_back.fill_with(&backgrounds::TITLE_BG);
        clear_bg(&mut self.bg_board);
        clear_bg(&mut self.bg_ui);
        clear_bg(&mut self.bg_overlay);
    }

    pub fn draw_title_menu(&mut self, save: &SaveData, selected: usize, tick: u32) {
        // Clear lower half of bg_ui so switching between 2-row and 3-row menus leaves no artifacts.
        for y in 10..SCREEN_TILES_H {
            for x in 4..26 {
                clear_tile(&mut self.bg_ui, x, y);
            }
        }

        let blink_arrow = (tick / 16).is_multiple_of(2);
        let has_resume = save.active_run.is_some();
        let bgm_val = bgm_value_label(save);

        // Plush wooden-rimmed menu plaque at x=5..=24 (20 tiles wide).
        let plaque_x = 5;
        let plaque_w = 20;
        let plaque_h = if has_resume { 7 } else { 6 };
        draw_nine_slice(
            &mut self.bg_ui,
            plaque_x,
            10,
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
                "CONTINUE",
                saved_score,
                selected == 0,
                blink_arrow,
            );
            draw_pill_row(
                &mut self.bg_ui,
                plaque_x,
                plaque_w,
                12,
                "NEW GAME",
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
            draw_divider(&mut self.bg_ui, plaque_x, plaque_w, 14);
            set_tile(&mut self.bg_ui, plaque_x + 2, 15, tile_ids::ICON_CROWN_CARD);
            draw_card_text(&mut self.bg_ui, plaque_x + 4, 15, "BEST");
            draw_card_u32_right(
                &mut self.bg_ui,
                plaque_x + plaque_w - 3,
                15,
                save.high_score,
            );
        } else {
            draw_pill_row(
                &mut self.bg_ui,
                plaque_x,
                plaque_w,
                11,
                "PLAY GAME",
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
            draw_divider(&mut self.bg_ui, plaque_x, plaque_w, 13);
            set_tile(&mut self.bg_ui, plaque_x + 2, 14, tile_ids::ICON_CROWN_CARD);
            draw_card_text(&mut self.bg_ui, plaque_x + 4, 14, "BEST");
            draw_card_u32_right(
                &mut self.bg_ui,
                plaque_x + plaque_w - 3,
                14,
                save.high_score,
            );
        }

        // Crisp shadowed light prompt floating over the mint hills at y = 18 (gentle 75% duty blink).
        if (tick / 18) % 4 != 3 {
            draw_text(&mut self.bg_ui, 7, 18, "PRESS A OR START", true);
        }
    }

    pub fn draw_play_static(&mut self) {
        self.bg_back.set_scroll_pos((0, 0));
        self.bg_board.set_scroll_pos((0, 0));
        self.bg_ui.set_scroll_pos((0, 0));
        self.bg_overlay.set_scroll_pos((0, 0));

        clear_bg(&mut self.bg_board);
        clear_bg(&mut self.bg_ui);
        clear_bg(&mut self.bg_overlay);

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
        draw_text(&mut self.bg_ui, 1, 0, "BENTO BLOCK", false);
        draw_text(&mut self.bg_ui, SIDEBAR_X + 1, 1, "SCORE", false);
        set_tile(&mut self.bg_ui, SIDEBAR_X + 1, 3, tile_ids::ICON_CROWN);

        // Bottom micro controls legend (y = 19, x = 1..=16).
        set_tile(&mut self.bg_ui, 1, 19, tile_ids::ICON_KEY_L);
        set_tile(&mut self.bg_ui, 2, 19, tile_ids::ICON_KEY_R);
        draw_text(&mut self.bg_ui, 3, 19, "SWAP", false);
        draw_text(&mut self.bg_ui, 9, 19, "A:DROP", false);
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
        let glow_pulse = (fx.tick / 12).is_multiple_of(2);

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

        // 2. Top header (BENTO BLOCK or live track toast) + combo badge & speaker icon (row y = 0).
        for x in 1..=15 {
            clear_tile(&mut self.bg_ui, x, 0);
        }
        if track_toast_timer > 0 {
            draw_text(&mut self.bg_ui, 1, 0, bgm_toast_label(save), false);
        } else {
            draw_text(&mut self.bg_ui, 1, 0, "BENTO BLOCK", false);
            if game.combo >= 2 {
                let c = game.combo.min(99);
                set_tile(&mut self.bg_ui, 12, 0, tile_ids::font_dark(b'X'));
                if c >= 10 {
                    set_tile(
                        &mut self.bg_ui,
                        13,
                        0,
                        tile_ids::font_dark(b'0' + (c / 10) as u8),
                    );
                    set_tile(
                        &mut self.bg_ui,
                        14,
                        0,
                        tile_ids::font_dark(b'0' + (c % 10) as u8),
                    );
                } else {
                    set_tile(&mut self.bg_ui, 13, 0, tile_ids::font_dark(b'0' + c as u8));
                }
                set_tile(&mut self.bg_ui, 15, 0, tile_ids::ICON_SPARKLE);
            }
        }
        set_tile(
            &mut self.bg_ui,
            16,
            0,
            if save.bgm_muted {
                tile_ids::ICON_SPEAKER_OFF
            } else {
                tile_ids::ICON_SPEAKER_ON
            },
        );

        // 3. Score, Best, and Streak Pips on Score Card.
        for i in 0..3u8 {
            let tile = if i < game.streak_grace && game.combo >= 1 {
                tile_ids::ICON_STREAK_ON
            } else {
                tile_ids::ICON_STREAK_OFF
            };
            set_tile(&mut self.bg_ui, SIDEBAR_X + 8 + i as i32, 1, tile);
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

            // Clear mini-block UI region for this slot.
            for dy in 0..5 {
                for dx in 0..SIDEBAR_W {
                    clear_tile(&mut self.bg_ui, SIDEBAR_X + dx, y0 + dy);
                }
            }

            if let Some(tp) = game.tray[slot] {
                if is_selected && arrow_on {
                    set_tile(
                        &mut self.bg_ui,
                        SIDEBAR_X + 1,
                        y0 + 2,
                        tile_ids::ICON_CURSOR_ARROW,
                    );
                }
                let def = piece_def(tp.piece_id);
                let px = SIDEBAR_X + 2 + ((9 - def.width as i32) / 2);
                let py = y0 + ((5 - def.height as i32) / 2);
                let mini_tile = tile_ids::mini_block(tp.color);
                for &(cx, cy) in def.cells {
                    set_tile(&mut self.bg_ui, px + cx as i32, py + cy as i32, mini_tile);
                }
            } else {
                // Soft empty recess dots for placed slots.
                set_tile(
                    &mut self.bg_ui,
                    SIDEBAR_X + 5,
                    y0 + 2,
                    tile_ids::MINI_TRAY_EMPTY_DOT,
                );
                set_tile(
                    &mut self.bg_ui,
                    SIDEBAR_X + 6,
                    y0 + 2,
                    tile_ids::MINI_TRAY_EMPTY_DOT,
                );
            }
        }
    }

    pub fn draw_pause_overlay(&mut self, save: &SaveData, selected: usize, tick: u32) {
        draw_scrim(&mut self.bg_overlay);

        // Plush wooden-caramel modal with header ribbon: x=5..=24 (w=20), y=3..=16.
        let mx = 5;
        let mw = 20;
        let my = 3;
        draw_ribbon_modal(&mut self.bg_overlay, mx, my, mw, 14, "PAUSED", false);

        let blink = (tick / 16).is_multiple_of(2);
        let bgm_val = bgm_value_label(save);
        let sfx_val = if save.sfx_muted { "<OFF>" } else { "<ON>" };

        draw_pill_row(
            &mut self.bg_overlay,
            mx,
            mw,
            my + 3,
            "RESUME",
            None,
            selected == 0,
            blink,
        );
        draw_pill_row(
            &mut self.bg_overlay,
            mx,
            mw,
            my + 5,
            "BGM",
            Some(bgm_val),
            selected == 1,
            blink,
        );
        draw_pill_row(
            &mut self.bg_overlay,
            mx,
            mw,
            my + 6,
            "SFX",
            Some(sfx_val),
            selected == 2,
            blink,
        );
        draw_divider(&mut self.bg_overlay, mx, mw, my + 7);
        draw_pill_row(
            &mut self.bg_overlay,
            mx,
            mw,
            my + 8,
            "RESTART",
            None,
            selected == 3,
            blink,
        );
        draw_pill_row(
            &mut self.bg_overlay,
            mx,
            mw,
            my + 9,
            "TITLE SCREEN",
            None,
            selected == 4,
            blink,
        );
        draw_divider(&mut self.bg_overlay, mx, mw, my + 10);
        draw_card_text(&mut self.bg_overlay, mx + 2, my + 11, "A:OK");
        draw_card_text(&mut self.bg_overlay, mx + mw - 8, my + 11, "B:BACK");
    }

    pub fn draw_gameover_overlay(
        &mut self,
        game: &GameState,
        is_new_best: bool,
        selected: usize,
        tick: u32,
    ) {
        draw_scrim(&mut self.bg_overlay);

        // Plush wooden-caramel modal with header ribbon: x=4..=25 (w=22), y=2..=17.
        let mx = 4;
        let mw = 22;
        let my = 2;
        let title = if is_new_best {
            "NEW RECORD!"
        } else {
            "GAME OVER"
        };
        draw_ribbon_modal(&mut self.bg_overlay, mx, my, mw, 16, title, is_new_best);

        let right_col = mx + mw - 3;
        draw_card_text(&mut self.bg_overlay, mx + 3, my + 3, "SCORE");
        draw_card_u32_right(&mut self.bg_overlay, right_col, my + 3, game.score);

        set_tile(
            &mut self.bg_overlay,
            mx + 2,
            my + 4,
            tile_ids::ICON_CROWN_CARD,
        );
        draw_card_text(&mut self.bg_overlay, mx + 3, my + 4, " BEST");
        draw_card_u32_right(&mut self.bg_overlay, right_col, my + 4, game.high_score);

        draw_card_text(&mut self.bg_overlay, mx + 3, my + 5, "LINES");
        draw_card_u32_right(&mut self.bg_overlay, right_col, my + 5, game.lines_cleared);

        draw_card_text(&mut self.bg_overlay, mx + 3, my + 6, "MAX COMBO");
        let combo_val = game.max_combo as u32;
        draw_card_u32_right(&mut self.bg_overlay, right_col, my + 6, combo_val);
        let digits = if combo_val >= 10 { 2 } else { 1 };
        set_tile(
            &mut self.bg_overlay,
            right_col - digits,
            my + 6,
            tile_ids::font_card(b'X'),
        );

        draw_divider(&mut self.bg_overlay, mx, mw, my + 8);

        let blink = (tick / 16).is_multiple_of(2);
        draw_pill_row(
            &mut self.bg_overlay,
            mx,
            mw,
            my + 10,
            "PLAY AGAIN",
            None,
            selected == 0,
            blink,
        );
        draw_pill_row(
            &mut self.bg_overlay,
            mx,
            mw,
            my + 12,
            "TITLE SCREEN",
            None,
            selected == 1,
            blink,
        );
    }

    pub fn show(
        &self,
        frame: &mut GraphicsFrame<'_>,
        mode: ScreenMode,
        game: &GameState,
        fx: &FxState,
    ) {
        self.bg_back.show(frame);
        if mode != ScreenMode::Title {
            self.bg_board.show(frame);
        }
        self.bg_ui.show(frame);
        if mode == ScreenMode::Paused || mode == ScreenMode::GameOver {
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
// Low-level Tile Helpers
// =============================================================================

#[inline]
fn set_tile(bg: &mut RegularBackground, x: i32, y: i32, tile_index: usize) {
    bg.set_tile(
        (x, y),
        &backgrounds::BG_TILES.tiles,
        backgrounds::BG_TILES.tile_settings[tile_index],
    );
}

#[inline]
fn clear_tile(bg: &mut RegularBackground, x: i32, y: i32) {
    bg.set_tile((x, y), &backgrounds::BG_TILES.tiles, TileSetting::BLANK);
}

fn clear_bg(bg: &mut RegularBackground) {
    for y in 0..SCREEN_TILES_H {
        for x in 0..SCREEN_TILES_W {
            clear_tile(bg, x, y);
        }
    }
}

fn draw_2x2(bg: &mut RegularBackground, x: i32, y: i32, tiles: &[usize; 4]) {
    set_tile(bg, x, y, tiles[0]);
    set_tile(bg, x + 1, y, tiles[1]);
    set_tile(bg, x, y + 1, tiles[2]);
    set_tile(bg, x + 1, y + 1, tiles[3]);
}

fn draw_nine_slice(bg: &mut RegularBackground, x: i32, y: i32, w: i32, h: i32, slice: &NineSlice) {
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
            set_tile(bg, x + dx, y + dy, tile);
        }
    }
}

fn draw_scrim(bg: &mut RegularBackground) {
    for y in 0..SCREEN_TILES_H {
        for x in 0..SCREEN_TILES_W {
            set_tile(bg, x, y, tile_ids::MODAL_SCRIM);
        }
    }
}

fn draw_text(bg: &mut RegularBackground, x: i32, y: i32, text: &str, light: bool) {
    for (i, &b) in text.as_bytes().iter().enumerate() {
        let tile = if light {
            tile_ids::font_light(b)
        } else {
            tile_ids::font_dark(b)
        };
        set_tile(bg, x + i as i32, y, tile);
    }
}

fn draw_card_text(bg: &mut RegularBackground, x: i32, y: i32, text: &str) {
    for (i, &b) in text.as_bytes().iter().enumerate() {
        set_tile(bg, x + i as i32, y, tile_ids::font_card(b));
    }
}

fn draw_ribbon_modal(
    bg: &mut RegularBackground,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    title: &str,
    use_crowns: bool,
) {
    // Row 0 (y): Caramel ribbon rounded top cap.
    set_tile(bg, x, y, tile_ids::RIBBON_TOP_L);
    for dx in 1..(w - 1) {
        set_tile(bg, x + dx, y, tile_ids::RIBBON_TOP_C);
    }
    set_tile(bg, x + w - 1, y, tile_ids::RIBBON_TOP_R);

    // Row 1 (y + 1): Caramel ribbon title bar with centered cream shadowed text.
    set_tile(bg, x, y + 1, tile_ids::RIBBON_L);
    for dx in 1..(w - 1) {
        set_tile(bg, x + dx, y + 1, tile_ids::font_ribbon(b' '));
    }
    set_tile(bg, x + w - 1, y + 1, tile_ids::RIBBON_R);

    let accent = if use_crowns {
        tile_ids::RIBBON_CROWN
    } else {
        tile_ids::RIBBON_SPARKLE
    };
    set_tile(bg, x + 2, y + 1, accent);
    set_tile(bg, x + w - 3, y + 1, accent);

    let title_len = title.len() as i32;
    let tx = x + (w - title_len) / 2;
    for (i, &b) in title.as_bytes().iter().enumerate() {
        set_tile(bg, tx + i as i32, y + 1, tile_ids::font_ribbon(b));
    }

    // Rows 2..(h - 1): Plush wooden-trimmed modal body.
    for dy in 2..(h - 1) {
        set_tile(bg, x, y + dy, tile_ids::MODAL_FRAME.l);
        for dx in 1..(w - 1) {
            set_tile(bg, x + dx, y + dy, tile_ids::MODAL_FRAME.c);
        }
        set_tile(bg, x + w - 1, y + dy, tile_ids::MODAL_FRAME.r);
    }

    // Bottom row (y + h - 1): Rounded bottom border.
    set_tile(bg, x, y + h - 1, tile_ids::MODAL_FRAME.bl);
    for dx in 1..(w - 1) {
        set_tile(bg, x + dx, y + h - 1, tile_ids::MODAL_FRAME.b);
    }
    set_tile(bg, x + w - 1, y + h - 1, tile_ids::MODAL_FRAME.br);
}

fn draw_divider(bg: &mut RegularBackground, plaque_x: i32, plaque_w: i32, y: i32) {
    set_tile(bg, plaque_x, y, tile_ids::DIV_L);
    for dx in 1..(plaque_w - 1) {
        set_tile(bg, plaque_x + dx, y, tile_ids::DIV_C);
    }
    set_tile(bg, plaque_x + plaque_w - 1, y, tile_ids::DIV_R);
}

#[allow(clippy::too_many_arguments)]
fn draw_pill_row(
    bg: &mut RegularBackground,
    plaque_x: i32,
    plaque_w: i32,
    y: i32,
    label: &str,
    right_val: Option<&str>,
    selected: bool,
    blink_arrow: bool,
) {
    let inner_l = plaque_x + 1;
    let inner_r = plaque_x + plaque_w - 2;
    let label_x = plaque_x + 4;
    let val_right_x = plaque_x + plaque_w - 3;

    if selected {
        set_tile(bg, inner_l, y, tile_ids::PILL_L);
        for x in (inner_l + 1)..inner_r {
            set_tile(bg, x, y, tile_ids::font_pill(b' '));
        }
        set_tile(bg, inner_r, y, tile_ids::PILL_R);

        if blink_arrow {
            set_tile(bg, plaque_x + 2, y, tile_ids::PILL_ARROW);
        }
        for (i, &b) in label.as_bytes().iter().enumerate() {
            set_tile(bg, label_x + i as i32, y, tile_ids::font_pill(b));
        }
        if let Some(val) = right_val {
            let start = val_right_x - (val.len() as i32) + 1;
            for (i, &b) in val.as_bytes().iter().enumerate() {
                set_tile(bg, start + i as i32, y, tile_ids::font_pill(b));
            }
        }
    } else {
        for x in inner_l..=inner_r {
            set_tile(bg, x, y, tile_ids::SOLID_CREAM_CARD);
        }
        for (i, &b) in label.as_bytes().iter().enumerate() {
            set_tile(bg, label_x + i as i32, y, tile_ids::font_card(b));
        }
        if let Some(val) = right_val {
            let start = val_right_x - (val.len() as i32) + 1;
            for (i, &b) in val.as_bytes().iter().enumerate() {
                set_tile(bg, start + i as i32, y, tile_ids::font_card(b));
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_pill_row_score(
    bg: &mut RegularBackground,
    plaque_x: i32,
    plaque_w: i32,
    y: i32,
    label: &str,
    score: u32,
    selected: bool,
    blink_arrow: bool,
) {
    draw_pill_row(
        bg,
        plaque_x,
        plaque_w,
        y,
        label,
        None,
        selected,
        blink_arrow,
    );
    let right_x = plaque_x + plaque_w - 3;
    let mut buf = [b'0'; 10];
    let mut len = 0usize;
    let mut v = score;
    if v == 0 {
        len = 1;
    } else {
        while v > 0 && len < buf.len() {
            buf[len] = b'0' + (v % 10) as u8;
            v /= 10;
            len += 1;
        }
    }
    for (i, &ch) in buf.iter().enumerate().take(len) {
        let tile = if selected {
            tile_ids::font_pill(ch)
        } else {
            tile_ids::font_card(ch)
        };
        set_tile(bg, right_x - i as i32, y, tile);
    }
}

fn draw_card_u32_right(bg: &mut RegularBackground, right_x: i32, y: i32, mut val: u32) {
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
    for (i, &ch) in buf.iter().enumerate().take(len) {
        set_tile(bg, right_x - i as i32, y, tile_ids::font_card(ch));
    }
}

fn bgm_value_label(save: &SaveData) -> &'static str {
    if save.bgm_muted {
        return "<OFF>";
    }
    match save.bgm_track % block_core::BGM_TRACK_COUNT {
        0 => "<SUNBEAM>",
        1 => "<MATCHA>",
        2 => "<MOONLIT>",
        _ => "<PEBBLE>",
    }
}

fn bgm_toast_label(save: &SaveData) -> &'static str {
    if save.bgm_muted {
        return "BGM: OFF       ";
    }
    match save.bgm_track % block_core::BGM_TRACK_COUNT {
        0 => "BGM: SUNBEAM   ",
        1 => "BGM: MATCHA    ",
        2 => "BGM: MOONLIT   ",
        _ => "BGM: PEBBLE    ",
    }
}

fn draw_u32_right_padded(
    bg: &mut RegularBackground,
    left_x: i32,
    right_x: i32,
    y: i32,
    mut val: u32,
) {
    for x in left_x..=right_x {
        clear_tile(bg, x, y);
    }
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
    for (i, &ch) in buf.iter().enumerate().take(len) {
        set_tile(bg, right_x - i as i32, y, tile_ids::font_dark(ch));
    }
}
