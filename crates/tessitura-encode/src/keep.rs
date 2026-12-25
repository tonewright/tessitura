// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::exact::holds;
use tessitura::bc7_shapes::{FOUR_BITS, HALVES, SHORT_OF_HALVES, THREE_BITS, TWO_BITS};
use tessitura::{Format, Texels};

#[derive(Clone, Copy)]
struct Block {
    mode: u8,
    partition: u8,
    rotation: u8,
    swapped: bool,
    ends: [[u8; 4]; 4],
    pbits: [u8; 4],
    vector: [u8; 16],
    scalar: [u8; 16],
}

pub(crate) fn from_floor(floor: &[u8], texels: &Texels, exact: [bool; 4]) -> Option<[u8; 16]> {
    let block = read(floor)?;
    let shipped = Format::Bc7.decode_block(floor);
    if !(0..16).all(|i| (0..4).all(|c| !exact[c] || shipped[i][c] == texels[i][c])) {
        return None;
    }
    let slot = |c: usize| match (block.rotation, c) {
        (0, c) => c,
        (r, 3) => r as usize - 1,
        (r, c) if c == r as usize - 1 => 3,
        (_, c) => c,
    };
    let inner: Texels = std::array::from_fn(|i| std::array::from_fn(|s| texels[i][slot(s)]));
    let held: [bool; 4] = std::array::from_fn(|s| exact[slot(s)]);
    let bytes = write(&refit(block, &inner, held));
    holds(Format::Bc7, &bytes, texels, exact).then_some(bytes)
}

fn bits(mode: u8) -> (u32, u32, &'static [u8], &'static [u8]) {
    match mode {
        4 => (5, 6, &TWO_BITS, &THREE_BITS),
        5 => (7, 8, &TWO_BITS, &TWO_BITS),
        6 => (7, 7, &FOUR_BITS, &FOUR_BITS),
        _ => (5, 5, &TWO_BITS, &TWO_BITS),
    }
}

fn subsets(mode: u8) -> usize {
    if mode == 7 { 2 } else { 1 }
}

fn subset(block: &Block, texel: usize) -> usize {
    if block.mode == 7 { HALVES[block.partition as usize][texel] as usize } else { 0 }
}

fn anchor(block: &Block, texel: usize) -> bool {
    texel == 0 || (block.mode == 7 && texel == SHORT_OF_HALVES[block.partition as usize] as usize)
}

fn read(bytes: &[u8]) -> Option<Block> {
    let mut at = 0;
    let mut take = |count: u32| {
        let value = (0..count).fold(0u32, |v, bit| v | ((bytes[(at + bit as usize) / 8] as u32 >> ((at + bit as usize) % 8)) & 1) << bit);
        at += count as usize;
        value
    };
    let mode = (0..8).find(|_| take(1) == 1)? as u8;
    if mode < 4 {
        return None;
    }
    let partition = if mode == 7 { take(6) as u8 } else { 0 };
    let rotation = if mode == 4 || mode == 5 { take(2) as u8 } else { 0 };
    let swapped = mode == 4 && take(1) == 1;
    let (colour, alpha, first, second) = bits(mode);
    let mut block = Block { mode, partition, rotation, swapped, ends: [[0; 4]; 4], pbits: [0; 4], vector: [0; 16], scalar: [0; 16] };
    let ends = subsets(mode) * 2;
    for c in 0..4 {
        for end in &mut block.ends[..ends] {
            end[c] = take(if c < 3 { colour } else { alpha }) as u8;
        }
    }
    if mode >= 6 {
        for pbit in &mut block.pbits[..ends] {
            *pbit = take(1) as u8;
        }
    }
    let mut set = |weights: &[u8]| -> [u8; 16] {
        let width = weights.len().trailing_zeros();
        std::array::from_fn(|i| take(if anchor(&block, i) { width - 1 } else { width }) as u8)
    };
    let one = set(first);
    let two = if mode >= 6 { one } else { set(second) };
    (block.vector, block.scalar) = if swapped { (two, one) } else { (one, two) };
    Some(block)
}

