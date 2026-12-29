use crate::board::Board;
use crate::movement::{MovementConfig, MovementGenerator};
use crate::position::Position;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Color {
    Black, // Sente (first player)
    White, // Gote (second player)
}

impl Color {
    pub fn opposite(&self) -> Color {
        match self {
            Color::Black => Color::White,
            Color::White => Color::Black,
        }
    }
}

/// Builds [`PieceType`] and its data from one line per piece.
macro_rules! piece_types {
    (@promotion) => { None };
    (@promotion $to:ident) => { Some(PieceType::$to) };
    ($($name:ident $($symbol:literal)? $(=> $to:ident)?,)*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
        pub enum PieceType {
            $($name,)*
        }

        impl PieceType {
            /// Every piece type. `PieceType::ALL[i] as usize == i`.
            pub const ALL: &'static [PieceType] = &[$(PieceType::$name,)*];

            /// Number of piece types, for tables indexed by `piece as usize`.
            pub const COUNT: usize = Self::ALL.len();

            /// The piece this one promotes to, if it promotes.
            pub fn promotes_to(&self) -> Option<PieceType> {
                match self {
                    $(PieceType::$name => piece_types!(@promotion $($to)?),)*
                }
            }

            /// The symbol of the unpromoted piece, or "" for a piece that only
            /// exists by promotion. Those show the original's symbol and a "+".
            pub fn display_symbol(&self) -> &'static str {
                match self {
                    $(PieceType::$name => concat!($($symbol)?),)*
                }
            }
        }
    };
}

