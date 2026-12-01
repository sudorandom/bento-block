#![no_std]

#[cfg(test)]
extern crate std;

pub mod board;
pub mod game;
pub mod omnibuf_codec;
pub mod opening;
pub mod pieces;
pub mod rng;
pub mod save;

pub const BOARD_SIZE: usize = 8;
pub const TRAY_SIZE: usize = 3;
pub const NUM_COLORS: u8 = 7;
pub const SAVE_VERSION: u8 = 2;
pub const STREAK_GRACE_MOVES: u8 = 3;
pub const BGM_TRACK_COUNT: u8 = 4;

pub use board::{Board, ClearMask};
pub use game::{
    base_line_clear_points, GameState, PlaceOutcome, PURE_LINE_BONUS, RAINBOW_LINE_BONUS,
};
pub use omnibuf_codec::{
    decode_save_data, encode_save_data, encode_save_data_opts, MAX_SAVE_PACKET_LEN,
};
pub use pieces::{piece_def, PieceDef, TrayPiece, PIECES};
pub use rng::XorShift32;
pub use save::{SaveData, SavedRun};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pieces::{
        PIECE_ID_1X1, PIECE_ID_1X2, PIECE_ID_1X5, PIECE_ID_2X2, PIECE_ID_3X3, PIECE_ID_5X1,
    };

    #[test]
    fn piece_catalog_validity() {
        assert!(PIECES.len() >= 26);

        for (idx, piece) in PIECES.iter().enumerate() {
            assert_eq!(piece.id as usize, idx, "piece id must match catalog index");
            assert!(!piece.name.is_empty(), "piece name must be non-empty");
            assert!(!piece.cells.is_empty(), "piece {} has no cells", piece.name);
            assert!(piece.weight > 0, "piece {} has zero weight", piece.name);
            assert!(
                piece.width >= 1 && piece.width <= 5,
                "piece {} width out of range",
                piece.name
            );
            assert!(
                piece.height >= 1 && piece.height <= 5,
                "piece {} height out of range",
                piece.name
            );

            let mut min_x = u8::MAX;
            let mut min_y = u8::MAX;
            let mut max_x = 0u8;
            let mut max_y = 0u8;

            for (i, &(x, y)) in piece.cells.iter().enumerate() {
                assert!(
                    x < piece.width && y < piece.height,
                    "piece {} cell ({x},{y}) out of bounds {}x{}",
                    piece.name,
                    piece.width,
                    piece.height
                );
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);

                for &(ox, oy) in &piece.cells[i + 1..] {
                    assert!(
                        (x, y) != (ox, oy),
                        "piece {} has duplicate cell ({x},{y})",
                        piece.name
                    );
                }
            }

            assert_eq!(min_x, 0, "piece {} not left-normalized", piece.name);
            assert_eq!(min_y, 0, "piece {} not top-normalized", piece.name);
            assert_eq!(
                max_x + 1,
                piece.width,
                "piece {} width mismatch",
                piece.name
            );
            assert_eq!(
                max_y + 1,
                piece.height,
                "piece {} height mismatch",
                piece.name
            );
        }

        // Fallback safety for out-of-range IDs
        let wrapped = piece_def(PIECES.len() as u8);
        assert_eq!(wrapped.id, 0);
        let max_id = piece_def(u8::MAX);
        assert_eq!(max_id.id as usize, (u8::MAX as usize) % PIECES.len());
    }

    #[test]
    fn placement_bounds_overlap_and_cursor_clamping() {
        let mut board = Board::new();
        assert!(!board.can_place(PIECE_ID_1X1, -1, 0));
        assert!(!board.can_place(PIECE_ID_1X1, 0, -1));
        assert!(!board.can_place(PIECE_ID_1X1, 8, 0));
        assert!(!board.can_place(PIECE_ID_5X1, 4, 0));
        assert!(board.can_place(PIECE_ID_5X1, 3, 0));
        assert!(!board.can_place(PIECE_ID_1X5, 0, 4));
        assert!(board.can_place(PIECE_ID_1X5, 0, 3));

        board.set(2, 2, 3);
        assert!(!board.can_place(PIECE_ID_2X2, 1, 1));
        assert!(!board.can_place(PIECE_ID_2X2, 2, 2));
        assert!(board.can_place(PIECE_ID_2X2, 3, 2));
        assert!(board
            .place_and_clear(
                TrayPiece {
                    piece_id: PIECE_ID_2X2,
                    color: 4
                },
                1,
                1
            )
            .is_none());

        // Cursor clamping on movement and piece cycling
        let mut game = GameState::new(42, 0);
        game.tray = [
            Some(TrayPiece {
                piece_id: PIECE_ID_1X1,
                color: 1,
            }),
            Some(TrayPiece {
                piece_id: PIECE_ID_5X1,
                color: 2,
            }),
            Some(TrayPiece {
                piece_id: PIECE_ID_3X3,
                color: 3,
            }),
        ];
        game.selected = 0;
        game.cursor_x = 7;
        game.cursor_y = 7;
        assert!(!game.move_cursor(1, 0));
        assert!(!game.move_cursor(0, 1));
        assert_eq!((game.cursor_x, game.cursor_y), (7, 7));

        // Cycling to 5x1 clamps x to 3 (8 - 5), keeps y = 7
        assert!(game.cycle_piece(1));
        assert_eq!(game.selected, 1);
        assert_eq!((game.cursor_x, game.cursor_y), (3, 7));

        // Cycling to 3x3 clamps y to 5 (8 - 3), keeps x = 3
        assert!(game.cycle_piece(1));
        assert_eq!(game.selected, 2);
        assert_eq!((game.cursor_x, game.cursor_y), (3, 5));

        // Backward cycle skips empty slots
        game.tray[1] = None;
        assert!(game.cycle_piece(-1));
        assert_eq!(game.selected, 0);

        // select_slot rejects empty or out-of-range slots
        assert!(!game.select_slot(1));
        assert!(!game.select_slot(3));
        assert!(!game.select_slot(0)); // already selected
        assert!(game.select_slot(2));
        assert_eq!(game.selected, 2);
    }

    #[test]
    fn single_row_col_and_cross_clears_match_prediction() {
        // 1. Single row clear
        let mut board = Board::new();
        for x in 0..7 {
            board.set(x, 3, 2);
        }
        board.set(0, 0, 5); // unrelated cell
        let dot = TrayPiece {
            piece_id: PIECE_ID_1X1,
            color: 4,
        };
        let predicted = board.predict_clears(dot.piece_id, 7, 3);
        assert_eq!(
            predicted,
            ClearMask {
                rows: 1 << 3,
                cols: 0
            }
        );
        assert_eq!(predicted.line_count(), 1);
        assert!(predicted.is_cell_clearing(4, 3));
        assert!(!predicted.is_cell_clearing(0, 0));

        let (placed, cleared, pure, rainbow, all_clear) = board.place_and_clear(dot, 7, 3).unwrap();
        assert_eq!(placed, 1);
        assert_eq!(cleared, predicted);
        assert_eq!(pure, 0);
        assert_eq!(rainbow, 0);
        assert!(!all_clear);
        for x in 0..8 {
            assert_eq!(board.get(x, 3), 0);
        }
        assert_eq!(board.get(0, 0), 5);

        // 2. Single column clear
        let mut board = Board::new();
        for y in 0..6 {
            board.set(5, y, 1);
        }
        let dom = TrayPiece {
            piece_id: PIECE_ID_1X2,
            color: 3,
        };
        let predicted = board.predict_clears(dom.piece_id, 5, 6);
        assert_eq!(
            predicted,
            ClearMask {
                rows: 0,
                cols: 1 << 5
            }
        );
        let (placed, cleared, pure, rainbow, all_clear) = board.place_and_clear(dom, 5, 6).unwrap();
        assert_eq!(placed, 2);
        assert_eq!(cleared, predicted);
        assert_eq!(pure, 0);
        assert_eq!(rainbow, 0);
        assert!(all_clear);
        assert!(board.is_empty());

        // 3. Simultaneous multi-row + multi-col cross clear (2 rows + 2 cols = 4 lines)
        let mut board = Board::new();
        // Fill rows 2 and 3 except cols 4 and 5
        for &r in &[2usize, 3] {
            for x in 0..8 {
                if x != 4 && x != 5 {
                    board.set(x, r, 1);
                }
            }
        }
        // Fill cols 4 and 5 except rows 2 and 3
        for &c in &[4usize, 5] {
            for y in 0..8 {
                if y != 2 && y != 3 {
                    board.set(c, y, 6);
                }
            }
        }
        board.set(0, 7, 7); // bystander cell

        let sq = TrayPiece {
            piece_id: PIECE_ID_2X2,
            color: 5,
        };
        let predicted = board.predict_clears(sq.piece_id, 4, 2);
        assert_eq!(
            predicted,
            ClearMask {
                rows: (1 << 2) | (1 << 3),
                cols: (1 << 4) | (1 << 5),
            }
        );
        assert_eq!(predicted.line_count(), 4);
        assert!(predicted.is_cell_clearing(4, 2));
        assert!(predicted.is_cell_clearing(0, 3));
        assert!(predicted.is_cell_clearing(5, 7));
        assert!(!predicted.is_cell_clearing(0, 7));

        let (placed, cleared, pure, rainbow, all_clear) = board.place_and_clear(sq, 4, 2).unwrap();
        assert_eq!(placed, 4);
        assert_eq!(cleared, predicted);
        assert_eq!(pure, 0);
        assert_eq!(rainbow, 0);
        assert!(!all_clear);
        assert_eq!(board.occupied_count(), 1);
        assert_eq!(board.get(0, 7), 7);

        // Invalid placement predicts empty ClearMask
        assert!(board.predict_clears(PIECE_ID_1X1, 0, 7).is_empty());
        assert!(board.predict_clears(PIECE_ID_1X1, -1, 0).is_empty());
    }

    #[test]
    fn scoring_combo_streak_decay_and_all_clear_bonus() {
        assert_eq!(base_line_clear_points(0), 0);
        assert_eq!(base_line_clear_points(1), 100);
        assert_eq!(base_line_clear_points(2), 300);
        assert_eq!(base_line_clear_points(3), 600);
        assert_eq!(base_line_clear_points(4), 1000);
        assert_eq!(base_line_clear_points(5), 1500);

        let mut game = GameState::new_empty(123, 50);
        // Setup row 0 with 7 filled cells so placing a 1x1 at (7,0) clears row 0 AND causes All-Clear!
        for x in 0..7 {
            game.board.set(x, 0, 1);
        }
        game.tray = [
            Some(TrayPiece {
                piece_id: PIECE_ID_1X1,
                color: 2,
            }),
            Some(TrayPiece {
                piece_id: PIECE_ID_1X1,
                color: 3,
            }),
            Some(TrayPiece {
                piece_id: PIECE_ID_1X1,
                color: 4,
            }),
        ];
        game.selected = 0;
        game.cursor_x = 7;
        game.cursor_y = 0;

        let out1 = game.place_active().unwrap();
        assert_eq!(out1.placed_cells, 1);
        assert_eq!(out1.lines_cleared, 1);
        assert!(out1.all_clear);
        assert_eq!(out1.new_combo, 1);
        // 1 cell + 100 * 1 (combo) + 500 (all-clear) = 601
        assert_eq!(out1.points_gained, 601);
        assert!(out1.new_high_score);
        assert_eq!(game.score, 601);
        assert_eq!(game.high_score, 601);
        assert_eq!(game.streak_grace, STREAK_GRACE_MOVES);

        // Two non-clearing moves: streak_grace drops 3 -> 2 -> 1, combo stays 1
        game.cursor_x = 0;
        game.cursor_y = 7;
        let out2 = game.place_active().unwrap();
        assert_eq!(out2.lines_cleared, 0);
        assert_eq!(out2.points_gained, 1);
        assert_eq!(game.combo, 1);
        assert_eq!(game.streak_grace, 2);

        game.cursor_x = 1;
        game.cursor_y = 7;
        let out3 = game.place_active().unwrap();
        assert_eq!(out3.lines_cleared, 0);
        assert_eq!(game.combo, 1);
        assert_eq!(game.streak_grace, 1);
        assert!(out3.refilled_tray);

        // Third move clears 2 lines while streak_grace == 1 -> combo becomes 2!
        for x in 0..6 {
            game.board.set(x, 2, 1);
            game.board.set(x, 3, 1);
        }
        game.tray = [
            Some(TrayPiece {
                piece_id: PIECE_ID_2X2,
                color: 5,
            }),
            Some(TrayPiece {
                piece_id: PIECE_ID_1X1,
                color: 6,
            }),
            Some(TrayPiece {
                piece_id: PIECE_ID_1X1,
                color: 7,
            }),
        ];
        game.selected = 0;
        game.cursor_x = 6;
        game.cursor_y = 2;
        let out4 = game.place_active().unwrap();
        assert_eq!(out4.lines_cleared, 2);
        assert_eq!(out4.new_combo, 2);
        assert!(!out4.all_clear);
        // 4 cells + 300 * 2 (combo 2) = 604
        assert_eq!(out4.points_gained, 604);
        assert_eq!(game.streak_grace, 3);
        assert_eq!(game.max_combo, 2);

        // Now 3 consecutive non-clearing moves decay streak_grace 3 -> 2 -> 1 -> 0 and reset combo to 0
        game.tray = [
            Some(TrayPiece {
                piece_id: PIECE_ID_1X1,
                color: 1,
            }),
            Some(TrayPiece {
                piece_id: PIECE_ID_1X1,
                color: 2,
            }),
            Some(TrayPiece {
                piece_id: PIECE_ID_1X1,
                color: 3,
            }),
        ];
        game.selected = 0;
        for step in 0..3 {
            game.cursor_x = step;
            game.cursor_y = 0;
            let o = game.place_active().unwrap();
            assert_eq!(o.lines_cleared, 0);
            if step < 2 {
                assert_eq!(game.combo, 2);
            } else {
                assert_eq!(game.streak_grace, 0);
                assert_eq!(game.combo, 0);
            }
        }
    }

    /// Builds a valid board (no pre-filled lines) whose only empty cells are
    /// non-adjacent 1x1 holes, with 2 holes in row 0 and col 0 so placing at `(0, 0)` clears nothing.
    fn make_single_hole_board() -> Board {
        let mut b = Board::new();
        for y in 0..8 {
            for x in 0..8 {
                b.set(x, y, 1);
            }
        }
        let holes = [
            (0, 0),
            (6, 0),
            (2, 1),
            (4, 2),
            (6, 3),
            (1, 4),
            (3, 5),
            (0, 6),
            (5, 6),
            (7, 7),
        ];
        for &(hx, hy) in &holes {
            b.set(hx, hy, 0);
        }
        b
    }

    #[test]
    fn smart_fair_bag_properties_and_rescue() {
        // Test 100 fresh deals for distinct colors & non-triple-identical IDs
        for seed in 1u32..=100 {
            let game = GameState::new_empty(seed * 7919, 0);
            let p0 = game.tray[0].unwrap();
            let p1 = game.tray[1].unwrap();
            let p2 = game.tray[2].unwrap();

            for p in [p0, p1, p2] {
                assert!((1..=NUM_COLORS).contains(&p.color));
                assert!((p.piece_id as usize) < PIECES.len());
            }
            assert_ne!(p0.color, p1.color);
            assert_ne!(p1.color, p2.color);
            assert_ne!(p0.color, p2.color);
            assert!(!(p0.piece_id == p1.piece_id && p1.piece_id == p2.piece_id));
            assert!(!game.game_over);
        }

        // Tight board where only isolated 1x1 holes remain after placing at (0,0):
        // Smart fair bag should deal a fitting 1x1 piece instead of unfairly deadlocking.
        let mut game = GameState::new(999, 0);
        game.board = make_single_hole_board();
        game.tray = [
            Some(TrayPiece {
                piece_id: PIECE_ID_1X1,
                color: 2,
            }),
            None,
            None,
        ];
        game.selected = 0;
        game.cursor_x = 0;
        game.cursor_y = 0;
        game.score = 500;

        let out = game.place_active().unwrap();
        assert!(out.refilled_tray);
        assert_eq!(out.lines_cleared, 0);
        assert!(
            !out.game_over,
            "smart fair bag should inject a fitting 1x1 piece when only 1x1 holes exist"
        );
        assert!(game.has_playable_move());
    }

    #[test]
    fn game_over_detection_and_auto_select_playable() {
        // Board with only non-adjacent 1x1 holes: after placing the last 1x1 at (0,0),
        // remaining 2x2 and 3x3 pieces cannot fit anywhere -> game over!
        let mut game = GameState::new(77, 0);
        game.board = make_single_hole_board();
        game.tray = [
            Some(TrayPiece {
                piece_id: PIECE_ID_1X1,
                color: 1,
            }),
            Some(TrayPiece {
                piece_id: PIECE_ID_2X2,
                color: 2,
            }),
            Some(TrayPiece {
                piece_id: PIECE_ID_3X3,
                color: 3,
            }),
        ];
        game.selected = 0;
        game.cursor_x = 0;
        game.cursor_y = 0;
        assert!(game.can_place_active());
        assert!(game.preview_clears().is_empty());

        let out = game.place_active().unwrap();
        assert_eq!(out.lines_cleared, 0);
        assert!(out.game_over);
        assert!(game.game_over);
        assert!(!game.has_playable_move());
        assert!(game.place_active().is_none());

        // Auto-select prefers a playable tray piece over an unplayable one
        let mut game2 = GameState::new(88, 0);
        game2.board = make_single_hole_board();
        game2.tray = [
            Some(TrayPiece {
                piece_id: PIECE_ID_1X1,
                color: 1,
            }),
            Some(TrayPiece {
                piece_id: PIECE_ID_3X3,
                color: 2,
            }), // unplayable
            Some(TrayPiece {
                piece_id: PIECE_ID_1X1,
                color: 3,
            }), // playable!
        ];
        game2.selected = 0;
        game2.cursor_x = 0;
        game2.cursor_y = 0;
        let out2 = game2.place_active().unwrap();
        assert!(!out2.game_over);
        assert_eq!(
            game2.selected, 2,
            "should skip unplayable slot 1 and select playable slot 2"
        );
    }

    #[test]
    fn rng_zero_seed_and_range_bounds() {
        let mut rng = XorShift32::new(0);
        assert_ne!(rng.0, 0);
        for _ in 0..200 {
            let v = rng.next_range(7);
            assert!(v < 7);
        }
        assert_eq!(rng.next_range(0), 0);
        assert_eq!(rng.next_range(1), 0);
    }

    #[test]
    fn saved_run_round_trip_and_sanitization() {
        let mut game = GameState::new(31337, 1000);
        let _ = game.move_cursor(1, -1);
        let _ = game.place_active();

        let saved = game.to_saved_run();
        let restored = GameState::from_saved_run(&saved, 500);
        assert_eq!(restored.board, game.board);
        assert_eq!(restored.tray, game.tray);
        assert_eq!(restored.selected, game.selected);
        assert_eq!(restored.cursor_x, game.cursor_x);
        assert_eq!(restored.cursor_y, game.cursor_y);
        assert_eq!(restored.score, game.score);
        assert_eq!(restored.high_score, 500u32.max(game.score));
        assert_eq!(restored.combo, game.combo);
        assert_eq!(restored.streak_grace, game.streak_grace);
        assert_eq!(restored.lines_cleared, game.lines_cleared);
        assert_eq!(restored.max_combo, game.max_combo);
        assert_eq!(restored.pieces_placed, game.pieces_placed);
        assert_eq!(restored.rng, game.rng);

        // Defensive sanitization of corrupt/out-of-range fields
        let mut corrupt_grid = [[0u8; BOARD_SIZE]; BOARD_SIZE];
        corrupt_grid[0][0] = 250;
        let corrupt = SavedRun {
            board_grid: corrupt_grid,
            tray: [
                None,
                Some(TrayPiece {
                    piece_id: 240,
                    color: 0,
                }),
                Some(TrayPiece {
                    piece_id: 255,
                    color: 99,
                }),
            ],
            selected: 99,
            cursor_x: -40,
            cursor_y: 120,
            score: 420,
            combo: 5,
            streak_grace: 50,
            lines_cleared: 12,
            max_combo: 2, // smaller than combo
            pieces_placed: 30,
            rng_state: 0,
        };

        let sanitized = GameState::from_saved_run(&corrupt, 100);
        assert!((1..=NUM_COLORS).contains(&sanitized.board.get(0, 0)));
        assert!(sanitized.selected < TRAY_SIZE);
        assert!(sanitized.tray[sanitized.selected].is_some());
        let p1 = sanitized.tray[1].unwrap();
        assert!((p1.piece_id as usize) < PIECES.len());
        assert!((1..=NUM_COLORS).contains(&p1.color));
        let p2 = sanitized.tray[2].unwrap();
        assert!((p2.piece_id as usize) < PIECES.len());
        assert!((1..=NUM_COLORS).contains(&p2.color));
        assert!(sanitized.cursor_x >= 0 && sanitized.cursor_y >= 0);
        assert_eq!(sanitized.high_score, 420);
        assert_eq!(sanitized.max_combo, 5);
        assert_eq!(sanitized.streak_grace, STREAK_GRACE_MOVES);
        assert_ne!(sanitized.rng.0, 0);

        // All-None tray in corrupt save gets a fresh fair tray
        let empty_tray_run = SavedRun {
            tray: [None; TRAY_SIZE],
            ..corrupt
        };
        let recovered = GameState::from_saved_run(&empty_tray_run, 0);
        assert!(recovered.tray.iter().all(|s| s.is_some()));

        // SaveData helpers
        let mut save = SaveData::default();
        assert_eq!(save.version, SAVE_VERSION);
        assert!(save.active_run.is_none());

        save.snapshot_run(&game);
        assert!(save.active_run.is_some());
        assert_eq!(save.high_score, game.high_score);

        save.record_game_over(&game);
        assert!(save.active_run.is_none());
        assert_eq!(save.total_games, 1);
        assert_eq!(save.total_lines, game.lines_cleared);
        assert_eq!(save.best_combo, game.max_combo);
    }

    #[test]
    fn omnibuf_round_trip_and_official_runtime_cross_check() {
        let mut game = GameState::new(0x1234_5678, 900);
        game.board.set(0, 0, 1);
        game.board.set(3, 5, 4);
        game.board.set(7, 7, 7);
        game.score = 1250;
        game.high_score = 1250;
        game.combo = 3;
        game.streak_grace = 2;
        game.lines_cleared = 9;
        game.max_combo = 4;
        game.pieces_placed = 17;
        game.tray = [
            Some(TrayPiece {
                piece_id: 4,
                color: 2,
            }),
            None,
            Some(TrayPiece {
                piece_id: 10,
                color: 6,
            }),
        ];
        game.selected = 2;
        game.cursor_x = 4;
        game.cursor_y = 2;

        let mut save = SaveData {
            version: SAVE_VERSION,
            high_score: 1250,
            total_games: 12,
            total_lines: 88,
            best_combo: 5,
            bgm_track: 2,
            bgm_muted: false,
            sfx_muted: true,
            active_run: Some(game.to_saved_run()),
        };

        // 1. Encode self-describing OmniBuf v1 packet with Field #0
        let mut buf = [0u8; MAX_SAVE_PACKET_LEN];
        let len = encode_save_data(&save, &mut buf).expect("encode_save_data failed");
        let pkt = &buf[..len];
        assert!(
            len < MAX_SAVE_PACKET_LEN,
            "packet unexpectedly large: {len} bytes"
        );

        // 2. Validate Field #0 and blind-decode using the official `omnibuf` crate!
        let meta = omnibuf::field0::read_field0_schema_meta(pkt)
            .expect("official omnibuf rejected Field #0");
        assert_eq!(meta.type_name, "bento.v1.SaveData");
        let json = omnibuf::decode_blind_json(pkt).expect("official omnibuf blind decode failed");
        assert!(json.contains("\"high_score\":1250"), "json: {json}");
        assert!(json.contains("\"bgm_track\":2"), "json: {json}");
        assert!(json.contains("\"sfx_muted\":true"), "json: {json}");
        assert!(json.contains("\"active_run\":{"), "json: {json}");
        assert!(json.contains("\"pieces_placed\":17"), "json: {json}");
        assert!(json.contains("\"piece_id\":10"), "json: {json}");

        // 3. Decode back into SaveData with our `#![no_std]` decoder
        let decoded = decode_save_data(pkt).expect("decode_save_data failed");
        assert_eq!(decoded, save);

        // 4. Compact mode (no Field #0) also round-trips cleanly
        let mut compact_buf = [0u8; MAX_SAVE_PACKET_LEN];
        let compact_len = encode_save_data_opts(&save, &mut compact_buf, false).unwrap();
        assert!(compact_len < len);
        assert_eq!(decode_save_data(&compact_buf[..compact_len]).unwrap(), save);

        // 5. Forward schema evolution: append unknown future fields (uint, string, bool)
        //    using the official `omnibuf::wire` primitives and confirm our decoder skips them!
        let mut extended = std::vec::Vec::from(pkt);
        omnibuf::wire::append_tag(&mut extended, 99, omnibuf::wire::WIRE_UINT);
        omnibuf::wire::append_varint(&mut extended, 424242);
        omnibuf::wire::append_tag(&mut extended, 100, omnibuf::wire::WIRE_STRING);
        omnibuf::wire::append_varint(&mut extended, 5);
        extended.extend_from_slice(b"hello");
        omnibuf::wire::append_tag(&mut extended, 101, omnibuf::wire::WIRE_BOOL_TRUE);
        assert_eq!(decode_save_data(&extended).unwrap(), save);

        // 6. Save without active_run (post game-over)
        save.active_run = None;
        let len2 = encode_save_data(&save, &mut buf).unwrap();
        omnibuf::field0::read_field0_schema_meta(&buf[..len2]).expect("Field #0 present");
        assert_eq!(decode_save_data(&buf[..len2]).unwrap(), save);
    }

    #[test]
    fn opening_templates_all_variants_teach_lines_cleanly() {
        use crate::opening::{build_opening_variant, OPENING_TEMPLATES};

        for tpl_idx in 0..OPENING_TEMPLATES.len() {
            for flip_x in [false, true] {
                for flip_y in [false, true] {
                    let mut rng = XorShift32::new(
                        (tpl_idx as u32 + 1) * 977 + (flip_x as u32) * 31 + (flip_y as u32) * 7,
                    );
                    let setup = build_opening_variant(tpl_idx, flip_x, flip_y, &mut rng);

                    // Clean starting density and zero pre-completed lines.
                    let occupied = setup.board.occupied_count();
                    assert!(
                        (14..=22).contains(&occupied),
                        "tpl {tpl_idx} ({flip_x},{flip_y}) occupied={occupied}"
                    );
                    for r in 0..BOARD_SIZE {
                        let row_filled = (0..BOARD_SIZE).all(|c| setup.board.get(c, r) != 0);
                        assert!(
                            !row_filled,
                            "tpl {tpl_idx} ({flip_x},{flip_y}) pre-filled row {r}"
                        );
                    }
                    for c in 0..BOARD_SIZE {
                        let col_filled = (0..BOARD_SIZE).all(|r| setup.board.get(c, r) != 0);
                        assert!(
                            !col_filled,
                            "tpl {tpl_idx} ({flip_x},{flip_y}) pre-filled col {c}"
                        );
                    }

                    // Distinct pastel colors and valid non-triple piece IDs in opening tray.
                    let p0 = setup.tray[0].unwrap();
                    let p1 = setup.tray[1].unwrap();
                    let p2 = setup.tray[2].unwrap();
                    assert_ne!(p0.color, p1.color);
                    assert_ne!(p1.color, p2.color);
                    assert_ne!(p0.color, p2.color);
                    assert!(!(p0.piece_id == p1.piece_id && p1.piece_id == p2.piece_id));

                    let mut game = GameState {
                        board: setup.board,
                        tray: setup.tray,
                        selected: 0,
                        cursor_x: setup.cursor_x,
                        cursor_y: setup.cursor_y,
                        score: 0,
                        high_score: 0,
                        combo: 0,
                        streak_grace: 0,
                        lines_cleared: 0,
                        max_combo: 0,
                        pieces_placed: 0,
                        game_over: false,
                        rng,
                    };

                    // Move 1: immediate line clear right at initial cursor (golden glow on frame 1).
                    assert!(
                        game.can_place_active(),
                        "tpl {tpl_idx} ({flip_x},{flip_y}) move 1 invalid at ({},{})",
                        game.cursor_x,
                        game.cursor_y
                    );
                    let preview1 = game.preview_clears();
                    assert_eq!(
                        preview1.line_count(),
                        1,
                        "tpl {tpl_idx} ({flip_x},{flip_y}) move 1 should clear 1 line, got {:?}",
                        preview1
                    );

                    // Ensure the line being cleared on move 1 uses mixed colors (not monochrome).
                    let mut distinct_line_colors = [false; (NUM_COLORS as usize) + 1];
                    for y in 0..BOARD_SIZE {
                        for x in 0..BOARD_SIZE {
                            if preview1.is_cell_clearing(x, y) {
                                let cell = game.board.get(x, y);
                                if cell != 0 {
                                    distinct_line_colors[cell as usize] = true;
                                }
                            }
                        }
                    }
                    let line_color_count = distinct_line_colors.iter().filter(|&&b| b).count();
                    assert!(
                        line_color_count >= 2,
                        "tpl {tpl_idx} ({flip_x},{flip_y}) move 1 line should have mixed colors"
                    );

                    let out1 = game.place_active().expect("move 1 should succeed");
                    assert_eq!(out1.lines_cleared, 1);
                    assert!(!out1.all_clear);
                    assert_eq!(out1.new_combo, 1);
                    assert_eq!(game.selected, 1);

                    // Move 2: clears a perpendicular line (row -> col or col -> row) for a 2x combo.
                    game.cursor_x = setup.guided_moves[1].0;
                    game.cursor_y = setup.guided_moves[1].1;
                    assert!(
                        game.can_place_active(),
                        "tpl {tpl_idx} ({flip_x},{flip_y}) move 2 invalid at {:?}",
                        setup.guided_moves[1]
                    );
                    let preview2 = game.preview_clears();
                    assert_eq!(
                        preview2.line_count(),
                        1,
                        "tpl {tpl_idx} ({flip_x},{flip_y}) move 2 should clear 1 line"
                    );
                    assert_ne!(
                        preview1.rows != 0,
                        preview2.rows != 0,
                        "tpl {tpl_idx} ({flip_x},{flip_y}) move 2 should teach the perpendicular axis"
                    );
                    let out2 = game.place_active().expect("move 2 should succeed");
                    assert_eq!(out2.lines_cleared, 1);
                    assert!(!out2.all_clear);
                    assert_eq!(out2.new_combo, 2);
                    assert_eq!(game.selected, 2);

                    // Move 3: clears a 3rd line, refills the tray cleanly, and leaves starter blocks (no free All-Clear).
                    game.cursor_x = setup.guided_moves[2].0;
                    game.cursor_y = setup.guided_moves[2].1;
                    assert!(
                        game.can_place_active(),
                        "tpl {tpl_idx} ({flip_x},{flip_y}) move 3 invalid at {:?}",
                        setup.guided_moves[2]
                    );
                    let out3 = game.place_active().expect("move 3 should succeed");
                    assert_eq!(out3.lines_cleared, 1);
                    assert!(
                        !out3.all_clear,
                        "tpl {tpl_idx} ({flip_x},{flip_y}) move 3 should not hand out a free All-Clear"
                    );
                    assert_eq!(out3.new_combo, 3);
                    assert!(out3.refilled_tray);
                    assert!(!out3.game_over);
                    assert!(
                        (2..=6).contains(&game.board.occupied_count()),
                        "tpl {tpl_idx} ({flip_x},{flip_y}) left {} blocks",
                        game.board.occupied_count()
                    );
                }
            }
        }

        // Confirm GameState::new across 100 seeds always starts with a glowing 1-line clear ready!
        for seed in 1u32..=100 {
            let game = GameState::new(seed * 7919, 0);
            assert!(!game.game_over);
            assert!(game.can_place_active());
            assert_eq!(game.preview_clears().line_count(), 1);
        }
    }

    #[test]
    fn single_food_pure_line_bonus_scoring() {
        let mut game = GameState::new_empty(55, 0);
        // Row 0: 7 cells of color 3 (pure row once completed with color 3)
        // Add bystander at (0, 7) so it is not an All-Clear.
        for x in 0..7 {
            game.board.set(x, 0, 3);
        }
        game.board.set(0, 7, 1);
        game.tray = [
            Some(TrayPiece {
                piece_id: PIECE_ID_1X1,
                color: 3,
            }),
            Some(TrayPiece {
                piece_id: PIECE_ID_1X1,
                color: 4,
            }),
            Some(TrayPiece {
                piece_id: PIECE_ID_1X1,
                color: 5,
            }),
        ];
        game.selected = 0;
        game.cursor_x = 7;
        game.cursor_y = 0;

        let out = game.place_active().unwrap();
        assert_eq!(out.lines_cleared, 1);
        assert_eq!(out.pure_lines, 1);
        assert!(!out.all_clear);
        assert_eq!(out.new_combo, 1);
        // 1 placed cell + (100 base + 200 pure bonus) * combo 1 = 301
        assert_eq!(out.points_gained, 1 + 100 + PURE_LINE_BONUS);

        // Second move: complete a pure column (col 5, all color 4) while combo advances to 2!
        for y in 0..7 {
            game.board.set(5, y, 4);
        }
        game.selected = 1;
        game.cursor_x = 5;
        game.cursor_y = 7;
        let out2 = game.place_active().unwrap();
        assert_eq!(out2.lines_cleared, 1);
        assert_eq!(out2.pure_lines, 1);
        assert_eq!(out2.rainbow_lines, 0);
        assert_eq!(out2.new_combo, 2);
        // 1 placed cell + (100 base + 200 pure bonus) * combo 2 = 601
        assert_eq!(out2.points_gained, 1 + (100 + PURE_LINE_BONUS) * 2);

        // Third move: complete a full-sampler row containing ALL 7 food types (1..=7, with one repeat) at combo 3!
        let row_foods = [1u8, 2, 3, 4, 5, 6, 1];
        for (x, &color) in row_foods.iter().enumerate() {
            game.board.set(x, 3, color);
        }
        game.tray[2] = Some(TrayPiece {
            piece_id: PIECE_ID_1X1,
            color: 7,
        });
        game.selected = 2;
        game.cursor_x = 7;
        game.cursor_y = 3;
        let out3 = game.place_active().unwrap();
        assert_eq!(out3.lines_cleared, 1);
        assert_eq!(out3.pure_lines, 0);
        assert_eq!(out3.rainbow_lines, 1);
        assert_eq!(out3.new_combo, 3);
        // 1 placed cell + (100 base + 200 rainbow bonus) * combo 3 = 901
        assert_eq!(out3.points_gained, 1 + (100 + RAINBOW_LINE_BONUS) * 3);
    }
}
