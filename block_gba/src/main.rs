//! Bento Block — Cozy Pastel Retro block-puzzle game for Game Boy Advance.

#![no_std]
#![no_main]

mod assets;
mod audio;
mod fx;
mod render;
mod storage;
mod tile_ids;

use agb::input::{Button, ButtonController, Tri};
use agb::Gba;
use block_core::{piece_def, GameState, SaveData};

use crate::assets::backgrounds;
use crate::audio::{AudioPlayer, Sfx};
use crate::fx::FxState;
use crate::render::{Renderer, ScreenMode, BOARD_PX_X, BOARD_PX_Y};
use crate::storage::Storage;

/// Snappy D-pad Delayed Auto-Shift (12 frames initial delay, 4 frames repeat).
const DAS_DELAY: u8 = 12;
const DAS_REPEAT: u8 = 4;

/// How many frames to show the track name toast in the top bar after pressing SELECT.
const TRACK_TOAST_FRAMES: u8 = 90;

struct AxisRepeat {
    last_dir: i8,
    timer: u8,
}

impl AxisRepeat {
    const fn new() -> Self {
        Self {
            last_dir: 0,
            timer: 0,
        }
    }

    fn reset(&mut self) {
        self.last_dir = 0;
        self.timer = 0;
    }

    fn step(&mut self, dir: i8) -> i8 {
        if dir == 0 {
            self.last_dir = 0;
            self.timer = 0;
            return 0;
        }
        if dir != self.last_dir {
            self.last_dir = dir;
            self.timer = DAS_DELAY;
            return dir;
        }
        if self.timer > 1 {
            self.timer -= 1;
            0
        } else {
            self.timer = DAS_REPEAT;
            dir
        }
    }
}

