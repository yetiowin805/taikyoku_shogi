//! Common publication order and JSON formatting for tournament grids.
use super::{
    durable,
    history::append_history_entrants,
    tournament::{TourneyEntrant, TourneyManifest},
};
use crate::eval::{EvalCheckpoint, EvalWeights, SearchDefaults};
use serde::Serialize;
use std::fs;
use std::path::Path;

/// Shared output for grids that change weights on a single seed. Each
/// experiment owns its axes and typed grid metadata. The writer owns the
/// corresponding model files and ordered tournament entries.
pub(super) struct SeedGrid<'a> {
    pub seed: EvalCheckpoint,
    source: &'a Path,
    out: &'a Path,
    entrants: Vec<TourneyEntrant>,
}

impl<'a> SeedGrid<'a> {
    pub fn open(source: &'a Path, out: &'a Path) -> Result<Self, String> {
        if !source.is_file() {
            return Err(format!("missing seed model {}", source.display()));
        }
        let seed = EvalCheckpoint::load_path(source)?;
        fs::create_dir_all(out).map_err(|e| format!("create {}: {e}", out.display()))?;
        Ok(Self {
            seed,
            source,
            out,
            entrants: vec![],
        })
    }

    /// Preserve the original bytes, including omitted legacy defaults.
    pub fn copy_seed(&mut self, id: &str) -> Result<String, String> {
        let bytes =
            fs::read(self.source).map_err(|e| format!("read {}: {e}", self.source.display()))?;
        self.add(id, &bytes)
    }

    pub fn variant(
        &mut self,
        id: &str,
        weights: EvalWeights,
        search: Option<SearchDefaults>,
    ) -> Result<String, String> {
        let model = EvalCheckpoint {
            format_version: self.seed.format_version,
            name: id.to_owned(),
            created_at: self.seed.created_at.clone(),
            search_defaults: search.unwrap_or_else(|| self.seed.search_defaults.clone()),
            weights,
        };
        let bytes =
            serde_json::to_vec_pretty(&model).map_err(|e| format!("serialize {id}: {e}"))?;
        self.add(id, &bytes)
    }

    fn add(&mut self, id: &str, bytes: &[u8]) -> Result<String, String> {
        if self.entrants.iter().any(|entrant| entrant.id == id) {
            return Err(format!("duplicate grid cell {id}"));
        }
        let path = self.out.join(format!("{id}.json"));
        durable::write(&path, bytes, false)?;
        let model = path.display().to_string();
        self.entrants.push(TourneyEntrant {
            id: id.to_owned(),
            model: model.clone(),
            engine: None,
            generation: None,
        });
        Ok(model)
    }

    pub fn finish<G: Serialize>(
        mut self,
        grid: G,
        history: Option<&Path>,
    ) -> Result<(TourneyManifest, G), String> {
        if let Some(path) = history {
            append_history_entrants(path, self.out, &mut self.entrants)?;
        }
        let manifest = TourneyManifest {
            entrants: self.entrants,
        };
        write(self.out, &grid, &manifest)?;
        Ok((manifest, grid))
    }
}

/// Prepare both payloads before replacing either file. Each replacement is
/// atomic, with the manifest written last. The pair is not a transaction.
pub(super) fn write(
    out: &Path,
    grid: &impl Serialize,
    manifest: &TourneyManifest,
) -> Result<(), String> {
    let grid = serde_json::to_vec_pretty(grid).map_err(|e| format!("serialize grid.json: {e}"))?;
    let manifest =
        serde_json::to_vec_pretty(manifest).map_err(|e| format!("serialize manifest.json: {e}"))?;
    durable::write(&out.join("grid.json"), &grid, false)?;
    durable::write(&out.join("manifest.json"), &manifest, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seed_copy_and_duplicate_cell_preserve_the_first_model() {
        let dir = crate::test_support::TempDir::new();
        let source = dir.path().join("SEED.json");
        let mut bytes = serde_json::to_vec(&EvalCheckpoint::seed("test")).unwrap();
        bytes.push(b'\n');
        fs::write(&source, &bytes).unwrap();
        let root = dir.path();
        let mut grid = SeedGrid::open(&source, &root).unwrap();
        grid.copy_seed("SEED").unwrap();
        assert!(grid
            .variant("SEED", EvalWeights::seed(), None)
            .unwrap_err()
            .contains("duplicate grid cell"));
        assert_eq!(fs::read(&source).unwrap(), bytes);
    }

    #[test]
    fn preserves_pretty_json_and_leaves_the_manifest_alone_on_grid_failure() {
        let dir = crate::test_support::TempDir::new();
        let root = dir.path();
        let manifest = TourneyManifest { entrants: vec![] };
        let grid = serde_json::json!({"cells": [{"id": "A"}]});
        write(&root, &grid, &manifest).unwrap();
        let grid_path = root.join("grid.json");
        let manifest_path = root.join("manifest.json");
        assert_eq!(
            fs::read(&grid_path).unwrap(),
            serde_json::to_vec_pretty(&grid).unwrap()
        );
        assert_eq!(
            fs::read(&manifest_path).unwrap(),
            serde_json::to_vec_pretty(&manifest).unwrap()
        );

        fs::remove_file(&grid_path).unwrap();
        fs::create_dir(&grid_path).unwrap();
        fs::write(&manifest_path, "previous").unwrap();
        let error = write(&root, &grid, &manifest).unwrap_err();
        assert!(error.contains("grid.json"));
        assert_eq!(fs::read_to_string(manifest_path).unwrap(), "previous");
        assert_eq!(fs::read_dir(root).unwrap().count(), 2);
    }
}
