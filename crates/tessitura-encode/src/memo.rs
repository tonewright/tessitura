// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use rustc_hash::FxHashMap;

use crate::Target;

// A block's texels, and the bytes it stands in for where a channel is held exact.
pub(crate) type Key = ([u8; 64], [u8; 16]);

#[derive(Debug, Clone, Copy)]
pub(crate) struct Coded {
    pub bytes: [u8; 16],
    pub inexact: bool,
}

/// BC7 blocks already encoded, by the texels each holds and the target it was encoded into: a block met again in a later
/// [`encode_levels`](crate::encode_levels) with this memo takes the bytes it was given, which are the bytes encoding it
/// again gives, as every block is encoded alone. The other formats encode sooner than they are looked up, and leave it
/// empty.
#[derive(Default)]
pub struct Memo {
    targets: Vec<(Target, FxHashMap<Key, Coded>)>,
}

impl Memo {
    pub(crate) fn get(&self, target: Target, key: &Key) -> Option<Coded> {
        self.targets.iter().find(|(held, _)| *held == target)?.1.get(key).copied()
    }

    pub(crate) fn keep(&mut self, target: Target, new: Vec<(Key, Coded)>) {
        match self.targets.iter_mut().find(|(held, _)| *held == target) {
            Some((_, known)) => known.extend(new),
            None => self.targets.push((target, new.into_iter().collect())),
        }
    }
}
