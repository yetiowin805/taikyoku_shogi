//! Fixed-shape CPU inference. The exported weights travel inside the checkpoint,
//! so copying or pinning a model also pins its move network.
use super::features::{Feat, DENSE};
use serde::{Deserialize, Serialize};

const PIECES: usize = 2048;
const SQUARES: usize = 1296;
const EMBED: usize = 3 * 24 + 2 * 12;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Weights {
    mu: Vec<f32>,
    sd: Vec<f32>,
    pe: Vec<f32>,
    se: Vec<f32>,
    w1: Vec<f32>,
    b1: Vec<f32>,
    w2: Vec<f32>,
    b2: Vec<f32>,
    w3: Vec<f32>,
    b3: Vec<f32>,
}

pub(super) struct Net {
    // Project the five lookup tables into the first hidden layer at load time.
    embeddings: [Vec<f32>; 5],
    cols: Vec<f32>,
    second: Vec<f32>,
}
impl Weights {
    pub(super) fn prepare(&self, h: usize) -> Result<Net, String> {
        self.prepare_dense(h, DENSE)
    }
    pub(super) fn prepare_dense(&self, h: usize, dense: usize) -> Result<Net, String> {
        let input = dense + EMBED;
        for (name, v, len) in [
            ("mu", &self.mu, dense),
            ("sd", &self.sd, dense),
            ("pe", &self.pe, PIECES * 24),
            ("se", &self.se, SQUARES * 12),
            ("w1", &self.w1, h * input),
            ("b1", &self.b1, h),
            ("w2", &self.w2, 32 * h),
            ("b2", &self.b2, 32),
            ("w3", &self.w3, 32),
            ("b3", &self.b3, 1),
        ] {
            if v.len() != len || !v.iter().all(|x| x.is_finite()) {
                return Err(format!(
                    "invalid policy_v1 tensor {name} (expected {len} finite values)"
                ));
            }
        }
        if self.sd.iter().any(|&s| s <= 0.) {
            return Err("invalid policy_v1 normalization".into());
        }
        let project = |e: &[f32], d: usize, offset: usize| {
            let mut table = Vec::with_capacity(e.len() / d * h);
            for row in e.chunks_exact(d) {
                for unit in self.w1.chunks_exact(input) {
                    table.push(row.iter().zip(&unit[offset..]).map(|(x, y)| x * y).sum());
                }
            }
            table
        };
        let embeddings = [
            project(&self.pe, 24, dense),
            project(&self.pe, 24, dense + 24),
            project(&self.pe, 24, dense + 48),
            project(&self.se, 12, dense + 72),
            project(&self.se, 12, dense + 84),
        ];
        let cols = (0..dense * h)
            .map(|i| self.w1[(i % h) * input + i / h])
            .collect();
        let second = (0..h * 32).map(|j| self.w2[j % 32 * h + j / 32]).collect();
        Ok(Net {
            embeddings,
            cols,
            second,
        })
    }
}

impl Net {
    /// Both widths use the same inner loop. Keeping H constant enables vectorization.
    pub(super) fn score<const H: usize>(&self, w: &Weights, f: &Feat, i: usize) -> f32 {
        self.score_extra::<H>(w, f, i, &[])
    }
    pub(super) fn score_extra<const H: usize>(
        &self,
        w: &Weights,
        f: &Feat,
        i: usize,
        extra: &[f32],
    ) -> f32 {
        let mut a = [0f32; H];
        a.copy_from_slice(&w.b1);
        for (e, &id) in self.embeddings.iter().zip(&f.ids[i]) {
            let row = &e[usize::from(id) * H..][..H];
            for j in 0..H {
                a[j] += row[j];
            }
        }
        let x = &f.dense[i * DENSE..][..DENSE];
        for (k, (value, r)) in x
            .iter()
            .chain(extra)
            .zip(self.cols.chunks_exact(H))
            .enumerate()
        {
            let dx = (value - w.mu[k]) / w.sd[k];
            if dx != 0. {
                for j in 0..H {
                    a[j] += dx * r[j];
                }
            }
        }
        let mut b = [0f32; 32];
        for (v, row) in a.iter().zip(self.second.chunks_exact(32)) {
            if *v > 0. {
                for j in 0..32 {
                    b[j] += *v * row[j];
                }
            }
        }
        b.iter()
            .zip(&w.b2)
            .zip(&w.w3)
            .fold(w.b3[0], |s, ((v, bias), weight)| {
                s + (v + bias).max(0.) * weight
            })
    }
}
