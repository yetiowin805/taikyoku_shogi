//! Per-search transposition tables, replacement rules and thread-local buffer reuse.
use super::MoveKey;
use std::cell::RefCell;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum TtBound {
    Exact,
    Lower,
    Upper,
}

#[derive(Clone, Copy)]
pub(super) struct TtEntry {
    pub(super) key: u64,
    pub(super) depth: u32,
    pub(super) score: i32,
    pub(super) bound: TtBound,
    pub(super) best: Option<MoveKey>, // from_file, from_rank, to_file, to_rank, promoted
}

impl TtEntry {
    /// A bound can end the search or tighten alpha. A rejected score may
    /// still supply a move hint, so depth and PV eligibility stay with callers.
    pub(super) fn cutoff(&self, alpha: &mut i32, beta: i32) -> Option<i32> {
        match self.bound {
            TtBound::Exact => Some(self.score),
            TtBound::Lower if self.score >= beta => Some(self.score),
            TtBound::Lower => {
                *alpha = (*alpha).max(self.score);
                None
            }
            TtBound::Upper if self.score <= *alpha => Some(self.score),
            TtBound::Upper => None,
        }
    }
}

pub(super) struct TranspositionTable {
    touched: Vec<usize>,
    entries: Vec<Option<TtEntry>>,
    clusters: usize,
    set_mask: usize,
}

impl TranspositionTable {
    pub(super) fn new(size_pow2: usize) -> Self {
        Self::with_clusters(size_pow2, 1)
    }

    pub(super) fn with_clusters(size_pow2: usize, clusters: usize) -> Self {
        let clusters = clusters.clamp(1, 8);
        let n = size_pow2.next_power_of_two().max(1024);
        // Mask indexing needs a power-of-two number of sets, independently of
        // the cluster width. Keep the entry budget and round sets down; widths
        // 1/2/4/8 retain their previous capacity and key-to-slot mapping.
        let n_sets = 1usize << (n / clusters).ilog2();
        let n = n_sets * clusters;
        Self {
            entries: take_storage(n),
            touched: Vec::new(),
            clusters,
            set_mask: n_sets - 1,
        }
    }

    fn set_base(&self, key: u64) -> usize {
        (key as usize & self.set_mask) * self.clusters
    }

    pub(super) fn probe(&self, key: u64) -> Option<&TtEntry> {
        let base = self.set_base(key);
        for i in 0..self.clusters {
            if let Some(e) = &self.entries[base + i] {
                if e.key == key {
                    return Some(e);
                }
            }
        }
        None
    }

    pub(super) fn store_result(
        &mut self,
        key: u64,
        depth: u32,
        score: i32,
        best: Option<MoveKey>,
        alpha: i32,
        beta: i32,
    ) {
        let bound = if score <= alpha {
            TtBound::Upper
        } else if score >= beta {
            TtBound::Lower
        } else {
            TtBound::Exact
        };
        self.store(TtEntry {
            key,
            depth,
            score,
            bound,
            best,
        });
    }

    pub(super) fn store(&mut self, entry: TtEntry) {
        let base = self.set_base(entry.key);
        if self.clusters == 1 {
            let replace = match &self.entries[base] {
                None => true,
                Some(old) => entry.depth >= old.depth || old.key != entry.key,
            };
            if replace {
                if self.entries[base].is_none() {
                    self.touched.push(base);
                }
                self.entries[base] = Some(entry);
            }
            return;
        }
        let mut empty = None;
        let mut worst = base;
        let mut worst_depth = u32::MAX;
        for i in 0..self.clusters {
            let idx = base + i;
            match &self.entries[idx] {
                None => {
                    empty = Some(idx);
                    break;
                }
                Some(old) if old.key == entry.key => {
                    if entry.depth >= old.depth {
                        self.entries[idx] = Some(entry);
                    }
                    return;
                }
                Some(old) => {
                    if old.depth < worst_depth {
                        worst_depth = old.depth;
                        worst = idx;
                    }
                }
            }
        }
        let idx = empty.unwrap_or(worst);
        if self.entries[idx].is_none() {
            self.touched.push(idx);
        }
        self.entries[idx] = Some(entry);
    }
}

// Searches on one thread can reuse capacity, never scores. Evict the oldest
// allocation when all slots are occupied by other sizes. Otherwise a width
// sweep can permanently prevent the next table sizes from being pooled.
const POOL_LIMIT: usize = 8;
thread_local! {
    static TT_STORAGE: RefCell<Vec<Vec<Option<TtEntry>>>> = const { RefCell::new(Vec::new()) };
}

