//! Cozy visual polish: fixed-pool sparkle/confetti particles, clear-wave animations,
//! popup badges, subtle screen shake, invalid wobble, and rolling score counter.

use block_core::{ClearMask, PlaceOutcome, XorShift32};

use crate::tile_ids;

pub const MAX_PARTICLES: usize = 24;
pub const CLEAR_ANIM_DURATION: u8 = 15;

#[derive(Clone, Copy)]
pub struct Particle {
    pub active: bool,
    /// Fixed-point 8.8 pixel coordinates.
    pub x: i32,
    pub y: i32,
    pub vx: i32,
    pub vy: i32,
    pub age: u8,
    pub max_age: u8,
    /// `0` = sparkle animation (0..=3), `1` = heart, `2` = diamond, `3` = star.
    pub kind: u8,
}

impl Particle {
    pub const EMPTY: Self = Self {
        active: false,
        x: 0,
        y: 0,
        vx: 0,
        vy: 0,
        age: 0,
        max_age: 1,
        kind: 0,
    };

    pub fn sprite_frame(&self) -> usize {
        match self.kind {
            0 => {
                let stage = (self.age as usize * 4) / (self.max_age.max(1) as usize);
                match stage {
                    0 => tile_ids::SPR_FX_SPARKLE_0,
                    1 => tile_ids::SPR_FX_SPARKLE_1,
                    2 => tile_ids::SPR_FX_SPARKLE_2,
                    _ => tile_ids::SPR_FX_SPARKLE_3,
                }
            }
            1 => tile_ids::SPR_FX_CONFETTI_HEART,
            2 => tile_ids::SPR_FX_CONFETTI_DIAMOND,
            _ => tile_ids::SPR_FX_CONFETTI_STAR,
        }
    }
}

#[derive(Clone, Copy)]
pub struct PopupBadge {
    pub active: bool,
    pub frame_idx: usize,
    pub x: i32,
    pub y_fp: i32,
    pub timer: u8,
}

impl PopupBadge {
    pub const EMPTY: Self = Self {
        active: false,
        frame_idx: 0,
        x: 0,
        y_fp: 0,
        timer: 0,
    };
}

#[derive(Clone, Copy)]
pub struct ClearAnim {
    pub mask: ClearMask,
    pub timer: u8,
}

impl ClearAnim {
    pub const EMPTY: Self = Self {
        mask: ClearMask { rows: 0, cols: 0 },
        timer: 0,
    };

    pub fn is_active(&self) -> bool {
        self.timer > 0
    }

    pub fn stage(&self) -> usize {
        let elapsed = CLEAR_ANIM_DURATION.saturating_sub(self.timer);
        if elapsed < 5 {
            0
        } else if elapsed < 10 {
            1
        } else {
            2
        }
    }
}

pub struct FxState {
    pub particles: [Particle; MAX_PARTICLES],
    pub badge: PopupBadge,
    pub clear_anim: ClearAnim,
    pub shake_timer: u8,
    pub shake_mag: i32,
    pub invalid_wobble: u8,
    pub displayed_score: u32,
    pub rng: XorShift32,
    pub tick: u32,
}

impl FxState {
    pub fn new(seed: u32, initial_score: u32) -> Self {
        Self {
            particles: [Particle::EMPTY; MAX_PARTICLES],
            badge: PopupBadge::EMPTY,
            clear_anim: ClearAnim::EMPTY,
            shake_timer: 0,
            shake_mag: 0,
            invalid_wobble: 0,
            displayed_score: initial_score,
            rng: XorShift32::new(seed ^ 0xA5A5_1337),
            tick: 0,
        }
    }

    pub fn reset(&mut self, score: u32) {
        self.particles = [Particle::EMPTY; MAX_PARTICLES];
        self.badge = PopupBadge::EMPTY;
        self.clear_anim = ClearAnim::EMPTY;
        self.shake_timer = 0;
        self.shake_mag = 0;
        self.invalid_wobble = 0;
        self.displayed_score = score;
    }

    pub fn spawn_particle(&mut self, px: i32, py: i32, vx: i32, vy: i32, max_age: u8, kind: u8) {
        for slot in self.particles.iter_mut() {
            if !slot.active {
                *slot = Particle {
                    active: true,
                    x: px << 8,
                    y: py << 8,
                    vx,
                    vy,
                    age: 0,
                    max_age: max_age.max(4),
                    kind,
                };
                return;
            }
        }
    }

