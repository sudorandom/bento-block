//! `#![no_std]`, zero-`alloc` OmniBuf Wire Specification v1 DRAFT-1 codec
//! matching `proto/bento/v1/save.proto`.
//!
//! Emits self-describing OmniBuf packets (`Field #0` inline `SchemaMeta` +
//! Prefix-Varint wire tags) so every GBA SRAM save can be inspected directly
//! with the `omnibuf` CLI (blind or schema-aware via `buf build` descriptors)
//! and supports forward/backward Protobuf schema evolution.

use crate::pieces::TrayPiece;
use crate::save::{SaveData, SavedRun};
use crate::{BGM_TRACK_COUNT, BOARD_SIZE, NUM_COLORS, PIECES, TRAY_SIZE};

/// Generous fixed stack buffer size for encoding a self-describing `bento.v1.SaveData` packet.
pub const MAX_SAVE_PACKET_LEN: usize = 768;

// OmniBuf v1 wire types (Spec §3)
const WIRE_UINT: u8 = 0;
const WIRE_SINT: u8 = 1;
const WIRE_BOOL_FALSE: u8 = 2;
const WIRE_BOOL_TRUE: u8 = 3;
const WIRE_FIXED32: u8 = 4;
const WIRE_FIXED64: u8 = 5;
const WIRE_SFIXED32: u8 = 6;
const WIRE_SFIXED64: u8 = 7;
const WIRE_FLOAT32: u8 = 8;
const WIRE_FLOAT64: u8 = 9;
const WIRE_STRING: u8 = 10;
const WIRE_BYTES: u8 = 11;
const WIRE_SUB_MSG: u8 = 12;
const WIRE_ARRAY: u8 = 13;
const WIRE_MAP: u8 = 14;
const WIRE_EXTENDED: u8 = 15;

const MAX_SKIP_DEPTH: usize = 16;

// =============================================================================
// Prefix-Varint & ZigZag Primitives (Spec §2)
// =============================================================================

#[inline]
const fn encode_zigzag(n: i64) -> u64 {
    ((n << 1) ^ (n >> 63)) as u64
}

#[inline]
const fn decode_zigzag(u: u64) -> i64 {
    ((u >> 1) as i64) ^ -((u & 1) as i64)
}

struct Writer<'a> {
    buf: &'a mut [u8],
    pos: usize,
}

impl<'a> Writer<'a> {
    fn new(buf: &'a mut [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    fn push(&mut self, b: u8) -> Option<()> {
        if self.pos >= self.buf.len() {
            return None;
        }
        self.buf[self.pos] = b;
        self.pos += 1;
        Some(())
    }

    fn push_slice(&mut self, s: &[u8]) -> Option<()> {
        let end = self.pos.checked_add(s.len())?;
        if end > self.buf.len() {
            return None;
        }
        self.buf[self.pos..end].copy_from_slice(s);
        self.pos = end;
        Some(())
    }

    fn push_varint(&mut self, v: u64) -> Option<()> {
        if v <= 127 {
            self.push(((v as u8) << 1) | 1)
        } else if v <= 16_383 {
            let u = ((v as u16) << 2) | 2;
            self.push_slice(&u.to_le_bytes())
        } else if v <= 536_870_911 {
            let u = ((v as u32) << 3) | 4;
            self.push_slice(&u.to_le_bytes())
        } else {
            self.push(0x00)?;
            self.push_slice(&v.to_le_bytes())
        }
    }

    fn push_tag(&mut self, field_num: u32, wire_type: u8) -> Option<()> {
        let tag = ((field_num as u64) << 4) | ((wire_type & 0x0F) as u64);
        self.push_varint(tag)
    }

    fn push_uint(&mut self, field_num: u32, val: u64) -> Option<()> {
        if val == 0 {
            return Some(());
        }
        self.push_tag(field_num, WIRE_UINT)?;
        self.push_varint(val)
    }

    fn push_sint(&mut self, field_num: u32, val: i64) -> Option<()> {
        if val == 0 {
            return Some(());
        }
        self.push_tag(field_num, WIRE_SINT)?;
        self.push_varint(encode_zigzag(val))
    }

    fn push_bool(&mut self, field_num: u32, val: bool) -> Option<()> {
        if !val {
            return Some(());
        }
        self.push_tag(field_num, WIRE_BOOL_TRUE)
    }

