#!/usr/bin/env python3
"""
Asset generator for Bento Block GBA (Cozy Pastel Retro theme).
Zero external dependencies — runs with stock /usr/bin/python3 (stdlib only).

Generates:
  - block_gba/assets/bg_tiles.png      (256x128, 32x16 tiles, 4bpp GBA palette safe)
  - block_gba/assets/title_bg.png      (240x160, 30x20 tiles, 4bpp GBA palette safe)
  - block_gba/assets/spr_ghost.png     (144x16, 9 frames of 16x16)
  - block_gba/assets/spr_fx.png        (64x8,   8 frames of 8x8)
  - block_gba/assets/spr_badges.png    (192x16, 6 frames of 32x16)
  - block_gba/assets/bgm_sunbeam.wav   (Track 0: Sunbeam, 18157 Hz, 16-bit mono PCM)
  - block_gba/assets/bgm_matcha.wav    (Track 1: Matcha,  18157 Hz, 16-bit mono PCM)
  - block_gba/assets/bgm_moonlit.wav   (Track 2: Moonlit, 18157 Hz, 16-bit mono PCM)
  - block_gba/assets/bgm_pebble.wav    (Track 3: Pebble,  18157 Hz, 16-bit mono PCM)
  - block_gba/assets/sfx_*.wav         (8 cozy tactile SFX, 18157 Hz, 16-bit mono PCM)
"""

from __future__ import annotations

import math
import os
import struct
import wave
import zlib
from typing import Dict, List, Optional, Sequence, Set, Tuple

RGBA = Tuple[int, int, int, int]

SCRIPT_DIR = os.path.dirname(os.path.abspath(__file__))
REPO_ROOT = os.path.dirname(SCRIPT_DIR)
ASSETS_DIR = os.path.join(REPO_ROOT, "block_gba", "assets")

SAMPLE_RATE = 18157


def hex_rgba(hex_str: str, a: int = 255) -> RGBA:
    s = hex_str.lstrip("#")
    return (int(s[0:2], 16), int(s[2:4], 16), int(s[4:6], 16), a)


# =============================================================================
# Master "Cozy Pastel Retro" Color Palette
# =============================================================================

TRANSPARENT: RGBA = (0, 0, 0, 0)

# Base UI & Cozy Paper/Wood Palette (exact 15 opaque colors = 1 GBA 4bpp palette!)
CREAM_BG      = hex_rgba("#FAF3E3")  # 1. Cream background
CREAM_CARD    = hex_rgba("#FFFBF2")  # 2. Warm cream card / specular / light font fg
LINEN         = hex_rgba("#F3E7D2")  # 3. Soft linen (cell A)
LATTE         = hex_rgba("#E7D7BC")  # 4. Soft latte (cell B)
SHADOW_RECESS = hex_rgba("#D5C1A3")  # 5. Recessed shadow
CARAMEL       = hex_rgba("#C59E7B")  # 6. Warm toasted caramel (frame mid)
BISCUIT       = hex_rgba("#DEC09E")  # 7. Soft biscuit (frame light)
WALNUT        = hex_rgba("#967259")  # 8. Warm walnut (frame shadow)
COCOA         = hex_rgba("#57413B")  # 9. Deep cocoa (outline & primary text)
SOFT_COCOA    = hex_rgba("#7D6157")  # 10. Soft cocoa (secondary text)
HONEY         = hex_rgba("#F6CA64")  # 11. Warm golden honey (glow / crown)
BUTTER_GLOW   = hex_rgba("#FCE7A2")  # 12. Soft butter glow
WHITE         = hex_rgba("#FFFFFF")  # 13. Cream sparkle white
CORAL_ACCENT  = hex_rgba("#EB8A7E")  # 14. Cozy coral accent (active highlight / combo)
SAGE_ACCENT   = hex_rgba("#87C9AE")  # 15. Soft sage accent
NORI          = hex_rgba("#384A42")  # Roasted seaweed dark charcoal-green (onigiri & nigiri wrap)

# 7 Cozy Pastel Block Color Families: (light, mid, shade, deep)
BLOCK_FAMILIES: List[Tuple[str, RGBA, RGBA, RGBA, RGBA]] = [
    ("peach_coral",    hex_rgba("#FBC4BC"), hex_rgba("#F29A8F"), hex_rgba("#D9786E"), hex_rgba("#B85C54")),
    ("mint_sage",      hex_rgba("#BCE8D5"), hex_rgba("#8AD1B5"), hex_rgba("#65B296"), hex_rgba("#4A8E76")),
    ("butter_lemon",   hex_rgba("#FDF0AE"), hex_rgba("#F4DA74"), hex_rgba("#D9BA52"), hex_rgba("#B59436")),
    ("sky_periwinkle", hex_rgba("#BEE0FA"), hex_rgba("#8BC0ED"), hex_rgba("#669CD0"), hex_rgba("#4A7CAD")),
    ("lavender_lilac", hex_rgba("#E0CCF7"), hex_rgba("#C1A0E8"), hex_rgba("#9F7CC9"), hex_rgba("#7E5CA8")),
    ("rose_berry",     hex_rgba("#F9C5DC"), hex_rgba("#EA97BC"), hex_rgba("#CA749B"), hex_rgba("#A6557A")),
    ("apricot_honey",  hex_rgba("#FCD8AE"), hex_rgba("#F3B374"), hex_rgba("#D69150"), hex_rgba("#B37136")),
]


# =============================================================================
# Minimal Zero-Dependency RGBA PNG Canvas & Writer
# =============================================================================

class Canvas:
    def __init__(self, width: int, height: int, fill: RGBA = TRANSPARENT) -> None:
        self.w = width
        self.h = height
        self.px: List[RGBA] = [fill] * (width * height)

    def set(self, x: int, y: int, color: RGBA) -> None:
        if 0 <= x < self.w and 0 <= y < self.h:
            self.px[y * self.w + x] = color

    def get(self, x: int, y: int) -> RGBA:
        if 0 <= x < self.w and 0 <= y < self.h:
            return self.px[y * self.w + x]
        return TRANSPARENT

    def fill_rect(self, x: int, y: int, w: int, h: int, color: RGBA) -> None:
        for yy in range(max(0, y), min(self.h, y + h)):
            row_off = yy * self.w
            for xx in range(max(0, x), min(self.w, x + w)):
                self.px[row_off + xx] = color

    def hline(self, x: int, y: int, length: int, color: RGBA) -> None:
        self.fill_rect(x, y, length, 1, color)

    def vline(self, x: int, y: int, length: int, color: RGBA) -> None:
        self.fill_rect(x, y, 1, length, color)

    def draw_pattern(
        self,
        ox: int,
        oy: int,
        rows: Sequence[str],
        cmap: Dict[str, RGBA],
    ) -> None:
        for dy, row in enumerate(rows):
            for dx, ch in enumerate(row):
                if ch in cmap:
                    col = cmap[ch]
                    if col[3] > 0:
                        self.set(ox + dx, oy + dy, col)
                elif ch == ".":
                    pass

    def write_png(self, path: str) -> None:
        raw = bytearray()
        for y in range(self.h):
            raw.append(0)  # Filter type 0 (None)
            row_start = y * self.w
            for x in range(self.w):
                r, g, b, a = self.px[row_start + x]
                raw.extend((r, g, b, a))

        def chunk(tag: bytes, data: bytes) -> bytes:
            crc = zlib.crc32(tag + data) & 0xFFFFFFFF
            return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", crc)

        ihdr = struct.pack(">IIBBBBB", self.w, self.h, 8, 6, 0, 0, 0)  # 8-bit RGBA
        idat = zlib.compress(bytes(raw), level=9)
        png = (
            b"\x89PNG\r\n\x1a\n"
            + chunk(b"IHDR", ihdr)
            + chunk(b"IDAT", idat)
            + chunk(b"IEND", b"")
        )
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "wb") as f:
            f.write(png)


# =============================================================================
# Custom Crisp 8x8 Pixel Bitmap Font (ASCII 32..=95)
# Each glyph is a 6-row x 5-col bitmap rendered at (ox+1, oy+1) inside 8x8.
# Leaves 1px right/bottom room so light-font +1,+1 drop shadow never clips!
# =============================================================================

