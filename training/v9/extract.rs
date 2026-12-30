use std::{
    collections::HashMap,
    fs::File,
    io::{BufWriter, Write},
};
use taikyoku_shogi::{
    eval::{
        is_fast_piece, is_range_capturer, is_range_two_mover, material_piece_value, skips_rank_pst,
        EvalCheckpoint,
    },
    game_history::GameHistory,
    nnue::material,
    piece::{Color::*, PieceType::*},
    training::{record::GameRecordV2, worker::replay_to_ply},
};
#[path = "../../src/eval/v9_geometry.rs"]
mod geometry;
fn main() {
    let mut extra = BufWriter::new(File::create("geometry.bin").unwrap());
    let w = EvalCheckpoint::load_path("parent.json").unwrap().weights;
    let mut file = BufWriter::new(File::create("counts.bin").unwrap());
    let mut rows = BufWriter::new(File::create("pos.tsv").unwrap());
    let mut defs = BufWriter::new(File::create("pieces.tsv").unwrap());
    let mut ids = HashMap::new();
    let mut n = 0;
    for line in std::io::stdin().lines() {
        let line = line.unwrap();
        let v: Vec<_> = line.split('\t').collect();
        let id = v[0];
        let r: GameRecordV2 = serde_json::from_slice(&std::fs::read(v[7]).unwrap())
            .unwrap_or_else(|e| panic!("game {id}: {e}"));
        let mut s = replay_to_ply(&r, 0).unwrap();
        let mut last = 0;
        let mut queue = vec![];
        for (i, m) in r.moves.iter().enumerate().take(2005) {
            assert_eq!(s.get_current_turn(), m.color, "{id} {i}");
            let b = s.get_board();
            let size = b.pieces_by_color(Black).len() + b.pieces_by_color(White).len();
            if [
                12, 24, 40, 60, 100, 150, 220, 300, 450, 650, 900, 1200, 1600, 2000,
            ]
            .contains(&i)
            {
                let mut feat = [[0i32; 8]; 6];
                let mut raw = [0u8; 640];
                let mut advanced = [0, 0];
                let mut prom = [0, 0];
                for (side, c) in [Black, White].into_iter().enumerate() {
                    for p in b.pieces_by_color(c) {
                        let pt = p.piece_type;
                        let fk = pt == FreeKing && p.is_promoted;
                        let k = ids.len();
                        let j = *ids.entry((pt, fk)).or_insert_with(|| {
                            let name = if fk {
                                "FreeKingPromoted".to_string()
                            } else {
                                format!("{:?}", pt)
                            };
                            writeln!(
                                defs,
                                "{k} {name} {} {} {} {} {} {}",
                                material_piece_value(p, &w),
                                pt.is_royal() as u8,
                                is_range_two_mover(pt) as u8,
                                is_range_capturer(pt) as u8,
                                skips_rank_pst(pt) as u8,
                                is_fast_piece(pt) as u8
                            )
                            .unwrap();
                            k
                        });
                        assert!(j < 320);
                        raw[side * 320 + j] += 1;
                        let g = if pt.is_royal() {
                            0
                        } else if is_range_two_mover(pt) {
                            1
                        } else if !fk && is_range_capturer(pt) {
                            2
                        } else if pt == Shitennou {
                            3
                        } else if is_fast_piece(pt) {
                            4
                        } else {
                            5
                        };
                        let x = p.position.file();
                        let y = p.position.rank();
                        let sign = if side == 0 { 1 } else { -1 };
                        for (t, value) in geometry::placement(x, if side == 0 { y } else { 35 - y })
                            .into_iter()
                            .enumerate()
                        {
                            feat[g][t] += sign * value;
                        }
                        if g < 4 {
                            for dx in -1i8..=1 {
                                for dy in -1i8..=1 {
                                    if dx == 0 && dy == 0 {
                                        continue;
                                    }
                                    if let Some(pos) = taikyoku_shogi::position::Position::new(
                                        x.wrapping_add_signed(dx),
                                        y.wrapping_add_signed(dy),
                                    ) {
                                        let k = match b.get_piece(pos) {
                                            None => 5,
                                            Some(q) if q.color == c => 6,
                                            _ => 7,
                                        };
                                        feat[g][k] += sign;
                                    }
                                }
                            }
                        }
                        let rank = p.position.rank();
                        if (if side == 0 { rank } else { 35 - rank }) >= 18 {
                            advanced[side] += 1;
                        }
                        if p.is_promoted {
                            prom[side] += 1;
                        }
                    }
                }
                for z in feat.into_iter().flatten() {
                    extra.write_all(&z.to_le_bytes()).unwrap();
                }
                file.write_all(&raw).unwrap();
                queue.push((
                    i,
                    format!(
                        "{id} {i} {} {} {size} {} {} {} {} {}",
                        material(b, &w),
                        r.moves.len(),
                        i - last,
                        advanced[0],
                        advanced[1],
                        prom[0],
                        prom[1]
                    ),
                ));
            }
            let mv = GameHistory::record_to_move(m).unwrap();
            s.make_move(mv);
            let b = s.get_board();
            if b.pieces_by_color(Black).len() + b.pieces_by_color(White).len() != size || m.promoted
            {
                last = i + 1;
            }
            if queue.first().is_some_and(|(p, _)| *p + 4 == i + 1) {
                let (p, line) = queue.remove(0);
                writeln!(rows, "{line} {}", (last <= p) as u8).unwrap();
            }
        }
        for (_, line) in queue {
            writeln!(rows, "{line} -1").unwrap();
        }
        n += 1;
        if n % 1000 == 0 {
            eprintln!("replayed {n}");
        }
    }
    eprintln!("complete {n}");
}
