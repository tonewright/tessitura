# Tessitura's design

**Status:** partly built, 2026-12-27. What belongs in Tessitura, the choices it rests on and what each beat, and the steps ahead. Steps 1 and 2 stand, and 6 but for ARM.

## Scope

**Tessitura turns a texture's bytes into texels, and texels into a texture's bytes.** A thing belongs when it is true of
any texture in any program.

| Tessitura's | Its caller's |
| :--- | :--- |
| What a format is: its block, bytes, channels, sRGB and typeless twins | What a texture is for: diffuse, normal map, mask |
| Where each level, face and row lies in a file, and reading only those | Opening, finding or watching a file |
| Decoding, as a GPU rounds | Telling whether two pictures are alike |
| Encoding, whole or only the blocks that changed, some channels held exact | Hashing or naming a texture |
| The levels below, each channel by its rule: colour, normal, coverage, category | Which rule a texture's channels take, though a colour picture's are offered |
| DDS files; PNG and JPEG as the texels a texture is made from | Which files on disk are textures, and the format a picture is uploaded in |
| Which texels a sampler reads at a place | Uploading, drawing, resizing by a filter, brushes, layers |

**The test for a new thing:** two programs that share no other code would both want it, and it can be checked against a
file format, a GPU's rules or a plain loop. If it needs an opinion about what a picture shows, it is not Tessitura's.

## Decisions

1. **The caller owns the buffer.** A decode writes into texels it is handed, with a pitch, so it can land in an upload
   buffer or a tile of a larger picture. A form returning a new image stands beside it, for code where that costs
   nothing that matters. *Beat: returning an image always, three to four times slower for a large level.*
2. **Work flows in bands.** A band is a few rows of blocks, small enough to stay in a core's cache. `reduced` decodes and
   folds a band at a time and never holds the whole level. *Beat: decoding whole, then folding.*
3. **A kernel has a plain twin, which is the truth.** The fast one is chosen by what the processor has when it runs, and
   a test holds the two equal: in every mode, for every pair of ends of a block of one or two channels, and for every
   half float. A machine with neither AVX2 nor a kernel of its own runs the plain one. No kernel uses `pdep`, which AMD's
   processors before Zen 3 run very slowly, or `gather`, by which the efficiency cores of the processor measured folded a
   level slower than the plain twin. No setting picks a kernel.
4. **The caller brings the threads.** Work goes to a `Runner`: `InTurn` runs it where it is called, `Pool` on the rayon
   pool the caller is in, and a program with threads of its own writes a third. The forms returning a new image and halving
   a level take the caller's rayon pool still, or run in turn where the `rayon` feature is left out; encoding needs it.
5. **Wrong bytes are refused by name**, a picture's as a texture's, in the words of whichever decoder refused it, and a
   caller's `fetch` that gave none as well. *Beat: a
   bare `None`, which left a host to guess whether a file was broken or too large.* Sizes are checked once, before a kernel runs. No bytes panic or
   hang, and a DDS makes room only for what its bytes hold; `tools/spoilt` holds the readers to it. A PNG or a JPEG
   packs a flat picture into almost nothing, so one takes up to what 16,384 texels a side do: a caller with less room
   asks its shape first.
6. **`unsafe` is where the processor's own instructions need it**: loading and storing a register, in `avx2.rs`, the calls
   into the kernels, in `bc7.rs`, `blocks.rs`, `floats.rs` and `mips/squares.rs`, and an image's allocation, which must not
   abort a process short of memory. The kernels are safe functions.
7. **Encoding is Intel's code, and what is ours works above it**: only changed blocks encoded, a block met before reused,
   a channel held exact, BC1's clear texels. *Beat: an encoder of our own, for its upkeep; Overtone measured
   seven BC7 encoders on its users' textures, and Intel's gave the best alpha and the smallest worst error.*
   Most BC7 blocks of a game's texture are met more than once ([BENCHMARKS](BENCHMARKS.md)), so each is held against the
   few thousand around it and encoded once; a memo joins one call to the next, never the levels of one. *Beat: against its whole level, which finds hardly more and makes every thread wait for the others.*
   The other formats encode sooner than a block is looked up.
8. **Formats are a closed set, not a trait**: they are known, and a table can be read, listed and tested whole. The set
   grows, as the refusals and the rules do, so each of those enums is `non_exhaustive`: a program that matches on one
   says what it does with the rest. *Beat: a new format breaking every program that lists them.*
9. **DXGI's formats are a crate apart, using nothing**, for a program that reads their names and never a texel. Its `serde`
   feature, off unless asked for, writes and reads an element, a colour space and how textures are made, for a program
   that keeps them; a number no element has is refused. *Beat: a copy of the crate in the program that keeps them, which
   is what there was.*
10. **What is signed or wider than a byte is cut to 0 to 1.** A decode gives what a shader's sample, saturated and stored in
    eight bits, would. *Beat: spreading a signed value over the byte, as the `dds` crate does, which reads better as a
    picture and is no longer the value.* A caller that wants the rest waits for step 7.
11. **What links a private or a foreign crate is a workspace of its own**: `tools/checks`, `tools/fuzz` and `tools/rivals`.
    *Beat: one lock for all, which nobody without Metronome could resolve.*

## Why not another library

- **`dds`** is the best rival: safe Rust, over 70 formats, ASTC among them, MIT or Apache-2.0. Its texels equal ours on
  every format but BC4, R8 and the signed ones, which it reads otherwise by choice: one channel as grey, and signed
  values spread over the byte. It decodes blocks at a fifth to a half of our speed on one thread, and offers, as far
  as seen, no rules by channel and no encoding of changed blocks alone. A program that needs its formats or its licence
  should take it.
- **`ctt`** encodes only, by its own description.
- **Decoding on the GPU** is fastest for one large picture, but asks for a device where a tool may have none, or have a
  game using it.

## Steps

| Step | Lands |
| :--- | :--- |
| 1 | Decoding, folding and encoding as they stood in Overtone; decisions 1 to 4 for decoding and `reduced`; the BC7 kernel. Built |
| 2 | This repository: the readers held to spoilt files, no side past a texture's accepted. Built |
| 3 | A format as one row of a table: its block, channels, storage and DXGI number, where today a match stands for each |
| 4 | Halving, encoding and the forms returning an image on a `Runner`; the crate cut into its table, its decoders and its files. rayon is a feature already |
| 5 | An encoder behind a small interface, two standing today: Intel's, and ours for BC1's clear texels |
| 6 | Kernels for BC1 to BC6H and small floats, and folds by rule. Built for AVX2; NEON is left |
| 7 | Texels as floats, for BC6H, half floats and signed values |

## Left out

- **KTX2, ETC and ASTC**: the first user brings each. A block that is not 4 by 4 waits for step 3.
- **A volume's slices past the first**: its levels are found and its first slice read. An array's layers are all read.
- **Sharpened or filtered resizing**: levels halve, and nothing else.
- **Publishing to crates.io**: the owner decided against it for now; the README installs from Git.

## Where it came from

The code began in [Overtone](https://github.com/tonewright/overtone), a private repository for now, at the commit
[`SOURCE`](../SOURCE) names, and lives here alone. Overtone pins a commit of this repository: a change it needs is made
here first, tried there through the pin, and committed here before the pin moves.
