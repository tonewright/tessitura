// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::{Fold, Rule};
use crate::light::Encoder;

#[cfg(target_arch = "x86_64")]
mod avx2;

type Square<'a> = ([&'a [u8; 4]; 4], &'a mut [u8; 4]);

impl Fold {
    // A rule at a time over a whole row, so that each is a plain loop a compiler gives to a vector unit; the texels are
    // `folded`'s own, whose sums are taken in the same order.
    #[allow(unsafe_code)]
    pub(super) fn squares(&self, top: &[u8], under: &[u8], out: &mut [[u8; 4]]) {
        let (top, under) = (top.as_chunks::<8>().0, under.as_chunks::<8>().0);
        #[cfg(target_arch = "x86_64")]
        if crate::avx2::had() {
            // SAFETY: the processor has AVX2, which is all the call asks for.
            let made = unsafe { avx2::squares(self, top, under, out) };
            return self.plain(&top[made..], &under[made..], &mut out[made..]);
        }
        self.plain(top, under, out);
    }

    pub(super) fn plain(&self, top: &[[u8; 8]], under: &[[u8; 8]], out: &mut [[u8; 4]]) {
        let has = |rule: fn(&Rule) -> bool| self.rules.channels.iter().any(rule);
        for ((out, a), b) in out.iter_mut().zip(top).zip(under) {
            *out = std::array::from_fn(|c| ((u16::from(a[c]) + u16::from(a[c + 4]) + u16::from(b[c]) + u16::from(b[c + 4]) + 2) >> 2) as u8);
        }
        if let Some(shows) = self.shows {
            let linear = self.linear;
            let averaged = self.rules.channels.map(|rule| rule == Rule::Average);
            let encoder = Encoder::new();
            for (samples, out) in squares(top, under, out) {
                self.weighted(&samples, shows, linear, averaged, &encoder, out);
            }
        } else if has(|rule| *rule == Rule::Linear) {
            let encoder = Encoder::new();
            for c in (0..4).filter(|&c| self.linear[c]) {
                for ([p, q, r, s], out) in squares(top, under, out) {
                    let lit = [p, q, r, s].iter().fold(0.0, |sum, sample| sum + self.light[usize::from(sample[c])]);
                    out[c] = encoder.byte(lit / 4.0);
                }
            }
        }
        if has(|rule| *rule == Rule::Majority) {
            for c in (0..4).filter(|&c| self.rules.channels[c] == Rule::Majority) {
                for ([p, q, r, s], out) in squares(top, under, out) {
                    out[c] = most(p[c], q[c], r[c], s[c]);
                }
            }
        }
        if let Some((a, b)) = self.normals {
            for c in (0..4).filter(|&c| self.rules.channels[c] == Rule::Normal && c != a && c != b) {
                out.iter_mut().for_each(|texel| texel[c] = 0);
            }
            for (samples, out) in squares(top, under, out) {
                (out[a], out[b]) = turned(samples.map(|s| [s[a], s[b]]));
            }
        }
    }

    #[inline(always)]
    fn weighted(&self, samples: &[&[u8; 4]; 4], shows: usize, linear: [bool; 4], averaged: [bool; 4], encoder: &Encoder, out: &mut [u8; 4]) {
        let (mut shown, mut lit, mut weight) = ([0.0f32; 4], [0.0f32; 4], 0.0f32);
        for s in samples {
            let share = f32::from(s[shows]);
            weight += share;
            let value: [f32; 4] = std::array::from_fn(|c| if linear[c] { self.light[usize::from(s[c])] } else { f32::from(s[c]) });
            lit = std::array::from_fn(|c| lit[c] + value[c]);
            shown = std::array::from_fn(|c| shown[c] + value[c] * share);
        }
        let mean: [f32; 4] = if weight > 0.0 { shown.map(|sum| sum / weight) } else { lit.map(|sum| sum / 4.0) };
        for c in 0..4 {
            if linear[c] {
                out[c] = encoder.byte(mean[c]);
            } else if averaged[c] {
                out[c] = (mean[c] + 0.5) as u8;
            }
        }
    }
}

fn squares<'a>(top: &'a [[u8; 8]], under: &'a [[u8; 8]], out: &'a mut [[u8; 4]]) -> impl Iterator<Item = Square<'a>> {
    out.iter_mut().zip(top).zip(under).map(|((out, a), b)| {
        let ([p, q], [r, s]) = (halves(a), halves(b));
        ([p, q, r, s], out)
    })
}

fn halves(pair: &[u8; 8]) -> [&[u8; 4]; 2] {
    let (first, second) = pair.split_first_chunk().expect("eight bytes hold four");
    [first, second.first_chunk().expect("four are left")]
}

fn most(p: u8, q: u8, r: u8, s: u8) -> u8 {
    let later = if (q == r) | (q == s) { q } else if r == s { r } else { p };
    if (p == q) | (p == r) | (p == s) { p } else { later }
}

fn turned(samples: [[u8; 2]; 4]) -> (u8, u8) {
    let x = samples.map(|s| f32::from(s[0]) / 255.0 * 2.0 - 1.0);
    let y = samples.map(|s| f32::from(s[1]) / 255.0 * 2.0 - 1.0);
    let z: [f32; 4] = std::array::from_fn(|at| (1.0 - x[at] * x[at] - y[at] * y[at]).max(0.0).sqrt());
    super::facing([x, y, z].map(|axis| axis.iter().sum()))
}