    fn push_str_val(&mut self, s: &str) -> Option<()> {
        self.push_varint(s.len() as u64)?;
        self.push_slice(s.as_bytes())
    }

    fn push_string(&mut self, field_num: u32, s: &str) -> Option<()> {
        if s.is_empty() {
            return Some(());
        }
        self.push_tag(field_num, WIRE_STRING)?;
        self.push_str_val(s)
    }

    fn push_bytes(&mut self, field_num: u32, bytes: &[u8]) -> Option<()> {
        if bytes.is_empty() {
            return Some(());
        }
        self.push_tag(field_num, WIRE_BYTES)?;
        self.push_varint(bytes.len() as u64)?;
        self.push_slice(bytes)
    }

    /// Reserves a 2-byte Prefix-Varint length placeholder for containers up to 16,383 bytes.
    fn begin_len2(&mut self) -> Option<usize> {
        let len_pos = self.pos;
        self.push_slice(&[0, 0])?;
        Some(len_pos)
    }

    /// Backpatches a 2-byte Prefix-Varint length placeholder.
    fn finish_len2(&mut self, len_pos: usize) -> Option<()> {
        let body_len = self.pos.checked_sub(len_pos + 2)?;
        if body_len > 16_383 {
            return None;
        }
        let encoded = ((body_len as u16) << 2) | 2;
        self.buf[len_pos..len_pos + 2].copy_from_slice(&encoded.to_le_bytes());
        Some(())
    }

    /// Writes a length-prefixed sub-message field.
    fn push_submsg<F>(&mut self, field_num: u32, f: F) -> Option<()>
    where
        F: FnOnce(&mut Self) -> Option<()>,
    {
        self.push_tag(field_num, WIRE_SUB_MSG)?;
        let len_pos = self.begin_len2()?;
        f(self)?;
        self.finish_len2(len_pos)
    }
}

struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.buf.len()
    }

    fn read_byte(&mut self) -> Option<u8> {
        let b = *self.buf.get(self.pos)?;
        self.pos += 1;
        Some(b)
    }

    fn read_exact(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.pos.checked_add(n)?;
        if end > self.buf.len() {
            return None;
        }
        let s = &self.buf[self.pos..end];
        self.pos = end;
        Some(s)
    }

    fn read_varint(&mut self) -> Option<u64> {
        let b0 = *self.buf.get(self.pos)?;
        match b0.trailing_zeros() {
            0 => {
                self.pos += 1;
                Some((b0 >> 1) as u64)
            }
            1 => {
                let s = self.read_exact(2)?;
                let raw = u16::from_le_bytes([s[0], s[1]]);
                Some((raw >> 2) as u64)
            }
            2 => {
                let s = self.read_exact(4)?;
                let raw = u32::from_le_bytes([s[0], s[1], s[2], s[3]]);
                Some((raw >> 3) as u64)
            }
            8 => {
                let s = self.read_exact(9)?;
                Some(u64::from_le_bytes([
                    s[1], s[2], s[3], s[4], s[5], s[6], s[7], s[8],
                ]))
            }
            _ => None, // Non-canonical/invalid prefix bits
        }
    }

    fn read_tag(&mut self) -> Option<(u32, u8)> {
        let raw = self.read_varint()?;
        let wt = (raw & 0x0F) as u8;
        let field_num = (raw >> 4) as u32;
        Some((field_num, wt))
    }

    fn read_len_slice(&mut self) -> Option<&'a [u8]> {
        let len = self.read_varint()? as usize;
        self.read_exact(len)
    }

    fn skip_value(&mut self, wire_type: u8, depth: usize) -> Option<()> {
        if depth > MAX_SKIP_DEPTH {
            return None;
        }
        match wire_type {
            WIRE_UINT | WIRE_SINT => {
                let _ = self.read_varint()?;
                Some(())
            }
            WIRE_BOOL_FALSE | WIRE_BOOL_TRUE => Some(()),
            WIRE_FIXED32 | WIRE_SFIXED32 | WIRE_FLOAT32 => {
                let _ = self.read_exact(4)?;
                Some(())
            }
            WIRE_FIXED64 | WIRE_SFIXED64 | WIRE_FLOAT64 => {
                let _ = self.read_exact(8)?;
                Some(())
            }
            WIRE_STRING | WIRE_BYTES | WIRE_SUB_MSG | WIRE_ARRAY | WIRE_MAP | WIRE_EXTENDED => {
                let _ = self.read_len_slice()?;
                Some(())
            }
            _ => None,
        }
    }
}

