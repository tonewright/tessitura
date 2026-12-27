// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use rayon::prelude::*;
use rustc_hash::{FxBuildHasher, FxHashMap};

use crate::blocks::{coded, texels, Work};
use crate::memo::{Coded, Key, Memo};

const SIZE: usize = 16;

// A file made so that all its blocks' hashes are one costs this many compares a block, so no more are held against each
// other; in a game's textures a wider look finds hardly more.
const BAND: usize = 1 << 12;

// A longer piece leaves a thread working alone at the end, and a shorter one costs more to hand out.
const TOGETHER: usize = 32;

/// Every BC7 block `work` asks for, one met again near by encoded once; and how many could not give back an exact channel
/// exactly, by [`Work::nth`].
pub(crate) fn once(work: Vec<Work>, memo: Option<&mut Memo>) -> Vec<(usize, usize)> {
    let known = memo.as_deref();
    let bands: Vec<Work> = work.into_iter().flat_map(bands).collect();
    let made: Vec<_> = bands.into_par_iter().with_max_len(1).map(|band| (band.nth, band.target, encoded(band, known))).collect();
    let inexact = made.iter().map(|(nth, _, (inexact, _))| (*nth, *inexact)).collect();
    if let Some(memo) = memo {
        made.into_iter().for_each(|(_, target, (_, fresh))| memo.keep(target, fresh));
    }
    inexact
}

fn bands(work: Work) -> impl Iterator<Item = Work> {
    let across = work.across();
    let tall = (BAND / across).max(1);
    let Work { nth, image, target, first, mut spans, level } = work;
    let bands = level.chunks_mut(tall * across * SIZE).enumerate().map(move |(at, level)| {
        let spans = spans.iter_mut().skip(at * tall).take(tall).map(std::mem::take).collect();
        Work { nth, image, target, first: first + at * tall, spans, level }
    });
    bands.filter(|band| band.spans.iter().any(|spans| !spans.is_empty()))
}

fn encoded(band: Work, known: Option<&Memo>) -> (usize, Vec<(Key, Coded)>) {
    let across = band.across();
    let Work { image, target, first, spans, level, .. } = band;
    let floored = target.exact.contains(&true);
    let most = spans.iter().flatten().map(|(first, last)| last - first).sum();
    let mut keys: Vec<Key> = Vec::with_capacity(most);
    let mut met: FxHashMap<Key, u32> = FxHashMap::with_capacity_and_hasher(most.min(BAND), FxBuildHasher);
    // Where each run of equal blocks starts, how long it is and which of `keys` it holds.
    let mut runs: Vec<(usize, usize, usize)> = Vec::new();
    for (row, spans) in spans.iter().enumerate() {
        for col in spans.iter().flat_map(|&(first, last)| first..last) {
            let at = row * across + col;
            let mut key = (texels(image, first + row, col), [0; SIZE]);
            if floored {
                key.1.copy_from_slice(&level[at * SIZE..][..SIZE]);
            }
            match runs.last_mut() {
                Some((start, count, of)) if *start + *count == at && keys[*of] == key => *count += 1,
                _ => {
                    // One row of a wide level is a band however long it is.
                    if met.len() == BAND {
                        met.clear();
                    }
                    let of = *met.entry(key).or_insert(keys.len() as u32) as usize;
                    if of == keys.len() {
                        keys.push(key);
                    }
                    runs.push((at, 1, of));
                }
            }
        }
    }
    let mut held: Vec<Option<Coded>> = keys.iter().map(|key| known.and_then(|memo| memo.get(target, key))).collect();
    let rest: Vec<usize> = (0..keys.len()).filter(|&at| held[at].is_none()).collect();
    let piece = |piece: &[usize]| coded(&piece.iter().map(|&at| &keys[at]).collect::<Vec<_>>(), target);
    let made: Vec<Coded> = rest.par_chunks(TOGETHER).with_max_len(1).flat_map_iter(piece).collect();
    rest.iter().zip(&made).for_each(|(&at, coded)| held[at] = Some(*coded));
    let mut inexact = 0;
    for (start, count, of) in runs {
        let Coded { bytes, inexact: drifts } = held[of].expect("each was held or encoded");
        level[start * SIZE..][..count * SIZE].as_chunks_mut::<SIZE>().0.fill(bytes);
        inexact += usize::from(drifts) * count;
    }
    (inexact, if known.is_some() { rest.iter().map(|&at| keys[at]).zip(made).collect() } else { Vec::new() })
}