    pub fn trigger_invalid(&mut self) {
        self.invalid_wobble = 10;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn trigger_placement(
        &mut self,
        board_x: i32,
        board_y: i32,
        piece_cells: &[(u8, u8)],
        cursor_x: i8,
        cursor_y: i8,
        outcome: &PlaceOutcome,
        celebrate_new_best: bool,
    ) {
        // Gentle sparkles on placed piece corners.
        for (idx, &(cx, cy)) in piece_cells.iter().enumerate() {
            if idx >= 4 {
                break;
            }
            let px = board_x + (cursor_x as i32 + cx as i32) * 16 + 4;
            let py = board_y + (cursor_y as i32 + cy as i32) * 16 + 4;
            let vx = (self.rng.next_range(240) as i32) - 120;
            let vy = -((self.rng.next_range(160) as i32) + 80);
            self.spawn_particle(px, py, vx, vy, 18, 0);
        }

        if outcome.lines_cleared > 0 {
            self.clear_anim = ClearAnim {
                mask: outcome.cleared,
                timer: CLEAR_ANIM_DURATION,
            };

            let special_lines = outcome.pure_lines.saturating_add(outcome.rainbow_lines);

            // Cozy damped screen shake for multi-line / pure or full-bento / combo / all-clear.
            if outcome.all_clear || outcome.lines_cleared >= 3 || special_lines >= 2 {
                self.shake_timer = 14;
                self.shake_mag = 2;
            } else if outcome.lines_cleared >= 2 || special_lines >= 1 || outcome.new_combo >= 2 {
                self.shake_timer = 10;
                self.shake_mag = 1;
            }

            // Spawn celebratory sparkle & pastel confetti burst across cleared rows & cols.
            let mut spawned = 0usize;
            for gy in 0..8usize {
                for gx in 0..8usize {
                    if outcome.cleared.is_cell_clearing(gx, gy) && ((gx + gy) % 2 == 0) {
                        if spawned >= 16 {
                            break;
                        }
                        let px = board_x + gx as i32 * 16 + 4;
                        let py = board_y + gy as i32 * 16 + 4;
                        let vx = (self.rng.next_range(360) as i32) - 180;
                        let vy = -((self.rng.next_range(280) as i32) + 110);
                        let kind = if spawned.is_multiple_of(3) {
                            1 + (self.rng.next_range(3) as u8)
                        } else {
                            0
                        };
                        let life = 24 + (self.rng.next_range(12) as u8);
                        self.spawn_particle(px, py, vx, vy, life, kind);
                        spawned += 1;
                    }
                }
            }

            // Pick celebratory popup badge.
            let badge_frame = if outcome.all_clear {
                tile_ids::SPR_BADGE_CLEAR
            } else if celebrate_new_best {
                tile_ids::SPR_BADGE_BEST
            } else if outcome.lines_cleared >= 3 || special_lines >= 1 {
                tile_ids::SPR_BADGE_SUPER
            } else if outcome.new_combo >= 2 {
                tile_ids::SPR_BADGE_COMBO
            } else if outcome.lines_cleared == 2 {
                tile_ids::SPR_BADGE_GREAT
            } else {
                tile_ids::SPR_BADGE_NICE
            };

            self.badge = PopupBadge {
                active: true,
                frame_idx: badge_frame,
                x: board_x + 48,
                y_fp: (board_y + 54) << 8,
                timer: 52,
            };
        }
    }

    pub fn update(&mut self, target_score: u32) {
        self.tick = self.tick.wrapping_add(1);

        // Smooth rolling score counter.
        if self.displayed_score < target_score {
            let diff = target_score - self.displayed_score;
            let step = (diff / 6).max(1);
            self.displayed_score = (self.displayed_score + step).min(target_score);
        } else if self.displayed_score > target_score {
            self.displayed_score = target_score;
        }

        if self.clear_anim.timer > 0 {
            self.clear_anim.timer -= 1;
        }
        if self.shake_timer > 0 {
            self.shake_timer -= 1;
        }
        if self.invalid_wobble > 0 {
            self.invalid_wobble -= 1;
        }

        if self.badge.active {
            if self.badge.timer > 0 {
                self.badge.timer -= 1;
                self.badge.y_fp -= 96; // gentle upward float
            } else {
                self.badge.active = false;
            }
        }

        for p in self.particles.iter_mut() {
            if !p.active {
                continue;
            }
            p.age = p.age.saturating_add(1);
            if p.age >= p.max_age {
                p.active = false;
                continue;
            }
            p.x += p.vx;
            p.y += p.vy;
            p.vy += 12; // cozy gentle gravity
        }
    }

    pub fn update_title_ambient(&mut self) {
        self.tick = self.tick.wrapping_add(1);

        // Spawn gentle floating sparkles across the cozy title sky every ~26 frames.
        if self.tick.is_multiple_of(26) {
            let px = 16 + self.rng.next_range(208) as i32;
            let py = 128 + self.rng.next_range(16) as i32;
            let vx = (self.rng.next_range(80) as i32) - 40;
            let vy = -((self.rng.next_range(70) as i32) + 55);
            let kind = if self.rng.next_range(3) == 0 {
                1 + self.rng.next_range(3) as u8
            } else {
                0
            };
            self.spawn_particle(px, py, vx, vy, 60, kind);
        }

        for p in self.particles.iter_mut() {
            if !p.active {
                continue;
            }
            p.age = p.age.saturating_add(1);
            if p.age >= p.max_age {
                p.active = false;
                continue;
            }
            p.x += p.vx;
            p.y += p.vy;
        }
    }

    pub fn shake_offset(&self) -> (i32, i32) {
        if self.shake_timer == 0 {
            return (0, 0);
        }
        let m = self.shake_mag;
        match self.shake_timer % 4 {
            0 => (m, 0),
            1 => (-m, m),
            2 => (0, -m),
            _ => (m, -m),
        }
    }

    pub fn wobble_offset_x(&self) -> i32 {
        if self.invalid_wobble == 0 {
            return 0;
        }
        match self.invalid_wobble % 4 {
            0 | 1 => 2,
            _ => -2,
        }
    }
}
