//! Versioned, content-verified NNUE with explicit residual or total-score output.
pub mod features;
mod packed;
mod storage;
use crate::{
    board::Board,
    piece::{Color, Piece},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{BufReader, Read, Seek, SeekFrom},
    path::Path,
    sync::{Arc, Mutex, OnceLock},
};
pub(crate) use storage::{PlayerCache, Snapshot};

/// v6 representation experiment: legacy residual or learned total score.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutputMode {
    #[default]
    Residual,
    Total,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Descriptor {
    #[serde(default)]
    pub output_mode: OutputMode,
    pub file: String,
    pub sha256: String,
    pub width: usize,
    pub feature_hash: String,
}
pub struct Network {
    pub schema: &'static features::Schema,
    pub output_mode: OutputMode,
    pub width: usize,
    pub sha256: String,
    weights: TransformerWeights,
    bias: Vec<i32>,
    h1: Vec<i8>,
    b1: Vec<i32>,
    h2: Vec<i8>,
    b2: Vec<i32>,
    out: Vec<f32>,
    out_bias: f32,
}
// Checkpoints always store little-endian i16. Pick an exact in-memory representation
// before publishing the network. Accumulation remains i32 in both cases.
#[derive(Clone, Debug)]
enum TransformerWeights {
    Byte(Vec<i8>),
    Wide(Vec<i16>),
}

impl TransformerWeights {
    fn read(reader: &mut (impl Read + Seek), count: usize) -> Result<Self, String> {
        let start = reader.stream_position().map_err(|e| e.to_string())?;
        let mut bytes = [0u8; 8192];
        let mut narrow = vec![0i8; count];
        for chunk in narrow.chunks_mut(bytes.len() / 2) {
            let raw = &mut bytes[..chunk.len() * 2];
            reader.read_exact(raw).map_err(|e| e.to_string())?;
            let mut fits = true;
            for (dst, pair) in chunk.iter_mut().zip(raw.chunks_exact(2)) {
                let weight = i16::from_le_bytes([pair[0], pair[1]]);
                *dst = weight as i8;
                fits &= i16::from(*dst) == weight;
            }
            if !fits {
                // A late outlier must not leave both full tables resident at once.
                drop(narrow);
                reader
                    .seek(SeekFrom::Start(start))
                    .map_err(|e| e.to_string())?;
                let mut wide = vec![0i16; count];
                for chunk in wide.chunks_mut(bytes.len() / 2) {
                    let raw = &mut bytes[..chunk.len() * 2];
                    reader.read_exact(raw).map_err(|e| e.to_string())?;
                    for (dst, pair) in chunk.iter_mut().zip(raw.chunks_exact(2)) {
                        *dst = i16::from_le_bytes([pair[0], pair[1]]);
                    }
                }
                return Ok(Self::Wide(wide));
            }
        }
        Ok(Self::Byte(narrow))
    }