// Name, symbol and promotion. How each piece moves is in `movement/pieces.rs`.
// Saved files and networks depend on this order: add new pieces at the end.
piece_types! {
    King "K",
    Pawn "P" => GoldGeneral,
    GoldGeneral "G" => Rook,
    Dog "D" => MixedGeneral,
    MixedGeneral "MG",
    GoBetween "GB" => DrunkenElephant,
    DrunkenElephant "DE" => CrownPrince,
    CrownPrince "CP" => King,
    NeighboringKing "NK" => FrontStandard,
    FrontStandard "SD" => GreatStandard,
    Rook "R" => DragonKing,
    LeftGeneral "LG" => LeftArmy,
    RightGeneral "RG" => RightArmy,
    LeftArmy "LA",
    RightArmy,
    RearStandard "RS" => CenterStandard,
    CenterStandard "CN" => FrontStandard,
    FreeKing "Q" => GreatGeneral,
    GreatGeneral "GG",
    FreeBaku "FB" => FreeKing,
    FreeDemon "FR" => FreeKing,
    RunningHorse "HR" => FreeDemon,
    Tengu "LO",
    WoodenDove "WO",
    CeramicDove "CD",
    EarthDragon "ED" => RainDragon,
    RainDragon "RA" => GreatDragon,
    LeftMountainEagle "ML" => FlyingEagle,
    RightMountainEagle "MR" => FlyingEagle,
    FlyingEagle "EL" => GreatEagle,
    FireDemon "DM" => FreeFire,
    FreeFire "FF",
    Whale "W" => GreatWhale,
    GreatWhale "GW",
    RunningRabbit "RR" => TreacherousFox,
    TreacherousFox "TF" => MountainCrane,
    MountainCrane "MC",
    TurtleSnake "TS" => DivineTurtle,
    DivineTurtle "DT",
    WhiteTiger "WT" => DivineTiger,
    DivineTiger,
    Lance "L" => WhiteFoal,
    WhiteFoal "WH" => GreatFoal,
    BeastCadet "BC" => BeastOfficer,
    BeastOfficer "BO" => BeastBird,
    BeastBird "BB",
    FlyingSwallow "FS" => Rook,
    GreatDragon "GD" => PrimordialDragon,
    PrimordialDragon "PD",
    MountainStag "MS" => GreatStag,
    GreatStag "GS" => FreeStag,
    SilverGeneral "S" => VerticalMover,
    VerticalMover "VM" => FlyingOx,
    Rikishi "WR" => Shiten,
    Kongou "GU" => Shiten,
    Rasetsu "BD" => Shiten,
    Yasha "YA" => Shiten,
    Shiten "ST",
    RunningBear "BA" => FreeBear,
    FreeBear "FB",
    RunningTiger "RT" => FreeTiger,
    FreeTiger "FT",
    GreatDove "GR" => WoodenDove,
    SideSerpent "SS" => GreatShark,
    GreatShark "GS",
    RunningSerpent "RU" => FreeSerpent,
    FreeSerpent "FS",
    RunningPup "RP" => FreeLeopard,
    FreeLeopard,
    ForestDemon "FO" => ThunderRunner,
    ThunderRunner "TR",
    FowlOfficer "CO" => Fowl,
    Fowl "FW",
    Turtledove "TD" => GreatDove,
    WhiteElephant "WE" => ElephantKing,
    FragrantElephant "FG" => ElephantKing,
    ElephantKing "EK",
    ReverseChariot "RV" => Whale,
    LeftDragon "LE" => VermillionSparrow,
    VermillionSparrow "VS" => DivineSparrow,
    DivineSparrow "DS",
    RightDragon "RI" => BlueDragon,
    BlueDragon "BL" => DivineDragon,
    DivineDragon "DD",
    LeftTiger "LT" => TurtleSnake,
    RightTiger "TT" => WhiteTiger,
    FlyingGeneral "RO" => FlyingCrocodile,
    FlyingCrocodile "FC",
    BishopGeneral "BG" => RainDemon,
    RainDemon "RD",
    KirinMaster "KM",
    PhoenixMaster "PM",
    CopperGeneral "C" => HorizontalMover,
    HorizontalMover,
    FireDragon "FI" => KirinMaster,
    WaterDragon "WA" => PhoenixMaster,
    Peacock "PC" => Tengu,
    OldKite "OK" => Tengu,
    RushingBird "RB" => FreeDemon,
    FreePup "FP" => FreeDog,
    FreeDog,
    WindDragon "WD" => FreeDragon,
    FreeDragon,
    RunningWolf "RW" => FreeWolf,
    FreeWolf,
    RunningStag "RN" => FreeStag,
    FreeStag,
    SideDragon "SI" => RunningDragon,
    RunningDragon,
    GoldenChariot "GC" => PlayfulParrot,
    PlayfulParrot "PP",
    ViceGeneral "VG" => GreatGeneral,
    WoodlandDemon "WL" => OldPeng,
    OldPeng "OP",
    FierceDragon "VD" => GreatDragon,
    FowlCadet "CT" => FowlOfficer,
    Lion "LN" => FuriousFiend,
    FuriousFiend "FF",
    GoldStag "GL" => WhiteFoal,
    SilverRabbit "SR" => Whale,
    SideBoar "SA" => FreeBoar,
    FreeBoar "FB",
    OxGeneral "O" => FreeOx,
    FreeOx "FO",
    HorseGeneral "H" => FreeHorse,
    FreeHorse "FH",
    PupGeneral "PG" => FreePup,
    ChickenGeneral "CG" => FreeChicken,
    FreeChicken "FC",
    PigGeneral "PI" => FreePig,
    FreePig "FPI",
    Knight "N" => SideSoldier,
    SideSoldier "SL" => SideGeneral,
    VerticalBear "VE" => FreeBear,
    SilverChariot "SV" => GooseWing,
    GooseWing "GW",
    Daiba "DV" => KingOfTeachings,
    KingOfTeachings "KT",
    DarkSpirit "DS" => BuddhistSpirit,
    BuddhistSpirit "BS",
    GoldBird "GO" => FreeBird,
    FreeBird "FB",
    FierceOx "VO" => FlyingOx,
    FlyingOx "OX" => FireOx,
    FireOx,
    SheepSoldier "HE" => TigerSoldier,
    TigerSoldier "TS",
    RunningChariot "RH" => CannonChariot,
    CannonChariot "CC",
    CopperChariot "CR" => CopperElephant,
    CopperElephant "CE",
    CloudDragon "CL" => GreatDragon,
    LittleStandard "LS" => RearStandard,
    Soldier "SO" => Cavalier,
    Cavalier "CA",
    VerticalTiger "VT" => FreeTiger,
    MountainHawk "MH" => HornedHawk,
    HornedHawk "HF" => GreatHawk,
    FlyingCat "FC" => Rook,
    SideWolf "WF" => FreeWolf,
    DragonKing "DK" => FlyingEagle,
    CloudEagle "CE" => StrongEagle,
    StrongEagle "SE",
    StoneChariot "CI" => WalkingHeron,
    WalkingHeron "WH",
    Bishop "B" => DragonHorse,
    DragonHorse "DH" => HornedHawk,
    VerticalHorse "VH" => DragonHorse,
    VerticalPup "VP" => LeopardKing,
    LeopardKing "LK",
    LongbowSoldier "LB" => LongbowGeneral,
    LongbowGeneral "LG",
    SideMonkey "MK" => SideSoldier,
    LeftChariot "LC" => LeftIronChariot,
    LeftIronChariot,
    RightChariot "RC" => RightIronChariot,
    RightIronChariot,
    FreeEagle "FE",
    CannonSoldier "BN" => CannonGeneral,
    CannonGeneral "CG",
    GreatTurtle "GT" => SpiritTurtle,
    SpiritTurtle "SP",
    LittleTurtle "LL" => TreasureTurtle,
    TreasureTurtle "TT",
    Capricorn "CA" => HookMover,
    HookMover "HM",
    Kirin "KR" => GoldBird,
    Phoenix "PH" => GoldBird,
    FireGeneral "F" => GreatGeneral,
    WaterGeneral "WG" => ViceGeneral,
    BlindDog "BI" => FierceStag,
    FierceStag "VS" => MovingBoar,
    MovingBoar "MB",
    CrowMover "CM" => FlyingHawk,
    FlyingHawk,
    FlyingGoose "FY" => SwallowsWings,
    SwallowsWings "SW" => SwallowMover,
    PoisonousSerpent "PS" => HookMover,
    FlyingDragon "FD" => DragonKing,
    FierceEagle "EG" => FlyingEagle,
    FierceLeopard "FL" => Bishop,
    WaterOx "WB" => GreatBaku,
    GreatBaku "GB",
    DancingStag "PR" => SquareMover,
    SquareMover "SQ" => StrongChariot,
    SideMover "SM" => FreeBoar,
    LeftHowlingDog "DL" => LeftDog,
    RightHowlingDog "DR" => RightDog,
    LeftDog "LD",
    RightDog "RD",
    GreatFoal "GF",
    WoodChariot "WC" => WindSnappingTurtle,
    WindSnappingTurtle "WT",
    PengMaster "PE",
    CenterMaster "MT",
    FierceWolf "NT" => BearsEyes,
    BearsEyes "BE",
    EasternBarbarian "ES" => Lion,
    WesternBarbarian "WS" => LionDog,
    LionDog "LD" => GreatElephant,
    SouthernBarbarian "SU" => GoldBird,
    NorthernBarbarian "NB" => WoodenDove,
    LionHawk "LI",
    RecliningDragon "RD" => GreatDragon,
    CoiledSerpent "SN" => CoiledDragon,
    CoiledDragon "CD",
    HuaiChicken "CC" => WizardStork,
    WizardStork "WS",
    OldMonkey "OM" => MountainWitch,
    MountainWitch "MW",
    FlyingChicken "CK" => RaidingHawk,
    RaidingHawk "RH",
    WindHorse "WI" => HeavenlyHorse,
    HeavenlyHorse "HH",
    EvilWolf "EW" => PoisonousWolf,
    PoisonousWolf "PW",
    AngryBoar "AB" => FreeBoar,
    FierceBear "VB" => GreatBear,
    GreatBear "GB",
    FlyingHorse "FH" => FreeKing,
    Donkey "DO" => CeramicDove,
    SideOx "SX" => FlyingOx,
    VerticalWolf "VW" => RunningWolf,
    TileChariot "TC" => RunningTile,
    RunningTile "RT",
    StrongChariot "SC",
    OldRat "OR" => JiBird,
    JiBird "JB",
    BlindBear "BB" => FlyingStag,
    FlyingStag "FS",
    SideFlyer "SF" => SideDragon,
    OxChariot "OC" => PloddingOx,
    PloddingOx "PO",
    BlindTiger "BT" => FlyingStag,
    BlindMonkey "BM" => FlyingStag,
    SwallowMover "SM",
    CatSword "CS" => DragonHorse,
    ClimbingMonkey "CM" => FierceStag,
    OwlMover "OW" => CloudEagle,
    Horseman "HO" => Cavalier,
    Tanuki "EB" => CeramicDove,
    EarthChariot "EC" => ReedBird,
    ReedBird "RB",
    GreatMaster "GM",
    GreatStandard "GE",
    IronGeneral "I" => RunningOx,
    RunningOx "RO",
    BearSoldier "BE" => StrongBear,
    StrongBear "SB",
    TileGeneral "T" => RunningOx,
    LeopardSoldier "LP" => RunningLeopard,
    RunningLeopard "RL",
    StoneGeneral "SG" => RunningOx,
    BoarSoldier "BS" => RunningBoar,
    RunningBoar "RB",
    EarthGeneral "EA" => RunningOx,
    OxSoldier "OS" => RunningOx,
    WoodGeneral "GN" => WhiteElephant,
    HorseSoldier "HS" => RunningHorse,
    MountainGeneral "M" => MountTai,
    MountTai "MT",
    RiverGeneral "RE" => HuaiRiver,
    HuaiRiver "HR",
    WindGeneral "WN" => FierceWind,
    FierceWind "FW",
    VerticalSoldier "VR" => ChariotSoldier,
    ChariotSoldier "CH" => Shitennou,
    SideGeneral "SG",
    Shitennou "SH",
    GreatElephant "GE",
    RoaringDog "DG" => LionDog,
    CrossbowSoldier "SC" => CrossbowGeneral,
    CrossbowGeneral "CG",
    FierceTiger "TG" => GreatTiger,
    GreatTiger "GT",
    VerticalLeopard "VL" => GreatLeopard,
    GreatLeopard "GL",
    SpearSoldier "SP" => SpearGeneral,
    SpearGeneral "SG",
    GreatEagle "GE",
    GreatHawk "GH",
    SwordSoldier "SE" => SwordGeneral,
    SwordGeneral "SW",
}

