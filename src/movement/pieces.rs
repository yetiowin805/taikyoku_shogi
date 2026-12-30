//! How every piece moves, one entry per piece.
//!
//! Directions are from Black's side: `F` is forward, `FR` is forward-right.
//! White's moves are the same turned by 180 degrees. The rule behind each entry
//! is written next to the piece in `PieceType`.
//!
//! The order of a piece's entries is part of the version 1 network inputs, so
//! keep it when correcting a move.

use super::direction::{
    DirectionSet, DIRECTION_SET_ALL as ALL, DIRECTION_SET_DIAGONAL as DIAGONAL,
    DIRECTION_SET_ORTHOGONAL as ORTHOGONAL,
};
use super::types::{BlockingMode, MovementCapability, PieceTypeSet};
use crate::piece::PieceType::{self, *};

const F: DirectionSet = 1;
const FR: DirectionSet = 1 << 1;
const R: DirectionSet = 1 << 2;
const BR: DirectionSet = 1 << 3;
const B: DirectionSet = 1 << 4;
const BL: DirectionSet = 1 << 5;
const L: DirectionSet = 1 << 6;
const FL: DirectionSet = 1 << 7;
const VERTICAL: DirectionSet = F | B;
const SIDEWAYS: DirectionSet = L | R;
const FORWARD_DIAGONALS: DirectionSet = FL | FR;
const BACKWARD_DIAGONALS: DirectionSet = BL | BR;
const FORWARD: DirectionSet = F | FORWARD_DIAGONALS;
const BACKWARD: DirectionSet = B | BACKWARD_DIAGONALS;

const fn except(directions: DirectionSet) -> DirectionSet {
    ALL & !directions
}

/// Pieces that a capturing slide can neither pass nor take.
const BLOCKS_GREAT_GENERAL: PieceTypeSet = PieceTypeSet::of(&[King, CrownPrince, GreatGeneral]);
const BLOCKS_VICE_GENERAL: PieceTypeSet =
    PieceTypeSet::of(&[King, CrownPrince, GreatGeneral, ViceGeneral]);
const BLOCKS_FLYING_GENERAL: PieceTypeSet = PieceTypeSet::of(&[
    King,
    CrownPrince,
    GreatGeneral,
    FlyingGeneral,
    FlyingCrocodile,
]);
const BLOCKS_OTHER_CAPTURERS: PieceTypeSet = PieceTypeSet::of(&[
    King,
    CrownPrince,
    GreatGeneral,
    ViceGeneral,
    FlyingGeneral,
    FlyingCrocodile,
    BishopGeneral,
    FierceDragon,
]);

/// Every square exactly two away.
const LION_JUMPS: &[(i8, i8)] = &[
    (2, -2),
    (2, -1),
    (2, 0),
    (2, 1),
    (2, 2),
    (-2, -2),
    (-2, -1),
    (-2, 0),
    (-2, 1),
    (-2, 2),
    (-1, 2),
    (0, 2),
    (1, 2),
    (-1, -2),
    (0, -2),
    (1, -2),
];

/// Up to `max_distance` squares, stopping at the first piece.
fn step(directions: DirectionSet, max_distance: u8) -> MovementCapability {
    MovementCapability::Simple {
        directions,
        max_distance,
    }
}

fn range(
    directions: DirectionSet,
    blocking: BlockingMode,
    cannot_jump_over: PieceTypeSet,
) -> MovementCapability {
    MovementCapability::Range {
        directions,
        blocking,
        cannot_jump_over,
    }
}

/// Any distance, stopping at the first piece.
fn slide(directions: DirectionSet) -> MovementCapability {
    range(directions, BlockingMode::NoJump, PieceTypeSet::new())
}

/// Any distance, over any number of pieces.
fn jump_slide(directions: DirectionSet) -> MovementCapability {
    range(directions, BlockingMode::Jump, PieceTypeSet::new())
}

/// Any distance, over at most `pieces` pieces.
fn jump_slide_over(directions: DirectionSet, pieces: u8) -> MovementCapability {
    range(
        directions,
        BlockingMode::JumpUpTo(pieces),
        PieceTypeSet::new(),
    )
}

/// Any distance, capturing everything on the way.
fn capture_slide(directions: DirectionSet, blockers: PieceTypeSet) -> MovementCapability {
    range(directions, BlockingMode::Capturing, blockers)
}

/// Straight to these squares, given as (right, forward).
fn jump(offsets: &[(i8, i8)]) -> MovementCapability {
    MovementCapability::Jumping {
        offsets: offsets.to_vec(),
    }
}

fn two_step(first: MovementCapability, second: MovementCapability) -> MovementCapability {
    MovementCapability::TwoStep {
        first: Box::new(first),
        second: Box::new(second),
    }
}