    fn valid_magnitude(&self) -> bool {
        match self {
            Self::Byte(_) => true,
            Self::Wide(weights) => weights.iter().all(|&v| v.unsigned_abs() <= 2048),
        }
    }
}
impl std::fmt::Debug for Network {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NNUE")
            .field("width", &self.width)
            .field("sha256", &self.sha256)
            .finish()
    }
}
fn bytes<const N: usize>(r: &mut impl Read) -> Result<[u8; N], String> {
    let mut b = [0; N];
    r.read_exact(&mut b).map_err(|e| e.to_string())?;
    Ok(b)
}
fn u32le(r: &mut impl Read) -> Result<u32, String> {
    Ok(u32::from_le_bytes(bytes(r)?))
}
fn i32s(r: &mut impl Read, n: usize) -> Result<Vec<i32>, String> {
    (0..n).map(|_| Ok(i32::from_le_bytes(bytes(r)?))).collect()
}
fn i8s(r: &mut impl Read, n: usize) -> Result<Vec<i8>, String> {
    let mut v = vec![0; n];
    r.read_exact(&mut v).map_err(|e| e.to_string())?;
    Ok(v.into_iter().map(|b| b as i8).collect())
}
fn f32s(r: &mut impl Read, n: usize) -> Result<Vec<f32>, String> {
    (0..n)
        .map(|_| {
            let f = f32::from_le_bytes(bytes(r)?);
            if !f.is_finite() {
                Err("nonfinite NNUE parameter".into())
            } else {
                Ok(f)
            }
        })
        .collect()
}
pub fn hash_file(path: &Path) -> Result<String, String> {
    let mut r = BufReader::new(File::open(path).map_err(|e| e.to_string())?);
    let mut h = Sha256::new();
    let mut b = [0; 65536];
    loop {
        let n = r.read(&mut b).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        h.update(&b[..n]);
    }
    Ok(format!("{:x}", h.finalize()))
}
impl Network {
    pub fn load(checkpoint: &Path, d: &Descriptor) -> Result<Arc<Self>, String> {
        if d.width < 32 || d.width > 4096 || !d.width.is_multiple_of(32) {
            return Err("invalid NNUE width".into());
        }
        let schema = if d.feature_hash == features::schema().names_hash() {
            features::schema()
        } else {
            features::schema_v2()
        };
        if d.feature_hash != schema.names_hash() {
            return Err("NNUE descriptor feature names differ".into());
        }
        let path = checkpoint
            .parent()
            .unwrap_or(Path::new("."))
            .join(&d.file)
            .canonicalize()
            .map_err(|e| format!("NNUE blob {}: {e}", d.file))?;
        // Keep the active network alive between GUI/API requests. A weak-only
        // cache caused every analysis update to re-hash and parse hundreds of
        // megabytes after the previous AlphaBetaPlayer was dropped. Retaining
        // just the most recently used network avoids unbounded RAM growth when
        // users switch among the large NNUE models.
        type CacheEntry = ((std::path::PathBuf, String, OutputMode), Arc<Network>);
        static CACHE: OnceLock<Mutex<Option<CacheEntry>>> = OnceLock::new();
        let mut cache = CACHE
            .get_or_init(Default::default)
            .lock()
            .map_err(|_| "NNUE cache poisoned")?;
        let key = (path.clone(), d.sha256.clone(), d.output_mode);
        if let Some((cached_key, network)) = cache.as_ref() {
            if cached_key == &key && network.width == d.width {
                return Ok(Arc::clone(network));
            }
        }
        // Hash and parse the same open file: an atomic path replacement cannot
        // mix one checkpoint's identity with another checkpoint's bytes.
        let mut r = BufReader::new(File::open(&path).map_err(|e| e.to_string())?);
        let mut hasher = Sha256::new();
        let mut buffer = [0u8; 65536];
        loop {
            let n = r.read(&mut buffer).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            hasher.update(&buffer[..n]);
        }
        if format!("{:x}", hasher.finalize()) != d.sha256 {
            return Err("NNUE content hash mismatch".into());
        }
        r.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
        if &bytes::<8>(&mut r)? != b"TKNNUE01" {
            return Err("invalid NNUE magic".into());
        }
        if u32le(&mut r)? != schema.version
            || u32le(&mut r)? as usize != d.width
            || u32le(&mut r)? as usize != schema.channels
        {
            return Err("unsupported NNUE header".into());
        }
        if bytes::<32>(&mut r)? != schema.hash {
            return Err("NNUE feature schema mismatch".into());
        }
        if u32le(&mut r)? != 4096
            || u32le(&mut r)? != 64
            || u32le(&mut r)? != u32::from(d.output_mode == OutputMode::Residual)
        {
            return Err("unsupported NNUE quantization or baseline".into());
        }
        let w = d.width;
        let expected = 64
            + schema.features() * w * 2
            + w * 4
            + 2 * w * 32
            + 32 * 4
            + 32 * 32
            + 32 * 4
            + 33 * 4;
        if r.get_ref().metadata().map_err(|e| e.to_string())?.len() != expected as u64 {
            return Err("NNUE byte length mismatch".into());
        }
        let weights = TransformerWeights::read(&mut r, schema.features() * w)?;
        let net = Arc::new(Self {
            schema,
            output_mode: d.output_mode,
            width: w,
            sha256: d.sha256.clone(),
            weights,
            bias: i32s(&mut r, w)?,
            h1: i8s(&mut r, 2 * w * 32)?,
            b1: i32s(&mut r, 32)?,
            h2: i8s(&mut r, 32 * 32)?,
            b2: i32s(&mut r, 32)?,
            out: f32s(&mut r, 32)?,
            out_bias: f32s(&mut r, 1)?[0],
        });
        // Accumulator arithmetic stays bounded even on a completely occupied board.
        if !net.weights.valid_magnitude()
            || net.bias.iter().any(|x| x.unsigned_abs() > 1_000_000)
            || net
                .b1
                .iter()
                .chain(&net.b2)
                .any(|x| x.unsigned_abs() > 100_000_000)
        {
            return Err("NNUE quantized parameter out of bounds".into());
        }
        *cache = Some((key, Arc::clone(&net)));
        Ok(net)
    }
}
#[derive(Debug, Clone)]
pub struct Accumulator {
    pub net: Arc<Network>,
    sums: Vec<i32>,
    storage: storage::Storage,
}
thread_local! {static INPUT:std::cell::RefCell<Vec<u8>>=const{std::cell::RefCell::new(Vec::new())};}
impl Accumulator {
    pub fn new(net: Arc<Network>, board: &Board) -> Self {
        let mut sums = net.bias.clone();
        sums.extend_from_slice(&net.bias);
        let mut a = Self {
            net,
            sums,
            storage: storage::Storage::default(),
        };
        for c in [Color::Black, Color::White] {
            for p in board.pieces_by_color(c) {
                a.change(p, 1);
            }
        }
        a
    }
    pub fn matches(&self, net: &Arc<Network>) -> bool {
        Arc::ptr_eq(&self.net, net)
    }
    pub fn change(&mut self, p: &Piece, sign: i32) {
        self.change_cached(p, sign);
    }
    pub fn residual(&self, stm: Color) -> i32 {
        self.scaled_residual(stm, 1.)
    }
    // Scale the P01 output before integer rounding, keeping the shared network immutable.
    pub(crate) fn scaled_residual(&self, stm: Color, multiplier: f32) -> i32 {
        let w = self.net.width;
        let first = usize::from(stm == Color::White);
        INPUT.with(|input| {
            let mut x = input.borrow_mut();
            x.resize(2 * w, 0);
            for side in 0..2 {
                for (d, &a) in x[side * w..(side + 1) * w]
                    .iter_mut()
                    .zip(&self.sums[(first ^ side) * w..((first ^ side) + 1) * w])
                {
                    // Exact i32 form of ((a*127+2048)/4096).clamp(0,127): below -16 the
                    // quotient is <= 0 and above 4128 it is >= 127, so pre-clamping a
                    // keeps the product in i32 and lets the loop vectorize.
                    let a = a.clamp(-16, 4128);
                    *d = ((a * 127 + 2048) / 4096).clamp(0, 127) as u8;
                }
            }
            let mut h = [0i32; 32];
            packed::affine32(&x, &self.net.h1, &mut h);
            for (j, y) in h.iter_mut().enumerate() {
                *y = ((*y + self.net.b1[j] + 32) / 64).clamp(0, 127);
            }
            let mut result = self.net.out_bias;
            for j in 0..32 {
                let sum: i32 = h
                    .iter()
                    .zip(&self.net.h2[j * 32..(j + 1) * 32])
                    .map(|(&a, &b)| a * i32::from(b))
                    .sum();
                result += ((sum + self.net.b2[j] + 32) / 64).clamp(0, 127) as f32 / 127.
                    * self.net.out[j];
            }
            (result * 1000. * multiplier)
                .round()
                .clamp(-100_000., 100_000.) as i32
        })
    }
    pub fn matches_rebuild(&self, board: &Board) -> bool {
        self.sums == Self::new(self.net.clone(), board).sums
    }
}
pub fn material(board: &Board, weights: &crate::eval::EvalWeights) -> f32 {
    let mut sums = [0f32; 2];
    for (i, c) in [Color::Black, Color::White].into_iter().enumerate() {
        for p in board.pieces_by_color(c) {
            sums[i] += weights.v9.as_ref().map_or_else(
                || crate::eval::material_piece_value(p, weights),
                |model| model.price(p),
            );
        }
    }
    sums[0] - sums[1]
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{
        eval::{self, EvalWeights},
        game_state::{GameState, Move},
        piece::PieceType,
        position::Position,
        search::{search, SearchConfig},
    };
    impl Network {
        pub(super) fn wide_test_weights(&self) -> &[i16] {
            let TransformerWeights::Wide(weights) = &self.weights else {
                panic!("expected synthetic wide fixture");
            };
            weights
        }

        pub(super) fn wide_test_weights_mut(&mut self) -> &mut [i16] {
            let TransformerWeights::Wide(weights) = &mut self.weights else {
                panic!("expected synthetic wide fixture");
            };
            weights
        }
        pub(crate) fn clone_for_test(&self) -> Network {
            Network {
                schema: self.schema,
                output_mode: self.output_mode,
                width: self.width,
                sha256: self.sha256.clone(),
                weights: self.weights.clone(),
                bias: self.bias.clone(),
                h1: self.h1.clone(),
                b1: self.b1.clone(),
                h2: self.h2.clone(),
                b2: self.b2.clone(),
                out: self.out.clone(),
                out_bias: self.out_bias,
            }
        }
    }
    pub(crate) fn net(width: usize, tag: &str) -> Arc<Network> {
        Arc::new(Network {
            schema: features::schema(),
            output_mode: OutputMode::Residual,
            width,
            sha256: tag.into(),
            weights: TransformerWeights::Wide(
                (0..features::FEATURES * width)
                    .map(|i| (i % 13) as i16 - 6)
                    .collect(),
            ),
            bias: vec![2048; width],
            h1: (0..2 * width * 32).map(|i| (i % 7) as i8 - 3).collect(),
            b1: vec![1024; 32],
            h2: vec![1; 1024],
            b2: vec![1024; 32],
            out: vec![0.02; 32],
            out_bias: -0.1,
        })
    }
    fn state() -> GameState {
        let mut s = GameState::new();
        for (pt, c, x, y) in [
            (PieceType::King, Color::Black, 0, 0),
            (PieceType::King, Color::White, 35, 35),
            (PieceType::GreatGeneral, Color::Black, 5, 5),
            (PieceType::Pawn, Color::Black, 5, 6),
            (PieceType::Pawn, Color::White, 5, 7),
            (PieceType::Pawn, Color::White, 5, 8),
        ] {
            s.place_piece(Piece::new(pt, c, Position::new(x, y).unwrap()));
        }
        s
    }
    #[test]
    fn deltas_promotions_null_clone_and_model_switch() {
        let first_net = net(32, "a");
        let mut board = Board::new();
        for (i, &pt) in eval::ALL_PIECE_TYPES.iter().enumerate() {
            board.place_piece(Piece::new(
                pt,
                if i % 2 == 0 {
                    Color::Black
                } else {
                    Color::White
                },
                Position::from_index(i).unwrap(),
            ));
        }
        let mut acc = Accumulator::new(first_net.clone(), &board);
        for c in [Color::Black, Color::White] {
            for old in board.pieces_by_color(c).to_vec() {
                let mut new = old;
                new.promote();
                acc.change(&old, -1);
                board.remove_piece(old.position);
                acc.change(&new, 1);
                board.place_piece(new);
                assert!(acc.matches_rebuild(&board));
            }
        }
        let mut s = state();
        let mut w = EvalWeights::seed();
        w.nnue_runtime = Some(first_net.clone());
        s.ensure_eval_inc(&w);
        let old = s.nnue.clone().unwrap();
        let u = s
            .make_move_for_search_with_weights(
                Move::new(Position::new(5, 5).unwrap(), Position::new(5, 8).unwrap()),
                &w,
            )
            .unwrap();
        assert!(s.nnue.as_ref().unwrap().matches_rebuild(s.get_board()));
        let clone = s.clone();
        assert!(clone
            .nnue
            .as_ref()
            .unwrap()
            .matches_rebuild(clone.get_board()));
        s.unmake_move_for_search(u);
        assert_eq!(old.sums, s.nnue.as_ref().unwrap().sums);
        s.set_current_turn(Color::White);
        assert!(s.nnue.as_ref().unwrap().matches_rebuild(s.get_board()));
        s.set_current_turn(Color::Black);
        w.nnue_runtime = Some(net(64, "b"));
        s.ensure_eval_inc(&w);
        assert_eq!(s.nnue.as_ref().unwrap().net.width, 64);
        w.nnue_runtime = None;
        s.ensure_eval_inc(&w);
        assert!(s.nnue.is_none());
    }
    #[test]
    fn total_score_omits_material_for_both_evaluation_paths() {
        let mut s = state();
        let mut w = EvalWeights::seed();
        let mut total = net(32, "total").clone_for_test();
        total.output_mode = OutputMode::Total;
        w.nnue_runtime = Some(Arc::new(total));
        s.ensure_eval_inc(&w);
        let expected = s.nnue.as_ref().unwrap().residual(Color::Black);
        assert_eq!(eval::evaluate(&s, &w), expected);
        assert_eq!(
            eval::evaluate_absolute_black(s.get_board(), &w, 0),
            expected
        );
        s.set_current_turn(Color::White);
        assert_eq!(
            eval::evaluate(&s, &w),
            s.nnue.as_ref().unwrap().residual(Color::White)
        );
    }

    #[test]
    fn score_replaces_handcrafted_terms_but_preserves_rules_and_timeout() {
        let mut s = state();
        let mut w = EvalWeights::seed();
        w.noise_scale = 0.;
        w.nnue_runtime = Some(net(32, "eval"));
        s.ensure_eval_inc(&w);
        let expected = material(s.get_board(), &w).round() as i32
            + s.nnue.as_ref().unwrap().residual(Color::Black);
        assert_eq!(eval::evaluate(&s, &w), expected);
        w.two_mover_align_k = 999.;
        w.lr_flight_k = 999.;
        assert_eq!(eval::evaluate(&s, &w), expected);
        let cfg = SearchConfig {
            depth: 8,
            max_time_ms: Some(2),
            collect_trace: false,
            ..Default::default()
        };
        let _ = search(&s, &w, &cfg);
        assert!(s.nnue.as_ref().unwrap().matches_rebuild(s.get_board()));
        s.remove_piece(Position::new(35, 35).unwrap());
        assert_eq!(eval::evaluate(&s, &w), w.mate_score);
        assert!(s.nnue.is_none());
    }
    #[test]
    fn undo_after_model_rebinding_invalidates_the_old_snapshot() {
        for initially_bound in [false, true] {
            let mut s = state();
            let mut w = EvalWeights::seed();
            if initially_bound {
                w.nnue_runtime = Some(net(32, "before"));
                s.ensure_eval_inc(&w);
            }
            let undo = s
                .make_move_for_search(Move::new(
                    Position::new(5, 5).unwrap(),
                    Position::new(5, 8).unwrap(),
                ))
                .unwrap();
            w.nnue_runtime = Some(net(64, "after"));
            s.ensure_eval_inc(&w);
            s.unmake_move_for_search(undo);
            assert!(s.nnue.is_none());
            let score = eval::evaluate(&s, &w);
            s.ensure_eval_inc(&w);
            assert!(s.nnue.as_ref().unwrap().matches_rebuild(s.get_board()));
            assert_eq!(score, eval::evaluate(&s, &w));
        }
    }
    #[test]
    fn schema_stable_and_color_rotation_equivalent() {
        assert_eq!(features::schema().names.len(), 85);
        let mut a = Board::new();
        let mut b = Board::new();
        for (i, &pt) in [PieceType::King, PieceType::Pawn, PieceType::Rook]
            .iter()
            .enumerate()
        {
            let c = if i % 2 == 0 {
                Color::Black
            } else {
                Color::White
            };
            a.place_piece(Piece::new(pt, c, Position::from_index(i).unwrap()));
            b.place_piece(Piece::new(
                pt,
                c.opposite(),
                Position::from_index(1295 - i).unwrap(),
            ));
        }
        assert_eq!(
            features::active(&a, Color::Black),
            features::active(&b, Color::White)
        );
        // The version-1 feature encoding preserves the original White jump
        // reflection, even though legal moves now rotate both axes correctly.
        let p = Piece::new(
            PieceType::LeftMountainEagle,
            Color::Black,
            Position::new(10, 10).unwrap(),
        );
        let q = Piece::new(
            PieceType::LeftMountainEagle,
            Color::White,
            Position::new(25, 25).unwrap(),
        );
        let mut x = Vec::new();
        let mut y = Vec::new();
        features::visit(&p, Color::Black, |i| x.push(i));
        features::visit(&q, Color::White, |i| y.push(i));
        assert_ne!(x, y);
    }

    #[test]
    fn v1_feature_schema_keeps_existing_checkpoint_inputs() {
        // Full names + per-piece mapping hash from pre-audit v1 checkpoints,
        // including W512 v3. Checking only vocabulary size misses remapped rows.
        let actual: String = features::schema()
            .hash
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(
            actual,
            "e1aaa350f52836d488f7383a6859cc3f901dfce2df0098681e90b6fdf1034556"
        );
    }
    #[test]
    fn byte_extrema_match_wide_through_rebuild_update_and_undo() {
        let mut wide = Arc::try_unwrap(net(32, "test-wide-extrema")).unwrap();
        for (i, weight) in wide.wide_test_weights_mut().iter_mut().enumerate() {
            *weight = if (i ^ (i / 32)).count_ones() % 2 == 0 {
                -128
            } else {
                127
            };
        }
        let mut narrow = wide.clone_for_test();
        narrow.weights = TransformerWeights::Byte(
            wide.wide_test_weights()
                .iter()
                .map(|&w| i8::try_from(w).unwrap())
                .collect(),
        );
        let board = state();
        let mut a = Accumulator::new(Arc::new(wide), board.get_board());
        let mut b = Accumulator::new(Arc::new(narrow), board.get_board());
        assert_eq!(a.sums, b.sums);
        for (i, &kind) in eval::ALL_PIECE_TYPES.iter().enumerate() {
            let origin = Position::from_index(i).unwrap();
            let mut from = Piece::new(
                kind,
                if i % 2 == 0 {
                    Color::Black
                } else {
                    Color::White
                },
                origin,
            );
            from.is_promoted = i % 3 == 0;
            let mut to = from;
            to.position = Position::from_index(1295 - i).unwrap();
            let before = a.sums.clone();
            let x = a.save_and_apply([&from].into_iter(), Some(&to));
            let y = b.save_and_apply([&from].into_iter(), Some(&to));
            assert_eq!(a.sums, b.sums);
            for turn in [Color::Black, Color::White] {
                assert_eq!(a.residual(turn), b.residual(turn));
            }
            assert!(a.restore_sums(x) && b.restore_sums(y));
            assert_eq!(a.sums, before);
            assert_eq!(b.sums, before);
        }
    }

    #[test]
    fn transformer_exact_extrema_wide_fallback_and_reader_position() {
        use std::io::Cursor;
        // Place both representable extrema and outliers across a chunk boundary.
        for last in [-2049i16, -2048, -129, -128, 127, 128, 2048, 2049, i16::MIN] {
            let mut values = vec![-128i16, 0, 127];
            values.resize(4097, 42);
            values[4096] = last;
            let mut blob = vec![0xcd; 7];
            blob.extend(values.iter().flat_map(|weight| weight.to_le_bytes()));
            blob.push(0xab);
            let mut reader = Cursor::new(blob);
            reader.set_position(7);
            let weights = TransformerWeights::read(&mut reader, values.len()).unwrap();
            assert_eq!(weights.valid_magnitude(), last.unsigned_abs() <= 2048);
            match weights {
                TransformerWeights::Byte(x) => {
                    assert!(i8::try_from(last).is_ok());
                    assert!(x.into_iter().map(i16::from).eq(values));
                }
                TransformerWeights::Wide(x) => {
                    assert!(i8::try_from(last).is_err());
                    assert_eq!(x, values);
                }
            }
            assert_eq!(bytes::<1>(&mut reader).unwrap(), [0xab]);
        }
    }
    #[test]
    fn checkpoint_hash_length_and_schema_validation() {
        use std::io::{BufWriter, Write};
        let dir = std::env::temp_dir().join(format!("taikyoku-nnue-load-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("net.bin");
        let n = net(32, "fixture");
        let mut f = BufWriter::new(File::create(&path).unwrap());
        f.write_all(b"TKNNUE01").unwrap();
        for v in [1u32, 32, 92] {
            f.write_all(&v.to_le_bytes()).unwrap();
        }
        f.write_all(&features::schema().hash).unwrap();
        for v in [4096u32, 64, 1] {
            f.write_all(&v.to_le_bytes()).unwrap();
        }
        for v in n.wide_test_weights() {
            f.write_all(&v.to_le_bytes()).unwrap();
        }
        for v in &n.bias {
            f.write_all(&v.to_le_bytes()).unwrap();
        }
        for (w, b) in [(&n.h1, &n.b1), (&n.h2, &n.b2)] {
            f.write_all(&w.iter().map(|&x| x as u8).collect::<Vec<_>>())
                .unwrap();
            for v in b {
                f.write_all(&v.to_le_bytes()).unwrap();
            }
        }
        for v in n.out.iter().chain(std::iter::once(&n.out_bias)) {
            f.write_all(&v.to_le_bytes()).unwrap();
        }
        f.flush().unwrap();
        drop(f);
        let d = Descriptor {
            output_mode: OutputMode::Residual,
            file: "net.bin".into(),
            sha256: hash_file(&path).unwrap(),
            width: 32,
            feature_hash: format!(
                "{:x}",
                Sha256::digest(serde_json::to_vec(&features::schema().names).unwrap())
            ),
        };
        let loaded = Network::load(&dir.join("model.json"), &d).unwrap();
        let TransformerWeights::Byte(weights) = &loaded.weights else {
            panic!("expected exact byte representation");
        };
        assert!(weights
            .iter()
            .map(|&v| i16::from(v))
            .eq(n.wide_test_weights().iter().copied()));
        let pos = state();
        let narrow = Accumulator::new(loaded.clone(), pos.get_board());
        let wide = Accumulator::new(n.clone(), pos.get_board());
        assert_eq!(narrow.sums, wide.sums);
        for turn in [Color::Black, Color::White] {
            assert_eq!(narrow.residual(turn), wide.residual(turn));
        }
        drop(narrow);
        let retained = Arc::downgrade(&loaded);
        drop(loaded);
        let still_cached = retained
            .upgrade()
            .expect("active NNUE should remain cached between analysis requests");
        let loaded_again = Network::load(&dir.join("model.json"), &d).unwrap();
        assert!(Arc::ptr_eq(&still_cached, &loaded_again));
        drop(still_cached);
        drop(loaded_again);
        let mut wrong_width = d.clone();
        wrong_width.width = 64;
        assert!(Network::load(&dir.join("model.json"), &wrong_width).is_err());
        let mut wrong_mode = d.clone();
        wrong_mode.output_mode = OutputMode::Total;
        assert!(Network::load(&dir.join("model.json"), &wrong_mode).is_err());
        let mut wrong = d.clone();
        wrong.sha256 = "wrong".into();
        assert!(Network::load(&dir.join("model.json"), &wrong)
            .unwrap_err()
            .contains("hash mismatch"));
        wrong = d.clone();
        wrong.feature_hash = "wrong".into();
        assert!(Network::load(&dir.join("model.json"), &wrong).is_err());
        let mut f = std::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap();
        f.write_all(&[0]).unwrap();
        drop(f);
        wrong = d.clone();
        wrong.sha256 = hash_file(&path).unwrap();
        assert!(Network::load(&dir.join("model.json"), &wrong)
            .unwrap_err()
            .contains("length mismatch"));
        let mut blob = std::fs::read(&path).unwrap();
        blob.pop(); // Undo the deliberately appended invalid byte.
        blob[60..64].copy_from_slice(&0u32.to_le_bytes());
        std::fs::write(&path, blob).unwrap();
        let mut total = d.clone();
        total.output_mode = OutputMode::Total;
        total.sha256 = hash_file(&path).unwrap();
        assert_eq!(
            Network::load(&dir.join("model.json"), &total)
                .unwrap()
                .output_mode,
            OutputMode::Total
        );
        let legacy: Descriptor = serde_json::from_value(serde_json::json!({
            "file":d.file,"sha256":d.sha256,"width":d.width,"feature_hash":d.feature_hash
        }))
        .unwrap();
        assert_eq!(legacy.output_mode, OutputMode::Residual);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