impl PieceType {
    /// Check if this piece type is a royal piece (game ends when all are captured)
    pub fn is_royal(&self) -> bool {
        matches!(self, PieceType::King | PieceType::CrownPrince)
    }

    /// Get movement configuration for this piece type
    /// Note: For pieces that have different movement when promoted (like RainDragon or CloudEagle),
    /// use Piece::movement_config() instead which takes promotion status into account
    pub fn movement_config(&self) -> &'static MovementConfig {
        MovementConfig::for_piece_type(*self)
    }

    /// Parse a piece type from its serde/Debug name (e.g. "King", "FreeEagle", "Pawn").
    pub fn from_name(name: &str) -> Option<PieceType> {
        serde_json::from_str(&format!("\"{}\"", name)).ok()
    }

    /// Check if this piece type must promote when moving to the target rank
    /// This is piece-specific: some pieces (like pawns and dogs) must promote on the final rank
    pub fn must_promote_on_rank(&self, target_rank: u8, color: Color) -> bool {
        match self {
            PieceType::Pawn
            | PieceType::Dog
            | PieceType::Lance
            | PieceType::IronGeneral
            | PieceType::StoneGeneral
            | PieceType::FierceTiger => {
                // Pawns, dogs, iron general, and stone general must promote on the final rank
                match color {
                    Color::Black => target_rank == 35, // Final rank for Black
                    Color::White => target_rank == 0,  // Final rank for White
                }
            }
            PieceType::Knight => {
                // Knight must promote on the last 2 ranks (cannot move backwards from there)
                // Black advances toward high ranks; White toward low ranks.
                match color {
                    Color::Black => target_rank >= 34, // Last 2 ranks for Black (34, 35)
                    Color::White => target_rank <= 1,  // Last 2 ranks for White (0, 1)
                }
            }
            _ => false, // Other pieces don't have mandatory promotion
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Piece {
    pub piece_type: PieceType,
    pub color: Color,
    pub position: Position,
    pub is_promoted: bool, // Whether this piece has been promoted
    #[serde(default)]
    pub base_piece_type: Option<PieceType>, // The piece type before promotion (None if never promoted)
}

impl Piece {
    pub fn new(piece_type: PieceType, color: Color, position: Position) -> Piece {
        Piece {
            piece_type,
            color,
            position,
            is_promoted: false,
            base_piece_type: None, // Starting pieces have no base type
        }
    }

    /// Promote this piece to its promoted form
    pub fn promote(&mut self) {
        if let Some(promoted_type) = self.piece_type.promotes_to() {
            // Store the current piece type as the base type before promoting
            if self.base_piece_type.is_none() {
                self.base_piece_type = Some(self.piece_type);
            }
            self.piece_type = promoted_type;
            self.is_promoted = true;
        }
    }

    /// Get the base piece type for display/notation purposes
    /// Returns what the piece was before promotion, or the current type if not promoted
    pub fn base_type(&self) -> PieceType {
        if let Some(base_type) = self.base_piece_type {
            // Use the stored base type if available
            base_type
        } else {
            // Not promoted or no stored base type, return current type
            self.piece_type
        }
    }

    /// Get the display symbol for this piece (base type symbol)
    /// For promoted pieces, shows the base type symbol
    /// For unpromoted pieces, shows the current type symbol
    pub fn base_symbol(&self) -> &'static str {
        self.base_type().display_symbol()
    }

    /// Check if this piece can move to the target position (basic bounds check only)
    /// This doesn't check for blocking pieces or game rules
    /// Uses the movement system to determine if the target is reachable
    pub fn can_reach(&self, target: Position, board: &Board) -> bool {
        self.can_reach_boardlike(target, board)
    }

    /// Check if this piece can reach the target position using BoardLike trait
    /// This version works with both Board and VirtualBoard
    pub fn can_reach_boardlike<B: crate::move_simulation::BoardLike>(
        &self,
        target: Position,
        board: &B,
    ) -> bool {
        let config = MovementConfig::for_piece(self);
        MovementGenerator::can_reach_target(self, board, &config.capabilities, target)
    }

    /// Get all potential target squares for this piece (without checking for blocking or other pieces)
    /// Uses the movement system to generate targets
    pub fn get_potential_targets(&self, board: &Board) -> Vec<Position> {
        let config = MovementConfig::for_piece(self);
        MovementGenerator::generate_targets(self, board, &config.capabilities)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_king_movement() {
        let board = Board::new();
        let king = Piece::new(
            PieceType::King,
            Color::Black,
            Position::new(10, 10).unwrap(),
        );

        // Should be able to move to adjacent squares
        assert!(king.can_reach(Position::new(10, 11).unwrap(), &board));
        assert!(king.can_reach(Position::new(11, 10).unwrap(), &board));
        assert!(king.can_reach(Position::new(9, 9).unwrap(), &board));

        // Should not be able to move to same square
        assert!(!king.can_reach(Position::new(10, 10).unwrap(), &board));

        // Should be able to move up to 2 squares
        assert!(king.can_reach(Position::new(12, 10).unwrap(), &board)); // 2 squares right
        assert!(king.can_reach(Position::new(10, 12).unwrap(), &board)); // 2 squares up
        assert!(king.can_reach(Position::new(12, 12).unwrap(), &board)); // 2 squares diagonally

        // Should not be able to move more than 2 squares
        assert!(!king.can_reach(Position::new(13, 10).unwrap(), &board));
    }

    #[test]
    fn test_pawn_movement_black() {
        let board = Board::new();
        let pawn = Piece::new(
            PieceType::Pawn,
            Color::Black,
            Position::new(10, 10).unwrap(),
        );

        // Forward move only
        assert!(pawn.can_reach(Position::new(10, 11).unwrap(), &board));

        // Cannot move diagonally
        assert!(!pawn.can_reach(Position::new(9, 11).unwrap(), &board));
        assert!(!pawn.can_reach(Position::new(11, 11).unwrap(), &board));

        // Cannot move backward
        assert!(!pawn.can_reach(Position::new(10, 9).unwrap(), &board));

        // Cannot move sideways
        assert!(!pawn.can_reach(Position::new(11, 10).unwrap(), &board));
    }

    #[test]
    fn test_pawn_movement_white() {
        let board = Board::new();
        let pawn = Piece::new(
            PieceType::Pawn,
            Color::White,
            Position::new(10, 10).unwrap(),
        );

        // Forward move only (decreasing rank for white)
        assert!(pawn.can_reach(Position::new(10, 9).unwrap(), &board));

        // Cannot move diagonally
        assert!(!pawn.can_reach(Position::new(9, 9).unwrap(), &board));
        assert!(!pawn.can_reach(Position::new(11, 9).unwrap(), &board));

        // Cannot move backward
        assert!(!pawn.can_reach(Position::new(10, 11).unwrap(), &board));

        // Cannot move sideways
        assert!(!pawn.can_reach(Position::new(11, 10).unwrap(), &board));
    }

    #[test]
    fn test_knight_must_promote_on_last_two_ranks() {
        // Black advances toward high ranks — mandatory on 34 and 35, not home ranks.
        assert!(PieceType::Knight.must_promote_on_rank(34, Color::Black));
        assert!(PieceType::Knight.must_promote_on_rank(35, Color::Black));
        assert!(!PieceType::Knight.must_promote_on_rank(0, Color::Black));
        assert!(!PieceType::Knight.must_promote_on_rank(1, Color::Black));
        assert!(!PieceType::Knight.must_promote_on_rank(33, Color::Black));

        // White advances toward low ranks — mandatory on 0 and 1, not home ranks.
        assert!(PieceType::Knight.must_promote_on_rank(0, Color::White));
        assert!(PieceType::Knight.must_promote_on_rank(1, Color::White));
        assert!(!PieceType::Knight.must_promote_on_rank(34, Color::White));
        assert!(!PieceType::Knight.must_promote_on_rank(35, Color::White));
        assert!(!PieceType::Knight.must_promote_on_rank(2, Color::White));
    }
}
