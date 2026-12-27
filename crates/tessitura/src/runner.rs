// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The threads that work on a texture. The work is cut into bands, and each thread takes one at a time until none is left.

use std::sync::{Mutex, PoisonError};

/// The threads to work on. Implement it to use your own.
pub trait Runner: Sync {
    /// Calls `work` on this thread and, if you like, on others at the same time. Returns when every call has returned. Each
    /// call does pieces of the work until none is left, so one call is enough, and more than `most` are no use.
    fn run(&self, most: usize, work: &(dyn Fn() + Sync));
}

/// The caller's own thread alone.
pub struct InTurn;

impl Runner for InTurn {
    fn run(&self, _: usize, work: &(dyn Fn() + Sync)) {
        work();
    }
}

/// The rayon pool the caller is in, or the global one.
#[cfg(feature = "rayon")]
pub struct Pool;

#[cfg(feature = "rayon")]
impl Runner for Pool {
    fn run(&self, most: usize, work: &(dyn Fn() + Sync)) {
        let others = most.min(rayon::current_num_threads()).saturating_sub(1);
        if others == 0 {
            return work();
        }
        rayon::scope(|scope| {
            (0..others).for_each(|_| scope.spawn(|_| work()));
            work();
        });
    }
}

/// The threads of a form that takes no runner, and how many they are.
#[cfg(feature = "rayon")]
pub(crate) fn lent() -> (&'static dyn Runner, usize) {
    (&Pool, rayon::current_num_threads())
}

#[cfg(not(feature = "rayon"))]
pub(crate) fn lent() -> (&'static dyn Runner, usize) {
    (&InTurn, 1)
}

/// `work` over each of `bands` on `runner`'s threads, each keeping the scratch `scratch` makes it from one band to the
/// next.
pub fn each<T: Send, S>(runner: &dyn Runner, bands: impl ExactSizeIterator<Item = T> + Send, scratch: impl Fn() -> S + Sync, work: impl Fn(&mut S, T) + Sync) {
    let most = bands.len();
    let bands = Mutex::new(bands);
    let next = || bands.lock().unwrap_or_else(PoisonError::into_inner).next();
    runner.run(most, &|| {
        let Some(mut band) = next() else { return };
        let mut scratch = scratch();
        loop {
            work(&mut scratch, band);
            let Some(after) = next() else { return };
            band = after;
        }
    });
}