// =============================================================================
// Field #0 Inline SchemaMeta (`bento.v1.SaveData`)
// =============================================================================

fn write_fields_map(w: &mut Writer<'_>, entries: &[(u32, &str)]) -> Option<()> {
    w.push_tag(2, WIRE_MAP)?;
    let len_pos = w.begin_len2()?;
    w.push(WIRE_UINT)?;
    w.push(WIRE_STRING)?;
    w.push_varint(entries.len() as u64)?;
    for &(id, name) in entries {
        w.push_varint(id as u64)?;
        w.push_str_val(name)?;
    }
    w.finish_len2(len_pos)
}

fn write_field0_save_data(w: &mut Writer<'_>, include_active_run_child: bool) -> Option<()> {
    w.push_submsg(0, |w| {
        w.push_string(1, "bento.v1.SaveData")?;
        write_fields_map(
            w,
            &[
                (1, "version"),
                (2, "high_score"),
                (3, "total_games"),
                (4, "total_lines"),
                (5, "best_combo"),
                (6, "bgm_track"),
                (7, "bgm_muted"),
                (8, "sfx_muted"),
                (9, "active_run"),
            ],
        )?;

        if include_active_run_child {
            // Field #3: children map<uint32, SchemaMeta>
            w.push_tag(3, WIRE_MAP)?;
            let ch_len = w.begin_len2()?;
            w.push(WIRE_UINT)?;
            w.push(WIRE_SUB_MSG)?;
            w.push_varint(1)?; // 1 child: field 9 (active_run)

            w.push_varint(9)?;
            let run_meta_len = w.begin_len2()?;
            w.push_string(1, "bento.v1.SavedRun")?;
            write_fields_map(
                w,
                &[
                    (1, "board_cells"),
                    (2, "tray"),
                    (3, "selected"),
                    (4, "cursor_x"),
                    (5, "cursor_y"),
                    (6, "score"),
                    (7, "combo"),
                    (8, "streak_grace"),
                    (9, "lines_cleared"),
                    (10, "max_combo"),
                    (11, "pieces_placed"),
                    (12, "rng_state"),
                ],
            )?;
            // SavedRun child: field 2 (tray -> TraySlot)
            w.push_tag(3, WIRE_MAP)?;
            let tray_ch_len = w.begin_len2()?;
            w.push(WIRE_UINT)?;
            w.push(WIRE_SUB_MSG)?;
            w.push_varint(1)?;

            w.push_varint(2)?;
            let slot_meta_len = w.begin_len2()?;
            w.push_string(1, "bento.v1.TraySlot")?;
            write_fields_map(w, &[(1, "piece")])?;
            // TraySlot child: field 1 (piece -> TrayPiece)
            w.push_tag(3, WIRE_MAP)?;
            let piece_ch_len = w.begin_len2()?;
            w.push(WIRE_UINT)?;
            w.push(WIRE_SUB_MSG)?;
            w.push_varint(1)?;

            w.push_varint(1)?;
            let piece_meta_len = w.begin_len2()?;
            w.push_string(1, "bento.v1.TrayPiece")?;
            write_fields_map(w, &[(1, "piece_id"), (2, "color")])?;
            w.finish_len2(piece_meta_len)?;
            w.finish_len2(piece_ch_len)?;

            w.finish_len2(slot_meta_len)?;
            w.finish_len2(tray_ch_len)?;

            w.finish_len2(run_meta_len)?;
            w.finish_len2(ch_len)?;
        }
        Some(())
    })
}

// =============================================================================
// Encode / Decode `bento.v1.SaveData`
// =============================================================================

fn write_tray_slot_body(w: &mut Writer<'_>, slot: Option<TrayPiece>) -> Option<()> {
    if let Some(tp) = slot {
        w.push_submsg(1, |w| {
            w.push_uint(1, tp.piece_id as u64)?;
            w.push_uint(2, tp.color as u64)
        })?;
    }
    Some(())
}