fn write(block: &Block) -> [u8; 16] {
    let mut out = [0u8; 16];
    let mut at = 0;
    let mut put = |value: u32, count: u32| {
        for bit in 0..count as usize {
            out[(at + bit) / 8] |= ((value >> bit & 1) as u8) << ((at + bit) % 8);
        }
        at += count as usize;
    };
    put(1 << block.mode, block.mode as u32 + 1);
    if block.mode == 7 {
        put(block.partition as u32, 6);
    }
    if block.mode == 4 || block.mode == 5 {
        put(block.rotation as u32, 2);
    }
    if block.mode == 4 {
        put(block.swapped as u32, 1);
    }
    let (colour, alpha, first, second) = bits(block.mode);
    let ends = subsets(block.mode) * 2;
    for c in 0..4 {
        for end in &block.ends[..ends] {
            put(end[c] as u32, if c < 3 { colour } else { alpha });
        }
    }
    if block.mode >= 6 {
        for pbit in &block.pbits[..ends] {
            put(*pbit as u32, 1);
        }
    }
    let (one, two) = if block.swapped { (block.scalar, block.vector) } else { (block.vector, block.scalar) };
    let sets: &[(&[u8; 16], &[u8])] = if block.mode >= 6 { &[(&one, first)] } else { &[(&one, first), (&two, second)] };
    for (set, weights) in sets {
        let width = weights.len().trailing_zeros();
        for (i, index) in set.iter().enumerate() {
            put(*index as u32, if anchor(block, i) { width - 1 } else { width });
        }
    }
    out
}

fn value(block: &Block, slot: usize, end: usize, raw: u8) -> u32 {
    let raw = raw as u32;
    match (block.mode, slot < 3) {
        (4, true) => raw << 3 | raw >> 2,
        (4, false) => raw << 2 | raw >> 4,
        (5, true) => raw << 1 | raw >> 6,
        (5, false) => raw,
        (6, _) => raw << 1 | block.pbits[end] as u32,
        _ => {
            let six = raw << 1 | block.pbits[end] as u32;
            six << 2 | six >> 4
        }
    }
}

fn top(mode: u8, slot: usize) -> u8 {
    match (mode, slot < 3) {
        (4 | 7, true) | (7, false) => 31,
        (4, false) => 63,
        (5, false) => 255,
        _ => 127,
    }
}

fn mix(a: u32, b: u32, w: u32) -> u32 {
    ((64 - w) * a + w * b + 32) >> 6
}

fn refit(mut block: Block, texels: &Texels, held: [bool; 4]) -> Block {
    let (_, _, first, second) = bits(block.mode);
    let (vector, scalar) = if block.swapped { (second, first) } else { (first, second) };
    let sets: &[(&[usize], &[u8], bool)] =
        if block.mode >= 6 { &[(&[0, 1, 2, 3], vector, true)] } else { &[(&[0, 1, 2], vector, true), (&[3], scalar, false)] };
    for &(slots, weights, is_vector) in sets {
        let mut indices = if is_vector { block.vector } else { block.scalar };
        if slots.iter().any(|&s| held[s]) {
            for part in 0..subsets(block.mode) {
                let ends = (part * 2, part * 2 + 1);
                let members: Vec<usize> = (0..16).filter(|&i| subset(&block, i) == part).collect();
                for &slot in slots.iter().filter(|&&s| !held[s]) {
                    let (a, b) = fit(&indices, &members, weights, texels, slot);
                    block.ends[ends.0][slot] = nearest(&block, slot, ends.0, a);
                    block.ends[ends.1][slot] = nearest(&block, slot, ends.1, b);
                    settle(&mut block, &indices, &members, ends, weights, texels, slot);
                }
            }
        } else {
            free(&mut block, &mut indices, slots, weights, texels);
        }
        if is_vector {
            block.vector = indices;
        } else {
            block.scalar = indices;
        }
    }
    block
}

