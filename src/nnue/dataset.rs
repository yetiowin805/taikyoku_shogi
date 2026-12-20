//! Produce a complete, content-identified NNUE dataset from a stream of export jobs.
use super::{features, hash_file, material};
use crate::eval::{EvalCheckpoint, EvalWeights};
use crate::game_history::GameHistory;
use crate::game_state::GameState;
use crate::piece::Color;
use crate::training::{durable::StagingDirectory, record::GameRecordV2};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, BufWriter, Write};
use std::path::Path;

#[derive(Deserialize)]
struct Job {
    game: String,
    plies: BTreeSet<usize>,
    split: String,
    #[serde(default)]
    scores: BTreeMap<usize, f32>,
}

pub fn schema() -> Value {
    let schema = features::schema();
    json!({
        "version": 1,
        "channels": features::CHANNELS,
        "features": features::FEATURES,
        "hash": format!("{:x}", sha2::digest::Output::<Sha256>::from(schema.hash)),
        "names_hash": format!("{:x}", Sha256::digest(serde_json::to_vec(&schema.names).unwrap())),
        "names": schema.names,
    })
}

struct Samples {
    features: BufWriter<File>,
    index: BufWriter<File>,
    seen: HashSet<[u8; 32]>,
    offset: u64,
    encoded: Vec<u8>,
}

impl Samples {
    fn new(dir: &Path) -> io::Result<Self> {
        Ok(Self {
            features: BufWriter::new(File::create(dir.join("features.bin"))?),
            index: BufWriter::new(File::create(dir.join("samples.jsonl"))?),
            seen: HashSet::new(),
            offset: 0,
            encoded: Vec::new(),
        })
    }

    fn append(&mut self, job: &Job, weights: &EvalWeights) -> Result<(), String> {
        if !matches!(job.split.as_str(), "train" | "validation") {
            return Err("invalid split".into());
        }
        let last = *job.plies.last().ok_or("empty job")?;
        let rec = GameRecordV2::load_path(Path::new(&job.game))?;
        if last >= rec.moves.len() || rec.result.is_none() || rec.abort_reason.is_some() {
            return Err(format!("invalid completed game {}", job.game));
        }
        let mut state = rec.start.to_state()?;
        for (ply, m) in rec.moves.iter().enumerate().take(last + 1) {
            if state.get_current_turn() != m.color {
                return Err(format!("replay color mismatch {}:{ply}", job.game));
            }
            if job.plies.contains(&ply)
                && state.get_winner().is_none()
                && !state.is_draw_by_progress_rule()
            {
                let score = job
                    .scores
                    .get(&ply)
                    .copied()
                    .filter(|s| s.is_finite())
                    .or_else(|| {
                        m.eval
                            .filter(|s| s.unsigned_abs() < 900_000)
                            .map(|s| s as f32)
                    });
                if let Some(score) = score {
                    self.write(&state, weights, job, ply, score)
                        .map_err(|e| format!("write sample {}:{ply}: {e}", job.game))?;
                }
            }
            if ply < last {
                state.make_move(GameHistory::record_to_move(m)?);
                if state.get_current_turn() == m.color {
                    return Err(format!("replay failed {}:{ply}", job.game));
                }
            }
        }
        Ok(())
    }

    fn write(
        &mut self,
        state: &GameState,
        weights: &EvalWeights,
        job: &Job,
        ply: usize,
        score: f32,
    ) -> io::Result<()> {
        let stm = state.get_current_turn();
        let us = features::active(state.get_board(), stm);
        let them = features::active(state.get_board(), stm.opposite());
        self.encoded.clear();
        self.encoded.reserve((us.len() + them.len()) * 4);
        for &i in us.iter().chain(&them) {
            self.encoded.extend_from_slice(&(i as u32).to_le_bytes());
        }
        let hash = Sha256::digest(&self.encoded);
        if !self.seen.insert(hash.into()) {
            return Ok(());
        }
        let sign = if stm == Color::Black { 1. } else { -1. };
        let row = json!({
            "offset": self.offset,
            "us": us.len(),
            "them": them.len(),
            "score": score * sign,
            "material": material(state.get_board(), weights) * sign,
            "split": job.split,
            "game": job.game,
            "ply": ply,
            "position_hash": format!("{hash:x}"),
        });
        writeln!(self.index, "{row}")?;
        self.features.write_all(&self.encoded)?;
        self.offset += (us.len() + them.len()) as u64;
        Ok(())
    }
}

