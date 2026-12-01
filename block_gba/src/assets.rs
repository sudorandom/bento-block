//! Compile-time GBA asset imports (backgrounds, sprites, and 18157 Hz audio).

use agb::sound::mixer::SoundData;

agb::include_background_gfx!(
    pub mod backgrounds,
    "faf3e3",
    BG_TILES => "assets/bg_tiles.png",
    TITLE_BG => deduplicate "assets/title_bg.png",
);

agb::include_aseprite!(
    pub mod sprites,
    16x16 "assets/spr_ghost.png",
    8x8 "assets/spr_fx.png",
    32x16 "assets/spr_badges.png",
);

pub static BGM_SUNBEAM: SoundData = agb::include_wav!("assets/bgm_sunbeam.wav");
pub static BGM_MATCHA: SoundData = agb::include_wav!("assets/bgm_matcha.wav");
pub static BGM_MOONLIT: SoundData = agb::include_wav!("assets/bgm_moonlit.wav");
pub static BGM_PEBBLE: SoundData = agb::include_wav!("assets/bgm_pebble.wav");

pub static SFX_MOVE: SoundData = agb::include_wav!("assets/sfx_move.wav");
pub static SFX_SWITCH: SoundData = agb::include_wav!("assets/sfx_switch.wav");
pub static SFX_PLACE: SoundData = agb::include_wav!("assets/sfx_place.wav");
pub static SFX_INVALID: SoundData = agb::include_wav!("assets/sfx_invalid.wav");
pub static SFX_CLEAR1: SoundData = agb::include_wav!("assets/sfx_clear1.wav");
pub static SFX_CLEAR_MULTI: SoundData = agb::include_wav!("assets/sfx_clear_multi.wav");
pub static SFX_ALL_CLEAR: SoundData = agb::include_wav!("assets/sfx_all_clear.wav");
pub static SFX_GAMEOVER: SoundData = agb::include_wav!("assets/sfx_gameover.wav");
