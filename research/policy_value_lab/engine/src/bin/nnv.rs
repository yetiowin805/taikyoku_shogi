//! Scratch: material lead and static score (Black's view) before every move. nnv AGENT.json GAMES...
use serde_json::json;
use taikyoku_shogi::{
    eval::{self, EvalCheckpoint},
    game_history::GameHistory,
    piece::Color,
    training::record::GameRecordV2,
};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let cp = EvalCheckpoint::load_path(&a[0]).unwrap();
    let w = &cp.weights;
    for p in &a[1..] {
        let g: GameRecordV2 = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
        let mut st = g.start.to_state().unwrap();
        let (mut m, mut s, mut n) = (vec![], vec![], vec![]);
        for r in &g.moves {
            let b = st.get_board();
            let f = |c: Color| {
                b.pieces_by_color(c)
                    .iter()
                    .map(|p| eval::material_piece_value(p, w))
                    .sum::<f32>()
            };
            m.push((f(Color::Black) - f(Color::White)).round() as i32);
            n.push(b.pieces_by_color(Color::Black).len() + b.pieces_by_color(Color::White).len());
            let q = eval::evaluate(&st, w);
            s.push(if st.get_current_turn() == Color::Black {
                q
            } else {
                -q
            });
            st.make_move(GameHistory::record_to_move(r).unwrap());
        }
        println!(
            "{}",
            json!({"slot": std::path::Path::new(p).file_stem().unwrap().to_str().unwrap().parse::<u64>().unwrap(), "result": format!("{:?}", g.result), "m": m, "s": s, "n": n})
        );
    }
}
