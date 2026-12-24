//! Checkpoint names and the search behavior selected by each tournament arm.
//! Keep mutable search state and the implementations in `experiments`.
use serde::{Deserialize, Serialize};

// A choice that deserializes must also be advertised to the tournament
// scheduler. Generate both lists from the same ordered declarations.
macro_rules! checkpoint_options {
    ($(#[$doc:meta])* pub enum $name:ident {
        $($(#[$attr:meta])* $variant:ident),+ $(,)?
    }) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name {
            $($(#[$attr])* $variant),+
        }

        impl $name {
            /// Values accepted by the engine, in admission probe order.
            pub const ALL: [Self; [$(stringify!($variant)),+].len()] = [$(Self::$variant),+];
        }
    };
}

checkpoint_options! {
    /// October 2026 W512-v3 search tournament. Remove losing arms after adjudication.
    /// Named policies keep first-wave controls and second-wave combinations explicit.
    pub enum SearchExperiment {
        #[default]
        Baseline,
        History,
        TacticalLmr,
        /// November 2026 v6 transfer: tactical LMR with the now-default q corrections.
        TacticalLmrQFix,
        GuardedNull,
        Sacrifice,
        ThreatQ,
        ScoutQ,
        HistoryTacticalLmr,
        SacrificeThreatQ,
        /// Recursive-q check evasions and context-complete q cache (legacy tourney comparison).
        QFix,
        /// Second-wave HLF foundation; F is implicit on current main.
        HistoryTacticalLmrQFix,
        HistoryTacticalLmrQFixNull,
        HistoryTacticalLmrQFixContinuation,
        HistoryTacticalLmrQFixHistoryReduction,
        HistoryTacticalLmrQFixRecapture,
        HistoryTacticalLmrQFixSacrifice,
        HistoryTacticalLmrQFixNullVerify,
        QFixNull,
    }
}

checkpoint_options! {
    /// October 2026 third-wave search experiments on unchanged HLF/HLFS networks.
    /// Remove losing trials after tournament adjudication; None preserves old agents.
    pub enum SearchTrial {
        #[default]
        None,
        ContextRetry,
        QRefill,
        QHistory,
        InternalPvs,
        PromotePv,
        SearchedLmr,
        ShallowFutility,
        PartialRoot,
        MajorThreatLmr,
        QRefillHistory,
        PvsPromote,
        GrowthAware,
        PostCaptureSafety,
    }
}

impl SearchExperiment {
    pub(super) fn history(self) -> bool {
        matches!(self, Self::History | Self::HistoryTacticalLmr) || self.second_wave_hl()
    }
    pub(super) fn tactical_lmr(self) -> bool {
        matches!(
            self,
            Self::TacticalLmr | Self::TacticalLmrQFix | Self::HistoryTacticalLmr
        ) || self.second_wave_hl()
    }
    pub(super) fn guarded_null(self) -> bool {
        matches!(
            self,
            Self::GuardedNull
                | Self::QFixNull
                | Self::HistoryTacticalLmrQFixNull
                | Self::HistoryTacticalLmrQFixNullVerify
        )
    }
    pub(super) fn sacrifice(self) -> bool {
        matches!(
            self,
            Self::Sacrifice | Self::SacrificeThreatQ | Self::HistoryTacticalLmrQFixSacrifice
        )
    }
    pub(super) fn threat_q(self) -> bool {
        matches!(self, Self::ThreatQ | Self::SacrificeThreatQ)
    }
    fn second_wave_hl(self) -> bool {
        matches!(
            self,
            Self::HistoryTacticalLmrQFix
                | Self::HistoryTacticalLmrQFixNull
                | Self::HistoryTacticalLmrQFixContinuation
                | Self::HistoryTacticalLmrQFixHistoryReduction
                | Self::HistoryTacticalLmrQFixRecapture
                | Self::HistoryTacticalLmrQFixSacrifice
                | Self::HistoryTacticalLmrQFixNullVerify
        )
    }
    pub(super) fn continuation(self) -> bool {
        self == Self::HistoryTacticalLmrQFixContinuation
    }
    pub(super) fn history_reduction(self) -> bool {
        self == Self::HistoryTacticalLmrQFixHistoryReduction
    }
    pub(super) fn recapture_extension(self) -> bool {
        self == Self::HistoryTacticalLmrQFixRecapture
    }
    pub(super) fn verify_null(self) -> bool {
        self == Self::HistoryTacticalLmrQFixNullVerify
    }
}

impl SearchTrial {
    pub(super) fn active(self) -> bool {
        self != Self::None
    }
    pub(super) fn q_refill(self) -> bool {
        matches!(self, Self::QRefill | Self::QRefillHistory)
    }
    pub(super) fn q_history(self) -> bool {
        matches!(self, Self::QHistory | Self::QRefillHistory)
    }
    pub(super) fn internal_pvs(self) -> bool {
        matches!(self, Self::InternalPvs | Self::PvsPromote)
    }
    pub(super) fn promote_pv(self) -> bool {
        matches!(self, Self::PromotePv | Self::PvsPromote)
    }
}