#[agb::entry]
fn main(mut gba: Gba) -> ! {
    // 1. Initialize SRAM persistence and load saved stats / mid-run state.
    let mut storage = Storage::init(&mut gba.save);
    let mut save_data: SaveData = storage.load();

    // 2. Initialize graphics and load combined 4bpp background palettes.
    let mut gfx = gba.graphics.get();
    gfx.set_background_palettes(backgrounds::PALETTES);
    let mut renderer = Renderer::new();

    // 3. Initialize 18157 Hz cozy 4-track lo-fi audio mixer.
    let mut audio = AudioPlayer::new(
        &mut gba.mixer,
        save_data.bgm_track,
        save_data.bgm_muted,
        save_data.sfx_muted,
    );

    // 4. Input controller and state machine.
    let mut input = ButtonController::new();
    let mut repeat_x = AxisRepeat::new();
    let mut repeat_y = AxisRepeat::new();

    let mut frame_counter: u32 = 1;
    let mut mode = ScreenMode::Title;
    let mut menu_idx: usize = 0;
    let mut controls_open = false;
    let mut is_new_best = false;
    let mut run_start_best: u32 = save_data.high_score;
    let mut celebrated_new_best = false;
    let mut track_toast_timer: u8 = 0;

    let mut game = GameState::new(0x1357_9BDF, save_data.high_score);
    let mut fx = FxState::new(0x2468_ACE1, 0);

    renderer.draw_title_static();
    renderer.draw_title_menu(&save_data, menu_idx, 0);

    loop {
        frame_counter = frame_counter.wrapping_add(1);
        input.update();

        match mode {
            ScreenMode::Title => {
                fx.update_title_ambient();
                if controls_open {
                    if input.is_just_pressed(Button::A)
                        || input.is_just_pressed(Button::B)
                        || input.is_just_pressed(Button::Start)
                    {
                        controls_open = false;
                        audio.play_sfx(Sfx::Switch);
                    } else {
                        renderer.draw_controls_overlay(fx.tick);
                    }
                } else {
                    let has_resume = save_data.active_run.is_some();
                    let item_count = if has_resume { 4 } else { 3 };
                    let bgm_row = item_count - 2;
                    let controls_row = item_count - 1;

                    if input.is_just_pressed(Button::Up) {
                        menu_idx = (menu_idx + item_count - 1) % item_count;
                        audio.play_sfx(Sfx::Move);
                    } else if input.is_just_pressed(Button::Down) {
                        menu_idx = (menu_idx + 1) % item_count;
                        audio.play_sfx(Sfx::Move);
                    }

                    // Allow Left/Right on the BGM row (or SELECT anywhere on Title) to switch tracks live!
                    if menu_idx == bgm_row && input.is_just_pressed(Button::Left) {
                        let (t, muted) = audio.step_menu_bgm(-1);
                        save_data.bgm_track = t;
                        save_data.bgm_muted = muted;
                        storage.save(&save_data);
                        audio.play_sfx(Sfx::Switch);
                    } else if (menu_idx == bgm_row && input.is_just_pressed(Button::Right))
                        || input.is_just_pressed(Button::Select)
                    {
                        let (t, muted) = audio.step_menu_bgm(1);
                        save_data.bgm_track = t;
                        save_data.bgm_muted = muted;
                        storage.save(&save_data);
                        audio.play_sfx(Sfx::Switch);
                    } else if input.is_just_pressed(Button::A)
                        || input.is_just_pressed(Button::Start)
                    {
                        let seed = frame_counter.wrapping_mul(0x9E37_79B9) ^ save_data.total_games;

                        if has_resume && menu_idx == 0 {
                            // Continue saved run from SRAM.
                            if let Some(ref run) = save_data.active_run {
                                game = GameState::from_saved_run(run, save_data.high_score);
                            } else {
                                game = GameState::new(seed, save_data.high_score);
                            }
                            fx.reset(game.score);
                            is_new_best = false;
                            run_start_best = save_data.high_score;
                            celebrated_new_best = false;
                            track_toast_timer = 0;
                            repeat_x.reset();
                            repeat_y.reset();
                            mode = ScreenMode::Playing;
                            audio.play_sfx(Sfx::Switch);
                            renderer.draw_play_static();
                            renderer.draw_play_dynamic(&game, &save_data, &fx, track_toast_timer);
                        } else if (!has_resume && menu_idx == 0) || (has_resume && menu_idx == 1) {
                            // Start a brand-new run.
                            game = GameState::new(seed, save_data.high_score);
                            save_data.snapshot_run(&game);
                            storage.save(&save_data);
                            fx.reset(0);
                            is_new_best = false;
                            run_start_best = save_data.high_score;
                            celebrated_new_best = false;
                            track_toast_timer = 0;
                            repeat_x.reset();
                            repeat_y.reset();
                            mode = ScreenMode::Playing;
                            audio.play_sfx(Sfx::Switch);
                            renderer.draw_play_static();
                            renderer.draw_play_dynamic(&game, &save_data, &fx, track_toast_timer);
                        } else if menu_idx == controls_row {
                            controls_open = true;
                            audio.play_sfx(Sfx::Switch);
                            renderer.draw_controls_overlay(fx.tick);
                        } else {
                            // Cycle BGM track / OFF on title screen.
                            let (t, muted) = audio.step_menu_bgm(1);
                            save_data.bgm_track = t;
                            save_data.bgm_muted = muted;
                            storage.save(&save_data);
                            audio.play_sfx(Sfx::Switch);
                        }
                    }

                    if mode == ScreenMode::Title {
                        renderer.draw_title_menu(&save_data, menu_idx, fx.tick);
                    }
                }
            }

            ScreenMode::Playing => {
                fx.update(game.score);
                track_toast_timer = track_toast_timer.saturating_sub(1);

                // Pause with START.
                if input.is_just_pressed(Button::Start) {
                    menu_idx = 0;
                    mode = ScreenMode::Paused;
                    audio.play_sfx(Sfx::Switch);
                    renderer.draw_pause_overlay(&save_data, menu_idx, fx.tick);
                } else {
                    // Live track switcher with SELECT (cycles SUNBEAM -> MATCHA -> MOONLIT -> PEBBLE).
                    if input.is_just_pressed(Button::Select) {
                        let (t, muted) = audio.next_live_track();
                        save_data.bgm_track = t;
                        save_data.bgm_muted = muted;
                        storage.save(&save_data);
                        track_toast_timer = TRACK_TOAST_FRAMES;
                        audio.play_sfx(Sfx::Switch);
                    }

                    // Cycle between the 3 tray pieces with L, R, or B.
                    if input.is_just_pressed(Button::L) {
                        if game.cycle_piece(-1) {
                            audio.play_sfx(Sfx::Switch);
                        }
                    } else if (input.is_just_pressed(Button::R) || input.is_just_pressed(Button::B))
                        && game.cycle_piece(1)
                    {
                        audio.play_sfx(Sfx::Switch);
                    }

                    // Move Direct Ghost Cursor on the 8x8 board with D-pad DAS.
                    let dx = repeat_x.step(tri_to_i8(input.x_tri()));
                    let dy = repeat_y.step(tri_to_i8(input.y_tri()));
                    if (dx != 0 || dy != 0) && game.move_cursor(dx, dy) {
                        audio.play_sfx(Sfx::Move);
                    }

                    // Drop active piece with A.
                    if input.is_just_pressed(Button::A) {
                        let placed_info = game
                            .active_piece()
                            .map(|tp| (tp.piece_id, game.cursor_x, game.cursor_y));

                        if let Some(outcome) = game.place_active() {
                            // Keep audio ring buffer fed if a tight-board tray refill took noticeable CPU.
                            audio.frame();

                            let celebrate_now = run_start_best > 0
                                && !celebrated_new_best
                                && game.score > run_start_best;
                            if celebrate_now {
                                celebrated_new_best = true;
                            }

                            if let Some((pid, cx, cy)) = placed_info {
                                let def = piece_def(pid);
                                fx.trigger_placement(
                                    BOARD_PX_X,
                                    BOARD_PX_Y,
                                    def.cells,
                                    cx,
                                    cy,
                                    &outcome,
                                    celebrate_now,
                                );
                            }

                            if outcome.new_high_score {
                                is_new_best = true;
                            }

                            if outcome.game_over {
                                save_data.record_game_over(&game);
                                storage.save(&save_data);
                                audio.pause_bgm();
                                audio.play_sfx(Sfx::GameOver);
                                audio.frame();
                                menu_idx = 0;
                                mode = ScreenMode::GameOver;
                                renderer.draw_play_dynamic(&game, &save_data, &fx, 0);
                                renderer.draw_gameover_overlay(
                                    &game,
                                    is_new_best,
                                    menu_idx,
                                    fx.tick,
                                );
                            } else {
                                if outcome.all_clear {
                                    audio.play_sfx(Sfx::AllClear);
                                } else if outcome.lines_cleared >= 2
                                    || outcome.pure_lines >= 1
                                    || outcome.rainbow_lines >= 1
                                    || outcome.new_combo >= 2
                                {
                                    audio.play_sfx(Sfx::ClearMulti);
                                } else if outcome.lines_cleared == 1 {
                                    audio.play_sfx(Sfx::Clear1);
                                } else {
                                    audio.play_sfx(Sfx::Place);
                                }
                                save_data.snapshot_run(&game);
                                storage.save(&save_data);
                                audio.frame();
                            }
                        } else {
                            fx.trigger_invalid();
                            audio.play_sfx(Sfx::Invalid);
                        }
                    }

                    if mode == ScreenMode::Playing {
                        renderer.draw_play_dynamic(&game, &save_data, &fx, track_toast_timer);
                    }
                }
            }

            ScreenMode::Paused => {
                fx.tick = fx.tick.wrapping_add(1);
                if controls_open {
                    if input.is_just_pressed(Button::A)
                        || input.is_just_pressed(Button::B)
                        || input.is_just_pressed(Button::Start)
                    {
                        controls_open = false;
                        audio.play_sfx(Sfx::Switch);
                        renderer.draw_pause_overlay(&save_data, menu_idx, fx.tick);
                    } else {
                        renderer.draw_controls_overlay(fx.tick);
                    }
                } else {
                    const PAUSE_ITEMS: usize = 6;

                    if input.is_just_pressed(Button::Up) {
                        menu_idx = (menu_idx + PAUSE_ITEMS - 1) % PAUSE_ITEMS;
                        audio.play_sfx(Sfx::Move);
                    } else if input.is_just_pressed(Button::Down) {
                        menu_idx = (menu_idx + 1) % PAUSE_ITEMS;
                        audio.play_sfx(Sfx::Move);
                    }

                    // Support Left/Right directly on BGM (row 2) and SFX (row 3).
                    if menu_idx == 2 && input.is_just_pressed(Button::Left) {
                        let (t, muted) = audio.step_menu_bgm(-1);
                        save_data.bgm_track = t;
                        save_data.bgm_muted = muted;
                        storage.save(&save_data);
                        audio.play_sfx(Sfx::Switch);
                    } else if menu_idx == 2 && input.is_just_pressed(Button::Right) {
                        let (t, muted) = audio.step_menu_bgm(1);
                        save_data.bgm_track = t;
                        save_data.bgm_muted = muted;
                        storage.save(&save_data);
                        audio.play_sfx(Sfx::Switch);
                    } else if menu_idx == 3
                        && (input.is_just_pressed(Button::Left)
                            || input.is_just_pressed(Button::Right))
                    {
                        save_data.sfx_muted = !save_data.sfx_muted;
                        audio.set_sfx_muted(save_data.sfx_muted);
                        storage.save(&save_data);
                        audio.play_sfx(Sfx::Switch);
                    } else if input.is_just_pressed(Button::B)
                        || input.is_just_pressed(Button::Start)
                    {
                        repeat_x.reset();
                        repeat_y.reset();
                        mode = ScreenMode::Playing;
                        audio.play_sfx(Sfx::Switch);
                    } else if input.is_just_pressed(Button::A) {
                        match menu_idx {
                            0 => {
                                repeat_x.reset();
                                repeat_y.reset();
                                mode = ScreenMode::Playing;
                                audio.play_sfx(Sfx::Switch);
                            }
                            1 => {
                                controls_open = true;
                                audio.play_sfx(Sfx::Switch);
                                renderer.draw_controls_overlay(fx.tick);
                            }
                            2 => {
                                let (t, muted) = audio.step_menu_bgm(1);
                                save_data.bgm_track = t;
                                save_data.bgm_muted = muted;
                                storage.save(&save_data);
                                audio.play_sfx(Sfx::Switch);
                            }
                            3 => {
                                save_data.sfx_muted = !save_data.sfx_muted;
                                audio.set_sfx_muted(save_data.sfx_muted);
                                storage.save(&save_data);
                                audio.play_sfx(Sfx::Switch);
                            }
                            4 => {
                                let seed = frame_counter.wrapping_mul(0x9E37_79B9) ^ game.score;
                                game = GameState::new(seed, save_data.high_score);
                                save_data.snapshot_run(&game);
                                storage.save(&save_data);
                                fx.reset(0);
                                is_new_best = false;
                                run_start_best = save_data.high_score;
                                celebrated_new_best = false;
                                track_toast_timer = 0;
                                repeat_x.reset();
                                repeat_y.reset();
                                mode = ScreenMode::Playing;
                                audio.play_sfx(Sfx::Switch);
                                renderer.draw_play_static();
                                renderer.draw_play_dynamic(
                                    &game,
                                    &save_data,
                                    &fx,
                                    track_toast_timer,
                                );
                            }
                            _ => {
                                save_data.snapshot_run(&game);
                                storage.save(&save_data);
                                fx.reset(0);
                                menu_idx = 0;
                                mode = ScreenMode::Title;
                                audio.play_sfx(Sfx::Switch);
                                renderer.draw_title_static();
                                renderer.draw_title_menu(&save_data, menu_idx, fx.tick);
                            }
                        }
                    }

                    if mode == ScreenMode::Paused && !controls_open {
                        renderer.draw_pause_overlay(&save_data, menu_idx, fx.tick);
                    }
                }
            }

            ScreenMode::GameOver => {
                fx.update(game.score);

                if input.is_just_pressed(Button::Up) || input.is_just_pressed(Button::Down) {
                    menu_idx = 1 - menu_idx;
                    audio.play_sfx(Sfx::Move);
                }

                if input.is_just_pressed(Button::B) {
                    menu_idx = 0;
                    fx.reset(0);
                    mode = ScreenMode::Title;
                    audio.resume_bgm();
                    audio.play_sfx(Sfx::Switch);
                    renderer.draw_title_static();
                    renderer.draw_title_menu(&save_data, menu_idx, fx.tick);
                } else if input.is_just_pressed(Button::A) || input.is_just_pressed(Button::Start) {
                    if menu_idx == 0 {
                        let seed = frame_counter.wrapping_mul(0x9E37_79B9) ^ save_data.total_games;
                        game = GameState::new(seed, save_data.high_score);
                        save_data.snapshot_run(&game);
                        storage.save(&save_data);
                        fx.reset(0);
                        is_new_best = false;
                        run_start_best = save_data.high_score;
                        celebrated_new_best = false;
                        track_toast_timer = 0;
                        repeat_x.reset();
                        repeat_y.reset();
                        mode = ScreenMode::Playing;
                        audio.resume_bgm();
                        audio.play_sfx(Sfx::Switch);
                        renderer.draw_play_static();
                        renderer.draw_play_dynamic(&game, &save_data, &fx, track_toast_timer);
                    } else {
                        menu_idx = 0;
                        fx.reset(0);
                        mode = ScreenMode::Title;
                        audio.resume_bgm();
                        audio.play_sfx(Sfx::Switch);
                        renderer.draw_title_static();
                        renderer.draw_title_menu(&save_data, menu_idx, fx.tick);
                    }
                }

                if mode == ScreenMode::GameOver {
                    if fx.clear_anim.is_active() || fx.displayed_score != game.score {
                        renderer.draw_play_dynamic(&game, &save_data, &fx, 0);
                    }
                    renderer.draw_gameover_overlay(&game, is_new_best, menu_idx, fx.tick);
                }
            }
        }

        // Render frame and mix audio cleanly at locked 60 FPS (`commit()` waits for VBlank).
        let mut frame = gfx.frame();
        renderer.show(&mut frame, mode, controls_open, &game, &fx);
        audio.frame();
        frame.commit();
    }
}

#[inline]
fn tri_to_i8(t: Tri) -> i8 {
    match t {
        Tri::Negative => -1,
        Tri::Zero => 0,
        Tri::Positive => 1,
    }
}
