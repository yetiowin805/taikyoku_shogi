//! Finalist two-mover mobility cells (A1, C1/C2, K100/K200) plus a q-blowup twin
//! of each, SEED, and history baselines.
//!
//! Q twins share weights with the current-search cell and set
//! `sibling_mode=2` (same-wipe LMR R=2) + `q_loud_promo_simple_only`.

use crate::eval::SearchDefaults;
use crate::training::grid_output::SeedGrid;
use crate::training::history::DEFAULT_MANIFEST;
use crate::training::tournament::TourneyManifest;
use crate::training::two_mob_grid::{apply_two_mob_cell, cell_id};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const DEFAULT_OUT_DIR: &str = "models/two-mob-q-grid";
pub const DEFAULT_SEED_MODEL: &str = "models/ab-seed.json";

/// (curve, k, apply) finalists from the 18-cell two-mob Swiss.
pub const FINALISTS: [(u8, f32, u8); 4] =
    [(1, 100.0, 1), (1, 200.0, 1), (2, 100.0, 1), (2, 200.0, 1)];

/// Same-wipe LMR R=2 (see `SearchConfig::sibling_mode`).
pub const Q_BLOWUP_SIBLING_MODE: u8 = 2;

#[derive(Debug, Clone)]
pub struct TwoMobQGridConfig {
    pub seed_model: PathBuf,
    pub out_dir: PathBuf,
    pub history_manifest: PathBuf,
}

impl Default for TwoMobQGridConfig {
    fn default() -> Self {
        Self {
            seed_model: PathBuf::from(DEFAULT_SEED_MODEL),
            out_dir: PathBuf::from(DEFAULT_OUT_DIR),
            history_manifest: PathBuf::from(DEFAULT_MANIFEST),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GridCell {
    pub id: String,
    pub model: String,
    pub two_mover_mob_k: f32,
    pub two_mover_mob_curve: u8,
    pub two_mover_mob_apply: u8,
    pub q_blowup: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GridFile {
    pub seed_model: String,
    pub cells: Vec<GridCell>,
}

pub fn q_cell_id(curve: u8, k: f32, apply: u8) -> String {
    format!("{}Q", cell_id(curve, k, apply))
}

pub fn q_blowup_search_defaults(base: &SearchDefaults) -> SearchDefaults {
    let mut s = base.clone();
    s.sibling_mode = Q_BLOWUP_SIBLING_MODE;
    s.q_loud_promo_simple_only = true;
    s
}

pub fn run_two_mob_q_grid(cfg: &TwoMobQGridConfig) -> Result<(TourneyManifest, GridFile), String> {
    let mut output = SeedGrid::open(&cfg.seed_model, &cfg.out_dir)?;
    let mut cells = Vec::with_capacity(9);

    cells.push(GridCell {
        id: "SEED".into(),
        model: output.copy_seed("SEED")?,
        two_mover_mob_k: 0.0,
        two_mover_mob_curve: 0,
        two_mover_mob_apply: 0,
        q_blowup: false,
    });
    for &(curve, k, apply) in &FINALISTS {
        let weights = apply_two_mob_cell(&output.seed.weights, curve, k, apply);
        let twin = q_blowup_search_defaults(&output.seed.search_defaults);
        for (id, weights, search) in [
            (cell_id(curve, k, apply), weights.clone(), None),
            (q_cell_id(curve, k, apply), weights, Some(twin)),
        ] {
            cells.push(GridCell {
                q_blowup: search.is_some(),
                model: output.variant(&id, weights, search)?,
                id,
                two_mover_mob_k: k,
                two_mover_mob_curve: curve,
                two_mover_mob_apply: apply,
            });
        }
    }

    let grid = GridFile {
        seed_model: cfg.seed_model.display().to_string(),
        cells,
    };
    output.finish(grid, Some(&cfg.history_manifest))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::{EvalCheckpoint, EvalWeights};

    #[test]
    fn finalist_ids_and_q_twins() {
        let ids: Vec<String> = FINALISTS
            .iter()
            .flat_map(|&(c, k, a)| [cell_id(c, k, a), q_cell_id(c, k, a)])
            .collect();
        assert_eq!(
            ids,
            vec![
                "C1K100A1",
                "C1K100A1Q",
                "C1K200A1",
                "C1K200A1Q",
                "C2K100A1",
                "C2K100A1Q",
                "C2K200A1",
                "C2K200A1Q",
            ]
        );
    }

    #[test]
    fn q_defaults_set_lmr2_and_loud_st() {
        let s = q_blowup_search_defaults(&SearchDefaults::default());
        assert_eq!(s.sibling_mode, 2);
        assert!(s.q_loud_promo_simple_only);
        assert_eq!(s.quiescence_depth, 2);
    }

    #[test]
    fn apply_matches_two_mob_cell() {
        let seed = EvalWeights::seed();
        let w = apply_two_mob_cell(&seed, 1, 200.0, 1);
        assert!((w.two_mover_mob_k - 200.0).abs() < 1e-6);
        assert_eq!(w.two_mover_mob_curve, 1);
        assert_eq!(w.two_mover_mob_apply, 1);
    }

    #[test]
    fn grid_pairs_finalists_and_keeps_history() {
        let fixture = crate::test_support::TempDir::new();
        let tmp = fixture.path();
        let cfg = TwoMobQGridConfig {
            seed_model: fixture.seed(),
            out_dir: tmp.clone(),
            history_manifest: PathBuf::from(DEFAULT_MANIFEST),
        };
        let (man, grid) = run_two_mob_q_grid(&cfg).expect("grid");
        assert_eq!(grid.cells.len(), 9);
        assert!(man.entrants.iter().any(|e| e.id == "SEED"));
        assert!(man.entrants.iter().any(|e| e.id == "C1K100A1"));
        assert!(man.entrants.iter().any(|e| e.id == "C1K100A1Q"));
        assert!(man.entrants.iter().any(|e| e.id == "C2K200A1Q"));
        assert!(!man.entrants.iter().any(|e| e.id == "C0K100A1"));
        assert!(!man.entrants.iter().any(|e| e.id == "C1K40A1"));
        assert!(man.entrants.iter().any(|e| e.id == "BASE_P120H75B60"));
        let logic = man
            .entrants
            .iter()
            .find(|e| e.id == "LOGIC_H105")
            .expect("LOGIC_H105");
        assert!(logic.engine.as_ref().unwrap().contains("LOGIC_H105"));
        crate::test_support::assert_grid_roster(
            &man.entrants,
            grid.cells.iter().map(|cell| cell.id.as_str()),
            &cfg.history_manifest,
            &[],
        );

        let q = EvalCheckpoint::load_path(tmp.join("C2K100A1Q.json")).unwrap();
        assert_eq!(q.search_defaults.sibling_mode, 2);
        assert!(q.search_defaults.q_loud_promo_simple_only);
        let plain = EvalCheckpoint::load_path(tmp.join("C2K100A1.json")).unwrap();
        assert_eq!(plain.search_defaults.sibling_mode, 0);
        assert!(!plain.search_defaults.q_loud_promo_simple_only);
        assert_eq!(
            q.weights.two_mover_mob_curve,
            plain.weights.two_mover_mob_curve
        );
        assert!((q.weights.two_mover_mob_k - plain.weights.two_mover_mob_k).abs() < 1e-6);
    }
}