FONT_5X6: Dict[str, List[str]] = {
    " ": [".....", ".....", ".....", ".....", ".....", "....."],
    "!": ["..#..", "..#..", "..#..", "..#..", ".....", "..#.."],
    '"': [".#.#.", ".#.#.", ".....", ".....", ".....", "....."],
    "#": [".#.#.", "#####", ".#.#.", ".#.#.", "#####", ".#.#."],
    "$": ["..#..", ".####", "#.#..", ".###.", "..#.#", "####."],
    "%": ["##..#", "##.#.", "..#..", ".#...", "#..##", "...##"],
    "&": [".##..", "#..#.", ".##..", "#.##.", "#..#.", ".##.#"],
    "'": ["..#..", "..#..", ".....", ".....", ".....", "....."],
    "(": ["..##.", ".#...", ".#...", ".#...", ".#...", "..##."],
    ")": [".##..", "...#.", "...#.", "...#.", "...#.", ".##.."],
    "*": [".....", "#.#.#", ".###.", "#####", ".###.", "#.#.#"],
    "+": [".....", "..#..", "..#..", "#####", "..#..", "..#.."],
    ",": [".....", ".....", ".....", ".....", "..#..", ".#..."],
    "-": [".....", ".....", "#####", ".....", ".....", "....."],
    ".": [".....", ".....", ".....", ".....", ".##..", ".##.."],
    "/": ["....#", "...#.", "..#..", ".#...", "#....", "....."],
    "0": [".###.", "#..##", "#.#.#", "##..#", "#...#", ".###."],
    "1": ["..#..", ".##..", "..#..", "..#..", "..#..", ".###."],
    "2": [".###.", "#...#", "...#.", "..#..", ".#...", "#####"],
    "3": ["####.", "....#", ".###.", "....#", "#...#", ".###."],
    "4": ["#..#.", "#..#.", "#..#.", "#####", "...#.", "...#."],
    "5": ["#####", "#....", "####.", "....#", "#...#", ".###."],
    "6": [".###.", "#....", "####.", "#...#", "#...#", ".###."],
    "7": ["#####", "....#", "...#.", "..#..", "..#..", "..#.."],
    "8": [".###.", "#...#", ".###.", "#...#", "#...#", ".###."],
    "9": [".###.", "#...#", ".####", "....#", "...#.", ".##.."],
    ":": [".....", "..#..", ".....", ".....", "..#..", "....."],
    ";": [".....", "..#..", ".....", ".....", "..#..", ".#..."],
    "<": ["...#.", "..#..", ".#...", "..#..", "...#.", "....."],
    "=": [".....", "#####", ".....", "#####", ".....", "....."],
    ">": [".#...", "..#..", "...#.", "..#..", ".#...", "....."],
    "?": [".###.", "#...#", "...#.", "..#..", ".....", "..#.."],
    "@": [".###.", "#...#", "#.###", "#.#.#", "#....", ".###."],
    "A": [".###.", "#...#", "#####", "#...#", "#...#", "#...#"],
    "B": ["####.", "#...#", "####.", "#...#", "#...#", "####."],
    "C": [".###.", "#...#", "#....", "#....", "#...#", ".###."],
    "D": ["####.", "#...#", "#...#", "#...#", "#...#", "####."],
    "E": ["#####", "#....", "####.", "#....", "#....", "#####"],
    "F": ["#####", "#....", "####.", "#....", "#....", "#...."],
    "G": [".###.", "#....", "#.###", "#...#", "#...#", ".###."],
    "H": ["#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
    "I": [".###.", "..#..", "..#..", "..#..", "..#..", ".###."],
    "J": ["..###", "...#.", "...#.", "#..#.", "#..#.", ".##.."],
    "K": ["#...#", "#..#.", "###..", "#..#.", "#...#", "#...#"],
    "L": ["#....", "#....", "#....", "#....", "#....", "#####"],
    "M": ["#...#", "##.##", "#.#.#", "#...#", "#...#", "#...#"],
    "N": ["#...#", "##..#", "#.#.#", "#..##", "#...#", "#...#"],
    "O": [".###.", "#...#", "#...#", "#...#", "#...#", ".###."],
    "P": ["####.", "#...#", "####.", "#....", "#....", "#...."],
    "Q": [".###.", "#...#", "#...#", "#.#.#", "#..#.", ".##.#"],
    "R": ["####.", "#...#", "####.", "#..#.", "#...#", "#...#"],
    "S": [".####", "#....", ".###.", "....#", "#...#", "####."],
    "T": ["#####", "..#..", "..#..", "..#..", "..#..", "..#.."],
    "U": ["#...#", "#...#", "#...#", "#...#", "#...#", ".###."],
    "V": ["#...#", "#...#", "#...#", "#...#", ".#.#.", "..#.."],
    "W": ["#...#", "#...#", "#...#", "#.#.#", "##.##", "#...#"],
    "X": ["#...#", ".#.#.", "..#..", ".#.#.", "#...#", "#...#"],
    "Y": ["#...#", "#...#", ".#.#.", "..#..", "..#..", "..#.."],
    "Z": ["#####", "...#.", "..#..", ".#...", "#....", "#####"],
    "[": [".###.", ".#...", ".#...", ".#...", ".#...", ".###."],
    "\\": ["#....", ".#...", "..#..", "...#.", "....#", "....."],
    "]": [".###.", "...#.", "...#.", "...#.", "...#.", ".###."],
    "^": ["..#..", ".#.#.", "#...#", ".....", ".....", "....."],
    "_": [".....", ".....", ".....", ".....", ".....", "#####"],
}

# Compact 4x5 font for 32x16 sprite badges ("NICE!", "GREAT!", "SUPER!", "CLEAR!", "COMBO!", "BEST!")
BADGE_FONT_4X5: Dict[str, List[str]] = {
    "A": [".##.", "#..#", "####", "#..#", "#..#"],
    "B": ["###.", "#..#", "###.", "#..#", "###."],
    "C": [".###", "#...", "#...", "#...", ".###"],
    "E": ["####", "#...", "###.", "#...", "####"],
    "G": [".###", "#...", "#.##", "#..#", ".###"],
    "I": ["###", ".#.", ".#.", ".#.", "###"],
    "L": ["#...", "#...", "#...", "#...", "####"],
    "M": ["#...#", "##.##", "#.#.#", "#...#", "#...#"],
    "N": ["#..#", "##.#", "#.##", "#..#", "#..#"],
    "O": [".##.", "#..#", "#..#", "#..#", ".##."],
    "P": ["###.", "#..#", "###.", "#...", "#..."],
    "R": ["###.", "#..#", "###.", "#.#.", "#..#"],
    "S": [".###", "#...", ".##.", "...#", "###."],
    "T": ["###", ".#.", ".#.", ".#.", ".#."],
    "U": ["#..#", "#..#", "#..#", "#..#", ".##."],
    "!": ["#", "#", "#", ".", "#"],
}


# =============================================================================
# Reusable Block & Motif Drawing Helpers
# =============================================================================

def draw_block_16x16(canvas: Canvas, ox: int, oy: int, color_idx: int) -> None:
    """
    Draw a 16x16 cozy, low-noise bento food block tile. Each tile keeps a unified pastel
    pillow silhouette (no harsh internal dark outlines) with subtle bento food textures so
    8x8 rows, columns, and matching single-food lines read cleanly at a glance:
      0 (peach_coral):    Salmon Nigiri / Sashimi (marbled coral salmon + nori/rice base)
      1 (mint_sage):      Edamame / Matcha (calm mint cushion with soft twin bean puffs)
      2 (butter_lemon):   Tamagoyaki (fluffy yellow omelette with two gentle horizontal layers)
      3 (sky_periwinkle): Onigiri (soft sky-blue cushion with subtle rice peak & nori tab)
      4 (lavender_lilac): Taro / Sweet Potato (soft purple cushion with pale lilac coin & sesame)
      5 (rose_berry):     Narutomaki (soft rose cushion with gentle pastel pink swirl)
      6 (apricot_honey):  Carrot Slice (warm apricot cushion with subtle carved petal sheen)
    """
    _, light, mid, shade, deep = BLOCK_FAMILIES[color_idx]

    cmap: Dict[str, RGBA] = {
        "o": COCOA,
        "w": WHITE,
        "c": CREAM_CARD,
        "r": LINEN,
        "l": light,
        "m": mid,
        "s": shade,
        "d": deep,
        "n": NORI,
    }

    if color_idx == 0:
        # Salmon Sashimi / Nigiri: diagonal cream marbling on coral salmon + tidy nori/rice base
        art = [
            ".oooooooooooooo.",
            "odlllllllllllldo",
            "olwwlmlclmmlclmo",
            "olwmmlclmmlclmmo",
            "olmmlclmmlclmmmo",
            "olmlclmmlclmmmso",
            "ommclmmlclmmmmso",
            "ommmmlclmmmmmsso",
            "ommmmmmmmmmmmsso",
            "osssssonnnosssso",
            "odddddonnnoddddo",
            "occccconnnocccco",
            "ocwccconnnoccwco",
            "occccconnnocccco",
            "orrrcconnnoccrro",
            ".oooooooooooooo.",
        ]
    elif color_idx == 1:
        # Simple Edamame / Matcha Cushion: calm mint block with two soft plump edamame puffs
        art = [
            ".oooooooooooooo.",
            "odlllllllllllldo",
            "olwwlllllllllmso",
            "olwmmmmmmmmmmmso",
            "olmmllmmmmllmmso",
            "olmcllmmmlclmmso",
            "olmmmmmmmmmmmmso",
            "olmmssmmmmssmmso",
            "olmmmmmmmmmmmmso",
            "olmmmmllmmmmmmso",
            "olmmmcllmmmmmmso",
            "olmmmmmmmmmmmmso",
            "ommmmmssmmmmmmdo",
            "ossssssssssssddo",
            "oddddddddddddddo",
            ".oooooooooooooo.",
        ]
    elif color_idx == 2:
        # Simple Tamagoyaki: fluffy butter-yellow block with two soft horizontal omelette layers
        art = [
            ".oooooooooooooo.",
            "odlllllllllllldo",
            "olwwlllllllllmso",
            "olwmmmmmmmmmmmso",
            "olmmmmmmmmmmmmso",
            "olmmssssssssmmso",
            "olmmllllllllmmso",
            "olmmmmmmmmmmmmso",
            "olmmmmmmmmmmmmso",
            "olmmssssssssmmso",
            "olmmllllllllmmso",
            "olmmmmmmmmmmmmso",
            "ommmmmmmmmmmmmdo",
            "ossssssssssssddo",
            "oddddddddddddddo",
            ".oooooooooooooo.",
        ]
    elif color_idx == 3:
        # Simple Onigiri Cue: calm sky-blue pillow with subtle light triangle sheen & nori base tab
        art = [
            ".oooooooooooooo.",
            "odlllllllllllldo",
            "olwwlllllllllmso",
            "olwmmmmllmmmmmso",
            "olmmmmcllcmmmmso",
            "olmmmcllllcmmmso",
            "olmmcllllllcmmso",
            "olmmllllllllmmso",
            "olmmllllllllmmso",
            "olmmlssddsslmmso",
            "olmmmddddddmmmso",
            "olmmmddddddmmmso",
            "ommmmddddddmmmdo",
            "ossssssssssssddo",
            "oddddddddddddddo",
            ".oooooooooooooo.",
        ]
    elif color_idx == 4:
        # Simple Taro / Sweet Potato: soft lavender cushion with pale circular center & tiny sesame
        art = [
            ".oooooooooooooo.",
            "odlllllllllllldo",
            "olwwlllllllllmso",
            "olwmmmmmmmmmmmso",
            "olmmmllllllmmmso",
            "olmmllclclllmmso",
            "olmmlclllcllmmso",
            "olmmlclslcllmmso",
            "olmmllllllllmmso",
            "olmmllslclllmmso",
            "olmmmllllllmmmso",
            "olmmmmssssmmmmso",
            "ommmmmmmmmmmmmdo",
            "ossssssssssssddo",
            "oddddddddddddddo",
            ".oooooooooooooo.",
        ]
    elif color_idx == 5:
        # Simple Narutomaki: soft rose cushion with gentle pastel center & calm pink swirl
        art = [
            ".oooooooooooooo.",
            "odlllllllllllldo",
            "olwwlllllllllmso",
            "olwmmccccccmmmso",
            "olmmccssssccmmso",
            "olmmcsccccscmmso",
            "olmmcscsscscmmso",
            "olmmcscsccscmmso",
            "olmmcsccccscmmso",
            "olmmccssssccmmso",
            "olmmmccccccmmmso",
            "olmmmmmmmmmmmmso",
            "ommmmmmmmmmmmmdo",
            "ossssssssssssddo",
            "oddddddddddddddo",
            ".oooooooooooooo.",
        ]
    else:
        # Simple Carrot Slice: warm apricot cushion with subtle tonal 4-petal dimples
        art = [
            ".oooooooooooooo.",
            "odlllllllllllldo",
            "olwwlllllllllmso",
            "olwmmmmmmmmmmmso",
            "olmmmllmmllmmmso",
            "olmmllsmmsllmmso",
            "olmmmlmllmllmmso",
            "olmmmslcllsmmmso",
            "olmmmlmllmllmmso",
            "olmmllsmmsllmmso",
            "olmmmllmmllmmmso",
            "olmmmmmmmmmmmmso",
            "ommmmmmmmmmmmmdo",
            "ossssssssssssddo",
            "oddddddddddddddo",
            ".oooooooooooooo.",
        ]

    assert len(art) == 16 and all(len(row) == 16 for row in art), f"bad 16x16 art for {color_idx}"
    canvas.draw_pattern(ox, oy, art, cmap)


def draw_mini_block_8x8(canvas: Canvas, ox: int, oy: int, color_idx: int) -> None:
    """Draw a clean, low-noise 8x8 mini pastel bento block for the 3-piece side tray."""
    _, light, mid, shade, deep = BLOCK_FAMILIES[color_idx]

    cmap: Dict[str, RGBA] = {
        "o": COCOA,
        "c": CREAM_CARD,
        "l": light,
        "m": mid,
        "s": shade,
        "d": deep,
        "n": NORI,
    }

    if color_idx == 0:
        # Mini Salmon Sashimi
        art = [
            ".oooooo.",
            "olclclmo",
            "omlclmso",
            "ommmmsso",
            "osonnoso",
            "oconnoco",
            "osonnoso",
            ".oooooo.",
        ]
    elif color_idx == 1:
        # Mini Edamame / Mint
        art = [
            ".oooooo.",
            "olllllmo",
            "olclmlso",
            "olmmmlso",
            "ommlclso",
            "ommmmmso",
            "osssssdo",
            ".oooooo.",
        ]
    elif color_idx == 2:
        # Mini Tamagoyaki
        art = [
            ".oooooo.",
            "olclllmo",
            "omssssmo",
            "olllllso",
            "omssssso",
            "ommmmmso",
            "osssssdo",
            ".oooooo.",
        ]
    elif color_idx == 3:
        # Mini Onigiri Cue
        art = [
            ".oooooo.",
            "olllllmo",
            "olcllmso",
            "ollllmso",
            "omdddmso",
            "omdddmso",
            "osssssdo",
            ".oooooo.",
        ]
    elif color_idx == 4:
        # Mini Taro
        art = [
            ".oooooo.",
            "olllllmo",
            "olclllso",
            "olllmlso",
            "ollllmso",
            "ommmmmso",
            "osssssdo",
            ".oooooo.",
        ]
    elif color_idx == 5:
        # Mini Narutomaki
        art = [
            ".oooooo.",
            "olllllmo",
            "olccclso",
            "olcscmso",
            "olccclso",
            "ommmmmso",
            "osssssdo",
            ".oooooo.",
        ]
    else:
        # Mini Carrot Slice
        art = [
            ".oooooo.",
            "olllllmo",
            "olclmlso",
            "ommsmmso",
            "omlmmlso",
            "ommmmmso",
            "osssssdo",
            ".oooooo.",
        ]

    assert len(art) == 8 and all(len(row) == 8 for row in art), f"bad 8x8 art for {color_idx}"
    canvas.draw_pattern(ox, oy, art, cmap)


# =============================================================================
# 1. bg_tiles.png (256x128 = 32 cols x 16 rows)
# =============================================================================

def generate_bg_tiles() -> Canvas:
    c = Canvas(256, 128, TRANSPARENT)

    # -------------------------------------------------------------------------
    # Rows 0..=1: 16x16 (2x2 tile) metasprites
    # -------------------------------------------------------------------------

    # Cols 0..14: 7 Pastel Blocks
    for i in range(7):
        draw_block_16x16(c, i * 16, 0, i)

    # Cols 14..16 (x=112..128): Empty Board Cell A (Soft Linen #F3E7D2)
    ox = 14 * 8
    c.fill_rect(ox, 0, 16, 16, LINEN)
    c.hline(ox, 0, 16, LATTE)
    c.vline(ox, 0, 16, LATTE)
    c.hline(ox + 1, 1, 14, SHADOW_RECESS)
    c.vline(ox + 1, 1, 14, SHADOW_RECESS)
    c.fill_rect(ox + 2, 2, 13, 13, LINEN)
    c.hline(ox + 2, 14, 13, CREAM_CARD)
    c.vline(ox + 14, 2, 13, CREAM_CARD)
    c.hline(ox, 15, 16, LATTE)
    c.vline(ox + 15, 0, 16, LATTE)
    # Subtle soft recessed corner dot
    c.set(ox + 2, 2, LATTE)

    # Cols 16..18 (x=128..144): Empty Board Cell B (Soft Latte #E7D7BC)
    ox = 16 * 8
    c.fill_rect(ox, 0, 16, 16, LATTE)
    c.hline(ox, 0, 16, SHADOW_RECESS)
    c.vline(ox, 0, 16, SHADOW_RECESS)
    c.hline(ox + 1, 1, 14, SHADOW_RECESS)
    c.vline(ox + 1, 1, 14, SHADOW_RECESS)
    c.fill_rect(ox + 2, 2, 13, 13, LATTE)
    c.hline(ox + 2, 14, 13, LINEN)
    c.vline(ox + 14, 2, 13, LINEN)
    c.hline(ox, 15, 16, SHADOW_RECESS)
    c.vline(ox + 15, 0, 16, SHADOW_RECESS)
    c.set(ox + 2, 2, SHADOW_RECESS)

    # Cols 18..20 (x=144..160): Pre-clear Golden Glow Empty Cell
    ox = 18 * 8
    c.fill_rect(ox, 0, 16, 16, BUTTER_GLOW)
    c.hline(ox, 0, 16, HONEY)
    c.hline(ox, 15, 16, HONEY)
    c.vline(ox, 0, 16, HONEY)
    c.vline(ox + 15, 0, 16, HONEY)
    c.fill_rect(ox + 2, 2, 12, 12, CREAM_CARD)
    c.fill_rect(ox + 3, 3, 10, 10, BUTTER_GLOW)
    # Warm golden inner shimmer corners
    for dx, dy in ((2, 2), (13, 2), (2, 13), (13, 13)):
        c.set(ox + dx, oy := dy, HONEY)
    # Tiny white sparkle in center
    c.set(ox + 7, 7, WHITE)
    c.set(ox + 8, 7, WHITE)
    c.set(ox + 7, 8, WHITE)
    c.set(ox + 8, 8, WHITE)
    c.set(ox + 7, 6, CREAM_CARD)
    c.set(ox + 8, 9, CREAM_CARD)

    # Cols 20..22 (x=160..176): Pre-clear Golden Glow Filled Cell
    ox = 20 * 8
    c.hline(ox + 1, 0, 14, COCOA)
    c.hline(ox + 1, 15, 14, COCOA)
    c.vline(ox, 1, 14, COCOA)
    c.vline(ox + 15, 1, 14, COCOA)
    c.fill_rect(ox + 1, 1, 14, 14, HONEY)
    c.hline(ox + 1, 1, 14, WHITE)
    c.vline(ox + 1, 1, 14, WHITE)
    c.hline(ox + 2, 2, 12, BUTTER_GLOW)
    c.vline(ox + 2, 2, 12, BUTTER_GLOW)
    c.hline(ox + 2, 13, 12, CARAMEL)
    c.vline(ox + 13, 2, 12, CARAMEL)
    c.hline(ox + 1, 14, 14, WALNUT)
    c.vline(ox + 14, 1, 14, WALNUT)
    # Luminous center starburst
    star = [
        "...w...",
        "..www..",
        ".wwbww.",
        "wwwbwww",
        ".wwbww.",
        "..www..",
        "...w...",
    ]
    c.draw_pattern(ox + 4, 4, star, {"w": WHITE, "b": CREAM_CARD})

    # Cols 22..24 (x=176..192): Line-Clear Anim Frame 0 (bright starburst flash)
    ox = 22 * 8
    c.fill_rect(ox + 1, 1, 14, 14, BUTTER_GLOW)
    c.fill_rect(ox + 2, 2, 12, 12, CREAM_CARD)
    c.fill_rect(ox + 4, 4, 8, 8, WHITE)
    # Golden rays extending to edges
    for k in range(16):
        c.set(ox + k, 7, WHITE if 2 <= k <= 13 else HONEY)
        c.set(ox + k, 8, WHITE if 2 <= k <= 13 else HONEY)
        c.set(ox + 7, k, WHITE if 2 <= k <= 13 else HONEY)
        c.set(ox + 8, k, WHITE if 2 <= k <= 13 else HONEY)
    for d in (2, 3, 12, 13):
        c.set(ox + d, d, HONEY)
        c.set(ox + d, 15 - d, HONEY)
    c.set(ox + 1, 1, TRANSPARENT)
    c.set(ox + 14, 1, TRANSPARENT)
    c.set(ox + 1, 14, TRANSPARENT)
    c.set(ox + 14, 14, TRANSPARENT)

    # Cols 24..26 (x=192..208): Line-Clear Anim Frame 1 (shrinking 10x10 sparkle puff)
    ox = 24 * 8
    puff = [
        "....hh....",
        "..hbbbbh..",
        ".hbccccbh.",
        ".bcwwwwcb.",
        "hbcwwwwcbh",
        "hbcwwwwcbh",
        ".bcwwwwcb.",
        ".hbccccbh.",
        "..hbbbbh..",
        "....hh....",
    ]
    c.draw_pattern(
        ox + 3, 3, puff,
        {"h": HONEY, "b": BUTTER_GLOW, "c": CREAM_CARD, "w": WHITE},
    )
    # 4 little coral/honey confetti sparks around puff
    c.set(ox + 2, 2, CORAL_ACCENT)
    c.set(ox + 13, 2, HONEY)
    c.set(ox + 2, 13, HONEY)
    c.set(ox + 13, 13, CORAL_ACCENT)

    # Cols 26..28 (x=208..224): Line-Clear Anim Frame 2 (tiny 4x4 cozy twinkle dots)
    ox = 26 * 8
    twinkle = [
        "..w..",
        ".wbw.",
        "wbhbw",
        ".wbw.",
        "..w..",
    ]
    c.draw_pattern(ox + 5, 5, twinkle, {"w": WHITE, "b": BUTTER_GLOW, "h": HONEY})
    c.set(ox + 3, 3, CREAM_CARD)
    c.set(ox + 12, 4, BUTTER_GLOW)
    c.set(ox + 4, 12, BUTTER_GLOW)
    c.set(ox + 12, 12, CREAM_CARD)

    # Cols 28..30 (x=224..240): Cozy warm gingham/polka-dot wallpaper 2x2 pattern
    ox = 28 * 8
    c.fill_rect(ox, 0, 16, 16, CREAM_BG)
    # Subtle soft warm polka dots & delicate gingham weave in LINEN
    for y in range(16):
        for x in range(16):
            if (x == 3 and y == 3) or (x == 4 and y == 3) or (x == 3 and y == 4) or (x == 4 and y == 4):
                c.set(ox + x, y, LINEN)
            elif (x == 11 and y == 11) or (x == 12 and y == 11) or (x == 11 and y == 12) or (x == 12 and y == 12):
                c.set(ox + x, y, LINEN)
            elif (x == 11 and y == 3) or (x == 3 and y == 11):
                c.set(ox + x, y, CREAM_CARD)

    # Cols 30..32 (x=240..256): Soft solid warm cream (#FAF3E3) 2x2
    c.fill_rect(30 * 8, 0, 16, 16, CREAM_BG)

    # -------------------------------------------------------------------------
    # Row 2 (y = 16): 8x8 tiles
    # -------------------------------------------------------------------------
    ry = 2 * 8

    # Cols 0..=6: 7 mini 8x8 cozy beveled pastel blocks
    for i in range(7):
        draw_mini_block_8x8(c, i * 8, ry, i)

    # Col 7: mini empty tray cell dot (#E7D7BC subtle dot on #FFFBF2)
    ox = 7 * 8
    c.fill_rect(ox, ry, 8, 8, CREAM_CARD)
    c.fill_rect(ox + 3, ry + 3, 2, 2, LATTE)

    # Cols 8..=16: 9-slice Cozy Wooden Board Frame (TL, T, TR, L, C, R, BL, B, BR)
    # Crafted in BISCUIT / CARAMEL / WALNUT with COCOA rounded outer border
    def draw_wood_9slice() -> None:
        base_col = 8
        # TL (col 8)
        ox = (base_col + 0) * 8
        c.fill_rect(ox, ry, 8, 8, CARAMEL)
        c.set(ox + 0, ry + 0, TRANSPARENT)
        c.set(ox + 1, ry + 0, TRANSPARENT)
        c.set(ox + 0, ry + 1, TRANSPARENT)
        c.hline(ox + 2, ry + 0, 6, COCOA)
        c.vline(ox + 0, ry + 2, 6, COCOA)
        c.set(ox + 1, ry + 1, COCOA)
        c.hline(ox + 2, ry + 1, 6, BISCUIT)
        c.vline(ox + 1, ry + 2, 6, BISCUIT)
        c.set(ox + 2, ry + 2, CREAM_CARD)  # subtle warm wood glint
        c.hline(ox + 5, ry + 5, 3, WALNUT)
        c.vline(ox + 5, ry + 5, 3, WALNUT)
        c.fill_rect(ox + 6, ry + 6, 2, 2, COCOA)
        c.set(ox + 7, ry + 7, SHADOW_RECESS)

        # T (col 9)
        ox = (base_col + 1) * 8
        c.fill_rect(ox, ry, 8, 8, CARAMEL)
        c.hline(ox, ry + 0, 8, COCOA)
        c.hline(ox, ry + 1, 8, BISCUIT)
        c.hline(ox, ry + 2, 8, BISCUIT)
        c.hline(ox, ry + 5, 8, WALNUT)
        c.hline(ox, ry + 6, 8, COCOA)
        c.hline(ox, ry + 7, 8, SHADOW_RECESS)
        # Subtle wood grain highlight
        c.hline(ox + 2, ry + 3, 3, BISCUIT)

        # TR (col 10)
        ox = (base_col + 2) * 8
        c.fill_rect(ox, ry, 8, 8, CARAMEL)
        c.set(ox + 7, ry + 0, TRANSPARENT)
        c.set(ox + 6, ry + 0, TRANSPARENT)
        c.set(ox + 7, ry + 1, TRANSPARENT)
        c.hline(ox + 0, ry + 0, 6, COCOA)
        c.vline(ox + 7, ry + 2, 6, COCOA)
        c.set(ox + 6, ry + 1, COCOA)
        c.hline(ox + 0, ry + 1, 6, BISCUIT)
        c.vline(ox + 6, ry + 2, 6, WALNUT)
        c.hline(ox + 0, ry + 5, 3, WALNUT)
        c.vline(ox + 2, ry + 5, 3, WALNUT)
        c.fill_rect(ox + 0, ry + 6, 2, 2, COCOA)
        c.set(ox + 0, ry + 7, SHADOW_RECESS)

        # L (col 11)
        ox = (base_col + 3) * 8
        c.fill_rect(ox, ry, 8, 8, CARAMEL)
        c.vline(ox + 0, ry, 8, COCOA)
        c.vline(ox + 1, ry, 8, BISCUIT)
        c.vline(ox + 2, ry, 8, BISCUIT)
        c.vline(ox + 5, ry, 8, WALNUT)
        c.vline(ox + 6, ry, 8, COCOA)
        c.vline(ox + 7, ry, 8, SHADOW_RECESS)

        # Center (col 12)
        ox = (base_col + 4) * 8
        c.fill_rect(ox, ry, 8, 8, CARAMEL)

        # R (col 13)
        ox = (base_col + 5) * 8
        c.fill_rect(ox, ry, 8, 8, CARAMEL)
        c.vline(ox + 7, ry, 8, COCOA)
        c.vline(ox + 6, ry, 8, WALNUT)
        c.vline(ox + 5, ry, 8, WALNUT)
        c.vline(ox + 2, ry, 8, BISCUIT)
        c.vline(ox + 1, ry, 8, COCOA)
        c.vline(ox + 0, ry, 8, SHADOW_RECESS)

        # BL (col 14)
        ox = (base_col + 6) * 8
        c.fill_rect(ox, ry, 8, 8, CARAMEL)
        c.set(ox + 0, ry + 7, TRANSPARENT)
        c.set(ox + 1, ry + 7, TRANSPARENT)
        c.set(ox + 0, ry + 6, TRANSPARENT)
        c.hline(ox + 2, ry + 7, 6, COCOA)
        c.vline(ox + 0, ry + 0, 6, COCOA)
        c.set(ox + 1, ry + 6, COCOA)
        c.vline(ox + 1, ry + 0, 6, BISCUIT)
        c.hline(ox + 2, ry + 6, 6, WALNUT)
        c.hline(ox + 5, ry + 2, 3, BISCUIT)
        c.vline(ox + 5, ry + 0, 3, WALNUT)
        c.fill_rect(ox + 6, ry + 0, 2, 2, COCOA)
        c.set(ox + 7, ry + 0, SHADOW_RECESS)

        # B (col 15)
        ox = (base_col + 7) * 8
        c.fill_rect(ox, ry, 8, 8, CARAMEL)
        c.hline(ox, ry + 7, 8, COCOA)
        c.hline(ox, ry + 6, 8, WALNUT)
        c.hline(ox, ry + 5, 8, WALNUT)
        c.hline(ox, ry + 2, 8, BISCUIT)
        c.hline(ox, ry + 1, 8, COCOA)
        c.hline(ox, ry + 0, 8, SHADOW_RECESS)

        # BR (col 16)
        ox = (base_col + 8) * 8
        c.fill_rect(ox, ry, 8, 8, CARAMEL)
        c.set(ox + 7, ry + 7, TRANSPARENT)
        c.set(ox + 6, ry + 7, TRANSPARENT)
        c.set(ox + 7, ry + 6, TRANSPARENT)
        c.hline(ox + 0, ry + 7, 6, COCOA)
        c.vline(ox + 7, ry + 0, 6, COCOA)
        c.set(ox + 6, ry + 6, COCOA)
        c.hline(ox + 0, ry + 6, 6, WALNUT)
        c.vline(ox + 6, ry + 0, 6, WALNUT)
        c.hline(ox + 0, ry + 2, 3, BISCUIT)
        c.vline(ox + 2, ry + 0, 3, BISCUIT)
        c.fill_rect(ox + 0, ry + 0, 2, 2, COCOA)
        c.set(ox + 0, ry + 0, SHADOW_RECESS)

    draw_wood_9slice()

    # Cols 17..=25: 9-slice Warm Cream UI Card (TL, T, TR, L, Center, R, BL, B, BR)
    def draw_card_9slice(
        tiles_xy: Sequence[Tuple[int, int]],
        border_col: RGBA,
        inner_accent: RGBA,
        shadow_col: RGBA,
        fill_col: RGBA,
    ) -> None:
        # 0:TL, 1:T, 2:TR, 3:L, 4:C, 5:R, 6:BL, 7:B, 8:BR
        # TL
        ox, oy = tiles_xy[0]
        c.fill_rect(ox, oy, 8, 8, fill_col)
        c.set(ox + 0, oy + 0, TRANSPARENT)
        c.set(ox + 1, oy + 0, TRANSPARENT)
        c.set(ox + 0, oy + 1, TRANSPARENT)
        c.hline(ox + 2, oy + 0, 6, border_col)
        c.vline(ox + 0, oy + 2, 6, border_col)
        c.set(ox + 1, oy + 1, border_col)
        c.hline(ox + 2, oy + 1, 6, inner_accent)
        c.vline(ox + 1, oy + 2, 6, inner_accent)

        # T
        ox, oy = tiles_xy[1]
        c.fill_rect(ox, oy, 8, 8, fill_col)
        c.hline(ox, oy + 0, 8, border_col)
        c.hline(ox, oy + 1, 8, inner_accent)

        # TR
        ox, oy = tiles_xy[2]
        c.fill_rect(ox, oy, 8, 8, fill_col)
        c.set(ox + 7, oy + 0, TRANSPARENT)
        c.set(ox + 6, oy + 0, TRANSPARENT)
        c.set(ox + 7, oy + 1, TRANSPARENT)
        c.hline(ox + 0, oy + 0, 6, border_col)
        c.vline(ox + 7, oy + 2, 6, border_col)
        c.set(ox + 6, oy + 1, border_col)
        c.hline(ox + 0, oy + 1, 6, inner_accent)
        c.vline(ox + 6, oy + 2, 6, inner_accent)

        # L
        ox, oy = tiles_xy[3]
        c.fill_rect(ox, oy, 8, 8, fill_col)
        c.vline(ox + 0, oy, 8, border_col)
        c.vline(ox + 1, oy, 8, inner_accent)

        # Center
        ox, oy = tiles_xy[4]
        c.fill_rect(ox, oy, 8, 8, fill_col)

        # R
        ox, oy = tiles_xy[5]
        c.fill_rect(ox, oy, 8, 8, fill_col)
        c.vline(ox + 7, oy, 8, border_col)
        c.vline(ox + 6, oy, 8, inner_accent)

        # BL
        ox, oy = tiles_xy[6]
        c.fill_rect(ox, oy, 8, 8, fill_col)
        c.set(ox + 0, oy + 7, TRANSPARENT)
        c.set(ox + 1, oy + 7, TRANSPARENT)
        c.set(ox + 0, oy + 6, TRANSPARENT)
        c.hline(ox + 2, oy + 7, 6, border_col)
        c.vline(ox + 0, oy + 0, 6, border_col)
        c.set(ox + 1, oy + 6, border_col)
        c.hline(ox + 2, oy + 6, 6, shadow_col)
        c.vline(ox + 1, oy + 0, 6, inner_accent)

        # B
        ox, oy = tiles_xy[7]
        c.fill_rect(ox, oy, 8, 8, fill_col)
        c.hline(ox, oy + 7, 8, border_col)
        c.hline(ox, oy + 6, 8, shadow_col)

        # BR
        ox, oy = tiles_xy[8]
        c.fill_rect(ox, oy, 8, 8, fill_col)
        c.set(ox + 7, oy + 7, TRANSPARENT)
        c.set(ox + 6, oy + 7, TRANSPARENT)
        c.set(ox + 7, oy + 6, TRANSPARENT)
        c.hline(ox + 0, oy + 7, 6, border_col)
        c.vline(ox + 7, oy + 0, 6, border_col)
        c.set(ox + 6, oy + 6, border_col)
        c.hline(ox + 0, oy + 6, 6, shadow_col)
        c.vline(ox + 6, oy + 0, 6, inner_accent)

    draw_card_9slice(
        [(col * 8, ry) for col in range(17, 26)],
        border_col=CARAMEL,
        inner_accent=WHITE,
        shadow_col=LATTE,
        fill_col=CREAM_CARD,
    )

    # Cols 26..=31 (Row 2) + Cols 0..=2 (Row 3): Active Tray Highlight 9-slice
    draw_card_9slice(
        [(col * 8, 2 * 8) for col in range(26, 32)] + [(col * 8, 3 * 8) for col in range(0, 3)],
        border_col=COCOA,
        inner_accent=CORAL_ACCENT,
        shadow_col=HONEY,
        fill_col=CREAM_CARD,
    )

    # -------------------------------------------------------------------------
    # Row 3 (y = 24): Icons, badges, fills
    # -------------------------------------------------------------------------
    r3y = 3 * 8

    # Col 3: Golden Crown icon (8x8)
    crown = [
        "........",
        ".c....c.",
        "chc..chc",
        "chhcchhc",
        "chhrbhhc",
        "chhhhhhc",
        ".cccccc.",
        "........",
    ]
    c.draw_pattern(
        3 * 8, r3y, crown,
        {"c": COCOA, "h": HONEY, "b": BUTTER_GLOW, "r": CORAL_ACCENT},
    )

    # Col 4: Cozy Heart icon (8x8)
    heart = [
        "........",
        ".cc..cc.",
        "crwccrrc",
        "crrrrrrc",
        "crrrrrrc",
        ".crrrrc.",
        "..crrc..",
        "...cc...",
    ]
    c.draw_pattern(
        4 * 8, r3y, heart,
        {"c": COCOA, "r": CORAL_ACCENT, "w": CREAM_CARD},
    )

    # Col 5: Sparkle Star icon (8x8)
    star8 = [
        "...c....",
        "..chc...",
        ".chwhc..",
        "chwwwhc.",
        ".chwhc..",
        "..chc...",
        "...c....",
        "........",
    ]
    c.draw_pattern(
        5 * 8, r3y, star8,
        {"c": CARAMEL, "h": HONEY, "w": WHITE},
    )

    # Col 6: Streak Pip ON (warm coral/gold filled dot, 8x8)
    pip_on = [
        "........",
        "..cccc..",
        ".crwwrc.",
        ".crrrrc.",
        ".crrrrc.",
        ".chhhhc.",
        "..cccc..",
        "........",
    ]
    c.draw_pattern(
        6 * 8, r3y, pip_on,
        {"c": COCOA, "r": CORAL_ACCENT, "h": HONEY, "w": CREAM_CARD},
    )

    # Col 7: Streak Pip OFF (soft linen empty ring, 8x8)
    pip_off = [
        "........",
        "..ssss..",
        ".slllls.",
        ".sl..ls.",
        ".sl..ls.",
        ".slllls.",
        "..ssss..",
        "........",
    ]
    c.draw_pattern(
        7 * 8, r3y, pip_off,
        {"s": SHADOW_RECESS, "l": LATTE},
    )

    # Col 8: L shoulder keycap icon (8x8)
    key_l = [
        ".cccccc.",
        "cwwwwwwc",
        "cwcwwwwc",
        "cwcwwwwc",
        "cwcwwwwc",
        "cwcccwwc",
        "cllllllc",
        ".cccccc.",
    ]
    c.draw_pattern(
        8 * 8, r3y, key_l,
        {"c": COCOA, "w": CREAM_CARD, "l": LATTE},
    )

    # Col 9: R shoulder keycap icon (8x8) — unmistakable R with rounded top-right
    key_r = [
        ".cccccc.",
        "cwwwwwwc",
        "cwccwwwc",
        "cwcwcwwc",
        "cwccwwwc",
        "cwcwcwwc",
        "cllllllc",
        ".cccccc.",
    ]
    c.draw_pattern(
        9 * 8, r3y, key_r,
        {"c": COCOA, "w": CREAM_CARD, "l": LATTE},
    )

    # Col 10: Speaker ON icon (8x8)
    spk_on = [
        "........",
        "..cc..s.",
        "ccwc...s",
        "cwwc..s.",
        "cwwc..s.",
        "ccwc...s",
        "..cc..s.",
        "........",
    ]
    c.draw_pattern(
        10 * 8, r3y, spk_on,
        {"c": COCOA, "w": BISCUIT, "s": SAGE_ACCENT},
    )

    # Col 11: Speaker OFF icon (8x8) — clean gap between cone and coral X
    spk_off = [
        "........",
        "..cc....",
        "ccwc.r.r",
        "cwwc..r.",
        "cwwc..r.",
        "ccwc.r.r",
        "..cc....",
        "........",
    ]
    c.draw_pattern(
        11 * 8, r3y, spk_off,
        {"c": SOFT_COCOA, "w": LATTE, "r": CORAL_ACCENT},
    )

    # Col 12: Menu selector arrow `>` (8x8, warm coral)
    arrow = [
        "........",
        ".cc.....",
        ".crcc...",
        ".crwrcc.",
        ".crrrrrc",
        ".crrc...",
        ".cc.....",
        "........",
    ]
    c.draw_pattern(
        12 * 8, r3y, arrow,
        {"c": COCOA, "r": CORAL_ACCENT, "w": CREAM_CARD},
    )

    # Col 13: Solid warm cream card fill (#FFFBF2)
    c.fill_rect(13 * 8, r3y, 8, 8, CREAM_CARD)

    # Col 14: Solid warm caramel pill header fill (#C59E7B)
    c.fill_rect(14 * 8, r3y, 8, 8, CARAMEL)

    # Col 15: Cozy checkerboard modal scrim tile (dithered cocoa/transparent)
    for dy in range(8):
        for dx in range(8):
            if (dx + dy) % 2 == 0:
                c.set(15 * 8 + dx, r3y + dy, COCOA)

    # Col 16: Solid cozy coral badge fill (#EB8A7E)
    c.fill_rect(16 * 8, r3y, 8, 8, CORAL_ACCENT)

    # Col 17: Solid cozy sage badge fill (#87C9AE)
    c.fill_rect(17 * 8, r3y, 8, 8, SAGE_ACCENT)

    # Col 18: Solid warm honey badge fill (#F6CA64)
    c.fill_rect(18 * 8, r3y, 8, 8, HONEY)

    # Col 19: Solid warm wallpaper cream (#FAF3E3)
    c.fill_rect(19 * 8, r3y, 8, 8, CREAM_BG)

    # -------------------------------------------------------------------------
    # Rows 4..=5: Dark 8x8 pixel font (ASCII 32..=95), COCOA on transparent
    # Rows 6..=7: Light 8x8 pixel font (ASCII 32..=95), CREAM_CARD + COCOA shadow
    # -------------------------------------------------------------------------
    for code in range(32, 96):
        ch = chr(code)
        glyph = FONT_5X6.get(ch, FONT_5X6[" "])
        idx = code - 32
        col = idx % 32
        row_off = idx // 32

        # Dark font (rows 4..5)
        ox = col * 8
        oy_dark = (4 + row_off) * 8
        for gy, row_str in enumerate(glyph):
            for gx, bit in enumerate(row_str):
                if bit == "#":
                    c.set(ox + 1 + gx, oy_dark + 1 + gy, COCOA)

        # Light font with 1px cocoa drop-shadow (rows 6..7)
        oy_light = (6 + row_off) * 8
        # Draw shadow pass first (+1, +1)
        for gy, row_str in enumerate(glyph):
            for gx, bit in enumerate(row_str):
                if bit == "#":
                    c.set(ox + 2 + gx, oy_light + 2 + gy, COCOA)
        # Draw foreground pass over shadow
        for gy, row_str in enumerate(glyph):
            for gx, bit in enumerate(row_str):
                if bit == "#":
                    c.set(ox + 1 + gx, oy_light + 1 + gy, CREAM_CARD)

        # Opaque cream-card dark font (rows 8..9) for zero bleed-through on modals/cards
        oy_card = (8 + row_off) * 8
        c.fill_rect(ox, oy_card, 8, 8, CREAM_CARD)
        for gy, row_str in enumerate(glyph):
            for gx, bit in enumerate(row_str):
                if bit == "#":
                    c.set(ox + 1 + gx, oy_card + 1 + gy, COCOA)

        # Selected menu pill font (rows 11..12): crisp cocoa on warm butter-gold beveled pill
        oy_pill = (11 + row_off) * 8
        c.hline(ox, oy_pill + 0, 8, HONEY)
        c.hline(ox, oy_pill + 1, 8, CREAM_CARD)
        c.fill_rect(ox, oy_pill + 2, 8, 5, BUTTER_GLOW)
        c.hline(ox, oy_pill + 7, 8, HONEY)
        for gy, row_str in enumerate(glyph):
            for gx, bit in enumerate(row_str):
                if bit == "#":
                    c.set(ox + 1 + gx, oy_pill + 1 + gy, COCOA)

        # Ribbon header font (rows 14..15): cream-white + cocoa shadow on warm caramel banner
        oy_rib = (14 + row_off) * 8
        c.fill_rect(ox, oy_rib, 8, 6, CARAMEL)
        c.hline(ox, oy_rib + 6, 8, WALNUT)
        c.hline(ox, oy_rib + 7, 8, COCOA)
        for gy, row_str in enumerate(glyph):
            for gx, bit in enumerate(row_str):
                if bit == "#":
                    c.set(ox + 2 + gx, oy_rib + 1 + gy, COCOA)
        for gy, row_str in enumerate(glyph):
            for gx, bit in enumerate(row_str):
                if bit == "#":
                    c.set(ox + 1 + gx, oy_rib + 0 + gy, CREAM_CARD)

    # -------------------------------------------------------------------------
    # Row 10: Opaque card icons + Ribbon top caps (col 31 stays BLANK_TRANSPARENT)
    # -------------------------------------------------------------------------
    r10y = 10 * 8
    # Col 0: Crown on cream card
    c.fill_rect(0, r10y, 8, 8, CREAM_CARD)
    c.draw_pattern(
        0, r10y, crown,
        {"c": COCOA, "h": HONEY, "b": BUTTER_GLOW, "r": CORAL_ACCENT},
    )
    # Col 1: Cursor arrow on cream card
    c.fill_rect(8, r10y, 8, 8, CREAM_CARD)
    c.draw_pattern(
        8, r10y, arrow,
        {"c": COCOA, "r": CORAL_ACCENT, "w": CREAM_CARD},
    )
    # Col 2: Ribbon Top-Left rounded cap (sits directly above RIBBON_L, scrim-backed)
    ox = 2 * 8
    for dy in range(8):
        for dx in range(8):
            if (dx + dy) % 2 == 0:
                c.set(ox + dx, r10y + dy, COCOA)
    c.fill_rect(ox + 1, r10y + 4, 7, 4, CARAMEL)
    c.hline(ox + 2, r10y + 3, 6, COCOA)
    c.set(ox + 1, r10y + 4, COCOA)
    c.vline(ox + 0, r10y + 5, 3, COCOA)
    c.hline(ox + 2, r10y + 4, 6, BISCUIT)
    c.vline(ox + 1, r10y + 5, 3, BISCUIT)
    # Col 3: Ribbon Top-Center cap (scrim-backed above cap)
    ox = 3 * 8
    for dy in range(4):
        for dx in range(8):
            if (dx + dy) % 2 == 0:
                c.set(ox + dx, r10y + dy, COCOA)
    c.hline(ox, r10y + 3, 8, COCOA)
    c.hline(ox, r10y + 4, 8, BISCUIT)
    c.fill_rect(ox, r10y + 5, 8, 3, CARAMEL)
    # Col 4: Ribbon Top-Right rounded cap (scrim-backed above cap)
    ox = 4 * 8
    for dy in range(8):
        for dx in range(8):
            if (dx + dy) % 2 == 0:
                c.set(ox + dx, r10y + dy, COCOA)
    c.fill_rect(ox, r10y + 4, 7, 4, CARAMEL)
    c.hline(ox, r10y + 3, 6, COCOA)
    c.set(ox + 6, r10y + 4, COCOA)
    c.vline(ox + 7, r10y + 5, 3, COCOA)
    c.hline(ox, r10y + 4, 6, BISCUIT)
    c.vline(ox + 6, r10y + 5, 3, WALNUT)

    # -------------------------------------------------------------------------
    # Row 13: Plush Menu Plaque Frame, Selection Pill Caps, Dividers, Ribbon Edges
    # -------------------------------------------------------------------------
    r13y = 13 * 8

    # Col 0: PILL_L (rounded left end of butter-gold selection pill on CREAM_CARD)
    ox = 0 * 8
    c.fill_rect(ox, r13y, 8, 8, CREAM_CARD)
    c.hline(ox + 2, r13y + 0, 6, HONEY)
    c.set(ox + 1, r13y + 1, HONEY)
    c.hline(ox + 2, r13y + 1, 6, CREAM_CARD)
    c.vline(ox + 1, r13y + 2, 4, HONEY)
    c.fill_rect(ox + 2, r13y + 2, 6, 5, BUTTER_GLOW)
    c.set(ox + 1, r13y + 6, HONEY)
    c.hline(ox + 2, r13y + 7, 6, HONEY)

    # Col 1: PILL_R (rounded right end of butter-gold selection pill on CREAM_CARD)
    ox = 1 * 8
    c.fill_rect(ox, r13y, 8, 8, CREAM_CARD)
    c.hline(ox, r13y + 0, 6, HONEY)
    c.set(ox + 6, r13y + 1, HONEY)
    c.hline(ox, r13y + 1, 6, CREAM_CARD)
    c.vline(ox + 6, r13y + 2, 4, HONEY)
    c.fill_rect(ox, r13y + 2, 6, 5, BUTTER_GLOW)
    c.set(ox + 6, r13y + 6, HONEY)
    c.hline(ox, r13y + 7, 6, HONEY)

    # Col 2: PILL_ARROW (coral cursor arrow on butter-gold pill fill)
    ox = 2 * 8
    c.hline(ox, r13y + 0, 8, HONEY)
    c.hline(ox, r13y + 1, 8, CREAM_CARD)
    c.fill_rect(ox, r13y + 2, 8, 5, BUTTER_GLOW)
    c.hline(ox, r13y + 7, 8, HONEY)
    c.draw_pattern(
        ox, r13y, arrow,
        {"c": COCOA, "r": CORAL_ACCENT, "w": CREAM_CARD},
    )

    # Col 3: PILL_CROWN (golden crown on butter-gold pill fill)
    ox = 3 * 8
    c.hline(ox, r13y + 0, 8, HONEY)
    c.hline(ox, r13y + 1, 8, CREAM_CARD)
    c.fill_rect(ox, r13y + 2, 8, 5, BUTTER_GLOW)
    c.hline(ox, r13y + 7, 8, HONEY)
    c.draw_pattern(
        ox, r13y, crown,
        {"c": COCOA, "h": HONEY, "b": BUTTER_GLOW, "r": CORAL_ACCENT},
    )

    # Col 4..=6: Cozy dotted horizontal divider (DIV_L, DIV_C, DIV_R)
    # Col 4: DIV_L (connects seamlessly to MODAL_FRAME left border)
    ox = 4 * 8
    c.fill_rect(ox, r13y, 8, 8, CREAM_CARD)
    c.vline(ox + 0, r13y, 8, COCOA)
    c.vline(ox + 1, r13y, 8, BISCUIT)
    c.vline(ox + 2, r13y, 8, CARAMEL)
    c.vline(ox + 3, r13y, 8, LATTE)
    c.hline(ox + 5, r13y + 3, 2, CARAMEL)
    c.hline(ox + 5, r13y + 4, 2, LATTE)

    # Col 5: DIV_C (warm caramel dotted rule on CREAM_CARD)
    ox = 5 * 8
    c.fill_rect(ox, r13y, 8, 8, CREAM_CARD)
    for dx in (1, 2, 5, 6):
        c.set(ox + dx, r13y + 3, CARAMEL)
        c.set(ox + dx, r13y + 4, LATTE)

    # Col 6: DIV_R (connects seamlessly to MODAL_FRAME right border)
    ox = 6 * 8
    c.fill_rect(ox, r13y, 8, 8, CREAM_CARD)
    c.vline(ox + 4, r13y, 8, LATTE)
    c.vline(ox + 5, r13y, 8, CARAMEL)
    c.vline(ox + 6, r13y, 8, WALNUT)
    c.vline(ox + 7, r13y, 8, COCOA)
    c.hline(ox + 1, r13y + 3, 2, CARAMEL)
    c.hline(ox + 1, r13y + 4, 2, LATTE)

    # Col 7: RIBBON_L (left border of caramel header text row)
    ox = 7 * 8
    c.fill_rect(ox, r13y, 8, 6, CARAMEL)
    c.hline(ox, r13y + 6, 8, WALNUT)
    c.hline(ox, r13y + 7, 8, COCOA)
    c.vline(ox + 0, r13y, 8, COCOA)
    c.vline(ox + 1, r13y, 7, BISCUIT)

    # Col 8: RIBBON_R (right border of caramel header text row)
    ox = 8 * 8
    c.fill_rect(ox, r13y, 8, 6, CARAMEL)
    c.hline(ox, r13y + 6, 8, WALNUT)
    c.hline(ox, r13y + 7, 8, COCOA)
    c.vline(ox + 6, r13y, 7, WALNUT)
    c.vline(ox + 7, r13y, 8, COCOA)

    # Col 9: RIBBON_SPARKLE (golden sparkle star on caramel header row)
    ox = 9 * 8
    c.fill_rect(ox, r13y, 8, 6, CARAMEL)
    c.hline(ox, r13y + 6, 8, WALNUT)
    c.hline(ox, r13y + 7, 8, COCOA)
    c.draw_pattern(
        ox, r13y, star8,
        {"c": WALNUT, "h": HONEY, "w": CREAM_CARD},
    )

    # Col 10: RIBBON_CROWN (golden crown on caramel header row)
    ox = 10 * 8
    c.fill_rect(ox, r13y, 8, 6, CARAMEL)
    c.hline(ox, r13y + 6, 8, WALNUT)
    c.hline(ox, r13y + 7, 8, COCOA)
    c.draw_pattern(
        ox, r13y - 1, crown,
        {"c": COCOA, "h": HONEY, "b": BUTTER_GLOW, "r": CORAL_ACCENT},
    )

    # Cols 11..=19: Plush Double-Beveled Cozy Modal Plaque 9-slice (MODAL_FRAME)
    # (1px COCOA outer rounded edge, 2px warm wooden BISCUIT/CARAMEL/WALNUT bevel,
    #  1px LATTE inner seam, plush CREAM_CARD interior)
    # 11: TL
    ox = 11 * 8
    c.fill_rect(ox, r13y, 8, 8, CREAM_CARD)
    c.set(ox + 0, r13y + 0, TRANSPARENT)
    c.set(ox + 1, r13y + 0, TRANSPARENT)
    c.set(ox + 0, r13y + 1, TRANSPARENT)
    c.hline(ox + 2, r13y + 0, 6, COCOA)
    c.vline(ox + 0, r13y + 2, 6, COCOA)
    c.set(ox + 1, r13y + 1, COCOA)
    c.hline(ox + 2, r13y + 1, 6, BISCUIT)
    c.vline(ox + 1, r13y + 2, 6, BISCUIT)
    c.hline(ox + 2, r13y + 2, 6, CARAMEL)
    c.vline(ox + 2, r13y + 2, 6, CARAMEL)
    c.hline(ox + 3, r13y + 3, 5, LATTE)
    c.vline(ox + 3, r13y + 3, 5, LATTE)

    # 12: T
    ox = 12 * 8
    c.fill_rect(ox, r13y, 8, 8, CREAM_CARD)
    c.hline(ox, r13y + 0, 8, COCOA)
    c.hline(ox, r13y + 1, 8, BISCUIT)
    c.hline(ox, r13y + 2, 8, CARAMEL)
    c.hline(ox, r13y + 3, 8, LATTE)

    # 13: TR
    ox = 13 * 8
    c.fill_rect(ox, r13y, 8, 8, CREAM_CARD)
    c.set(ox + 7, r13y + 0, TRANSPARENT)
    c.set(ox + 6, r13y + 0, TRANSPARENT)
    c.set(ox + 7, r13y + 1, TRANSPARENT)
    c.hline(ox + 0, r13y + 0, 6, COCOA)
    c.vline(ox + 7, r13y + 2, 6, COCOA)
    c.set(ox + 6, r13y + 1, COCOA)
    c.hline(ox + 0, r13y + 1, 6, BISCUIT)
    c.vline(ox + 6, r13y + 2, 6, WALNUT)
    c.hline(ox + 0, r13y + 2, 6, CARAMEL)
    c.vline(ox + 5, r13y + 2, 6, CARAMEL)
    c.hline(ox + 0, r13y + 3, 5, LATTE)
    c.vline(ox + 4, r13y + 3, 5, LATTE)

    # 14: L
    ox = 14 * 8
    c.fill_rect(ox, r13y, 8, 8, CREAM_CARD)
    c.vline(ox + 0, r13y, 8, COCOA)
    c.vline(ox + 1, r13y, 8, BISCUIT)
    c.vline(ox + 2, r13y, 8, CARAMEL)
    c.vline(ox + 3, r13y, 8, LATTE)

    # 15: C
    ox = 15 * 8
    c.fill_rect(ox, r13y, 8, 8, CREAM_CARD)

    # 16: R
    ox = 16 * 8
    c.fill_rect(ox, r13y, 8, 8, CREAM_CARD)
    c.vline(ox + 4, r13y, 8, LATTE)
    c.vline(ox + 5, r13y, 8, CARAMEL)
    c.vline(ox + 6, r13y, 8, WALNUT)
    c.vline(ox + 7, r13y, 8, COCOA)

    # 17: BL
    ox = 17 * 8
    c.fill_rect(ox, r13y, 8, 8, CREAM_CARD)
    c.set(ox + 0, r13y + 7, TRANSPARENT)
    c.set(ox + 1, r13y + 7, TRANSPARENT)
    c.set(ox + 0, r13y + 6, TRANSPARENT)
    c.hline(ox + 2, r13y + 7, 6, COCOA)
    c.vline(ox + 0, r13y + 0, 6, COCOA)
    c.set(ox + 1, r13y + 6, COCOA)
    c.hline(ox + 2, r13y + 6, 6, WALNUT)
    c.vline(ox + 1, r13y + 0, 6, BISCUIT)
    c.hline(ox + 2, r13y + 5, 6, CARAMEL)
    c.vline(ox + 2, r13y + 0, 6, CARAMEL)
    c.hline(ox + 3, r13y + 4, 5, LATTE)
    c.vline(ox + 3, r13y + 0, 5, LATTE)

    # 18: B
    ox = 18 * 8
    c.fill_rect(ox, r13y, 8, 8, CREAM_CARD)
    c.hline(ox, r13y + 4, 8, LATTE)
    c.hline(ox, r13y + 5, 8, CARAMEL)
    c.hline(ox, r13y + 6, 8, WALNUT)
    c.hline(ox, r13y + 7, 8, COCOA)

    # 19: BR
    ox = 19 * 8
    c.fill_rect(ox, r13y, 8, 8, CREAM_CARD)
    c.set(ox + 7, r13y + 7, TRANSPARENT)
    c.set(ox + 6, r13y + 7, TRANSPARENT)
    c.set(ox + 7, r13y + 6, TRANSPARENT)
    c.hline(ox + 0, r13y + 7, 6, COCOA)
    c.vline(ox + 7, r13y + 0, 6, COCOA)
    c.set(ox + 6, r13y + 6, COCOA)
    c.hline(ox + 0, r13y + 6, 6, WALNUT)
    c.vline(ox + 6, r13y + 0, 6, WALNUT)
    c.hline(ox + 0, r13y + 5, 6, CARAMEL)
    c.vline(ox + 5, r13y + 0, 6, CARAMEL)
    c.hline(ox + 0, r13y + 4, 5, LATTE)
    c.vline(ox + 4, r13y + 0, 5, LATTE)

    return c


# =============================================================================
# 2. title_bg.png (240x160 = 30x20 tiles, Cozy Pastel Retro title screen)
# =============================================================================

# Chunky master glyphs for the handcrafted "BENTO BLOCK" logo.
# 6x7 glyphs scale 3x3 -> 18x21 px; 9x7 glyphs (like 'N') scale 2x3 -> 18x21 px.
# Each letter sits strictly inside its own 24px (3-tile) horizontal slot so adjacent
# letters NEVER cross an 8x8 tile boundary! Guarantees ultra-low palette count!
LOGO_FONT: Dict[str, List[str]] = {
    "B": [
        "#####.",
        "##..##",
        "##..##",
        "#####.",
        "##..##",
        "##..##",
        "#####.",
    ],
    "E": [
        "######",
        "##....",
        "##....",
        "#####.",
        "##....",
        "##....",
        "######",
    ],
    "N": [
        "##.....##",
        "###....##",
        "####...##",
        "##.##..##",
        "##..##.##",
        "##...####",
        "##....###",
    ],
    "T": [
        "######",
        "..##..",
        "..##..",
        "..##..",
        "..##..",
        "..##..",
        "..##..",
    ],
    "O": [
        ".####.",
        "##..##",
        "##..##",
        "##..##",
        "##..##",
        "##..##",
        ".####.",
    ],
    "L": [
        "##....",
        "##....",
        "##....",
        "##....",
        "##....",
        "##....",
        "######",
    ],
    "C": [
        ".####.",
        "##..##",
        "##....",
        "##....",
        "##....",
        "##..##",
        ".####.",
    ],
    "K": [
        "##..##",
        "##.##.",
        "####..",
        "###...",
        "####..",
        "##.##.",
        "##..##",
    ],
}


def draw_chunky_logo_letter(
    canvas: Canvas,
    slot_x: int,
    slot_y: int,
    letter: str,
    color_idx: int,
    x_offset: int = 2,
) -> None:
    """
    Draw a chunky handcrafted pixel-art logo letter inside a 24x24 tile-aligned box.
    Actual glyph is 18x21 + 1px COCOA outline + 1px shadow = 21x23,
    strictly staying inside [slot_x, slot_x+23] and [slot_y, slot_y+23] so zero pixels
    cross into neighboring horizontal 8x8 tiles!
    """
    _, light, mid, shade, deep = BLOCK_FAMILIES[color_idx]
    bitmap = LOGO_FONT[letter]
    cols = len(bitmap[0])
    scale_x = 18 // cols  # 3 for 6-col glyphs, 2 for 9-col glyphs ('M')

    w, h = 24, 24
    solid = [[False] * w for _ in range(h)]
    for gy in range(7):
        for gx in range(cols):
            if bitmap[gy][gx] == "#":
                for sy in range(3):
                    for sx in range(scale_x):
                        solid[1 + gy * 3 + sy][x_offset + gx * scale_x + sx] = True

    # Slightly round outer corners of the 3x3 blocks for warm cozy retro chunkiness
    # Draw drop shadow (+1, +1 outside outline) in COCOA
    for y in range(h):
        for x in range(w):
            if solid[y][x]:
                for dy in (1, 2):
                    for dx in (1, 2):
                        ny, nx = y + dy, x + dx
                        if 0 <= nx < w and 0 <= ny < h and not solid[ny][nx]:
                            canvas.set(slot_x + nx, slot_y + ny, COCOA)

    # Draw 1px COCOA outline around solid mask (8-connected)
    for y in range(h):
        for x in range(w):
            if not solid[y][x]:
                adj = False
                for dy in (-1, 0, 1):
                    for dx in (-1, 0, 1):
                        ny, nx = y + dy, x + dx
                        if 0 <= nx < w and 0 <= ny < h and solid[ny][nx]:
                            adj = True
                            break
                    if adj:
                        break
                if adj:
                    canvas.set(slot_x + x, slot_y + y, COCOA)

    # Fill shaded pastel letter interior
    for y in range(h):
        for x in range(w):
            if solid[y][x]:
                top_edge = (y == 0) or not solid[y - 1][x]
                top_edge2 = (y <= 1) or not solid[y - 2][x]
                left_edge = (x == 0) or not solid[y][x - 1]
                bot_edge = (y == h - 1) or not solid[y + 1][x]
                bot_edge2 = (y >= h - 2) or not solid[y + 2][x]
                right_edge = (x == w - 1) or not solid[y][x + 1]

                if top_edge and left_edge:
                    col = CREAM_CARD
                elif top_edge:
                    col = CREAM_CARD if (x % 4 != 0) else light
                elif top_edge2 or left_edge:
                    col = light
                elif bot_edge:
                    col = deep
                elif bot_edge2 or right_edge:
                    col = shade
                else:
                    col = mid
                canvas.set(slot_x + x, slot_y + y, col)


def draw_fluffy_cloud(canvas: Canvas, cx: int, cy: int, scale: int = 1) -> None:
    """Draw a soft pixel-art cream cloud using ONLY Base UI colors (WHITE, CREAM_CARD, LINEN)."""
    # Built from overlapping filled circles
    puffs = [
        (-10, 2, 6),
        (-4, -2, 8),
        (5, -1, 7),
        (11, 3, 5),
        (0, 3, 7),
    ]
    if scale == 2:
        puffs = [
            (-14, 3, 7),
            (-6, -2, 9),
            (4, -3, 10),
            (13, 1, 7),
            (0, 4, 9),
        ]
    # Base shadow (LINEN) shifted +1y
    for px, py, r in puffs:
        for y in range(cy + py - r, cy + py + r + 2):
            for x in range(cx + px - r, cx + px + r + 1):
                dx = x - (cx + px)
                dy = y - (cy + py + 1)
                if dx * dx + dy * dy <= r * r:
                    canvas.set(x, y, LINEN)
    # Main body (CREAM_CARD)
    for px, py, r in puffs:
        for y in range(cy + py - r, cy + py + r + 1):
            for x in range(cx + px - r, cx + px + r + 1):
                dx = x - (cx + px)
                dy = y - (cy + py)
                if dx * dx + dy * dy <= r * r:
                    canvas.set(x, y, CREAM_CARD)
    # Bright top highlight (WHITE)
    for px, py, r in puffs:
        hr = max(2, r - 2)
        for y in range(cy + py - r, cy + py + 1):
            for x in range(cx + px - hr, cx + px + hr + 1):
                dx = x - (cx + px)
                dy = y - (cy + py - 1)
                if dx * dx + dy * dy <= hr * hr and y < cy + py:
                    canvas.set(x, y, WHITE)


def draw_tiny_sparkle(canvas: Canvas, x: int, y: int, col: RGBA = HONEY) -> None:
    canvas.set(x, y, WHITE)
    canvas.set(x - 1, y, col)
    canvas.set(x + 1, y, col)
    canvas.set(x, y - 1, col)
    canvas.set(x, y + 1, col)


def generate_title_bg() -> Canvas:
    c = Canvas(240, 160, CREAM_BG)

    # 1. Warm morning dawn sky bands — tile-row aligned (multiples of 8!) so band boundaries
    #    never create unnecessary multi-color tile mixes!
    c.fill_rect(0, 0, 240, 8, BLOCK_FAMILIES[6][1])  # Tile row 0: soft morning apricot peach (#FCD8AE)
    for x in range(0, 240, 2):
        c.set(x, 7, BUTTER_GLOW)
    c.fill_rect(0, 8, 240, 8, BUTTER_GLOW)           # Tile row 1: warm golden butter glow (#FCE7A2)
    for x in range(0, 240, 2):
        c.set(x, 15, CREAM_BG)
    for x in range(1, 240, 4):
        c.set(x, 14, CREAM_BG)

    c.fill_rect(0, 16, 240, 64, CREAM_BG)            # Tile rows 2..9: cozy warm cream sky behind logo
    # Subtle warm cream polka dots in the upper margins (x < 56 or x >= 184)
    for ty in range(2, 10):
        for tx in list(range(0, 7)) + list(range(23, 30)):
            if (tx + ty) % 2 == 0:
                c.fill_rect(tx * 8 + 3, ty * 8 + 3, 2, 2, LINEN)

    # 2. Fluffy cream clouds (placed in upper sky & flanks, cleanly away from logo letter slots!)
    draw_fluffy_cloud(c, 26, 22, scale=1)
    draw_fluffy_cloud(c, 212, 24, scale=1)
    draw_fluffy_cloud(c, 120, 8, scale=1)
    draw_fluffy_cloud(c, 34, 74, scale=1)
    draw_fluffy_cloud(c, 206, 72, scale=1)

    # 3. Gentle rolling pastel hills at bottom (clean smooth sage + linen hills, zero diagonal stripes)
    #    Keep center lower area (x=48..192, y=80..144) clean warm cream for the menu overlay card!
    for x in range(240):
        center_dip = math.exp(-((x - 120.0) / 58.0) ** 2) * 14.0
        back_y = int(134 + math.sin(x * 0.032 + 0.6) * 7 + center_dip)
        front_y = int(143 + math.sin(x * 0.042 + 2.4) * 6 + center_dip * 0.7)
        for y in range(max(120, back_y), 160):
            if y == back_y:
                c.set(x, y, SHADOW_RECESS)
            else:
                c.set(x, y, LINEN)
        for y in range(max(128, front_y), 160):
            if y == front_y:
                c.set(x, y, WALNUT)
            elif y == front_y + 1:
                c.set(x, y, CREAM_CARD)
            elif y < front_y + 5:
                c.set(x, y, SAGE_ACCENT)
            else:
                # Smooth cozy sage hill with tiny gentle texture speckles
                if (x % 7 == 0 and y % 5 == 0) or (x % 7 == 3 and y % 5 == 2):
                    c.set(x, y, LINEN)
                else:
                    c.set(x, y, SAGE_ACCENT)

    # Cute tiny daisies along the bottom hills (left & right flanks)
    for fx, fy in ((14, 148), (32, 152), (48, 154), (192, 153), (210, 149), (228, 146)):
        c.set(fx, fy, HONEY)
        c.set(fx - 1, fy, WHITE)
        c.set(fx + 1, fy, WHITE)
        c.set(fx, fy - 1, WHITE)
        c.set(fx, fy + 1, WHITE)

    # 4. Cute decorative floating pastel blocks on left & right margins!
    #    Snapped to 8x8 tile coordinates so each 16x16 block occupies exact 2x2 tiles!
    draw_block_16x16(c, 8, 40, 0)    # Peach Coral (cols 1..2, rows 5..6)
    draw_block_16x16(c, 8, 56, 0)    # Peach Coral (cols 1..2, rows 7..8)
    draw_block_16x16(c, 24, 56, 0)   # Peach Coral (cols 3..4, rows 7..8)
    draw_block_16x16(c, 16, 96, 3)   # Sky Periwinkle (cols 2..3, rows 12..13)
    draw_block_16x16(c, 16, 112, 3)  # Sky Periwinkle (cols 2..3, rows 14..15)

    draw_block_16x16(c, 216, 40, 1)  # Mint Sage (cols 27..28, rows 5..6)
    draw_block_16x16(c, 200, 56, 1)  # Mint Sage (cols 25..26, rows 7..8)
    draw_block_16x16(c, 216, 56, 1)  # Mint Sage (cols 27..28, rows 7..8)
    draw_block_16x16(c, 208, 96, 4)  # Lavender Lilac (cols 26..27, rows 12..13)
    draw_block_16x16(c, 208, 112, 5) # Rose Berry (cols 26..27, rows 14..15)

    # 5. Decorative sparkles (placed strictly on Base UI tiles, never overlapping blocks/letters!)
    for sx, sy in ((52, 20), (190, 20), (48, 46), (192, 46), (44, 88), (196, 88)):
        draw_tiny_sparkle(c, sx, sy, HONEY)

    # 6. Handcrafted chunky pastel pixel-art "BENTO" + "BLOCK" logo!
    #    "BENTO" (5 letters = 120px) at x=64..184 (tile cols 8..22, x_offset=1 -> spans 65..178,
    #    centered within 1.5px!) y=16..39.
    #    "BLOCK" (5 letters = 120px) at x=64..184 (tile cols 8..22, x_offset=1 -> spans 65..178)
    #    y=43..66 (clean 4px breathing gap!).
    bento_word = [("B", 0), ("E", 2), ("N", 1), ("T", 3), ("O", 6)]
    block_word = [("B", 5), ("L", 4), ("O", 0), ("C", 1), ("K", 3)]

    for i, (ch, col_idx) in enumerate(bento_word):
        draw_chunky_logo_letter(c, 64 + i * 24, 16, ch, col_idx, x_offset=1)

    for i, (ch, col_idx) in enumerate(block_word):
        draw_chunky_logo_letter(c, 64 + i * 24, 43, ch, col_idx, x_offset=1)

    # Cute warm honey divider bar with tiny golden blossom centered beneath logo (y=72..74, Base UI only!)
    c.hline(72, 72, 96, COCOA)
    c.hline(71, 73, 98, HONEY)
    c.hline(72, 74, 96, CARAMEL)
    # Tiny 7x7 golden blossom centered at (120, 73)
    blossom = [
        "..ccc..",
        ".cbhbc.",
        "cbhwhbc",
        "chwwwhc",
        "cbhwhbc",
        ".cbhbc.",
        "..ccc..",
    ]
    c.draw_pattern(
        117, 70, blossom,
        {"c": COCOA, "h": HONEY, "b": BUTTER_GLOW, "w": WHITE},
    )

    return c


# =============================================================================
# 3. Sprite Sheets (include_aseprite! horizontal strips)
# =============================================================================

def generate_spr_ghost() -> Canvas:
    """
    144x16 px, sliced 16x16 -> 9 frames:
      0..=6: Cozy translucent-style ghost block preview for colors 1..=7
      7:     Invalid placement tile (dusty rose + crisp cocoa X)
      8:     Cozy animated cursor corner brackets (gold/cocoa corners, transparent center)
    """
    c = Canvas(144, 16, TRANSPARENT)

    # Frames 0..=6: Translucent-style dithered ghost blocks
    for i in range(7):
        ox = i * 16
        _, light, mid, shade, deep = BLOCK_FAMILIES[i]

        # Crisp rounded outer border in COCOA (dashed at middle edges for airy ghost feel)
        for k in range(1, 15):
            if k not in (7, 8):
                c.set(ox + k, 0, COCOA)
                c.set(ox + k, 15, COCOA)
                c.set(ox + 0, k, COCOA)
                c.set(ox + 15, k, COCOA)
            else:
                c.set(ox + k, 0, shade)
                c.set(ox + k, 15, shade)
                c.set(ox + 0, k, shade)
                c.set(ox + 15, k, shade)

        # Bright cream/light inner bevel ring
        c.hline(ox + 2, 1, 12, CREAM_CARD)
        c.vline(ox + 1, 2, 12, CREAM_CARD)
        c.hline(ox + 2, 14, 12, shade)
        c.vline(ox + 14, 2, 12, shade)

        # Translucent 50% checkerboard interior so board grid shines right through!
        for y in range(2, 14):
            for x in range(2, 14):
                if (x + y) % 2 == 0:
                    if x <= 3 or y <= 3:
                        c.set(ox + x, y, light)
                    else:
                        c.set(ox + x, y, mid)
        # Cute little center cream dot
        c.set(ox + 7, 7, CREAM_CARD)
        c.set(ox + 8, 8, CREAM_CARD)

    # Frame 7: Invalid placement tile (soft dusty rose + crisp cocoa X)
    ox = 7 * 16
    _, light, mid, shade, deep = BLOCK_FAMILIES[0]  # Peach Coral family
    for k in range(1, 15):
        c.set(ox + k, 0, COCOA)
        c.set(ox + k, 15, COCOA)
        c.set(ox + 0, k, COCOA)
        c.set(ox + 15, k, COCOA)
    for y in range(1, 15):
        for x in range(1, 15):
            if (x + y) % 2 == 0:
                c.set(ox + x, y, mid)
    # Crisp bold X mark with cream highlight and cocoa outline
    for t in range(4, 12):
        # Main diagonals (2px thick)
        for dt in (-1, 0, 1):
            c.set(ox + t, t + dt, COCOA)
            c.set(ox + t, (15 - t) + dt, COCOA)
    for t in range(4, 12):
        c.set(ox + t, t, CREAM_CARD)
        c.set(ox + t, 15 - t, CREAM_CARD)

    # Frame 8: Cozy animated cursor corner brackets (16x16, transparent center)
    ox = 8 * 16
    # Draw symmetric 4 corners (5px arms, 2px thick golden honey with cocoa outline & white tip)
    corners = [
        (0, 0, 1, 1),    # TL
        (15, 0, -1, 1),  # TR
        (0, 15, 1, -1),  # BL
        (15, 15, -1, -1), # BR
    ]
    for cx, cy, sx, sy in corners:
        # Outer COCOA L-edge
        for i in range(1, 6):
            c.set(ox + cx + sx * i, cy, COCOA)
            c.set(ox + cx, cy + sy * i, COCOA)
        # Inner COCOA cap
        c.set(ox + cx + sx * 5, cy + sy * 1, COCOA)
        c.set(ox + cx + sx * 5, cy + sy * 2, COCOA)
        c.set(ox + cx + sx * 1, cy + sy * 5, COCOA)
        c.set(ox + cx + sx * 2, cy + sy * 5, COCOA)
        for i in range(2, 5):
            c.set(ox + cx + sx * i, cy + sy * 2, COCOA)
            c.set(ox + cx + sx * 2, cy + sy * i, COCOA)
        # Bright HONEY fill
        for i in range(1, 5):
            c.set(ox + cx + sx * i, cy + sy * 1, HONEY)
            c.set(ox + cx + sx * 1, cy + sy * i, HONEY)
        # Sparkle WHITE corner tip
        c.set(ox + cx + sx * 1, cy + sy * 1, WHITE)

    return c


def generate_spr_fx() -> Canvas:
    """
    64x8 px, sliced 8x8 -> 8 frames:
      0..=3: Sparkle star burst anim (7x7 -> 5x5 -> 3x3 -> 1x1)
      4..=6: Pastel confetti (peach heart, mint diamond, lavender star)
      7:     Mini golden crown
    """
    c = Canvas(64, 8, TRANSPARENT)

    # Frame 0: Big 7x7 sparkle star
    f0 = [
        "...h....",
        "...b....",
        "..bwb...",
        "hbwwwbh.",
        "..bwb...",
        "...b....",
        "...h....",
        "........",
    ]
    c.draw_pattern(0, 0, f0, {"h": HONEY, "b": BUTTER_GLOW, "w": WHITE})

    # Frame 1: Medium 5x5 sparkle star
    f1 = [
        "........",
        "...h....",
        "..bwb...",
        ".hwwwh..",
        "..bwb...",
        "...h....",
        "........",
        "........",
    ]
    c.draw_pattern(8, 0, f1, {"h": HONEY, "b": BUTTER_GLOW, "w": WHITE})

    # Frame 2: Small 3x3 cross
    f2 = [
        "........",
        "........",
        "...b....",
        "..bwb...",
        "...b....",
        "........",
        "........",
        "........",
    ]
    c.draw_pattern(16, 0, f2, {"b": BUTTER_GLOW, "w": WHITE})

    # Frame 3: Tiny 1x1 glint (2x2 soft)
    c.set(24 + 3, 3, WHITE)
    c.set(24 + 4, 3, BUTTER_GLOW)
    c.set(24 + 3, 4, BUTTER_GLOW)

    # Frame 4: Peach heart confetti
    _, pl, pm, ps, _ = BLOCK_FAMILIES[0]
    f4 = [
        "........",
        ".cc..cc.",
        "clmccmmc",
        "cmmmmmmc",
        ".cmmmsc.",
        "..cmsc..",
        "...cc...",
        "........",
    ]
    c.draw_pattern(32, 0, f4, {"c": COCOA, "l": pl, "m": pm, "s": ps})

    # Frame 5: Mint diamond confetti
    _, ml, mm, ms, _ = BLOCK_FAMILIES[1]
    f5 = [
        "........",
        "...cc...",
        "..clmc..",
        ".clmmsc.",
        ".cmmmsc.",
        "..cmsc..",
        "...cc...",
        "........",
    ]
    c.draw_pattern(40, 0, f5, {"c": COCOA, "l": ml, "m": mm, "s": ms})

    # Frame 6: Lavender star confetti (clean symmetric 4-point star)
    _, ll, lm, ls, _ = BLOCK_FAMILIES[4]
    f6 = [
        "...cc...",
        "..clmc..",
        ".cclmcc.",
        "clmmmssc",
        ".ccmscc.",
        "..cmsc..",
        "...cc...",
        "........",
    ]
    c.draw_pattern(48, 0, f6, {"c": COCOA, "l": ll, "m": lm, "s": ls})

    # Frame 7: Mini golden crown
    f7 = [
        "........",
        ".c....c.",
        "chc..chc",
        "chhcchhc",
        "chhrbhhc",
        "chhhhhhc",
        ".cccccc.",
        "........",
    ]
    c.draw_pattern(
        56, 0, f7,
        {"c": COCOA, "h": HONEY, "b": BUTTER_GLOW, "r": CORAL_ACCENT},
    )

    return c


def generate_spr_badges() -> Canvas:
    """
    192x16 px, sliced 32x16 -> 6 frames:
      0: NICE!   (mint pill)
      1: GREAT!  (peach pill)
      2: SUPER!  (lavender pill)
      3: CLEAR!  (golden honey pill)
      4: COMBO!  (warm coral pill)
      5: BEST!   (golden crown pill)
    """
    c = Canvas(192, 16, TRANSPARENT)

    specs = [
        ("NICE!",  BLOCK_FAMILIES[1][1], BLOCK_FAMILIES[1][2], BLOCK_FAMILIES[1][3], False),  # Mint
        ("GREAT!", BLOCK_FAMILIES[0][1], BLOCK_FAMILIES[0][2], BLOCK_FAMILIES[0][3], False),  # Peach
        ("SUPER!", BLOCK_FAMILIES[4][1], BLOCK_FAMILIES[4][2], BLOCK_FAMILIES[4][3], False),  # Lavender
        ("CLEAR!", BUTTER_GLOW,          HONEY,                BLOCK_FAMILIES[2][3], False),  # Golden Honey
        ("COMBO!", BLOCK_FAMILIES[0][1], CORAL_ACCENT,         BLOCK_FAMILIES[0][3], False),  # Warm Coral
        ("BEST!",  BUTTER_GLOW,          HONEY,                BLOCK_FAMILIES[6][3], True),   # Golden Crown
    ]

    for idx, (text, light, mid, shade, add_crown) in enumerate(specs):
        ox = idx * 32

        # Draw 32x14 rounded cozy pill centered vertically (y=1..14)
        # Row y=1 and y=14: rounded top/bottom border in COCOA
        c.hline(ox + 3, 1, 26, COCOA)
        c.hline(ox + 3, 14, 26, COCOA)
        c.set(ox + 2, 2, COCOA)
        c.set(ox + 29, 2, COCOA)
        c.set(ox + 1, 3, COCOA)
        c.set(ox + 30, 3, COCOA)
        c.set(ox + 2, 13, COCOA)
        c.set(ox + 29, 13, COCOA)
        c.set(ox + 1, 12, COCOA)
        c.set(ox + 30, 12, COCOA)
        c.vline(ox + 0, 4, 8, COCOA)
        c.vline(ox + 31, 4, 8, COCOA)

        # Pill interior fill
        c.fill_rect(ox + 3, 2, 26, 12, mid)
        c.fill_rect(ox + 2, 3, 28, 10, mid)
        c.fill_rect(ox + 1, 4, 30, 8, mid)

        # Top inner highlight stripe (light)
        c.hline(ox + 3, 2, 26, light)
        c.hline(ox + 2, 3, 28, light)
        c.set(ox + 3, 3, WHITE)
        c.set(ox + 4, 3, WHITE)

        # Bottom inner lip shadow (shade)
        c.hline(ox + 2, 12, 28, shade)
        c.hline(ox + 3, 13, 26, shade)

        # Measure text width using BADGE_FONT_4X5
        glyphs = [BADGE_FONT_4X5[ch] for ch in text]
        text_w = sum(len(g[0]) for g in glyphs) + (len(glyphs) - 1)
        crown_w = 6 if add_crown else 0
        total_w = text_w + (crown_w + 1 if add_crown else 0)
        start_x = ox + (32 - total_w) // 2
        start_y = 5

        if add_crown:
            # Cute tiny 5x5 golden sparkle crown left of "BEST!"
            mini_crown = [
                "c...c",
                "cw.wc",
                "cwwwc",
                "cwwwc",
                "ccccc",
            ]
            c.draw_pattern(start_x, start_y, mini_crown, {"c": COCOA, "w": WHITE})
            cur_x = start_x + 6
        else:
            cur_x = start_x

        # Render shadow (+1, +1) in COCOA, then crisp WHITE foreground
        tx = cur_x
        for g in glyphs:
            gw = len(g[0])
            for gy, row_str in enumerate(g):
                for gx, bit in enumerate(row_str):
                    if bit == "#":
                        c.set(tx + gx + 1, start_y + gy + 1, COCOA)
            tx += gw + 1

        tx = cur_x
        for g in glyphs:
            gw = len(g[0])
            for gy, row_str in enumerate(g):
                for gx, bit in enumerate(row_str):
                    if bit == "#":
                        c.set(tx + gx, start_y + gy, CREAM_CARD)
            tx += gw + 1

    return c


# =============================================================================
# 4. Cozy Lo-Fi Chiptune Audio Synthesis (18157 Hz, 16-bit signed mono PCM WAV)
# =============================================================================

def midi_to_hz(midi: float) -> float:
    return 440.0 * (2.0 ** ((midi - 69.0) / 12.0))


def write_wav(path: str, samples: Sequence[float]) -> None:
    os.makedirs(os.path.dirname(path), exist_ok=True)
    pcm = bytearray()
    for s in samples:
        clamped = max(-0.99, min(0.99, s))
        pcm.extend(struct.pack("<h", int(round(clamped * 32767.0))))
    with wave.open(path, "wb") as wf:
        wf.setnchannels(1)
        wf.setsampwidth(2)
        wf.setframerate(SAMPLE_RATE)
        wf.writeframes(bytes(pcm))


class LCG:
    """Deterministic PRNG for reproducible lo-fi shaker/brush percussion."""

    def __init__(self, seed: int = 1337) -> None:
        self.state = seed & 0xFFFFFFFF

    def next_float(self) -> float:
        self.state = (1664525 * self.state + 1013904223) & 0xFFFFFFFF
        return (self.state / 2147483648.0) - 1.0


def one_pole_lowpass(samples: List[float], cutoff_hz: float, circular: bool = False) -> List[float]:
    rc = 1.0 / (2.0 * math.pi * cutoff_hz)
    dt = 1.0 / SAMPLE_RATE
    alpha = dt / (rc + dt)
    out = [0.0] * len(samples)
    y = 0.0
    if circular and len(samples) > 0:
        # Pre-warm filter state from tail so loop boundary has zero discontinuity
        warm = min(len(samples), 2048)
        for i in range(len(samples) - warm, len(samples)):
            y += alpha * (samples[i] - y)
    for i, x in enumerate(samples):
        y += alpha * (x - y)
        out[i] = y
    return out


def generate_bgm_sunbeam() -> List[float]:
    """
    Track 0 ("SUNBEAM"): 8-bar cozy lo-fi chiptune track (~16.55s at ~116 BPM, exact circular wrap).
    Progression:
      A: Fmaj7 | Em7 | Dm7 | Cmaj7
      B: Fmaj7 | Em7 | Am9 | G13sus4 -> G7
    """
    step_samples = 2348  # 1/16 note (~0.1293s -> 115.99 BPM)
    num_steps = 8 * 16   # 128 sixteenth notes
    total_samples = num_steps * step_samples
    buf = [0.0] * total_samples
    rng = LCG(4207)

    def add_circular(start_idx: int, idx_offset: int, val: float) -> None:
        buf[(start_idx + idx_offset) % total_samples] += val

    # 1. Warm Rhodes / Lo-Fi Electric Piano Chords
    #    (step_start, duration_steps, midi_notes)
    chords = [
        # Bar 1: Fmaj7
        (0,  10, [53, 57, 60, 64]),
        (10,  6, [53, 57, 60, 64]),
        # Bar 2: Em7
        (16, 10, [52, 55, 59, 62]),
        (26,  6, [52, 55, 59, 62]),
        # Bar 3: Dm7
        (32, 10, [50, 53, 57, 60]),
        (42,  6, [50, 53, 57, 60]),
        # Bar 4: Cmaj7
        (48, 12, [48, 52, 55, 59]),
        (60,  4, [48, 52, 55, 59, 62]),
        # Bar 5: Fmaj7
        (64, 10, [53, 57, 60, 64]),
        (74,  6, [53, 57, 60, 64, 67]),
        # Bar 6: Em7
        (80, 10, [52, 55, 59, 62]),
        (90,  6, [52, 55, 59, 64]),
        # Bar 7: Am9
        (96, 12, [45, 52, 55, 59, 60]),
        (108, 4, [45, 52, 55, 59]),
        # Bar 8: G13sus4 -> G7
        (112, 8, [43, 50, 53, 57, 60]),
        (120, 8, [43, 50, 53, 59]),
    ]

    for step, dur_steps, notes in chords:
        base_start = step * step_samples
        dur_sec = dur_steps * step_samples / SAMPLE_RATE
        note_len = int((dur_sec + 0.22) * SAMPLE_RATE)
        amp_per_voice = 0.085 / math.sqrt(len(notes) / 4.0)
        for v_idx, midi in enumerate(notes):
            freq = midi_to_hz(midi)
            strum = int(v_idx * 0.009 * SAMPLE_RATE)
            w1 = 2.0 * math.pi * freq / SAMPLE_RATE
            for n in range(note_len):
                t = n / SAMPLE_RATE
                # Soft attack (14ms), gentle warm decay, smooth release after dur_sec
                att = min(1.0, t / 0.014)
                decay = math.exp(-t * 1.35)
                rel = 1.0 if t < dur_sec else max(0.0, 1.0 - (t - dur_sec) / 0.22)
                env = att * decay * rel
                if env <= 1e-4:
                    continue
                # Warm Rhodes timbre: pure fundamental + soft 2nd & subtle bell 3rd
                bell = math.exp(-t * 12.0) * 0.14
                sample = (
                    math.sin(w1 * n)
                    + 0.17 * math.sin(2.0 * w1 * n)
                    + (0.04 + bell) * math.sin(3.0 * w1 * n)
                )
                add_circular(base_start + strum, n, sample * env * amp_per_voice)

    # 2. Warm Deep Triangle/Sine Walking Bass
    bass_notes = [
        # Bar 1 (F)
        (0, 6, 41), (6, 4, 41), (10, 4, 45), (14, 2, 43),
        # Bar 2 (E)
        (16, 6, 40), (22, 4, 40), (26, 4, 43), (30, 2, 40),
        # Bar 3 (D)
        (32, 6, 38), (38, 4, 38), (42, 4, 41), (46, 2, 38),
        # Bar 4 (C)
        (48, 8, 36), (56, 4, 43), (60, 4, 40),
        # Bar 5 (F)
        (64, 6, 41), (70, 4, 41), (74, 4, 45), (78, 2, 48),
        # Bar 6 (E)
        (80, 6, 40), (86, 4, 40), (90, 4, 47), (94, 2, 43),
        # Bar 7 (A)
        (96, 6, 45), (102, 4, 45), (106, 4, 40), (110, 2, 43),
        # Bar 8 (G)
        (112, 6, 43), (118, 4, 43), (122, 4, 38), (126, 2, 40),
    ]
    for step, dur_steps, midi in bass_notes:
        start = step * step_samples
        dur_sec = dur_steps * step_samples / SAMPLE_RATE
        note_len = int((dur_sec + 0.08) * SAMPLE_RATE)
        freq = midi_to_hz(midi)
        w1 = 2.0 * math.pi * freq / SAMPLE_RATE
        for n in range(note_len):
            t = n / SAMPLE_RATE
            att = min(1.0, t / 0.015)
            decay = math.exp(-t * 1.4)
            rel = 1.0 if t < dur_sec else max(0.0, 1.0 - (t - dur_sec) / 0.08)
            env = att * decay * rel
            if env <= 1e-4:
                continue
            # Warm triangle approximation (odd harmonics softly rolled off) + subtle 2nd
            sample = (
                0.85 * math.sin(w1 * n)
                + 0.14 * math.sin(2.0 * w1 * n)
                - 0.07 * math.sin(3.0 * w1 * n)
            )
            add_circular(start, n, sample * env * 0.24)

    # 3. Cozy Pentatonic Music-Box / Soft Pulse Melody + Gentle 3-sixteenth Echo!
    melody = [
        # Bar 1 (Fmaj7): warm opening phrase
        (2,  4, 72), (6,  2, 74), (8,  4, 76), (12, 4, 79),
        # Bar 2 (Em7): gentle answer
        (18, 4, 76), (22, 2, 74), (24, 6, 72), (30, 2, 69),
        # Bar 3 (Dm7): cozy bounce
        (32, 4, 72), (36, 2, 74), (38, 4, 76), (42, 4, 74),
        # Bar 4 (Cmaj7): calm rest
        (48, 8, 72), (58, 4, 67),
        # Bar 5 (Fmaj7): brighter B-section lift
        (64, 4, 76), (68, 2, 79), (70, 4, 81), (74, 4, 79), (78, 2, 76),
        # Bar 6 (Em7): floating descent
        (80, 4, 79), (84, 4, 76), (88, 6, 74),
        # Bar 7 (Am9): cozy nostalgic sigh
        (96, 4, 72), (100, 2, 74), (102, 4, 76), (106, 4, 72), (110, 2, 69),
        # Bar 8 (G13sus4 -> G7): gentle turnaround back to bar 1
        (112, 6, 74), (118, 4, 72), (122, 4, 71),
    ]
    echo_delay = 3 * step_samples
    for step, dur_steps, midi in melody:
        start = step * step_samples
        dur_sec = dur_steps * step_samples / SAMPLE_RATE
        note_len = int((dur_sec + 0.16) * SAMPLE_RATE)
        freq = midi_to_hz(midi)
        w1 = 2.0 * math.pi * freq / SAMPLE_RATE
        for n in range(note_len):
            t = n / SAMPLE_RATE
            att = min(1.0, t / 0.008)
            decay = math.exp(-t * 3.1)
            rel = 1.0 if t < dur_sec else max(0.0, 1.0 - (t - dur_sec) / 0.16)
            env = att * decay * rel
            if env <= 1e-4:
                continue
            # Soft 25%-pulse / music-box harmonic blend (band-limited, zero harshness!)
            sample = (
                0.78 * math.sin(w1 * n)
                + 0.28 * math.sin(2.0 * w1 * n)
                + 0.10 * math.sin(3.0 * w1 * n)
                + 0.04 * math.sin(4.0 * w1 * n)
            ) * env
            add_circular(start, n, sample * 0.145)
            # Soft dreamy echo 3 sixteenths later
            add_circular(start + echo_delay, n, sample * 0.036)

    # 4. Gentle Lo-Fi Brushed Percussion Groove
    kick_steps = [0, 8, 10, 16, 24, 28, 32, 40, 42, 48, 56, 64, 72, 74, 80, 88, 92, 96, 104, 106, 112, 120]
    snare_steps = [4, 12, 20, 28, 36, 44, 52, 60, 68, 76, 84, 92, 100, 108, 116, 124]

    # Soft muted lo-fi kick
    kick_len = int(0.095 * SAMPLE_RATE)
    kick_wave = []
    phase = 0.0
    for n in range(kick_len):
        t = n / SAMPLE_RATE
        f = 46.0 + 72.0 * math.exp(-t * 36.0)
        phase += 2.0 * math.pi * f / SAMPLE_RATE
        env = min(1.0, t / 0.003) * math.exp(-t * 28.0)
        kick_wave.append(math.sin(phase) * env * 0.22)
    for st in kick_steps:
        base = st * step_samples
        for n, v in enumerate(kick_wave):
            add_circular(base, n, v)

    # Soft brushed rim/snare
    snare_len = int(0.065 * SAMPLE_RATE)
    for st in snare_steps:
        base = st * step_samples
        lp = 0.0
        for n in range(snare_len):
            t = n / SAMPLE_RATE
            noise = rng.next_float()
            lp += 0.32 * (noise - lp)
            wood = math.sin(2.0 * math.pi * 290.0 * t) * math.exp(-t * 85.0)
            env = min(1.0, t / 0.002) * math.exp(-t * 48.0)
            add_circular(base, n, (lp * 0.075 + wood * 0.055) * env)

    # Delicate swung lo-fi shaker on 8th notes
    shaker_len = int(0.032 * SAMPLE_RATE)
    swing_off = int(0.14 * step_samples)
    for st in range(0, num_steps, 2):
        # Slightly swing off-beat 8ths (st % 4 == 2)
        base = st * step_samples + (swing_off if (st % 4 == 2) else 0)
        accent = 0.030 if (st % 4 == 0) else 0.020
        prev = 0.0
        for n in range(shaker_len):
            t = n / SAMPLE_RATE
            w = rng.next_float()
            hp = w - 0.6 * prev
            prev = w
            env = min(1.0, t / 0.004) * math.exp(-t * 95.0)
            add_circular(base, n, hp * env * accent)

    # Warm master low-pass (circular!) + gentle soft saturation + normalize to 0.90 peak for full 8-bit PCM depth
    buf = one_pole_lowpass(buf, cutoff_hz=4200.0, circular=True)
    buf = [math.tanh(x * 1.15) for x in buf]
    peak = max(abs(x) for x in buf) or 1.0
    scale = 0.90 / peak
    return [x * scale for x in buf]


def generate_bgm_matcha() -> List[float]:
    """
    Track 1 ("MATCHA"): Chill jazzy lo-fi bossa-nova (~17.46s at ~110 BPM, 8 bars, circular wrap).
    Progression:
      A: Dmaj7 | Bm7 | Em7 | A9sus4 -> A7
      B: Dmaj7 | Bm9 | Em9 | A13 -> A7
    Timbre: Warm Rhodes bossa clave chords, wooden marimba/pluck melody + echo,
    syncopated triangle bossa bass, soft bossa rimshot clave & brushed shaker.
    """
    step_samples = 2476  # 1/16 note (~0.1364s -> 110.00 BPM)
    num_steps = 8 * 16   # 128 sixteenth notes
    total_samples = num_steps * step_samples
    buf = [0.0] * total_samples
    rng = LCG(7719)

    def add_circular(start_idx: int, idx_offset: int, val: float) -> None:
        buf[(start_idx + idx_offset) % total_samples] += val

    # 1. Warm Rhodes Bossa-Nova Syncopated Chords
    #    Dmaj7 (D3 F#3 A3 C#4) | Bm7 (B2 D3 F#3 A3) | Em7 (E3 G3 B3 D4) | A9sus4/A7
    chords = [
        # Bar 1: Dmaj7 (bossa 3-side: steps 0, 6, 12)
        (0,  5, [50, 54, 57, 61]),
        (6,  5, [50, 54, 57, 61]),
        (12, 4, [50, 54, 57, 61, 64]),
        # Bar 2: Bm7 (bossa 2-side: steps 2, 8, 14)
        (18, 5, [47, 50, 54, 57]),
        (24, 5, [47, 50, 54, 57]),
        (30, 4, [47, 50, 54, 57, 61]),
        # Bar 3: Em7
        (32, 5, [52, 55, 59, 62]),
        (38, 5, [52, 55, 59, 62]),
        (44, 4, [52, 55, 59, 62, 66]),
        # Bar 4: A9sus4 -> A7
        (50, 6, [45, 52, 55, 59, 62]),
        (56, 6, [45, 52, 55, 61]),
        (62, 3, [45, 52, 55, 61]),
        # Bar 5: Dmaj9
        (64, 5, [50, 54, 57, 61, 64]),
        (70, 5, [50, 54, 57, 61]),
        (76, 4, [50, 54, 57, 61, 66]),
        # Bar 6: Bm9
        (82, 5, [47, 50, 54, 57, 61]),
        (88, 5, [47, 50, 54, 57]),
        (94, 4, [47, 50, 54, 61]),
        # Bar 7: Em9
        (96, 5, [52, 55, 59, 62, 66]),
        (102, 5, [52, 55, 59, 62]),
        (108, 4, [52, 55, 59, 64]),
        # Bar 8: A13 -> A7
        (114, 6, [45, 52, 55, 61, 66]),
        (120, 6, [45, 52, 55, 61, 64]),
        (126, 2, [45, 52, 55, 61]),
    ]

    for step, dur_steps, notes in chords:
        base_start = step * step_samples
        dur_sec = dur_steps * step_samples / SAMPLE_RATE
        note_len = int((dur_sec + 0.18) * SAMPLE_RATE)
        amp_per_voice = 0.080 / math.sqrt(len(notes) / 4.0)
        for v_idx, midi in enumerate(notes):
            freq = midi_to_hz(midi)
            strum = int(v_idx * 0.008 * SAMPLE_RATE)
            w1 = 2.0 * math.pi * freq / SAMPLE_RATE
            for n in range(note_len):
                t = n / SAMPLE_RATE
                att = min(1.0, t / 0.012)
                decay = math.exp(-t * 1.9)
                rel = 1.0 if t < dur_sec else max(0.0, 1.0 - (t - dur_sec) / 0.18)
                env = att * decay * rel
                if env <= 1e-4:
                    continue
                tine = math.exp(-t * 16.0) * 0.15
                sample = (
                    math.sin(w1 * n)
                    + 0.16 * math.sin(2.0 * w1 * n)
                    + (0.03 + tine) * math.sin(3.0 * w1 * n)
                )
                add_circular(base_start + strum, n, sample * env * amp_per_voice)

    # 2. Syncopated Warm Triangle Bossa Bass (dotted-quarter + eighth feel)
    bass_notes = [
        # Bar 1: D2 -> A2
        (0, 6, 38), (6, 2, 45), (8, 6, 45), (14, 2, 38),
        # Bar 2: B1/B2 -> F#2
        (16, 6, 47), (22, 2, 42), (24, 6, 42), (30, 2, 47),
        # Bar 3: E2 -> B2
        (32, 6, 40), (38, 2, 47), (40, 6, 47), (46, 2, 40),
        # Bar 4: A2 -> E2 -> G2
        (48, 6, 45), (54, 2, 40), (56, 4, 45), (60, 4, 43),
        # Bar 5: D2 -> A2
        (64, 6, 38), (70, 2, 45), (72, 6, 45), (78, 2, 42),
        # Bar 6: B2 -> F#2
        (80, 6, 47), (86, 2, 42), (88, 6, 42), (94, 2, 45),
        # Bar 7: E2 -> B2
        (96, 6, 40), (102, 2, 47), (104, 6, 47), (110, 2, 40),
        # Bar 8: A2 -> E2 -> A2
        (112, 6, 45), (118, 2, 40), (120, 6, 45), (126, 2, 43),
    ]
    for step, dur_steps, midi in bass_notes:
        start = step * step_samples
        dur_sec = dur_steps * step_samples / SAMPLE_RATE
        note_len = int((dur_sec + 0.07) * SAMPLE_RATE)
        freq = midi_to_hz(midi)
        w1 = 2.0 * math.pi * freq / SAMPLE_RATE
        for n in range(note_len):
            t = n / SAMPLE_RATE
            att = min(1.0, t / 0.012)
            decay = math.exp(-t * 1.8)
            rel = 1.0 if t < dur_sec else max(0.0, 1.0 - (t - dur_sec) / 0.07)
            env = att * decay * rel
            if env <= 1e-4:
                continue
            sample = (
                0.86 * math.sin(w1 * n)
                + 0.13 * math.sin(2.0 * w1 * n)
                - 0.06 * math.sin(3.0 * w1 * n)
            )
            add_circular(start, n, sample * env * 0.23)

    # 3. Cozy Wooden Marimba / Nylon Pluck Bossa Melody + 3-sixteenth Echo
    #    D major pentatonic + sweet major 7th/9th color (D5=74, E5=76, F#5=78, A5=81, B5=83, C#6=85)
    melody = [
        # Bar 1 (Dmaj7): breezy syncopated opening
        (2,  4, 78), (6,  4, 76), (10, 4, 74), (14, 4, 73),
        # Bar 2 (Bm7): playful answer
        (20, 4, 74), (24, 4, 78), (28, 4, 76),
        # Bar 3 (Em7): sunny glide
        (34, 4, 79), (38, 2, 78), (40, 4, 76), (44, 4, 74),
        # Bar 4 (A9sus4 -> A7): warm pause
        (50, 6, 76), (58, 4, 73),
        # Bar 5 (Dmaj9): B-section bloom higher
        (66, 4, 81), (70, 4, 78), (74, 4, 76), (78, 4, 78),
        # Bar 6 (Bm9): cozy descending sigh
        (84, 4, 81), (88, 4, 78), (92, 4, 74),
        # Bar 7 (Em9): floating bossa phrase
        (98, 4, 79), (102, 2, 81), (104, 4, 79), (108, 4, 76),
        # Bar 8 (A13 -> A7): gentle turnaround back to Dmaj7
        (114, 4, 78), (118, 4, 76), (122, 4, 73),
    ]
    echo_delay = 3 * step_samples
    for step, dur_steps, midi in melody:
        start = step * step_samples
        dur_sec = dur_steps * step_samples / SAMPLE_RATE
        note_len = int((dur_sec + 0.14) * SAMPLE_RATE)
        freq = midi_to_hz(midi)
        w1 = 2.0 * math.pi * freq / SAMPLE_RATE
        for n in range(note_len):
            t = n / SAMPLE_RATE
            att = min(1.0, t / 0.004)
            decay = math.exp(-t * 4.4)
            rel = 1.0 if t < dur_sec else max(0.0, 1.0 - (t - dur_sec) / 0.14)
            env = att * decay * rel
            if env <= 1e-4:
                continue
            # Authentic cozy wooden marimba / nylon pluck harmonic blend
            wood_ping = math.exp(-t * 28.0) * 0.22
            sample = (
                0.82 * math.sin(w1 * n)
                + 0.15 * math.sin(2.0 * w1 * n)
                + wood_ping * math.sin(3.98 * w1 * n)
            ) * env
            add_circular(start, n, sample * 0.165)
            add_circular(start + echo_delay, n, sample * 0.042)

    # 4. Bossa-Nova Soft Kick, Cross-Stick Rimshot Clave, and Swung 16th Shaker
    kick_len = int(0.085 * SAMPLE_RATE)
    kick_wave = []
    phase = 0.0
    for n in range(kick_len):
        t = n / SAMPLE_RATE
        f = 48.0 + 62.0 * math.exp(-t * 38.0)
        phase += 2.0 * math.pi * f / SAMPLE_RATE
        env = min(1.0, t / 0.003) * math.exp(-t * 32.0)
        kick_wave.append(math.sin(phase) * env * 0.18)

    for bar in range(8):
        for off in (0, 6, 8, 14):
            base = (bar * 16 + off) * step_samples
            for n, v in enumerate(kick_wave):
                add_circular(base, n, v)

    # Warm woody cross-stick rimshot on classic 2-bar bossa clave
    rim_len = int(0.032 * SAMPLE_RATE)
    for pair in range(4):
        base_bar = pair * 32
        for off in (0, 3, 6, 10, 12, 18, 22, 26, 30):
            base = (base_bar + off) * step_samples
            for n in range(rim_len):
                t = n / SAMPLE_RATE
                env = min(1.0, t / 0.0015) * math.exp(-t * 110.0)
                tone = (
                    0.65 * math.sin(2.0 * math.pi * 540.0 * t)
                    + 0.35 * math.sin(2.0 * math.pi * 1120.0 * t)
                )
                click = rng.next_float() * math.exp(-t * 220.0) * 0.25
                add_circular(base, n, (tone + click) * env * 0.068)

    # Cozy soft bossa 16th-note shaker
    shaker_len = int(0.024 * SAMPLE_RATE)
    for st in range(num_steps):
        base = st * step_samples
        mod = st % 4
        accent = (0.026, 0.012, 0.020, 0.014)[mod]
        prev = 0.0
        for n in range(shaker_len):
            t = n / SAMPLE_RATE
            w = rng.next_float()
            hp = w - 0.65 * prev
            prev = w
            env = min(1.0, t / 0.003) * math.exp(-t * 115.0)
            add_circular(base, n, hp * env * accent)

    buf = one_pole_lowpass(buf, cutoff_hz=4000.0, circular=True)
    buf = [math.tanh(x * 1.15) for x in buf]
    peak = max(abs(x) for x in buf) or 1.0
    scale = 0.90 / peak
    return [x * scale for x in buf]


def generate_bgm_moonlit() -> List[float]:
    """
    Track 2 ("MOONLIT"): Dreamy late-night lo-fi chillhop lullaby (~19.16s at ~100 BPM,
    8 bars, circular wrap).
    Progression:
      A: Ebmaj7 | Cm9 | Abmaj7 | Bb13sus4
      B: Ebmaj7 | Cm9 | Fm9    | Bb13sus4 -> Bb7
    Timbre: Warm soft sine/triangle pad chords, delicate music-box / celesta arpeggio &
    tender melody with dreamy echo, deep cozy sub-triangle bass, laid-back mellow brushed beat.
    """
    step_samples = 2718  # 1/16 note (~0.1497s -> 100.2 BPM, 8 bars = 19.16s; gentle chillhop sway)
    num_steps = 8 * 16   # 128 sixteenth notes
    total_samples = num_steps * step_samples
    buf = [0.0] * total_samples
    rng = LCG(9041)

    def add_circular(start_idx: int, idx_offset: int, val: float) -> None:
        buf[(start_idx + idx_offset) % total_samples] += val

    # 1. Lush Warm Sine/Triangle Dreamy Pad Chords (slow swell, subtle breath vibrato)
    pads = [
        # Bar 1: Ebmaj7 (Eb3 G3 Bb3 D4)
        (0,  16, [51, 55, 58, 62]),
        # Bar 2: Cm9 (C3 G3 Bb3 D4 Eb4)
        (16, 16, [48, 55, 58, 62, 63]),
        # Bar 3: Abmaj7 (Ab2 Eb3 G3 C4)
        (32, 16, [44, 51, 55, 60]),
        # Bar 4: Bb13sus4 (Bb2 Eb3 Ab3 C4 G4)
        (48, 16, [46, 51, 56, 60, 67]),
        # Bar 5: Ebmaj9
        (64, 16, [51, 55, 58, 62, 65]),
        # Bar 6: Cm9
        (80, 16, [48, 55, 58, 62, 63]),
        # Bar 7: Fm9 (F3 Ab3 C4 Eb4 G4)
        (96, 16, [53, 56, 60, 63, 67]),
        # Bar 8: Bb13sus4 -> Bb7
        (112, 8, [46, 51, 56, 60, 65]),
        (120, 8, [46, 50, 56, 60, 65]),
    ]

    for step, dur_steps, notes in pads:
        base_start = step * step_samples
        dur_sec = dur_steps * step_samples / SAMPLE_RATE
        note_len = int((dur_sec + 0.35) * SAMPLE_RATE)
        amp_per_voice = 0.068 / math.sqrt(len(notes) / 4.0)
        for midi in notes:
            freq = midi_to_hz(midi)
            w1 = 2.0 * math.pi * freq / SAMPLE_RATE
            for n in range(note_len):
                t = n / SAMPLE_RATE
                att = min(1.0, t / 0.095)
                rel = 1.0 if t < dur_sec else max(0.0, 1.0 - (t - dur_sec) / 0.35)
                env = att * rel
                if env <= 1e-4:
                    continue
                pad = (
                    0.86 * math.sin(w1 * n)
                    + 0.10 * math.sin(2.0 * w1 * n)
                    - 0.06 * math.sin(3.0 * w1 * n)
                )
                add_circular(base_start, n, pad * env * amp_per_voice)

    # 2. Delicate Music-Box / Celesta Background Twinkle Arpeggio
    arp_bars = [
        [63, 67, 70, 74, 70, 67, 74, 70],  # Bar 1: Ebmaj7
        [60, 67, 70, 74, 75, 74, 70, 67],  # Bar 2: Cm9
        [63, 67, 68, 72, 75, 72, 68, 67],  # Bar 3: Abmaj7
        [65, 68, 70, 72, 75, 72, 70, 68],  # Bar 4: Bb13sus4
        [63, 67, 70, 74, 77, 74, 70, 67],  # Bar 5: Ebmaj9
        [60, 67, 70, 74, 75, 74, 70, 67],  # Bar 6: Cm9
        [65, 68, 72, 75, 79, 75, 72, 68],  # Bar 7: Fm9
        [65, 68, 70, 74, 77, 74, 70, 65],  # Bar 8: Bb13sus4 -> Bb7
    ]
    for bar, notes in enumerate(arp_bars):
        for i, midi in enumerate(notes):
            start = (bar * 16 + i * 2) * step_samples
            note_len = int(0.45 * SAMPLE_RATE)
            freq = midi_to_hz(midi)
            w1 = 2.0 * math.pi * freq / SAMPLE_RATE
            for n in range(note_len):
                t = n / SAMPLE_RATE
                env = min(1.0, t / 0.004) * math.exp(-t * 6.5)
                if env <= 1e-4:
                    continue
                celesta = (
                    0.82 * math.sin(w1 * n)
                    + 0.16 * math.sin(2.0 * w1 * n)
                    + 0.07 * math.sin(3.0 * w1 * n) * math.exp(-t * 15.0)
                )
                add_circular(start, n, celesta * env * 0.052)

    # 3. Tender Lullaby Top Melody (sparkling celesta-bell + dreamy 6-sixteenth echo)
    #    Eb major: Eb5=75, F5=77, G5=79, Ab5=80, Bb5=82, C6=84, D6=86
    melody = [
        # Bar 1 (Ebmaj7)
        (0,  6, 79), (6,  4, 77), (10, 6, 75),
        # Bar 2 (Cm9)
        (18, 4, 74), (22, 4, 75), (26, 6, 79),
        # Bar 3 (Abmaj7)
        (32, 6, 80), (38, 4, 79), (42, 6, 75),
        # Bar 4 (Bb13sus4)
        (48, 10, 77), (60, 4, 75),
        # Bar 5 (Ebmaj9)
        (64, 6, 82), (70, 4, 79), (74, 6, 77),
        # Bar 6 (Cm9)
        (82, 4, 75), (86, 4, 77), (90, 6, 79),
        # Bar 7 (Fm9)
        (96, 6, 80), (102, 4, 82), (106, 6, 79),
        # Bar 8 (Bb13sus4 -> Bb7)
        (112, 8, 77), (120, 6, 74),
    ]
    echo_delay = 6 * step_samples
    for step, dur_steps, midi in melody:
        start = step * step_samples
        dur_sec = dur_steps * step_samples / SAMPLE_RATE
        note_len = int((dur_sec + 0.32) * SAMPLE_RATE)
        freq = midi_to_hz(midi)
        w1 = 2.0 * math.pi * freq / SAMPLE_RATE
        for n in range(note_len):
            t = n / SAMPLE_RATE
            att = min(1.0, t / 0.010)
            decay = math.exp(-t * 2.4)
            rel = 1.0 if t < dur_sec else max(0.0, 1.0 - (t - dur_sec) / 0.32)
            env = att * decay * rel
            if env <= 1e-4:
                continue
            sparkle = math.exp(-t * 14.0) * 0.14
            sample = (
                0.84 * math.sin(w1 * n)
                + 0.18 * math.sin(2.0 * w1 * n)
                + (0.04 + sparkle) * math.sin(3.0 * w1 * n)
            ) * env
            add_circular(start, n, sample * 0.138)
            add_circular(start + echo_delay, n, sample * 0.038)

    # 4. Deep Cozy Sub-Triangle Bass
    bass_notes = [
        (0,  10, 39), (10, 6, 39),  # Eb2
        (16, 10, 36), (26, 6, 43),  # C2 -> G2
        (32, 10, 44), (42, 6, 39),  # Ab2 -> Eb2
        (48, 12, 46), (60, 4, 41),  # Bb2 -> F2
        (64, 10, 39), (74, 6, 46),  # Eb2 -> Bb2
        (80, 10, 36), (90, 6, 43),  # C2 -> G2
        (96, 10, 41), (106, 6, 44), # F2 -> Ab2
        (112, 8, 46), (120, 8, 46), # Bb2
    ]
    for step, dur_steps, midi in bass_notes:
        start = step * step_samples
        dur_sec = dur_steps * step_samples / SAMPLE_RATE
        note_len = int((dur_sec + 0.12) * SAMPLE_RATE)
        freq = midi_to_hz(midi)
        w1 = 2.0 * math.pi * freq / SAMPLE_RATE
        for n in range(note_len):
            t = n / SAMPLE_RATE
            att = min(1.0, t / 0.025)
            decay = math.exp(-t * 0.9)
            rel = 1.0 if t < dur_sec else max(0.0, 1.0 - (t - dur_sec) / 0.12)
            env = att * decay * rel
            if env <= 1e-4:
                continue
            sample = 0.90 * math.sin(w1 * n) + 0.10 * math.sin(2.0 * w1 * n)
            add_circular(start, n, sample * env * 0.25)

    # 5. Laid-Back Mellow Chillhop Brushed Beat
    kick_len = int(0.11 * SAMPLE_RATE)
    kick_wave = []
    phase = 0.0
    for n in range(kick_len):
        t = n / SAMPLE_RATE
        f = 42.0 + 58.0 * math.exp(-t * 32.0)
        phase += 2.0 * math.pi * f / SAMPLE_RATE
        env = min(1.0, t / 0.005) * math.exp(-t * 24.0)
        kick_wave.append(math.sin(phase) * env * 0.19)

    for bar in range(8):
        k_offs = (0, 10) if (bar % 2 == 0) else (0, 7, 10)
        for off in k_offs:
            base = (bar * 16 + off) * step_samples
            for n, v in enumerate(kick_wave):
                add_circular(base, n, v)

    # Soft dusty brushed snare on beats 2 & 4
    snare_len = int(0.085 * SAMPLE_RATE)
    for bar in range(8):
        for off in (4, 12):
            base = (bar * 16 + off) * step_samples
            lp = 0.0
            for n in range(snare_len):
                t = n / SAMPLE_RATE
                noise = rng.next_float()
                lp += 0.22 * (noise - lp)
                body = math.sin(2.0 * math.pi * 235.0 * t) * math.exp(-t * 60.0)
                env = min(1.0, t / 0.006) * math.exp(-t * 36.0)
                add_circular(base, n, (lp * 0.068 + body * 0.036) * env)

    # Sleepy swung 8th lo-fi brush hat
    hat_len = int(0.040 * SAMPLE_RATE)
    swing_off = int(0.20 * step_samples)
    for st in range(0, num_steps, 2):
        base = st * step_samples + (swing_off if (st % 4 == 2) else 0)
        accent = 0.022 if (st % 4 == 0) else 0.015
        prev = 0.0
        for n in range(hat_len):
            t = n / SAMPLE_RATE
            w = rng.next_float()
            hp = w - 0.55 * prev
            prev = w
            env = min(1.0, t / 0.006) * math.exp(-t * 72.0)
            add_circular(base, n, hp * env * accent)

    # Extra-warm late-night tape low-pass (3400 Hz)
    buf = one_pole_lowpass(buf, cutoff_hz=3400.0, circular=True)
    buf = [math.tanh(x * 1.15) for x in buf]
    peak = max(abs(x) for x in buf) or 1.0
    scale = 0.90 / peak
    return [x * scale for x in buf]


def generate_bgm_pebble() -> List[float]:
    """
    Track 3 ("PEBBLE"): Upbeat cozy Sunday cafe stroll (~15.74s at ~122 BPM, 8 bars, circular wrap).
    Progression:
      A: Gmaj7 | Em9 | Cmaj7 | D9
      B: Bm7   | Em7 | Am7   | D13
    Timbre: Rhythmic electric-piano comping, bouncy warm triangle walking bass,
    playful warm-filtered 25% pulse + bell melody, light swung hi-hat & cozy kick/snare.
    """
    step_samples = 2232  # 1/16 note (~0.1229s -> 122.02 BPM)
    num_steps = 8 * 16   # 128 sixteenth notes
    total_samples = num_steps * step_samples
    buf = [0.0] * total_samples
    rng = LCG(3187)

    def add_circular(start_idx: int, idx_offset: int, val: float) -> None:
        buf[(start_idx + idx_offset) % total_samples] += val

    # 1. Rhythmic Cafe Electric-Piano Comping (lively off-beat push)
    chords = [
        # Bar 1: Gmaj7 (G3 B3 D4 F#4)
        (0,  4, [55, 59, 62, 66]),
        (6,  4, [55, 59, 62, 66]),
        (10, 4, [55, 59, 62, 66]),
        # Bar 2: Em9 (E3 G3 B3 D4 F#4)
        (16, 4, [52, 55, 59, 62, 66]),
        (22, 4, [52, 55, 59, 62]),
        (26, 4, [52, 55, 59, 66]),
        # Bar 3: Cmaj7 (C3 E3 G3 B3)
        (32, 4, [48, 52, 55, 59]),
        (38, 4, [48, 52, 55, 59]),
        (42, 4, [48, 52, 55, 59, 62]),
        # Bar 4: D9 (D3 F#3 A3 C4 E4)
        (48, 4, [50, 54, 57, 60, 64]),
        (54, 4, [50, 54, 57, 60]),
        (58, 4, [50, 54, 57, 60, 64]),
        # Bar 5: Bm7 (B2 D3 F#3 A3)
        (64, 4, [47, 50, 54, 57]),
        (70, 4, [47, 50, 54, 57]),
        (74, 4, [47, 50, 54, 57, 62]),
        # Bar 6: Em7 (E3 G3 B3 D4)
        (80, 4, [52, 55, 59, 62]),
        (86, 4, [52, 55, 59, 62]),
        (90, 4, [52, 55, 59, 64]),
        # Bar 7: Am7 (A2 E3 G3 C4)
        (96, 4, [45, 52, 55, 60]),
        (102, 4, [45, 52, 55, 60]),
        (106, 4, [45, 52, 55, 59, 60]),
        # Bar 8: D13 (D3 F#3 C4 E4 B4 -> compact D3 F#3 A3 C4 B3)
        (112, 4, [50, 54, 60, 64, 69]),
        (118, 4, [50, 54, 57, 60, 64]),
        (122, 4, [50, 54, 57, 60, 62]),
    ]

    for step, dur_steps, notes in chords:
        base_start = step * step_samples
        dur_sec = dur_steps * step_samples / SAMPLE_RATE
        note_len = int((dur_sec + 0.14) * SAMPLE_RATE)
        amp_per_voice = 0.078 / math.sqrt(len(notes) / 4.0)
        for v_idx, midi in enumerate(notes):
            freq = midi_to_hz(midi)
            strum = int(v_idx * 0.006 * SAMPLE_RATE)
            w1 = 2.0 * math.pi * freq / SAMPLE_RATE
            for n in range(note_len):
                t = n / SAMPLE_RATE
                att = min(1.0, t / 0.008)
                decay = math.exp(-t * 2.5)
                rel = 1.0 if t < dur_sec else max(0.0, 1.0 - (t - dur_sec) / 0.14)
                env = att * decay * rel
                if env <= 1e-4:
                    continue
                tine = math.exp(-t * 18.0) * 0.16
                sample = (
                    math.sin(w1 * n)
                    + 0.18 * math.sin(2.0 * w1 * n)
                    + (0.04 + tine) * math.sin(3.0 * w1 * n)
                )
                add_circular(base_start + strum, n, sample * env * amp_per_voice)

    # 2. Bouncy Warm Triangle Walking Bass (4-beat strolling line!)
    bass_notes = [
        # Bar 1 (Gmaj7): G2 B2 D3 F#3
        (0, 4, 43), (4, 4, 47), (8, 4, 50), (12, 4, 54),
        # Bar 2 (Em9): E2 G2 B2 D3
        (16, 4, 40), (20, 4, 43), (24, 4, 47), (28, 4, 50),
        # Bar 3 (Cmaj7): C2 E2 G2 B2
        (32, 4, 36), (36, 4, 40), (40, 4, 43), (44, 4, 47),
        # Bar 4 (D9): D2 F#2 A2 C3
        (48, 4, 38), (52, 4, 42), (56, 4, 45), (60, 4, 48),
        # Bar 5 (Bm7): B2 A2 F#2 D2
        (64, 4, 47), (68, 4, 45), (72, 4, 42), (76, 4, 38),
        # Bar 6 (Em7): E2 G2 B2 G2
        (80, 4, 40), (84, 4, 43), (88, 4, 47), (92, 4, 43),
        # Bar 7 (Am7): A2 G2 E2 C2
        (96, 4, 45), (100, 4, 43), (104, 4, 40), (108, 4, 36),
        # Bar 8 (D13): D2 F#2 A2 F#2
        (112, 4, 38), (116, 4, 42), (120, 4, 45), (124, 4, 42),
    ]
    for step, dur_steps, midi in bass_notes:
        start = step * step_samples
        dur_sec = dur_steps * step_samples / SAMPLE_RATE
        note_len = int((dur_sec + 0.06) * SAMPLE_RATE)
        freq = midi_to_hz(midi)
        w1 = 2.0 * math.pi * freq / SAMPLE_RATE
        for n in range(note_len):
            t = n / SAMPLE_RATE
            att = min(1.0, t / 0.010)
            decay = math.exp(-t * 2.2)
            rel = 1.0 if t < dur_sec else max(0.0, 1.0 - (t - dur_sec) / 0.06)
            env = att * decay * rel
            if env <= 1e-4:
                continue
            sample = (
                0.84 * math.sin(w1 * n)
                + 0.16 * math.sin(2.0 * w1 * n)
                - 0.08 * math.sin(3.0 * w1 * n)
            )
            add_circular(start, n, sample * env * 0.22)

    # 3. Playful Warm-Filtered 25% Pulse + Bell Cafe Stroll Melody + Light Slapback Echo
    #    G major: G5=79, A5=81, B5=83, C6=84, D6=86, E6=88, F#5=78, D5=74, E5=76
    melody = [
        # Bar 1 (Gmaj7): cheerful bouncy hop
        (0,  3, 79), (4,  2, 83), (6,  4, 86), (10, 2, 83), (12, 4, 81),
        # Bar 2 (Em9): sunny step down
        (16, 4, 79), (20, 2, 78), (22, 4, 76), (26, 4, 79),
        # Bar 3 (Cmaj7): playful lilting jump
        (32, 3, 76), (36, 2, 79), (38, 4, 83), (42, 4, 81),
        # Bar 4 (D9): crisp cadence lift
        (48, 6, 78), (56, 2, 79), (58, 4, 81),
        # Bar 5 (Bm7): B-section high sparkle
        (64, 4, 83), (68, 2, 86), (70, 4, 88), (74, 4, 86),
        # Bar 6 (Em7): breezy cascade
        (80, 4, 83), (84, 2, 81), (86, 4, 79), (90, 4, 76),
        # Bar 7 (Am7): cozy upbeat bounce
        (96, 3, 79), (100, 2, 81), (102, 4, 84), (106, 4, 83),
        # Bar 8 (D13): sunny turnaround back to Gmaj7
        (112, 4, 81), (116, 4, 79), (120, 4, 78), (124, 4, 74),
    ]
    echo_delay = 2 * step_samples
    for step, dur_steps, midi in melody:
        start = step * step_samples
        dur_sec = dur_steps * step_samples / SAMPLE_RATE
        note_len = int((dur_sec + 0.12) * SAMPLE_RATE)
        freq = midi_to_hz(midi)
        w1 = 2.0 * math.pi * freq / SAMPLE_RATE
        for n in range(note_len):
            t = n / SAMPLE_RATE
            att = min(1.0, t / 0.005)
            decay = math.exp(-t * 3.8)
            rel = 1.0 if t < dur_sec else max(0.0, 1.0 - (t - dur_sec) / 0.12)
            env = att * decay * rel
            if env <= 1e-4:
                continue
            # Band-limited 25% pulse warmth + cozy bell attack glint
            bell = math.exp(-t * 22.0) * 0.20
            sample = (
                0.70 * math.sin(w1 * n)
                + (0.34 + bell) * math.sin(2.0 * w1 * n)
                + 0.14 * math.sin(3.0 * w1 * n)
                + 0.05 * math.sin(5.0 * w1 * n)
            ) * env
            add_circular(start, n, sample * 0.140)
            add_circular(start + echo_delay, n, sample * 0.032)

    # 4. Light Swung Hi-Hat & Cozy Cafe Kick/Snare
    kick_len = int(0.082 * SAMPLE_RATE)
    kick_wave = []
    phase = 0.0
    for n in range(kick_len):
        t = n / SAMPLE_RATE
        f = 50.0 + 75.0 * math.exp(-t * 42.0)
        phase += 2.0 * math.pi * f / SAMPLE_RATE
        env = min(1.0, t / 0.0025) * math.exp(-t * 32.0)
        kick_wave.append(math.sin(phase) * env * 0.20)

    for bar in range(8):
        k_offs = (0, 6, 8) if (bar % 2 == 0) else (0, 6, 8, 14)
        for off in k_offs:
            base = (bar * 16 + off) * step_samples
            for n, v in enumerate(kick_wave):
                add_circular(base, n, v)

    # Light snappy cafe brush snare on beats 2 & 4 (+ ghost tap on beat 4-and in bars 4, 8)
    snare_len = int(0.055 * SAMPLE_RATE)
    for bar in range(8):
        s_offs = [4, 12] + ([15] if bar in (3, 7) else [])
        for off in s_offs:
            base = (bar * 16 + off) * step_samples
            g = 0.55 if off == 15 else 1.0
            lp = 0.0
            for n in range(snare_len):
                t = n / SAMPLE_RATE
                noise = rng.next_float()
                lp += 0.36 * (noise - lp)
                snap = math.sin(2.0 * math.pi * 330.0 * t) * math.exp(-t * 95.0)
                env = min(1.0, t / 0.002) * math.exp(-t * 54.0)
                add_circular(base, n, (lp * 0.072 + snap * 0.052) * env * g)

    # Swung cafe hi-hat groove (quarter + swung off-beat 8th)
    hat_len = int(0.026 * SAMPLE_RATE)
    swing_off = int(0.24 * step_samples)
    for st in range(0, num_steps, 2):
        is_off = (st % 4 == 2)
        base = st * step_samples + (swing_off if is_off else 0)
        accent = 0.032 if (st % 4 == 0) else 0.022
        prev = 0.0
        for n in range(hat_len):
            t = n / SAMPLE_RATE
            w = rng.next_float()
            hp = w - 0.72 * prev
            prev = w
            env = min(1.0, t / 0.002) * math.exp(-t * 110.0)
            add_circular(base, n, hp * env * accent)

    buf = one_pole_lowpass(buf, cutoff_hz=4500.0, circular=True)
    buf = [math.tanh(x * 1.15) for x in buf]
    peak = max(abs(x) for x in buf) or 1.0
    scale = 0.90 / peak
    return [x * scale for x in buf]


def normalize_sfx(samples: List[float], target_peak: float = 0.78) -> List[float]:
    # Tiny 2ms fade-in/out to guarantee zero clicks
    fade = min(int(0.002 * SAMPLE_RATE), len(samples) // 4)
    for i in range(fade):
        g = i / float(fade)
        samples[i] *= g
        samples[-1 - i] *= g
    peak = max(abs(x) for x in samples) or 1.0
    scale = target_peak / peak
    return [x * scale for x in samples]


def gen_sfx_move() -> List[float]:
    """~0.035s: soft wooden marimba/click tick."""
    n_tot = int(0.036 * SAMPLE_RATE)
    out = []
    phase = 0.0
    for n in range(n_tot):
        t = n / SAMPLE_RATE
        f = 540.0 + 180.0 * math.exp(-t * 140.0)
        phase += 2.0 * math.pi * f / SAMPLE_RATE
        env = min(1.0, t / 0.002) * math.exp(-t * 95.0)
        s = math.sin(phase) + 0.25 * math.sin(2.0 * phase)
        out.append(s * env)
    return normalize_sfx(out, 0.58)


def gen_sfx_switch() -> List[float]:
    """~0.075s: gentle cozy two-tone wooden pluck (E5 -> G5)."""
    n_tot = int(0.076 * SAMPLE_RATE)
    out = [0.0] * n_tot
    tones = [(0.0, 659.25, 0.05), (0.028, 783.99, 0.055)]
    for t0, freq, dur in tones:
        start = int(t0 * SAMPLE_RATE)
        length = int(dur * SAMPLE_RATE)
        w = 2.0 * math.pi * freq / SAMPLE_RATE
        for n in range(length):
            if start + n >= n_tot:
                break
            t = n / SAMPLE_RATE
            env = min(1.0, t / 0.003) * math.exp(-t * 58.0)
            s = math.sin(w * n) + 0.22 * math.sin(2.0 * w * n) + 0.08 * math.sin(3.0 * w * n)
            out[start + n] += s * env
    return normalize_sfx(out, 0.68)


def gen_sfx_place() -> List[float]:
    """~0.115s: warm satisfying soft-thud + pastel pop."""
    n_tot = int(0.115 * SAMPLE_RATE)
    out = [0.0] * n_tot
    # Soft warm thud
    ph = 0.0
    for n in range(int(0.075 * SAMPLE_RATE)):
        t = n / SAMPLE_RATE
        f = 78.0 + 110.0 * math.exp(-t * 55.0)
        ph += 2.0 * math.pi * f / SAMPLE_RATE
        env = min(1.0, t / 0.002) * math.exp(-t * 42.0)
        out[n] += math.sin(ph) * env * 0.85
    # Cheerful pastel pop (C5 -> G5 glide)
    ph2 = 0.0
    start2 = int(0.012 * SAMPLE_RATE)
    for n in range(n_tot - start2):
        t = n / SAMPLE_RATE
        f = 523.25 + 260.0 * (1.0 - math.exp(-t * 45.0))
        ph2 += 2.0 * math.pi * f / SAMPLE_RATE
        env = min(1.0, t / 0.004) * math.exp(-t * 32.0)
        out[start2 + n] += (math.sin(ph2) + 0.20 * math.sin(2.0 * ph2)) * env * 0.65
    return normalize_sfx(out, 0.78)


def gen_sfx_invalid() -> List[float]:
    """~0.145s: gentle muted low double-bonk (non-harsh!)."""
    n_tot = int(0.145 * SAMPLE_RATE)
    out = [0.0] * n_tot
    for t0, freq in ((0.0, 174.61), (0.062, 146.83)):
        start = int(t0 * SAMPLE_RATE)
        length = int(0.075 * SAMPLE_RATE)
        w = 2.0 * math.pi * freq / SAMPLE_RATE
        for n in range(length):
            if start + n >= n_tot:
                break
            t = n / SAMPLE_RATE
            env = min(1.0, t / 0.004) * math.exp(-t * 36.0)
            s = math.sin(w * n) + 0.18 * math.sin(2.0 * w * n)
            out[start + n] += s * env
    return normalize_sfx(one_pole_lowpass(out, 900.0), 0.70)


def gen_sfx_clear1() -> List[float]:
    """~0.29s: warm major triad chime (C5 -> E5 -> G5)."""
    n_tot = int(0.29 * SAMPLE_RATE)
    out = [0.0] * n_tot
    notes = [(0.0, 72), (0.048, 76), (0.096, 79)]
    for t0, midi in notes:
        start = int(t0 * SAMPLE_RATE)
        freq = midi_to_hz(midi)
        w = 2.0 * math.pi * freq / SAMPLE_RATE
        for n in range(n_tot - start):
            t = n / SAMPLE_RATE
            env = min(1.0, t / 0.005) * math.exp(-t * 11.5)
            bell = math.exp(-t * 25.0) * 0.25
            s = math.sin(w * n) + 0.24 * math.sin(2.0 * w * n) + bell * math.sin(3.0 * w * n)
            out[start + n] += s * env
    return normalize_sfx(out, 0.80)


def gen_sfx_clear_multi() -> List[float]:
    """~0.46s: sparkling ascending cozy arpeggio (C5 E5 G5 B5 D6 E6)."""
    n_tot = int(0.46 * SAMPLE_RATE)
    out = [0.0] * n_tot
    notes = [
        (0.000, 72),
        (0.045, 76),
        (0.090, 79),
        (0.135, 83),
        (0.180, 86),
        (0.225, 88),
    ]
    for i, (t0, midi) in enumerate(notes):
        start = int(t0 * SAMPLE_RATE)
        freq = midi_to_hz(midi)
        w = 2.0 * math.pi * freq / SAMPLE_RATE
        gain = 0.75 + 0.06 * i
        for n in range(n_tot - start):
            t = n / SAMPLE_RATE
            env = min(1.0, t / 0.004) * math.exp(-t * 8.5)
            shimmer = 1.0 + 0.06 * math.sin(2.0 * math.pi * 12.0 * t)
            s = (
                math.sin(w * n)
                + 0.28 * math.sin(2.0 * w * n)
                + 0.10 * math.sin(3.0 * w * n) * math.exp(-t * 18.0)
            )
            out[start + n] += s * env * shimmer * gain
    return normalize_sfx(out, 0.82)


def gen_sfx_all_clear() -> List[float]:
    """~0.62s: joyful dreamy pastel fanfare chord (Fmaj9 -> Cmaj9 bloom)."""
    n_tot = int(0.62 * SAMPLE_RATE)
    out = [0.0] * n_tot
    notes = [
        (0.00, 65, 0.70),  # F4
        (0.04, 69, 0.70),  # A4
        (0.08, 72, 0.80),  # C5
        (0.12, 76, 0.85),  # E5
        (0.17, 79, 0.90),  # G5
        (0.22, 84, 1.00),  # C6
        (0.27, 86, 0.80),  # D6
        (0.32, 88, 0.95),  # E6
    ]
    for t0, midi, gain in notes:
        start = int(t0 * SAMPLE_RATE)
        freq = midi_to_hz(midi)
        w = 2.0 * math.pi * freq / SAMPLE_RATE
        for n in range(n_tot - start):
            t = n / SAMPLE_RATE
            env = min(1.0, t / 0.006) * math.exp(-t * 5.8)
            trem = 1.0 + 0.07 * math.sin(2.0 * math.pi * 7.5 * t)
            s = (
                math.sin(w * n)
                + 0.25 * math.sin(2.0 * w * n)
                + 0.12 * math.sin(3.0 * w * n) * math.exp(-t * 14.0)
            )
            out[start + n] += s * env * trem * gain
    return normalize_sfx(out, 0.84)


def gen_sfx_gameover() -> List[float]:
    """~0.66s: gentle warm descending lo-fi cadence (G4 -> E4 -> D4 -> C4 + Cmaj7)."""
    n_tot = int(0.66 * SAMPLE_RATE)
    out = [0.0] * n_tot
    notes = [
        (0.00, 67, 0.22, 0.85),  # G4
        (0.12, 64, 0.22, 0.85),  # E4
        (0.24, 62, 0.22, 0.85),  # D4
        (0.36, 60, 0.30, 0.90),  # C4
        (0.37, 52, 0.29, 0.55),  # E3
        (0.38, 55, 0.28, 0.50),  # G3
        (0.39, 59, 0.27, 0.45),  # B3
    ]
    for t0, midi, dur, gain in notes:
        start = int(t0 * SAMPLE_RATE)
        length = min(n_tot - start, int(dur * SAMPLE_RATE))
        freq = midi_to_hz(midi)
        w = 2.0 * math.pi * freq / SAMPLE_RATE
        for n in range(length):
            t = n / SAMPLE_RATE
            att = min(1.0, t / 0.012)
            dec = math.exp(-t * 5.5)
            rel = 1.0 if t < dur - 0.04 else max(0.0, (dur - t) / 0.04)
            s = math.sin(w * n) + 0.18 * math.sin(2.0 * w * n)
            out[start + n] += s * att * dec * rel * gain
    return normalize_sfx(one_pole_lowpass(out, 3200.0), 0.78)


# =============================================================================
# 5. GBA 4bpp Palette & Asset Verification
# =============================================================================

def tile_opaque_colors(canvas: Canvas, tx: int, ty: int, tw: int = 8, th: int = 8) -> Set[RGBA]:
    cols: Set[RGBA] = set()
    for y in range(ty * th, ty * th + th):
        for x in range(tx * tw, tx * tw + tw):
            rgba = canvas.get(x, y)
            if rgba[3] == 255:
                cols.add(rgba)
    return cols


def greedy_pack_palettes(color_sets: Sequence[Set[RGBA]], max_colors: int = 15) -> List[Set[RGBA]]:
    """
    Conservative greedy 4bpp palette packer (mirrors agb_image_converter's Palette16 packing).
    Each GBA 4bpp palette holds 1 transparent slot (index 0) + 15 opaque colors.
    """
    # Deduplicate and sort largest sets first
    unique_sets: List[Set[RGBA]] = []
    seen = set()
    for s in color_sets:
        if not s:
            continue
        fs = frozenset(s)
        if fs not in seen:
            seen.add(fs)
            unique_sets.append(set(s))
    unique_sets.sort(key=len, reverse=True)

    palettes: List[Set[RGBA]] = []
    for s in unique_sets:
        if len(s) > max_colors:
            raise ValueError(f"Tile/sprite exceeds {max_colors} opaque colors ({len(s)} colors)!")
        # Try to merge into the existing palette with maximum overlap
        best_idx = -1
        best_added = max_colors + 1
        for i, pal in enumerate(palettes):
            merged = pal | s
            if len(merged) <= max_colors:
                added = len(merged) - len(pal)
                if added < best_added:
                    best_added = added
                    best_idx = i
        if best_idx >= 0:
            palettes[best_idx] |= s
        else:
            palettes.append(set(s))
    return palettes


def verify_all(
    bg_tiles: Canvas,
    title_bg: Canvas,
    sprites: List[Tuple[str, Canvas, int, int]],
    wav_paths: List[str],
) -> None:
    print("=" * 72)
    print("Bento Block GBA — Cozy Pastel Retro Asset Verification Report")
    print("=" * 72)

    # 1. Background tiles + Title BG 4bpp palette verification
    all_bg_sets: List[Set[RGBA]] = []
    for name, canvas in (("bg_tiles.png", bg_tiles), ("title_bg.png", title_bg)):
        assert canvas.w % 8 == 0 and canvas.h % 8 == 0, f"{name} dims not multiple of 8"
        max_tile_cols = 0
        worst_tile = (0, 0)
        tile_sets: List[Set[RGBA]] = []
        for ty in range(canvas.h // 8):
            for tx in range(canvas.w // 8):
                cols = tile_opaque_colors(canvas, tx, ty, 8, 8)
                if len(cols) > max_tile_cols:
                    max_tile_cols = len(cols)
                    worst_tile = (tx, ty)
                assert len(cols) <= 15, f"{name} tile ({tx},{ty}) has {len(cols)} > 15 colors!"
                tile_sets.append(cols)
                all_bg_sets.append(cols)
        indiv_pals = greedy_pack_palettes(tile_sets)
        size_kb = os.path.getsize(os.path.join(ASSETS_DIR, name)) / 1024.0
        print(
            f"  [BG]  {name:16s} {canvas.w:3d}x{canvas.h:<3d} "
            f"({canvas.w//8:2d}x{canvas.h//8:<2d} tiles) | max {max_tile_cols:2d}/15 cols/tile "
            f"(at {worst_tile}) | {len(indiv_pals):2d} palettes | {size_kb:5.1f} KB"
        )

    combined_bg_pals = greedy_pack_palettes(all_bg_sets)
    print(f"  --> Combined BG palettes (bg_tiles + title_bg): {len(combined_bg_pals)} / 16 GBA limit")
    assert len(combined_bg_pals) <= 12, (
        f"Combined BG palettes ({len(combined_bg_pals)}) exceeded conservative target of 12!"
    )

    # 2. Sprite sheets verification
    all_spr_sets: List[Set[RGBA]] = []
    for name, canvas, fw, fh in sprites:
        assert canvas.w % fw == 0 and canvas.h == fh, f"{name} dims don't match {fw}x{fh} strip"
        frames = canvas.w // fw
        max_f_cols = 0
        f_sets: List[Set[RGBA]] = []
        for fi in range(frames):
            cols = tile_opaque_colors(canvas, fi, 0, fw, fh)
            max_f_cols = max(max_f_cols, len(cols))
            assert len(cols) <= 15, f"{name} frame {fi} has {len(cols)} > 15 colors!"
            f_sets.append(cols)
            all_spr_sets.append(cols)
        f_pals = greedy_pack_palettes(f_sets)
        size_kb = os.path.getsize(os.path.join(ASSETS_DIR, name)) / 1024.0
        print(
            f"  [SPR] {name:16s} {canvas.w:3d}x{canvas.h:<3d} "
            f"({frames:2d} x {fw:2d}x{fh:<2d}) | max {max_f_cols:2d}/15 cols/frame "
            f"| {len(f_pals):2d} palettes | {size_kb:5.1f} KB"
        )
    combined_spr_pals = greedy_pack_palettes(all_spr_sets)
    print(f"  --> Combined Sprite palettes (all sheets):      {len(combined_spr_pals)} / 16 GBA limit")
    assert len(combined_spr_pals) <= 12, (
        f"Combined Sprite palettes ({len(combined_spr_pals)}) exceeded target of 12!"
    )

    # 3. WAV verification
    print("-" * 72)
    for wpath in wav_paths:
        with wave.open(wpath, "rb") as wf:
            ch = wf.getnchannels()
            sw = wf.getsampwidth()
            sr = wf.getframerate()
            nf = wf.getnframes()
        assert ch == 1, f"{wpath}: expected mono, got {ch} channels"
        assert sw == 2, f"{wpath}: expected 16-bit PCM, got {sw*8}-bit"
        assert sr == SAMPLE_RATE, f"{wpath}: expected {SAMPLE_RATE} Hz, got {sr} Hz"
        dur = nf / float(sr)
        size_kb = os.path.getsize(wpath) / 1024.0
        print(
            f"  [WAV] {os.path.basename(wpath):20s} {sr} Hz | 16-bit mono | "
            f"{dur:6.3f}s ({nf:6d} samples) | {size_kb:6.1f} KB"
        )
    print("=" * 72)
    print("ALL ASSET CHECKS PASSED!")


def main() -> None:
    os.makedirs(ASSETS_DIR, exist_ok=True)

    # Graphics
    bg_tiles = generate_bg_tiles()
    bg_tiles.write_png(os.path.join(ASSETS_DIR, "bg_tiles.png"))

    title_bg = generate_title_bg()
    title_bg.write_png(os.path.join(ASSETS_DIR, "title_bg.png"))

    spr_ghost = generate_spr_ghost()
    spr_ghost.write_png(os.path.join(ASSETS_DIR, "spr_ghost.png"))

    spr_fx = generate_spr_fx()
    spr_fx.write_png(os.path.join(ASSETS_DIR, "spr_fx.png"))

    spr_badges = generate_spr_badges()
    spr_badges.write_png(os.path.join(ASSETS_DIR, "spr_badges.png"))

    # Audio (4-track Cozy Lo-Fi Chiptune soundtrack + 8 tactile SFX)
    wav_jobs = [
        ("bgm_sunbeam.wav",     generate_bgm_sunbeam()),
        ("bgm_matcha.wav",      generate_bgm_matcha()),
        ("bgm_moonlit.wav",     generate_bgm_moonlit()),
        ("bgm_pebble.wav",      generate_bgm_pebble()),
        ("sfx_move.wav",        gen_sfx_move()),
        ("sfx_switch.wav",      gen_sfx_switch()),
        ("sfx_place.wav",       gen_sfx_place()),
        ("sfx_invalid.wav",     gen_sfx_invalid()),
        ("sfx_clear1.wav",      gen_sfx_clear1()),
        ("sfx_clear_multi.wav", gen_sfx_clear_multi()),
        ("sfx_all_clear.wav",   gen_sfx_all_clear()),
        ("sfx_gameover.wav",    gen_sfx_gameover()),
    ]
    # Remove legacy bgm_cozy.wav if present so assets/ stays clean
    legacy_bgm = os.path.join(ASSETS_DIR, "bgm_cozy.wav")
    if os.path.exists(legacy_bgm):
        os.remove(legacy_bgm)
    wav_paths: List[str] = []
    for fname, samples in wav_jobs:
        p = os.path.join(ASSETS_DIR, fname)
        write_wav(p, samples)
        wav_paths.append(p)

    verify_all(
        bg_tiles=bg_tiles,
        title_bg=title_bg,
        sprites=[
            ("spr_ghost.png",  spr_ghost,  16, 16),
            ("spr_fx.png",     spr_fx,      8,  8),
            ("spr_badges.png", spr_badges, 32, 16),
        ],
        wav_paths=wav_paths,
    )


if __name__ == "__main__":
    main()
