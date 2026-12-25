// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::hash::BuildHasher;

use rayon::prelude::*;
use rustc_hash::{FxBuildHasher, FxHashMap};

pub(crate) type Key = ([u8; 64], [u8; 16]);

#[derive(Debug, Clone, Copy)]
pub(crate) struct Coded {
    pub bytes: [u8; 16],
    pub inexact: bool,
}

const SHARDS: usize = 64;

const CHUNK: usize = 256;

pub(crate) struct Known {
    shards: Vec<FxHashMap<Key, Coded>>,
}

impl Default for Known {
    fn default() -> Self {
        Self { shards: (0..SHARDS).map(|_| FxHashMap::default()).collect() }
    }
}

// hashbrown places a key by the hash's low bits and tags it by its top seven: the shard takes six bits neither reads while
// a shard's map holds under 2^20 buckets.
fn shard(hash: u64) -> usize {
    (hash >> 20) as usize % SHARDS
}

impl Known {
    fn get(&self, key: &Key) -> Option<&Coded> {
        self.shards[shard(FxBuildHasher.hash_one(key))].get(key)
    }

    fn extend(&mut self, new: impl Iterator<Item = (u64, Key, Coded)>) {
        let mut by: Vec<Vec<(Key, Coded)>> = (0..SHARDS).map(|_| Vec::new()).collect();
        for (hash, key, coded) in new {
            by[shard(hash)].push((key, coded));
        }
        self.shards.par_iter_mut().zip(by).for_each(|(shard, new)| shard.extend(new));
    }
}

pub(crate) fn once(keys: &[Key], known: &mut Known, code: impl Fn(&[&Key]) -> Vec<Coded> + Sync) -> Vec<Coded> {
    let held: Vec<Option<Coded>> = keys.par_iter().map(|k| known.get(k).copied()).collect();
    let mut order: Vec<(u64, u32)> = held.par_iter().zip(keys).enumerate().filter(|(_, (held, _))| held.is_none()).map(|(i, (_, key))| (FxBuildHasher.hash_one(key), i as u32)).collect();
    order.par_sort_unstable_by(|a, b| a.0.cmp(&b.0).then_with(|| keys[a.1 as usize].cmp(&keys[b.1 as usize])));
    let mut from = vec![0u32; keys.len()];
    let mut fresh: Vec<(u64, u32)> = Vec::new();
    for (at, &(hash, i)) in order.iter().enumerate() {
        let again = at > 0 && order[at - 1].0 == hash && keys[order[at - 1].1 as usize] == keys[i as usize];
        if !again {
            fresh.push((hash, i));
        }
        from[i as usize] = fresh.len() as u32 - 1;
    }
    let coded: Vec<Coded> = fresh.par_chunks(CHUNK).flat_map_iter(|chunk| code(&chunk.iter().map(|&(_, i)| &keys[i as usize]).collect::<Vec<_>>())).collect();
    let out = held.into_par_iter().zip(from).map(|(held, from)| held.unwrap_or_else(|| coded[from as usize])).collect();
    known.extend(fresh.iter().zip(&coded).map(|(&(hash, i), &coded)| (hash, keys[i as usize], coded)));
    out
}
