//! Versioned movement-ability features shared by inference and data export.
use crate::{
    board::Board,
    movement::{
        direction::Direction, types::PieceTypeSet, BlockingMode, MovementCapability as Cap,
        MovementConfig,
    },
    piece::{Color, Piece, PieceType},
    position::Position,
};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};
pub const CHANNELS: usize = 92;
pub const FEATURES: usize = 36 * 36 * 2 * CHANNELS;
fn ordinary(out: &mut BTreeSet<String>, dirs: u8, distance: u8) {
    assert!([1, 2, 3, 4, 5, 7, 255].contains(&distance));
    for d in 0..8 {
        if dirs & (1 << d) != 0 {
            out.insert(format!("ordinary:{distance}:{d}"));
        }
    }
}
/// Movement that version 1 was trained on, for pieces whose legal moves were
/// corrected afterwards. Encoding the corrected moves would remap the inputs of
/// existing checkpoints; drop this table when a new feature schema replaces v1.
fn v1_capabilities(piece: &Piece) -> Option<Vec<Cap>> {
    let step = |directions, max_distance| Cap::Simple {
        directions,
        max_distance,
    };
    let slide = |directions| Cap::Range {
        directions,
        blocking: BlockingMode::NoJump,
        cannot_jump_over: PieceTypeSet::new(),
    };
    let jump = |offsets: &[(i8, i8)]| Cap::Jumping {
        offsets: offsets.to_vec(),
    };
    let jump_1_to_3 = |directions: &[(i8, i8)]| Cap::Jumping {
        offsets: directions
            .iter()
            .flat_map(|&(x, y)| (1..=3).map(move |n| (x * n, y * n)))
            .collect(),
    };
    Some(match piece.piece_type {
        PieceType::RoaringDog => vec![
            step(0x28, 3),
            slide(0xC7),
            jump(&[(0, -3), (0, 3), (3, 0), (-3, 0), (3, -3), (-3, -3)]),
        ],
        PieceType::MountainHawk => vec![step(0x28, 2), slide(0xDF), jump(&[(0, 2)])],
        PieceType::FlyingChicken => vec![step(0xD6, 1)],
        PieceType::RaidingHawk => vec![step(0xD6, 1), slide(0x01)],
        PieceType::Cavalier => vec![slide(0xDF)],
        PieceType::GreatMaster => vec![
            step(0x6C, 5),
            slide(0x93),
            jump(&[(0, 3), (3, 3), (-3, 3), (0, -3), (3, -3), (-3, -3)]),
        ],
        PieceType::StrongBear => vec![step(0x10, 2), slide(0xC7)],
        PieceType::WhiteTiger => vec![slide(0x46), step(0x11, 2)],
        PieceType::DivineTiger => vec![slide(0x47), step(0x10, 2)],
        PieceType::SquareMover => vec![slide(0xAA)],
        PieceType::GreatElephant => vec![
            step(0x82, 3),
            jump_1_to_3(&[(0, -1), (0, 1), (1, 0), (-1, 0), (1, 1), (-1, 1)]),
        ],
        PieceType::GoldBird => vec![step(0x6C, 3), slide(0x11), jump_1_to_3(&[(1, 1), (-1, 1)])],
        PieceType::FreeBird => vec![slide(0x55), step(0x28, 3), jump_1_to_3(&[(1, 1), (-1, 1)])],
        PieceType::KingOfTeachings => {
            vec![jump_1_to_3(&Direction::ALL.map(|d| d.to_offset()))]
        }
        PieceType::CloudEagle => vec![step(0x44, 1), step(0x82, 3), slide(0x11)],
        _ => return None,
    })
}
fn abilities(piece: &Piece) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let v1 = v1_capabilities(piece);
    for cap in v1
        .as_ref()
        .unwrap_or(&MovementConfig::for_piece(piece).capabilities)
    {
        match cap {
            Cap::Simple {
                directions,
                max_distance,
            } => {
                // Version 1 encodes Flying Crocodile's historical lateral
                // diagonal masks. Its legal movement now uses forward/backward
                // diagonals; retain the trained inputs byte-for-byte until a
                // separately versioned feature schema replaces this encoding.
                let directions = match (piece.piece_type, *max_distance) {
                    (PieceType::FlyingCrocodile, 2) => 0xA0,
                    (PieceType::FlyingCrocodile, 3) => 0x0A,
                    _ => *directions,
                };
                ordinary(&mut out, directions, *max_distance);
            }
            Cap::Range {
                directions,
                blocking: BlockingMode::NoJump,
                ..
            } => {
                if piece.piece_type == PieceType::BuddhistSpirit {
                    // Version 1's trained representation used the old extra-
                    // step template. Keep its input channel stable after the
                    // legal move correction; this is not a movement capability.
                    out.insert("two:Range { directions: 255, blocking: NoJump, cannot_jump_over: {} }:Simple { directions: 255, max_distance: 1 }".into());
                } else {
                    ordinary(&mut out, *directions, 255);
                }
            }
            Cap::Range {
                directions,
                blocking: BlockingMode::Jump,
                ..
            } => {
                ordinary(&mut out, *directions, 255);
                out.insert(format!("jump-ray:{directions}"));
            }
            Cap::Range {
                blocking: BlockingMode::JumpUpTo(_),
                ..
            } => unreachable!("version 1 predates limited jumps: add {piece:?} to v1_capabilities"),
            Cap::Range {
                directions,
                cannot_jump_over,
                ..
            } => {
                let mut blockers: Vec<_> =
                    cannot_jump_over.iter().map(|p| format!("{p:?}")).collect();
                blockers.sort();
                out.insert(format!("capture-ray:{directions}:{blockers:?}"));
            }
            Cap::Jumping { offsets } => {
                for &(x, y) in offsets {
                    // Version 1 reflected only rank for White jumps. Legal
                    // jumps now rotate both axes, but the trained encoding
                    // retains that historical quirk for checkpoint compatibility.
                    let x = if piece.color == Color::White { -x } else { x };
                    let (ax, ay) = (x.abs(), y.abs());
                    if ax.max(ay) == 1 {
                        let d = [
                            (0, 1),
                            (1, 1),
                            (1, 0),
                            (1, -1),
                            (0, -1),
                            (-1, -1),
                            (-1, 0),
                            (-1, 1),
                        ]
                        .iter()
                        .position(|&p| p == (x, y))
                        .unwrap();
                        ordinary(&mut out, 1 << d, 1);
                    } else {
                        let key = if ax == 1 && ay == 2 {
                            format!("knight:forward:{}", y.signum())
                        } else if ax == 2 && ay == 1 {
                            "knight:sideways".to_string()
                        } else if y == 0 {
                            format!("jump:side:{ax}")
                        } else if ax == 3 && ay == 3 {
                            format!("jump:diagonal3:{}", y.signum())
                        } else {
                            format!("jump:{x}:{y}")
                        };
                        out.insert(key);
                    }
                }
            }
            // These templates contain only Simple/Range legs with stable Debug output.
            Cap::TwoStep { first, second } => {
                out.insert(format!("two:{first:?}:{second:?}"));
            }
            Cap::ConditionalDiagonalJump { .. } => {
                out.insert("wooden-dove".into());
            }
            Cap::FreeEagleMultiMove { .. } => {
                out.insert("free-eagle".into());
            }
        }
    }
    out.insert("occupancy".into());
    if piece.piece_type.is_royal() {
        out.insert("royal".into());
    }
    out
}
pub(super) fn key(p: &Piece) -> usize {
    (p.piece_type as usize * 4
        + usize::from(p.is_promoted)
        + 2 * usize::from(p.base_piece_type == Some(PieceType::ReverseChariot)))
        * 2
        + usize::from(p.color == Color::White)
}

