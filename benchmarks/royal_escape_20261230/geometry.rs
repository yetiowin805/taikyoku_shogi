//! Reads "slot path" lines for decisive games. See README.md for the CSV schema.
//! The terminal move is a royal capture. Inspect the board before that capture
//! (offset 0), the defender's last reply (1), and the preceding attack (2).
use taikyoku_shogi::{
    game_history::GameHistory, piece::PieceType::*, position::Position,
    training::record::GameRecordV2,
};
fn axis(p: Position, q: Position) -> u8 {
    let x = q.file() as i32 - p.file() as i32;
    let y = q.rank() as i32 - p.rank() as i32;
    if x == 0 {
        1
    } else if y == 0 {
        2
    } else if x == y {
        4
    } else if x == -y {
        8
    } else {
        0
    }
}
fn main() {
    println!("slot,offset,royals,kind,enemy_sh,in_check,physical,safe,without_sh,physical_count,safe_count,without_sh_count,ray,sh_at_source,opened,file,rank,arrives");
    for l in std::io::stdin().lines() {
        let l = l.unwrap();
        let (id, path) = l.split_once(' ').unwrap();
        let g = GameRecordV2::load_path(std::path::Path::new(path)).unwrap();
        let mut s = g.start.to_state().unwrap();
        let n = g.moves.len();
        let last = GameHistory::record_to_move(g.moves.last().unwrap()).unwrap();
        let a = g.moves.last().unwrap().color;
        let d = a.opposite();
        for (i, m) in g.moves.iter().enumerate() {
            let t = n - 1 - i;
            let mv = GameHistory::record_to_move(m).unwrap();
            if t <= 12 || [20, 30, 50, 80, 100, 150, 200].contains(&t) {
                // Hypothetical mobility of the eventual loser, even on attacker turns.
                let mut z = s.clone();
                z.set_current_turn(d);
                let royals: Vec<_> = z
                    .get_board()
                    .get_pieces_by_color(d)
                    .into_iter()
                    .filter(|p| matches!(p.piece_type, King | CrownPrince))
                    .collect();
                let attackers = z.get_board().get_pieces_by_color(a);
                let sh = attackers
                    .iter()
                    .filter(|p| p.piece_type == Shitennou)
                    .count();
                for king in &royals {
                    let k = king.position;
                    let b = z.get_board();
                    let check = b.is_position_attacked_by_color_for_check(k, a);
                    let line = axis(k, last.from);
                    let shooter = b
                        .get_piece(last.from)
                        .is_some_and(|p| p.piece_type == Shitennou && p.color == a);
                    let mut raw = 0;
                    let mut safe = 0;
                    let mut minus = 0;
                    let mut nr = 0;
                    let mut ns = 0;
                    let mut nm = 0;
                    for turn in z.generate_legal_moves_for_pieces(&[*king]) {
                        let to = turn.to;
                        let dir = axis(k, to);
                        raw |= dir;
                        nr += 1;
                        // Move first so the old square no longer blocks lines. This also handles captures.
                        let mut q = b.clone();
                        q.move_piece(k, to);
                        if !q.is_position_attacked_by_color_for_check(to, a) {
                            safe |= dir;
                            ns += 1;
                        }
                        if shooter && to != last.from {
                            q.remove_piece(last.from);
                        }
                        if !q.is_position_attacked_by_color_for_check(to, a) {
                            minus |= dir;
                            nm += 1;
                        }
                    }
                    let mut open = 0;
                    // One friendly neighbor at a time. This is a geometric counterfactual, not a legal move.
                    if t == 1 {
                        for x in -1..=1 {
                            for y in -1..=1 {
                                if x == 0 && y == 0 {
                                    continue;
                                }
                                let Some(p) = Position::new(
                                    (k.file() as i32 + x) as u8,
                                    (k.rank() as i32 + y) as u8,
                                ) else {
                                    continue;
                                };
                                if !b.has_piece_of_color(p, d) {
                                    continue;
                                }
                                let mut q = b.clone();
                                q.remove_piece(p);
                                q.move_piece(k, p);
                                if !q.is_position_attacked_by_color_for_check(p, a) {
                                    open |= axis(k, p);
                                }
                            }
                        }
                    }
                    println!("{id},{t},{},{:?},{sh},{},{raw},{safe},{minus},{nr},{ns},{nm},{line},{},{open},{},{},{}",royals.len(),king.piece_type,check as u8,shooter as u8,k.file(),k.rank(),(mv.to==last.from) as u8);
                }
            }
            assert_eq!(s.get_current_turn(), m.color);
            s.make_move(mv);
            assert_ne!(s.get_current_turn(), m.color);
        }
    }
}