/// Export into a new or empty directory. The final path never holds an
/// intermediate index, even if a later job fails or a buffered write fails.
pub fn export(base: &Path, jobs: &Path, output: &Path) -> Result<Value, String> {
    let baseline = hash_file(base)?;
    let cp = EvalCheckpoint::load_path(base)?;
    if cp.weights.nnue.is_some() {
        return Err("export baseline must be handcrafted".into());
    }
    let input = File::open(jobs).map_err(|e| format!("open {}: {e}", jobs.display()))?;
    if output.is_symlink()
        || output.try_exists().map_err(|e| e.to_string())?
            && (!output.is_dir()
                || fs::read_dir(output)
                    .map_err(|e| e.to_string())?
                    .next()
                    .is_some())
    {
        return Err(format!(
            "dataset already exists or output is not empty: {}",
            output.display()
        ));
    }
    let parent = output.parent().ok_or("dataset output has no parent")?;
    let stage = StagingDirectory::new(parent, "nnue")?;
    let dir = stage.path();
    let mut samples = Samples::new(dir).map_err(|e| format!("open sample files: {e}"))?;
    for (n, line) in BufReader::new(input).lines().enumerate() {
        let location = || format!("{}:{}", jobs.display(), n + 1);
        let line = line.map_err(|e| format!("{}: {e}", location()))?;
        let job = serde_json::from_str(&line).map_err(|e| format!("{}: {e}", location()))?;
        samples
            .append(&job, &cp.weights)
            .map_err(|e| format!("{}: {e}", location()))?;
        if n % 100 == 0 {
            eprintln!("games={} samples={}", n + 1, samples.seen.len());
        }
    }
    samples
        .features
        .flush()
        .and_then(|_| samples.index.flush())
        .map_err(|e| format!("flush samples: {e}"))?;
    let count = samples.seen.len();
    let offset = samples.offset;
    drop(samples);

    if hash_file(base)? != baseline {
        return Err(format!(
            "baseline changed during export: {}",
            base.display()
        ));
    }
    let save = |name: &str, data: Value| {
        fs::write(dir.join(name), serde_json::to_vec_pretty(&data).unwrap())
            .map_err(|e| format!("write {name}: {e}"))
    };
    save("schema.json", schema())?;
    save(
        "dataset.json",
        json!({
            "version": 1,
            "samples": count,
            "baseline_sha256": baseline,
            "features_sha256": hash_file(&dir.join("features.bin"))?,
            "samples_sha256": hash_file(&dir.join("samples.jsonl"))?,
            "schema_sha256": hash_file(&dir.join("schema.json"))?,
        }),
    )?;
    fs::rename(dir, output).map_err(|e| format!("publish dataset {}: {e}", output.display()))?;
    Ok(json!({"samples": count, "feature_indices": offset}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_export_can_retry_and_cannot_replace_an_existing_dataset() {
        let root = crate::test_support::TempDir::new();
        let base = root.seed();
        let jobs = root.path().join("jobs.jsonl");
        let output = root.path().join("data");
        let job = json!({
            "game": "tests/fixtures/progress_draw_free_tiger.json",
            "plies": [1, 0, 1], "split": "train", "scores": {"0": 9, "1": 10}
        });
        fs::write(&jobs, format!("{job}\ninvalid\n")).unwrap();
        assert!(export(&base, &jobs, &output)
            .unwrap_err()
            .contains("jobs.jsonl:2"));
        assert!(!output.exists());
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 2);

        fs::write(&jobs, format!("{job}\n{job}\n")).unwrap();
        assert_eq!(export(&base, &jobs, &output).unwrap()["samples"], 2);
        let before = fs::read(output.join("dataset.json")).unwrap();
        assert!(export(&base, &jobs, &output).is_err());
        assert_eq!(fs::read(output.join("dataset.json")).unwrap(), before);
        let rows = fs::read_to_string(output.join("samples.jsonl")).unwrap();
        let scores: Vec<_> = rows
            .lines()
            .map(|line| {
                serde_json::from_str::<Value>(line).unwrap()["score"]
                    .as_f64()
                    .unwrap()
            })
            .collect();
        // The Free Tiger fixture begins with White to move.
        assert_eq!(scores, [-9., 10.]);
    }
}