fn write_saved_run_body(w: &mut Writer<'_>, run: &SavedRun) -> Option<()> {
    // Field 1: board_cells (64 bytes, row-major)
    let mut flat = [0u8; BOARD_SIZE * BOARD_SIZE];
    for y in 0..BOARD_SIZE {
        for x in 0..BOARD_SIZE {
            flat[y * BOARD_SIZE + x] = run.board_grid[y][x];
        }
    }
    w.push_bytes(1, &flat)?;

    // Field 2: repeated TraySlot tray (WIRE_ARRAY of WIRE_SUB_MSG)
    w.push_tag(2, WIRE_ARRAY)?;
    let arr_len = w.begin_len2()?;
    w.push(WIRE_SUB_MSG)?;
    w.push_varint(TRAY_SIZE as u64)?;
    for &slot in &run.tray {
        let elem_len = w.begin_len2()?;
        write_tray_slot_body(w, slot)?;
        w.finish_len2(elem_len)?;
    }
    w.finish_len2(arr_len)?;

    w.push_uint(3, run.selected as u64)?;
    w.push_sint(4, run.cursor_x as i64)?;
    w.push_sint(5, run.cursor_y as i64)?;
    w.push_uint(6, run.score as u64)?;
    w.push_uint(7, run.combo as u64)?;
    w.push_uint(8, run.streak_grace as u64)?;
    w.push_uint(9, run.lines_cleared as u64)?;
    w.push_uint(10, run.max_combo as u64)?;
    w.push_uint(11, run.pieces_placed as u64)?;
    w.push_uint(12, run.rng_state as u64)
}

/// Encodes `SaveData` as a self-describing OmniBuf v1 packet (`Field #0` + payload)
/// conforming to `proto/bento/v1/save.proto`. Returns the written byte length.
pub fn encode_save_data(data: &SaveData, out: &mut [u8]) -> Option<usize> {
    encode_save_data_opts(data, out, true)
}

/// Encodes `SaveData` as an OmniBuf v1 packet, optionally omitting `Field #0`.
pub fn encode_save_data_opts(
    data: &SaveData,
    out: &mut [u8],
    self_describing: bool,
) -> Option<usize> {
    let mut w = Writer::new(out);

    if self_describing {
        write_field0_save_data(&mut w, data.active_run.is_some())?;
    }

    w.push_uint(1, data.version as u64)?;
    w.push_uint(2, data.high_score as u64)?;
    w.push_uint(3, data.total_games as u64)?;
    w.push_uint(4, data.total_lines as u64)?;
    w.push_uint(5, data.best_combo as u64)?;
    w.push_uint(6, data.bgm_track as u64)?;
    w.push_bool(7, data.bgm_muted)?;
    w.push_bool(8, data.sfx_muted)?;

    if let Some(ref run) = data.active_run {
        w.push_submsg(9, |w| write_saved_run_body(w, run))?;
    }

    Some(w.pos)
}

fn decode_tray_piece(bytes: &[u8]) -> Option<TrayPiece> {
    let mut r = Reader::new(bytes);
    let mut piece_id: u8 = 0;
    let mut color: u8 = 1;

    while !r.is_eof() {
        let (field_num, wt) = r.read_tag()?;
        match (field_num, wt) {
            (0, WIRE_SUB_MSG) => {
                let _ = r.read_len_slice()?;
            }
            (1, WIRE_UINT) => {
                piece_id = (r.read_varint()? as usize % PIECES.len()) as u8;
            }
            (2, WIRE_UINT) => {
                let raw = r.read_varint()? as u8;
                color = if raw == 0 || raw > NUM_COLORS { 1 } else { raw };
            }
            _ => r.skip_value(wt, 0)?,
        }
    }

    Some(TrayPiece { piece_id, color })
}

fn decode_tray_slot(bytes: &[u8]) -> Option<Option<TrayPiece>> {
    let mut r = Reader::new(bytes);
    let mut piece: Option<TrayPiece> = None;

    while !r.is_eof() {
        let (field_num, wt) = r.read_tag()?;
        match (field_num, wt) {
            (0, WIRE_SUB_MSG) => {
                let _ = r.read_len_slice()?;
            }
            (1, WIRE_SUB_MSG) => {
                let sub = r.read_len_slice()?;
                piece = Some(decode_tray_piece(sub)?);
            }
            _ => r.skip_value(wt, 0)?,
        }
    }

    Some(piece)
}