fn take_storage(n: usize) -> Vec<Option<TtEntry>> {
    TT_STORAGE
        .with(|pool| {
            let mut pool = pool.borrow_mut();
            if let Some(index) = pool.iter().rposition(|entries| entries.len() == n) {
                return Some(pool.remove(index));
            }
            if pool.len() == POOL_LIMIT {
                pool.remove(0);
            }
            None
        })
        .unwrap_or_else(|| vec![None; n])
}

impl Drop for TranspositionTable {
    fn drop(&mut self) {
        for i in self.touched.drain(..) {
            self.entries[i] = None;
        }
        let entries = std::mem::take(&mut self.entries);
        TT_STORAGE.with(|pool| {
            let mut pool = pool.borrow_mut();
            if pool.len() < POOL_LIMIT {
                pool.push(entries);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_allocated_cluster_is_addressable() {
        for requested in [1usize, 1024, 1025, 4096] {
            let budget = requested.next_power_of_two().max(1024);
            for clusters in 1..=8 {
                let table = TranspositionTable::with_clusters(requested, clusters);
                let n_sets = table.entries.len() / clusters;
                assert!(n_sets.is_power_of_two());
                assert!(table.entries.len() <= budget);
                assert!(n_sets * 2 > budget / clusters);
                let mut visited = vec![false; n_sets];
                for key in 0..2 * n_sets {
                    let base = table.set_base(key as u64);
                    assert_eq!(base, (key % n_sets) * clusters);
                    assert!(base + clusters <= table.entries.len());
                    visited[base / clusters] = true;
                    if clusters.is_power_of_two() {
                        assert_eq!(table.entries.len(), budget);
                        assert_eq!(base, (key & (budget / clusters - 1)) * clusters);
                    }
                }
                assert!(visited.into_iter().all(|reached| reached));
            }
        }
    }

    #[test]
    fn all_cluster_slots_store_distinct_full_keys() {
        for clusters in 1..=8 {
            let mut table = TranspositionTable::with_clusters(1024, clusters);
            let n_sets = table.entries.len() / clusters;
            for key in 0..table.entries.len() {
                table.store(TtEntry {
                    key: key as u64,
                    depth: 1,
                    score: key as i32,
                    bound: TtBound::Exact,
                    best: None,
                });
            }
            for key in 0..table.entries.len() {
                let entry = table
                    .probe(key as u64)
                    .expect("every slot remains populated");
                assert_eq!(entry.score, key as i32);
                assert_eq!(table.set_base(key as u64), (key % n_sets) * clusters);
            }
        }
    }

    #[test]
    fn a_full_pool_adapts_to_new_sizes_without_carrying_scores() {
        TT_STORAGE.with(|pool| pool.borrow_mut().clear());
        let tables: Vec<_> = (0..POOL_LIMIT)
            .map(|_| TranspositionTable::new(1024))
            .collect();
        drop(tables);
        let mut larger = TranspositionTable::new(2048);
        let storage = larger.entries.as_ptr();
        larger.store_result(7, 2, 25, None, 10, 30);
        drop(larger);
        TT_STORAGE.with(|pool| {
            let pool = pool.borrow();
            assert_eq!(pool.len(), POOL_LIMIT);
            assert!(pool.iter().any(|v| v.as_ptr() == storage));
        });
        let reused = TranspositionTable::new(2048);
        assert_eq!(reused.entries.as_ptr(), storage);
        assert!(reused.probe(7).is_none());
    }

    #[test]
    fn bounds_at_window_edges_and_lower_bound_narrowing() {
        let mut table = TranspositionTable::new(1024);
        for (key, score) in [(1, 10), (2, 12), (3, 20)] {
            table.store_result(key, 3, score, None, 10, 20);
            assert_eq!(table.probe(key).unwrap().cutoff(&mut 10, 20), Some(score));
        }
        let mut alpha = 0;
        assert_eq!(table.probe(1).unwrap().cutoff(&mut alpha, 30), None);
        assert_eq!(alpha, 0);
        assert_eq!(table.probe(2).unwrap().cutoff(&mut alpha, 30), Some(12));
        assert_eq!(table.probe(3).unwrap().cutoff(&mut alpha, 30), None);
        assert_eq!(alpha, 20);
    }
}
