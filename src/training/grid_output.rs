//! Common publication order and JSON formatting for tournament grids.
use super::{durable, tournament::TourneyManifest};
use serde::Serialize;
use std::path::Path;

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
    use std::fs;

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