fn free_eagle() -> MovementCapability {
    let [max_distance_forward_diagonal, max_distance_other] = super::free_eagle::LIMITS;
    MovementCapability::FreeEagleMultiMove {
        max_distance_forward_diagonal,
        max_distance_other,
    }
}

/// A Rain Dragon promoted from Earth Dragon also slides straight back.
pub(super) fn promoted_rain_dragon() -> Vec<MovementCapability> {
    vec![slide(SIDEWAYS | BACKWARD), step(FORWARD, 1)]
}

/// A Cloud Eagle promoted from Owl Mover steps one square less far diagonally.
pub(super) fn promoted_cloud_eagle() -> Vec<MovementCapability> {
    vec![
        step(SIDEWAYS, 1),
        step(FORWARD_DIAGONALS, 2),
        slide(VERTICAL),
    ]
}

/// A Whale promoted from Reverse Chariot only steps forward.
pub(super) fn promoted_whale() -> Vec<MovementCapability> {
    vec![step(F, 1), slide(BACKWARD)]
}

pub(super) fn moves(piece: PieceType) -> Vec<MovementCapability> {
    match piece {
        King => vec![step(ALL, 2)],
        Pawn => vec![step(F, 1)],
        GoldGeneral => vec![step(FORWARD_DIAGONALS | ORTHOGONAL, 1)],
        Dog => vec![step(FORWARD, 1)],
        MixedGeneral => vec![slide(FORWARD | B)],
        GoBetween => vec![step(VERTICAL, 1)],
        DrunkenElephant => vec![step(except(B), 1)],
        CrownPrince => vec![step(ALL, 1)],
        NeighboringKing => vec![step(except(B), 1)],
        FrontStandard => vec![slide(ORTHOGONAL), step(DIAGONAL, 3)],
        Rook => vec![slide(ORTHOGONAL)],
        LeftGeneral => vec![step(ALL, 1)],
        RightGeneral => vec![step(ALL, 1)],
        LeftArmy => vec![slide(FL | L | BL), step(FR | VERTICAL | R | BR, 1)],
        RightArmy => vec![slide(FR | R | BR), step(FL | VERTICAL | L | BL, 1)],
        RearStandard => vec![slide(ORTHOGONAL), step(DIAGONAL, 2)],
        CenterStandard => vec![slide(ORTHOGONAL), step(DIAGONAL, 3)],
        FreeKing => vec![slide(ALL)],
        GreatGeneral => vec![capture_slide(ALL, BLOCKS_GREAT_GENERAL)],
        FreeBaku => vec![slide(FORWARD | BACKWARD), step(SIDEWAYS, 5)],
        FreeDemon => vec![slide(DIAGONAL | SIDEWAYS), step(VERTICAL, 5)],
        RunningHorse => vec![slide(FORWARD), step(B, 1), jump(&[(2, -2), (-2, -2)])],
        Tengu => vec![slide(DIAGONAL), two_step(slide(DIAGONAL), slide(DIAGONAL))],
        WoodenDove => vec![
            slide(DIAGONAL),
            step(ORTHOGONAL, 2),
            jump(&[(3, 3), (3, -3), (-3, -3), (-3, 3)]),
            MovementCapability::ConditionalDiagonalJump {
                directions: DIAGONAL,
                base_jump: 3,
                conditional_jumps: vec![4, 5],
            },
        ],
        CeramicDove => vec![slide(DIAGONAL), step(ORTHOGONAL, 2)],
        EarthDragon => vec![
            slide(BACKWARD_DIAGONALS),
            step(F, 2),
            step(FORWARD_DIAGONALS | B, 1),
        ],
        RainDragon => vec![slide(SIDEWAYS | BACKWARD_DIAGONALS), step(FORWARD, 1)],
        LeftMountainEagle => vec![slide(except(BR)), step(BR, 2), jump(&[(-2, -2), (-2, 2)])],
        RightMountainEagle => vec![slide(except(BL)), step(BL, 2), jump(&[(2, 2), (2, -2)])],
        FlyingEagle => vec![slide(ALL), jump(&[(2, 2), (-2, 2)])],
        FireDemon => vec![slide(DIAGONAL | SIDEWAYS), step(VERTICAL, 2)],
        FreeFire => vec![slide(DIAGONAL | SIDEWAYS), step(VERTICAL, 5)],
        Whale => vec![slide(F | BACKWARD)],
        GreatWhale => vec![slide(FORWARD | BACKWARD)],
        RunningRabbit => vec![slide(FORWARD), step(BACKWARD, 1)],
        TreacherousFox => vec![slide(FORWARD | BACKWARD)],
        MountainCrane => vec![slide(ALL)],
        TurtleSnake => vec![slide(FR | BL), step(FL | ORTHOGONAL | BR, 1)],
        DivineTurtle => vec![slide(FR | BACKWARD_DIAGONALS), step(FL | ORTHOGONAL, 1)],
        WhiteTiger => vec![slide(FL | SIDEWAYS), step(VERTICAL, 2)],
        DivineTiger => vec![slide(F | FL | SIDEWAYS), step(B, 2)],
        Lance => vec![slide(F)],
        WhiteFoal => vec![slide(FORWARD | B)],
        BeastCadet => vec![step(except(B), 2)],
        BeastOfficer => vec![step(F | DIAGONAL, 3), step(SIDEWAYS, 2)],
        BeastBird => vec![step(B, 2), step(SIDEWAYS, 3), slide(F | DIAGONAL)],
        FlyingSwallow => vec![slide(FORWARD_DIAGONALS), step(B, 1)],
        GreatDragon => vec![slide(DIAGONAL), step(VERTICAL, 3)],
        PrimordialDragon => vec![slide(DIAGONAL), jump_slide(VERTICAL)],
        MountainStag => vec![
            step(F, 1),
            step(SIDEWAYS, 2),
            step(FORWARD_DIAGONALS, 3),
            step(B, 4),
        ],
        GreatStag => vec![
            slide(ORTHOGONAL),
            step(BACKWARD_DIAGONALS, 2),
            jump(&[(2, 2), (-2, 2)]),
        ],
        SilverGeneral => vec![step(F | DIAGONAL, 1)],
        VerticalMover => vec![slide(VERTICAL), step(SIDEWAYS, 1)],
        Rikishi => vec![step(DIAGONAL, 3)],
        Kongou => vec![step(ORTHOGONAL, 3)],
        Rasetsu => vec![step(SIDEWAYS | B, 1), step(FORWARD_DIAGONALS, 3)],
        Yasha => vec![step(FORWARD_DIAGONALS | B, 1), step(SIDEWAYS, 3)],
        Shiten => vec![step(ALL, 4)],
        RunningBear => vec![step(SIDEWAYS, 2), slide(VERTICAL)],
        FreeBear => vec![slide(FORWARD | BACKWARD)],
        RunningTiger => vec![step(SIDEWAYS, 2), slide(VERTICAL)],
        FreeTiger => vec![slide(except(F))],
        GreatDove => vec![step(ORTHOGONAL, 3), slide(DIAGONAL)],
        SideSerpent => vec![step(B, 1), step(F, 3), slide(SIDEWAYS)],
        GreatShark => vec![
            step(BACKWARD_DIAGONALS, 2),
            step(FORWARD_DIAGONALS, 5),
            slide(ORTHOGONAL),
        ],
        RunningSerpent => vec![step(SIDEWAYS, 1), slide(VERTICAL)],
        FreeSerpent => vec![slide(F | BACKWARD)],
        RunningPup => vec![step(SIDEWAYS, 1), slide(VERTICAL)],
        FreeLeopard => vec![slide(FORWARD | BACKWARD)],
        ForestDemon => vec![step(F | SIDEWAYS, 3), slide(FORWARD_DIAGONALS | B)],
        ThunderRunner => vec![step(SIDEWAYS | B, 4), slide(FORWARD)],
        FowlOfficer => vec![step(F | SIDEWAYS, 2), step(DIAGONAL, 3)],
        Fowl => vec![step(B, 2), step(SIDEWAYS, 3), slide(F | DIAGONAL)],
        Turtledove => vec![step(SIDEWAYS | B, 1), step(FORWARD_DIAGONALS, 5)],
        WhiteElephant => vec![step(ALL, 2)],
        FragrantElephant => vec![step(ALL, 2)],
        ElephantKing => vec![step(ORTHOGONAL, 2), slide(DIAGONAL)],
        ReverseChariot => vec![slide(VERTICAL)],
        LeftDragon => vec![step(L, 2), slide(FR | R | BR)],
        VermillionSparrow => vec![step(FR | ORTHOGONAL | BL, 1), slide(FL | BR)],
        DivineSparrow => vec![step(FR | ORTHOGONAL, 1), slide(FL | BACKWARD_DIAGONALS)],
        RightDragon => vec![step(R, 2), slide(FL | L | BL)],
        BlueDragon => vec![step(SIDEWAYS, 2), slide(FR | VERTICAL)],
        DivineDragon => vec![step(L, 2), slide(FR | VERTICAL | R)],
        LeftTiger => vec![step(FL | BL, 1), slide(FR | R | BR)],
        RightTiger => vec![step(FR | BR, 1), slide(FL | L | BL)],
        FlyingGeneral => vec![capture_slide(ORTHOGONAL, BLOCKS_FLYING_GENERAL)],
        FlyingCrocodile => vec![
            capture_slide(ORTHOGONAL, BLOCKS_OTHER_CAPTURERS),
            step(BACKWARD_DIAGONALS, 2),
            step(FORWARD_DIAGONALS, 3),
        ],
        BishopGeneral => vec![capture_slide(DIAGONAL, BLOCKS_OTHER_CAPTURERS)],
        RainDemon => vec![
            step(SIDEWAYS | BACKWARD_DIAGONALS, 2),
            step(F, 3),
            slide(B),
            jump_slide(FORWARD_DIAGONALS),
        ],
        KirinMaster => vec![
            step(SIDEWAYS, 3),
            slide(FORWARD | BACKWARD),
            jump(&[(0, 3), (0, -3)]),
        ],
        PhoenixMaster => vec![
            step(SIDEWAYS, 3),
            slide(FORWARD | BACKWARD),
            jump(&[(3, 3), (-3, 3)]),
        ],
        CopperGeneral => vec![step(FORWARD | B, 1)],
        HorizontalMover => vec![step(VERTICAL, 1), slide(SIDEWAYS)],
        FireDragon => vec![
            step(BACKWARD_DIAGONALS, 2),
            step(FORWARD_DIAGONALS, 4),
            slide(ORTHOGONAL),
        ],
        WaterDragon => vec![
            step(FORWARD_DIAGONALS, 2),
            step(BACKWARD_DIAGONALS, 4),
            slide(ORTHOGONAL),
        ],
        Peacock => vec![
            step(BACKWARD_DIAGONALS, 2),
            two_step(slide(FORWARD_DIAGONALS), slide(DIAGONAL)),
        ],
        OldKite => vec![step(SIDEWAYS, 1), step(DIAGONAL, 2)],
        RushingBird => vec![step(DIAGONAL | SIDEWAYS, 1), step(F, 2)],
        FreePup => vec![
            step(BACKWARD_DIAGONALS, 1),
            step(SIDEWAYS, 2),
            slide(FORWARD | B),
        ],
        FreeDog => vec![step(SIDEWAYS | BACKWARD_DIAGONALS, 2), slide(FORWARD | B)],
        WindDragon => vec![step(BL, 1), slide(FORWARD_DIAGONALS | SIDEWAYS | BR)],
        FreeDragon => vec![slide(except(F))],
        RunningWolf => vec![step(F, 1), slide(FORWARD_DIAGONALS | SIDEWAYS)],
        FreeWolf => vec![slide(FORWARD | SIDEWAYS)],
        RunningStag => vec![step(B, 2), slide(FORWARD_DIAGONALS | SIDEWAYS)],
        FreeStag => vec![slide(ALL)],
        SideDragon => vec![slide(F | SIDEWAYS)],
        RunningDragon => vec![step(B, 5), slide(except(B))],
        GoldenChariot => vec![step(DIAGONAL, 1), step(SIDEWAYS, 2), slide(VERTICAL)],
        PlayfulParrot => vec![
            step(BACKWARD_DIAGONALS, 2),
            step(FORWARD_DIAGONALS, 3),
            step(SIDEWAYS, 5),
            slide(VERTICAL),
        ],
        ViceGeneral => vec![
            capture_slide(DIAGONAL, BLOCKS_VICE_GENERAL),
            jump(&[(0, 2), (0, -2), (2, 0), (-2, 0)]),
        ],
        WoodlandDemon => vec![step(SIDEWAYS | BACKWARD_DIAGONALS, 2), slide(FORWARD | B)],
        OldPeng => vec![step(SIDEWAYS, 5), slide(DIAGONAL)],
        FierceDragon => vec![
            capture_slide(DIAGONAL, BLOCKS_OTHER_CAPTURERS),
            step(ORTHOGONAL, 2),
        ],
        FowlCadet => vec![step(except(B), 3)],
        Lion => vec![jump(LION_JUMPS), two_step(step(ALL, 1), step(ALL, 1))],
        FuriousFiend => vec![jump(LION_JUMPS), two_step(step(ALL, 3), step(ALL, 1))],
        GoldStag => vec![step(BACKWARD_DIAGONALS, 2), slide(FORWARD_DIAGONALS)],
        SilverRabbit => vec![step(FORWARD_DIAGONALS, 2), slide(BACKWARD_DIAGONALS)],
        SideBoar => vec![slide(SIDEWAYS), step(FORWARD | BACKWARD, 1)],
        FreeBoar => vec![step(B, 1), slide(FORWARD | SIDEWAYS)],
        OxGeneral => vec![step(FORWARD_DIAGONALS | B, 1), step(F, 3)],
        FreeOx => vec![
            step(BACKWARD_DIAGONALS, 1),
            step(SIDEWAYS, 2),
            slide(FORWARD | B),
        ],
        HorseGeneral => vec![step(FORWARD_DIAGONALS | B, 1), step(F, 3)],
        FreeHorse => vec![
            step(BACKWARD_DIAGONALS, 1),
            step(SIDEWAYS, 2),
            slide(FORWARD | B),
        ],
        PupGeneral => vec![step(BACKWARD_DIAGONALS, 1), step(F, 4)],
        ChickenGeneral => vec![step(BACKWARD_DIAGONALS, 1), step(F, 4)],
        FreeChicken => vec![step(SIDEWAYS | BACKWARD_DIAGONALS, 2), slide(FORWARD | B)],
        PigGeneral => vec![step(B, 2), step(FORWARD_DIAGONALS, 4)],
        FreePig => vec![
            step(BACKWARD_DIAGONALS, 1),
            step(SIDEWAYS, 2),
            slide(FORWARD | B),
        ],
        Knight => vec![jump(&[(1, 2), (-1, 2)])],
        SideSoldier => vec![step(B, 1), step(F, 2), slide(SIDEWAYS)],
        VerticalBear => vec![step(B, 1), step(SIDEWAYS, 2), slide(F)],
        SilverChariot => vec![
            step(BACKWARD_DIAGONALS, 1),
            step(FORWARD_DIAGONALS, 2),
            slide(VERTICAL),
        ],
        GooseWing => vec![step(DIAGONAL, 1), step(SIDEWAYS, 3), slide(VERTICAL)],
        Daiba => vec![step(except(FR), 1)],
        KingOfTeachings => vec![jump_slide_over(ALL, 3)],
        DarkSpirit => vec![step(except(FL), 1)],
        BuddhistSpirit => vec![jump(LION_JUMPS), slide(ALL)],
        GoldBird => vec![
            step(SIDEWAYS | BACKWARD_DIAGONALS, 3),
            slide(VERTICAL),
            jump_slide_over(FORWARD_DIAGONALS, 3),
        ],
        FreeBird => vec![
            slide(ORTHOGONAL),
            step(BACKWARD_DIAGONALS, 3),
            jump_slide_over(FORWARD_DIAGONALS, 3),
        ],
        FierceOx => vec![step(VERTICAL, 1), slide(FORWARD_DIAGONALS)],
        FlyingOx => vec![slide(FORWARD | BACKWARD)],
        FireOx => vec![step(SIDEWAYS, 1), slide(FORWARD | BACKWARD)],
        SheepSoldier => vec![step(B, 1), slide(FORWARD_DIAGONALS)],
        TigerSoldier => vec![step(B, 1), slide(FORWARD_DIAGONALS), step(F, 2)],
        RunningChariot => vec![slide(ORTHOGONAL)],
        CannonChariot => vec![step(SIDEWAYS, 1), slide(FORWARD | B)],
        CopperChariot => vec![step(FORWARD_DIAGONALS, 3), slide(VERTICAL)],
        CopperElephant => vec![slide(VERTICAL), step(DIAGONAL | SIDEWAYS, 1)],
        CloudDragon => vec![step(F | SIDEWAYS, 1), slide(DIAGONAL | B)],
        LittleStandard => vec![
            step(BACKWARD_DIAGONALS, 1),
            step(FORWARD_DIAGONALS, 2),
            slide(ORTHOGONAL),
        ],
        Soldier => vec![slide(ORTHOGONAL)],
        Cavalier => vec![slide(FORWARD_DIAGONALS | ORTHOGONAL)],
        VerticalTiger => vec![step(B, 2), slide(F)],
        MountainHawk => vec![
            step(BACKWARD_DIAGONALS, 2),
            slide(FORWARD_DIAGONALS | ORTHOGONAL),
            jump(&[(0, 2)]),
        ],
        HornedHawk => vec![slide(ALL), jump(&[(0, 2)])],
        FlyingCat => vec![
            step(BACKWARD, 1),
            jump(&[(3, 0), (-3, 0)]),
            jump(&[(0, 3), (3, 3), (-3, 3)]),
        ],
        SideWolf => vec![step(FL | BR, 1), slide(SIDEWAYS)],
        DragonKing => vec![slide(ORTHOGONAL), step(DIAGONAL, 1)],
        CloudEagle => vec![
            step(SIDEWAYS, 1),
            step(FORWARD_DIAGONALS, 3),
            slide(VERTICAL),
        ],
        StrongEagle => vec![slide(ALL)],
        StoneChariot => vec![
            step(FORWARD_DIAGONALS, 1),
            step(SIDEWAYS, 2),
            slide(VERTICAL),
        ],
        WalkingHeron => vec![step(FORWARD_DIAGONALS | SIDEWAYS, 2), slide(VERTICAL)],
        Bishop => vec![slide(DIAGONAL)],
        DragonHorse => vec![slide(DIAGONAL), step(ORTHOGONAL, 1)],
        VerticalHorse => vec![step(FORWARD_DIAGONALS | B, 1), slide(F)],
        VerticalPup => vec![step(BACKWARD, 1), slide(F)],
        LeopardKing => vec![step(ALL, 5)],
        LongbowSoldier => vec![
            step(B, 1),
            step(SIDEWAYS, 2),
            step(FORWARD_DIAGONALS, 5),
            slide(F),
        ],
        LongbowGeneral => vec![step(SIDEWAYS, 5), slide(FORWARD | B)],
        SideMonkey => vec![step(FORWARD_DIAGONALS | B, 1), slide(SIDEWAYS)],
        LeftChariot => vec![step(L, 1), slide(F | FR | BL)],
        LeftIronChariot => vec![step(L, 1), slide(FR | BACKWARD_DIAGONALS)],
        RightChariot => vec![step(R, 1), slide(F | FL | BR)],
        RightIronChariot => vec![step(R, 1), slide(FL | BACKWARD_DIAGONALS)],
        FreeEagle => vec![slide(ALL), free_eagle()],
        CannonSoldier => vec![
            step(B, 1),
            step(SIDEWAYS, 3),
            step(FORWARD_DIAGONALS, 5),
            step(F, 7),
        ],
        CannonGeneral => vec![step(B, 2), step(SIDEWAYS, 3), slide(FORWARD)],
        GreatTurtle => vec![
            step(SIDEWAYS, 3),
            slide(FORWARD | BACKWARD),
            jump(&[(0, 3), (0, -3)]),
        ],
        SpiritTurtle => vec![slide(ALL), jump(&[(0, 3), (3, 0), (0, -3), (-3, 0)])],
        LittleTurtle => vec![
            step(SIDEWAYS, 3),
            slide(FORWARD | BACKWARD),
            jump(&[(0, 2), (0, -2)]),
        ],
        TreasureTurtle => vec![slide(ALL), jump(&[(0, 2), (2, 0), (0, -2), (-2, 0)])],
        Capricorn => vec![slide(DIAGONAL), two_step(slide(DIAGONAL), slide(DIAGONAL))],
        HookMover => vec![
            slide(ORTHOGONAL),
            two_step(slide(ORTHOGONAL), slide(ORTHOGONAL)),
        ],
        Kirin => vec![step(FORWARD | BACKWARD, 1), jump(&[(2, 0), (-2, 0)])],
        Phoenix => vec![
            step(ORTHOGONAL, 1),
            jump(&[(2, 2), (2, -2), (-2, -2), (-2, 2)]),
        ],
        FireGeneral => vec![step(FORWARD_DIAGONALS, 1), step(VERTICAL, 3)],
        WaterGeneral => vec![step(VERTICAL, 1), step(FORWARD_DIAGONALS, 3)],
        BlindDog => vec![step(FORWARD_DIAGONALS | SIDEWAYS | B, 1)],
        FierceStag => vec![step(F | DIAGONAL, 1)],
        MovingBoar => vec![step(except(B), 1)],
        CrowMover => vec![step(F | BACKWARD_DIAGONALS, 1)],
        FlyingHawk => vec![step(F, 1), slide(DIAGONAL)],
        FlyingGoose => vec![step(FORWARD | B, 1)],
        SwallowsWings => vec![step(VERTICAL, 1), slide(SIDEWAYS)],
        PoisonousSerpent => vec![step(FORWARD_DIAGONALS | B, 1), step(F | SIDEWAYS, 2)],
        FlyingDragon => vec![jump(&[(2, 2), (2, -2), (-2, -2), (-2, 2)])],
        FierceEagle => vec![step(F | SIDEWAYS, 1), step(DIAGONAL, 2)],
        FierceLeopard => vec![step(FORWARD | BACKWARD, 1)],
        WaterOx => vec![step(VERTICAL, 2), slide(DIAGONAL | SIDEWAYS)],
        GreatBaku => vec![slide(ALL), jump(&[(3, 0), (-3, 0)])],
        DancingStag => vec![step(FORWARD | B, 1), step(SIDEWAYS, 2)],
        SquareMover => vec![slide(ORTHOGONAL)],
        SideMover => vec![step(VERTICAL, 1), slide(SIDEWAYS)],
        LeftHowlingDog => vec![step(B, 1), slide(F)],
        RightHowlingDog => vec![step(B, 1), slide(F)],
        LeftDog => vec![step(B, 1), slide(F), slide(BR)],
        RightDog => vec![step(B, 1), slide(F), slide(BL)],
        GreatFoal => vec![slide(FORWARD | B), step(SIDEWAYS, 2)],
        WoodChariot => vec![step(FL | BR, 1), slide(VERTICAL)],
        WindSnappingTurtle => vec![step(FORWARD_DIAGONALS, 2), slide(VERTICAL)],
        PengMaster => vec![
            step(SIDEWAYS | BACKWARD_DIAGONALS, 5),
            slide(FORWARD | B),
            jump(&[(3, 3), (-3, 3)]),
        ],
        CenterMaster => vec![
            step(SIDEWAYS | BACKWARD_DIAGONALS, 3),
            slide(FORWARD | B),
            jump(&[(0, 2), (2, 2), (-2, 2), (0, -2)]),
        ],
        FierceWolf => vec![step(FORWARD_DIAGONALS | ORTHOGONAL, 1)],
        BearsEyes => vec![step(ALL, 1)],
        EasternBarbarian => vec![step(FORWARD_DIAGONALS | SIDEWAYS, 1), step(VERTICAL, 2)],
        WesternBarbarian => vec![step(FORWARD_DIAGONALS | SIDEWAYS, 1), step(VERTICAL, 2)],
        LionDog => vec![
            slide(ALL),
            jump(&[
                (0, 3),
                (3, 3),
                (3, 0),
                (3, -3),
                (0, -3),
                (-3, -3),
                (-3, 0),
                (-3, 3),
            ]),
        ],
        SouthernBarbarian => vec![step(FORWARD | B, 1), step(SIDEWAYS, 2)],
        NorthernBarbarian => vec![step(FORWARD | B, 1), step(SIDEWAYS, 2)],
        LionHawk => vec![
            jump(LION_JUMPS),
            two_step(step(ORTHOGONAL, 1), step(ALL, 1)),
            two_step(slide(DIAGONAL), step(ALL, 1)),
        ],
        RecliningDragon => vec![step(ORTHOGONAL, 1)],
        CoiledSerpent => vec![step(F | BACKWARD, 1)],
        CoiledDragon => vec![slide(F | BACKWARD)],
        HuaiChicken => vec![step(FORWARD_DIAGONALS | SIDEWAYS | B, 1)],
        WizardStork => vec![slide(FORWARD_DIAGONALS | SIDEWAYS | B)],
        OldMonkey => vec![step(DIAGONAL | B, 1)],
        MountainWitch => vec![slide(DIAGONAL | B)],
        FlyingChicken => vec![step(FORWARD_DIAGONALS | SIDEWAYS, 1)],
        RaidingHawk => vec![step(FORWARD_DIAGONALS | SIDEWAYS, 1), slide(F)],
        WindHorse => vec![step(FORWARD_DIAGONALS, 1), step(B, 2), slide(F)],
        HeavenlyHorse => vec![slide(F), jump(&[(1, 2), (-1, 2), (1, -2), (-1, -2)])],
        EvilWolf => vec![step(FORWARD | SIDEWAYS, 1)],
        PoisonousWolf => vec![step(ALL, 1)],
        AngryBoar => vec![step(DIAGONAL | SIDEWAYS, 1)],
        FierceBear => vec![step(SIDEWAYS, 1), step(FORWARD_DIAGONALS, 2)],
        GreatBear => vec![step(SIDEWAYS | B, 1), slide(FORWARD)],
        FlyingHorse => vec![step(DIAGONAL, 2)],
        Donkey => vec![step(ORTHOGONAL, 2)],
        SideOx => vec![step(FR | BL, 1), slide(SIDEWAYS)],
        VerticalWolf => vec![step(SIDEWAYS, 1), step(B, 3), slide(F)],
        TileChariot => vec![step(FR | BL, 1), slide(VERTICAL)],
        RunningTile => vec![step(SIDEWAYS, 2), slide(VERTICAL)],
        StrongChariot => vec![slide(ORTHOGONAL), slide(FORWARD_DIAGONALS)],
        OldRat => vec![step(F | BACKWARD_DIAGONALS, 1)],
        JiBird => vec![slide(FORWARD), slide(B)],
        BlindBear => vec![step(DIAGONAL | SIDEWAYS, 1)],
        FlyingStag => vec![step(DIAGONAL | SIDEWAYS, 1), slide(VERTICAL)],
        SideFlyer => vec![step(DIAGONAL, 1), slide(SIDEWAYS)],
        OxChariot => vec![slide(F)],
        PloddingOx => vec![step(DIAGONAL, 1), slide(VERTICAL)],
        BlindTiger => vec![step(except(F), 1)],
        BlindMonkey => vec![step(DIAGONAL | SIDEWAYS, 1)],
        SwallowMover => vec![slide(ORTHOGONAL)],
        CatSword => vec![step(DIAGONAL, 1)],
        ClimbingMonkey => vec![step(FORWARD | B, 1)],
        OwlMover => vec![step(F | BACKWARD_DIAGONALS, 1)],
        Horseman => vec![step(SIDEWAYS, 2), slide(FORWARD | B)],
        Tanuki => vec![step(ORTHOGONAL, 2)],
        EarthChariot => vec![step(SIDEWAYS, 1), slide(VERTICAL)],
        ReedBird => vec![step(SIDEWAYS | BACKWARD_DIAGONALS, 2), slide(VERTICAL)],
        GreatMaster => vec![
            step(SIDEWAYS | BACKWARD_DIAGONALS, 5),
            slide(FORWARD | B),
            jump(&[(0, 3), (3, 3), (-3, 3)]),
        ],
        GreatStandard => vec![
            step(BACKWARD_DIAGONALS, 3),
            slide(FORWARD_DIAGONALS | ORTHOGONAL),
        ],
        IronGeneral => vec![step(FORWARD, 1)],
        RunningOx => vec![step(B, 2), slide(FORWARD | SIDEWAYS)],
        BearSoldier => vec![step(B, 1), step(SIDEWAYS, 2), slide(FORWARD)],
        StrongBear => vec![step(B, 2), slide(except(B))],
        TileGeneral => vec![step(FORWARD_DIAGONALS | B, 1)],
        LeopardSoldier => vec![step(B, 1), step(SIDEWAYS, 2), slide(FORWARD)],
        RunningLeopard => vec![slide(FORWARD | SIDEWAYS)],
        StoneGeneral => vec![step(FORWARD_DIAGONALS, 1)],
        BoarSoldier => vec![step(B, 1), step(SIDEWAYS, 2), slide(FORWARD)],
        RunningBoar => vec![step(SIDEWAYS, 1), slide(VERTICAL)],
        EarthGeneral => vec![step(VERTICAL, 1)],
        OxSoldier => vec![step(B, 1), step(SIDEWAYS, 3), slide(FORWARD)],
        WoodGeneral => vec![step(FORWARD_DIAGONALS, 2)],
        HorseSoldier => vec![step(B, 1), step(SIDEWAYS, 3), slide(FORWARD)],
        MountainGeneral => vec![step(VERTICAL, 1), step(FORWARD_DIAGONALS, 3)],
        MountTai => vec![step(F | SIDEWAYS, 5), slide(DIAGONAL)],
        RiverGeneral => vec![step(FORWARD_DIAGONALS | B, 1), step(F, 3)],
        HuaiRiver => vec![step(VERTICAL, 1), slide(DIAGONAL | SIDEWAYS)],
        WindGeneral => vec![step(FORWARD_DIAGONALS | B, 1), step(F, 3)],
        FierceWind => vec![step(SIDEWAYS, 1), slide(FORWARD | BACKWARD)],
        VerticalSoldier => vec![step(B, 1), step(SIDEWAYS, 2), slide(F)],
        ChariotSoldier => vec![step(SIDEWAYS, 2), slide(FORWARD | BACKWARD)],
        SideGeneral => vec![step(VERTICAL, 2), slide(DIAGONAL | SIDEWAYS)],
        Shitennou => vec![jump_slide(ALL)],
        GreatElephant => vec![
            step(FORWARD_DIAGONALS, 3),
            jump_slide_over(ORTHOGONAL | BACKWARD_DIAGONALS, 3),
        ],
        RoaringDog => vec![
            step(BACKWARD_DIAGONALS, 3),
            slide(FORWARD_DIAGONALS | ORTHOGONAL),
            jump(&[(0, 3), (3, 3), (3, 0), (0, -3), (-3, 0), (-3, 3)]),
        ],
        CrossbowSoldier => vec![
            step(B, 1),
            step(FORWARD_DIAGONALS | SIDEWAYS, 3),
            step(F, 5),
        ],
        CrossbowGeneral => vec![
            step(B, 2),
            step(SIDEWAYS, 3),
            step(FORWARD_DIAGONALS, 5),
            slide(F),
        ],
        FierceTiger => vec![slide(F)],
        GreatTiger => vec![step(F, 1), slide(SIDEWAYS | B)],
        VerticalLeopard => vec![step(FORWARD_DIAGONALS | SIDEWAYS | B, 1), slide(F)],
        GreatLeopard => vec![
            step(B, 1),
            step(SIDEWAYS, 2),
            step(FORWARD_DIAGONALS, 3),
            slide(F),
        ],
        SpearSoldier => vec![step(SIDEWAYS | B, 1), slide(F)],
        SpearGeneral => vec![step(B, 2), step(SIDEWAYS, 3), slide(F)],
        GreatEagle => vec![
            jump_slide(FORWARD_DIAGONALS),
            slide(ORTHOGONAL | BACKWARD_DIAGONALS),
        ],
        GreatHawk => vec![jump_slide(F), slide(except(F))],
        SwordSoldier => vec![step(FORWARD_DIAGONALS | B, 1)],
        SwordGeneral => vec![step(B, 1), step(FORWARD_DIAGONALS, 3)],
    }
}
