//! Hash containers for small search-internal keys.
//!
//! The standard library's keyed hash protects against chosen collisions. Search
//! keys come from the board, so a multiply per word is enough. Do not depend on
//! iteration order, and keep the standard containers for external input.
use std::hash::{BuildHasherDefault, Hasher};

pub(crate) type HashMap<K, V> = std::collections::HashMap<K, V, BuildHasherDefault<WordHasher>>;
pub(crate) type HashSet<K> = std::collections::HashSet<K, BuildHasherDefault<WordHasher>>;

#[derive(Default)]
pub(crate) struct WordHasher(u64);

impl Hasher for WordHasher {
    #[inline]
    fn write_u64(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(5) ^ word).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }

    fn write(&mut self, bytes: &[u8]) {
        for chunk in bytes.chunks(8) {
            let mut word = [0; 8];
            word[..chunk.len()].copy_from_slice(chunk);
            self.write_u64(u64::from_le_bytes(word));
        }
    }

    #[inline]
    fn write_u8(&mut self, value: u8) {
        self.write_u64(value.into());
    }

    #[inline]
    fn write_u16(&mut self, value: u16) {
        self.write_u64(value.into());
    }

    #[inline]
    fn write_u32(&mut self, value: u32) {
        self.write_u64(value.into());
    }

    #[inline]
    fn write_usize(&mut self, value: usize) {
        self.write_u64(value as u64);
    }

    /// The table takes its bucket from the low bits, which a product mixes least.
    #[inline]
    fn finish(&self) -> u64 {
        self.0 ^ (self.0 >> 32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::hash::Hash;

    #[test]
    fn move_endpoint_keys_spread_over_buckets_and_tags() {
        // Quiet-history keys: all 1296 landings from a few origins.
        let mut buckets = vec![0u32; 4096];
        for from in [0u32, 1, 36, 629, 1295] {
            for to in 0..1296u32 {
                let mut hasher = WordHasher::default();
                (from << 16 | to).hash(&mut hasher);
                buckets[hasher.finish() as usize % 4096] += 1;
            }
        }
        assert!(*buckets.iter().max().unwrap() <= 12);
    }

    #[test]
    fn byte_slices_and_word_order_affect_the_hash() {
        let hash = |value: &dyn Fn(&mut WordHasher)| {
            let mut hasher = WordHasher::default();
            value(&mut hasher);
            hasher.finish()
        };
        assert_ne!(hash(&|h| [1u8, 2].hash(h)), hash(&|h| [2u8, 1].hash(h)));
        assert_ne!(
            hash(&|h| (1u16, 2u16).hash(h)),
            hash(&|h| (2u16, 1u16).hash(h))
        );
    }
}