fn free(block: &mut Block, indices: &mut [u8; 16], slots: &[usize], weights: &[u8], texels: &Texels) {
    let every: Vec<usize> = (0..16).collect();
    for &slot in slots {
        let (lo, hi) = texels.iter().fold((255u32, 0u32), |(l, h), t| (l.min(t[slot] as u32), h.max(t[slot] as u32)));
        block.ends[0][slot] = nearest(block, slot, 0, lo);
        block.ends[1][slot] = nearest(block, slot, 1, hi);
    }
    let mut best: Option<(u64, [[u8; 4]; 4], [u8; 16])> = None;
    for _ in 0..3 {
        let mut error = 0u64;
        for (i, texel) in texels.iter().enumerate() {
            let cost = |k: usize| -> u64 {
                slots.iter().map(|&s| (mix(value(block, s, 0, block.ends[0][s]), value(block, s, 1, block.ends[1][s]), weights[k].into()) as i64 - texel[s] as i64).pow(2) as u64).sum()
            };
            let k = (0..weights.len()).min_by_key(|&k| cost(k)).unwrap_or(0);
            indices[i] = k as u8;
            error += cost(k);
        }
        if best.is_none_or(|(e, _, _)| error < e) {
            best = Some((error, block.ends, *indices));
        }
        for &slot in slots {
            let (a, b) = fit(indices, &every, weights, texels, slot);
            block.ends[0][slot] = nearest(block, slot, 0, a);
            block.ends[1][slot] = nearest(block, slot, 1, b);
        }
    }
    if let Some((_, ends, chosen)) = best {
        for &slot in slots {
            block.ends[0][slot] = ends[0][slot];
            block.ends[1][slot] = ends[1][slot];
        }
        *indices = chosen;
    }
    let last = weights.len() as u8 - 1;
    if indices[0] > last / 2 {
        for &slot in slots {
            let swap = block.ends[0][slot];
            block.ends[0][slot] = block.ends[1][slot];
            block.ends[1][slot] = swap;
        }
        indices.iter_mut().for_each(|i| *i = last - *i);
    }
}

fn settle(block: &mut Block, indices: &[u8; 16], members: &[usize], ends: (usize, usize), weights: &[u8], texels: &Texels, slot: usize) {
    let (a, b) = (block.ends[ends.0][slot] as i32, block.ends[ends.1][slot] as i32);
    let top = top(block.mode, slot) as i32;
    let mut best = (u64::MAX, a, b);
    for ra in (a - 1).max(0)..=(a + 1).min(top) {
        for rb in (b - 1).max(0)..=(b + 1).min(top) {
            let (ea, eb) = (value(block, slot, ends.0, ra as u8), value(block, slot, ends.1, rb as u8));
            let error: u64 = members.iter().map(|&i| (mix(ea, eb, weights[indices[i] as usize].into()) as i64 - texels[i][slot] as i64).pow(2) as u64).sum();
            if error < best.0 {
                best = (error, ra, rb);
            }
        }
    }
    block.ends[ends.0][slot] = best.1 as u8;
    block.ends[ends.1][slot] = best.2 as u8;
}

fn fit(indices: &[u8; 16], members: &[usize], weights: &[u8], texels: &Texels, slot: usize) -> (u32, u32) {
    let (mut aa, mut ab, mut bb, mut av, mut bv) = (0f64, 0f64, 0f64, 0f64, 0f64);
    for &i in members {
        let t = weights[indices[i] as usize] as f64 / 64.0;
        let v = texels[i][slot] as f64;
        (aa, ab, bb, av, bv) = (aa + (1.0 - t) * (1.0 - t), ab + (1.0 - t) * t, bb + t * t, av + (1.0 - t) * v, bv + t * v);
    }
    let det = aa * bb - ab * ab;
    if det.abs() < 1e-9 {
        let mean = (members.iter().map(|&i| texels[i][slot] as f64).sum::<f64>() / members.len().max(1) as f64).round() as u32;
        return (mean, mean);
    }
    let a = (av * bb - bv * ab) / det;
    let b = (bv * aa - av * ab) / det;
    (a.round().clamp(0.0, 255.0) as u32, b.round().clamp(0.0, 255.0) as u32)
}

// A raw end's value rises with it in every mode, so the nearest is one of the two around `wanted`, the lower on a tie.
fn nearest(block: &Block, slot: usize, end: usize, wanted: u32) -> u8 {
    let (top, wanted) = (top(block.mode, slot), wanted as i32);
    let at = |raw: u8| value(block, slot, end, raw) as i32;
    let (mut low, mut high) = (0u16, top as u16 + 1);
    while low < high {
        let middle = (low + high) / 2;
        if at(middle as u8) < wanted {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    match low {
        0 => 0,
        above if above > top as u16 => top,
        raw => {
            let raw = raw as u8;
            if wanted - at(raw - 1) <= at(raw) - wanted { raw - 1 } else { raw }
        }
    }
}

#[cfg(test)]
mod tests;