fn decode_saved_run(bytes: &[u8]) -> Option<SavedRun> {
    let mut r = Reader::new(bytes);
    let mut run = SavedRun {
        board_grid: [[0u8; BOARD_SIZE]; BOARD_SIZE],
        tray: [None; TRAY_SIZE],
        selected: 0,
        cursor_x: 0,
        cursor_y: 0,
        score: 0,
        combo: 0,
        streak_grace: 0,
        lines_cleared: 0,
        max_combo: 0,
        pieces_placed: 0,
        rng_state: 0,
    };

    while !r.is_eof() {
        let (field_num, wt) = r.read_tag()?;
        match (field_num, wt) {
            (0, WIRE_SUB_MSG) => {
                let _ = r.read_len_slice()?;
            }
            (1, WIRE_BYTES) => {
                let cells = r.read_len_slice()?;
                for (idx, &val) in cells.iter().take(BOARD_SIZE * BOARD_SIZE).enumerate() {
                    run.board_grid[idx / BOARD_SIZE][idx % BOARD_SIZE] =
                        if val <= NUM_COLORS { val } else { 0 };
                }
            }
            (2, WIRE_ARRAY) => {
                let arr_bytes = r.read_len_slice()?;
                let mut ar = Reader::new(arr_bytes);
                let elem_wt = ar.read_byte()?;
                if elem_wt != WIRE_SUB_MSG {
                    return None;
                }
                let count = ar.read_varint()? as usize;
                for idx in 0..count {
                    let elem = ar.read_len_slice()?;
                    if let Some(slot) = run.tray.get_mut(idx) {
                        *slot = decode_tray_slot(elem)?;
                    }
                }
            }
            (3, WIRE_UINT) => run.selected = r.read_varint()? as u8,
            (4, WIRE_SINT) => run.cursor_x = decode_zigzag(r.read_varint()?) as i8,
            (5, WIRE_SINT) => run.cursor_y = decode_zigzag(r.read_varint()?) as i8,
            (6, WIRE_UINT) => run.score = r.read_varint()? as u32,
            (7, WIRE_UINT) => run.combo = r.read_varint()? as u16,
            (8, WIRE_UINT) => run.streak_grace = r.read_varint()? as u8,
            (9, WIRE_UINT) => run.lines_cleared = r.read_varint()? as u32,
            (10, WIRE_UINT) => run.max_combo = r.read_varint()? as u16,
            (11, WIRE_UINT) => run.pieces_placed = r.read_varint()? as u32,
            (12, WIRE_UINT) => run.rng_state = r.read_varint()? as u32,
            _ => r.skip_value(wt, 0)?,
        }
    }

    Some(run)
}

/// Decodes an OmniBuf v1 packet conforming to `proto/bento/v1/save.proto`
/// (with or without `Field #0`, skipping any unknown future fields).
pub fn decode_save_data(bytes: &[u8]) -> Option<SaveData> {
    let mut r = Reader::new(bytes);
    let mut data = SaveData {
        version: 0,
        high_score: 0,
        total_games: 0,
        total_lines: 0,
        best_combo: 0,
        bgm_track: 0,
        bgm_muted: false,
        sfx_muted: false,
        active_run: None,
    };

    while !r.is_eof() {
        let (field_num, wt) = r.read_tag()?;
        match (field_num, wt) {
            (0, WIRE_SUB_MSG) => {
                // Skip Field #0 inline SchemaMeta cleanly.
                let _ = r.read_len_slice()?;
            }
            (1, WIRE_UINT) => data.version = r.read_varint()? as u8,
            (2, WIRE_UINT) => data.high_score = r.read_varint()? as u32,
            (3, WIRE_UINT) => data.total_games = r.read_varint()? as u32,
            (4, WIRE_UINT) => data.total_lines = r.read_varint()? as u32,
            (5, WIRE_UINT) => data.best_combo = r.read_varint()? as u16,
            (6, WIRE_UINT) => data.bgm_track = (r.read_varint()? as u8) % BGM_TRACK_COUNT,
            (7, WIRE_BOOL_FALSE) => data.bgm_muted = false,
            (7, WIRE_BOOL_TRUE) => data.bgm_muted = true,
            (8, WIRE_BOOL_FALSE) => data.sfx_muted = false,
            (8, WIRE_BOOL_TRUE) => data.sfx_muted = true,
            (9, WIRE_SUB_MSG) => {
                let sub = r.read_len_slice()?;
                data.active_run = Some(decode_saved_run(sub)?);
            }
            _ => r.skip_value(wt, 0)?,
        }
    }

    Some(data)
}
