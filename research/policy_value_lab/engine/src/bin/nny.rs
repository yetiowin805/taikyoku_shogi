//! Scratch: approximate after-move features for the positions of an nnx export. nny AGENT.json PREFIX -> PREFIX.approx
use std::{
    collections::HashMap,
    io::{BufRead, Write},
    time::Instant,
};
use taikyoku_shogi::{
    eval::EvalCheckpoint,
    game_history::GameHistory,
    game_state::{GameState, LegalMoveGen},
    labnn,
    training::record::GameRecordV2,
};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let cp = EvalCheckpoint::load_path(&a[0]).unwrap();
    let w = &cp.weights;
    let mut out =
        std::io::BufWriter::new(std::fs::File::create(format!("{}.approx", a[1])).unwrap());
    let mut cur: Option<(u64, usize, GameRecordV2, GameState)> = None;
    let (mut us, mut n) = (0u64, 0u64);
    for l in std::io::BufReader::new(std::fs::File::open(format!("{}.meta.jsonl", a[1])).unwrap())
        .lines()
    {
        let r: serde_json::Value = serde_json::from_str(&l.unwrap()).unwrap();
        let (s, i) = (
            r["slot"].as_u64().unwrap(),
            r["i"].as_u64().unwrap() as usize,
        );
        if cur.as_ref().is_none_or(|c| c.0 != s || c.1 > i) {
            let g: GameRecordV2 = serde_json::from_str(
                &std::fs::read_to_string(format!("games/{s}.json")).unwrap(),
            )
            .unwrap();
            let st = g.start.to_state().unwrap();
            cur = Some((s, 0, g, st));
        }
        let c = cur.as_mut().unwrap();
        while c.1 < i {
            let m = GameHistory::record_to_move(&c.2.moves[c.1]).unwrap();
            c.3.make_move(m);
            c.1 += 1;
        }
        let mv = c.3.generate_legal_moves_mode(LegalMoveGen::All);
        assert_eq!(mv.len() as u64, r["k"].as_u64().unwrap());
        let t = Instant::now();
        let om =
            c.3.with_opponent_turn()
                .generate_legal_moves_mode(LegalMoveGen::All);
        let v = labnn::approx(
            &c.3,
            w,
            &mv,
            &om,
            &(0..1296)
                .map(|i| {
                    let q = taikyoku_shogi::position::Position::new((i % 36) as u8, (i / 36) as u8)
                        .unwrap();
                    c.3.get_board()
                        .is_position_attacked_by_color(q, c.3.get_current_turn().opposite())
                })
                .collect::<Vec<_>>(),
            &mut HashMap::new(),
        );
        us += t.elapsed().as_micros() as u64;
        n += mv.len() as u64;
        for x in v {
            for y in x {
                out.write_all(&y.to_le_bytes()).unwrap();
            }
        }
    }
    eprintln!("us per move {:.3}", us as f64 / n as f64);
}
