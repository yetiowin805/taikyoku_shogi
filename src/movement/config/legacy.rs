//! Historical movement profiles used by archived games and the trained NNUE
//! input schema. Never use these to generate new moves.
use crate::movement::{
    direction::Direction, types::PieceTypeSet, BlockingMode, MovementCapability as Cap,
};
use crate::piece::{Piece, PieceType};

pub(crate) fn v1_capabilities(piece: &Piece) -> Option<Vec<Cap>> {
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
