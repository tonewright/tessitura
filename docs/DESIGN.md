# Design

**Status:** built, 2026-12-27. What belongs in Tessitura, and the choices behind its interface, its decoders and its encoder.

## Scope

Tessitura turns the bytes of a texture into texels, and texels into the bytes of a texture. It says what a texture holds,
never what the texture is for.

| Tessitura does | Your program does |
| :--- | :--- |
| Know each format: its blocks, channels, and sRGB and typeless relatives | Know whether a texture is a colour, a normal map or a mask |
| Find each mip level, cube face and array layer in a file | Open, find and watch files |
| Decode, encode, and encode again only the blocks that changed | Compare, hash or name textures |
| Make mip levels, with a rule for each channel | Choose the rules |
| Read DDS, and read PNG and JPEG as sources for a texture | Choose the format to upload |
| Say which texels a sampler reads | Upload, draw and paint |

A new feature belongs here if two unrelated programs would want it, and if it can be tested against a file format, a GPU's
rules or a simple loop.

## Decisions

1. **You own the buffer.** `decode_into` writes to memory you pass, with a row pitch, so it can fill an upload buffer or
   part of a larger picture. Simpler functions return a new image. *Why:* a new buffer for each large texture makes
   decoding [about three times slower](BENCHMARKS.md#decode).
2. **Work is done in bands.** A band is a few rows of blocks, small enough for the processor's cache. `reduced` decodes and
   shrinks one band at a time and never holds the full picture. *Why:* it is faster than decoding everything first, and
   needs little memory.
3. **Every fast path has a plain version, and the plain version is right.** Tests compare the two in every block mode, for
   every pair of end values in BC4 and in BC3's alpha, and for every half float. The fast one is chosen while the
   program runs, and no setting changes that. Two instructions are avoided: `pdep`, which is slow on AMD processors before
   Zen 3, and `gather`, which was slower than plain code on an Intel efficiency core.
4. **You provide the threads.** Work goes to a `Runner`: `InTurn` is the current thread, `Pool` is rayon, and your program
   can implement its own. Functions that take no `Runner` use rayon's current pool, or the current thread without the
   `rayon` feature. Encoding needs rayon.
5. **A bad file gives an error with the reason.** Sizes are checked before decoding starts. A damaged file never causes a
   panic or a hang, and a DDS file reserves only the memory its bytes can fill. A PNG or a JPEG can describe a huge
   picture in a few bytes, so check `image::shape_of` first if memory is short.
6. **Unsafe code is kept in a few files.** It loads and stores registers, calls the AVX2 code and allocates images. A test
   lists the files that may hold it.
7. **Intel's encoder does the compression.** Tessitura adds what surrounds it: it encodes identical blocks once, encodes
   only what changed, keeps chosen channels exact and writes BC1's transparent texels. *Why:* among seven BC7 encoders
   compared on game textures, Intel's had the best alpha and the smallest worst-case error. To find identical
   blocks, a level is searched 4,096 blocks at a time; searching all of it found few more and made threads wait. A `Memo` remembers blocks between
   calls.
8. **Formats are a fixed list, not a trait.** The list can be read and tested as a whole. It will grow, so `Format`, `Rule`
   and the error types are `non_exhaustive`.
9. **DXGI's format names are a crate of their own**, for programs that handle formats but never decode a texture. It
   depends on nothing unless you turn on its `serde` feature.
10. **Values are clamped to 0 to 1.** A signed or floating-point texel gives what a shader would read, clamped and stored in
    8 bits. *Why not spread −1 to 1 over the byte, as the `dds` crate does?* It looks better as a picture, but the
    byte is no longer the value.

## Mip rules

Each channel follows its own rule when a level is halved, as one average does not suit every kind of data.

| Rule | Use it for | What it does |
| :--- | :--- | :--- |
| `Average` | plain numbers, such as roughness | averages the stored values |
| `Linear` | sRGB colour | averages the light, so small levels keep their brightness |
| `Normal` | the two axes of a normal map | averages directions and makes the result one unit long |
| `Opacity` | blended alpha | averages alpha, and weights colour by it, so hidden colours do not bleed in |
| `Coverage` | alpha tested against a value | keeps the share of visible texels |
| `Cut` | alpha that is either 0 or 255 | keeps the share of visible texels, and stays 0 or 255 |
| `Majority` | index maps and categories | takes the commonest value, never a mix |

`picture_rules` gives the usual rules for a colour picture.

## Alternatives

| You need | Use |
| :--- | :--- |
| More formats, such as ASTC, or a permissive licence | [`dds`](https://crates.io/crates/dds) |
| A small block decoder and nothing else | [`bcdec_rs`](https://crates.io/crates/bcdec_rs) |
| To decode where a GPU is at hand | the GPU itself |