#[derive(Debug)]
pub struct Schema {
    pub names: Vec<String>,
    pub hash: [u8; 32],
    pub(crate) pieces: Vec<Vec<usize>>,
    pub(crate) row_classes: Vec<usize>,
}
pub fn schema() -> &'static Schema {
    static SCHEMA: OnceLock<Schema> = OnceLock::new();
    SCHEMA.get_or_init(|| {
        let mut pieces = Vec::new();
        for &pt in crate::eval::ALL_PIECE_TYPES {
            for promoted in [false, true] {
                for reverse in [false, true] {
                    let mut p = Piece::new(pt, Color::Black, Position::from_index(0).unwrap());
                    p.is_promoted = promoted;
                    if reverse {
                        p.base_piece_type = Some(PieceType::ReverseChariot);
                    }
                    pieces.push(p);
                    p.color = Color::White;
                    pieces.push(p);
                }
            }
        }
        let mut vocab = BTreeSet::new();
        for p in &pieces {
            vocab.extend(abilities(p));
        }
        assert!(vocab.len() <= CHANNELS);
        let names: Vec<_> = vocab.into_iter().collect();
        let ids: BTreeMap<_, _> = names
            .iter()
            .enumerate()
            .map(|(i, s)| (s.clone(), i))
            .collect();
        let mut mappings = vec![vec![]; pieces.iter().map(key).max().unwrap() + 1];
        for p in pieces {
            mappings[key(&p)] = abilities(&p).iter().map(|s| ids[s]).collect();
        }
        // Includes mappings, not just channel names: movement changes invalidate old nets.
        let data = serde_json::to_vec(&(1, CHANNELS, &names, &mappings)).unwrap();
        let hash = Sha256::digest(data).into();
        // Identical ability lists select identical weight rows regardless of
        // piece identity. Preserve the original schema hash and model format.
        let mut representatives = BTreeMap::new();
        let row_classes = mappings
            .iter()
            .enumerate()
            .map(|(i, abilities)| *representatives.entry(abilities.clone()).or_insert(i))
            .collect();
        Schema {
            row_classes,
            names,
            hash,
            pieces: mappings,
        }
    })
}
pub fn visit(piece: &Piece, perspective: Color, mut f: impl FnMut(usize)) {
    let flipped = perspective == Color::White;
    let square = if flipped {
        1295 - piece.position.to_index()
    } else {
        piece.position.to_index()
    };
    let color = usize::from(piece.color != perspective);
    for &a in &schema().pieces[key(piece)] {
        f((color * 1296 + square) * CHANNELS + a);
    }
}
pub fn active(board: &Board, perspective: Color) -> Vec<usize> {
    let mut out = Vec::new();
    for c in [Color::Black, Color::White] {
        for p in board.pieces_by_color(c) {
            visit(p, perspective, |i| out.push(i));
        }
    }
    out.sort_unstable();
    out
}
