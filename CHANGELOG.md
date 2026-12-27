# Changelog

**Status:** built, 2026-12-27. What changed for a program that uses Tessitura, newest first. Nothing is released yet.

## Unreleased

**Texels that changed** (`READING` is 3)

- Signed BC4 and BC5 were read as unsigned. They are formats of their own, `Bc4Snorm` and `Bc5Snorm`.
- BC3's alpha is rounded to the nearest byte, as BC4's red is. It was cut down, so it may move by one.
- A volume's levels past the first were read from the wrong place.
- `mips::small` of a file with no small level makes it straight from the top, not level by level, so a texel may move by
  two, and by more in the last row or column under an odd side, which halving over-weighted.

**Added**

- `Header::layers`, `depth` and `surfaces`: an array's layers are read as a cube's faces are, and an array of cubes'
  faces one by one.
- `image::Refusal`: why a PNG or a JPEG was not read or written.
- `encode_levels`: several levels in one call, with a `Memo` or without.
- The `rayon` feature of `tessitura`, on by default.
- An example for each crate that decodes or encodes, run as a test, and a word on every public item.

**Changed**

- `image::shape_of`, `pixels_of`, `image_of` and `png_of`, and `mips::small`, `small_read` and `glance`, return a
  `Result`; `.ok()` gives what they gave.
- `tessitura_encode::reduced` is `tessitura::mips::reduced`, with `tessitura`'s own `Refusal`.
- `encode_with` is `encode_levels` with a memo. A `Memo` holds BC7's blocks alone, as the other formats encode sooner than a
  block is looked up.
- `Format`, `Rule`, `image::Kind` and both `Refusal`s are `non_exhaustive`: a `match` on one needs a last arm.

**Faster**, on one thread

- BC1 to BC5 by 2.5 to 4 times, BC6H by 9, half floats by 4 and R11G11B10 by 6.
- Halving a level, or a part of one, by 2.5 to 12 times, by its rule.
- BC7 textures made for games decode 1.3 times faster, as a block equal to the one on its left is not decoded again.
- On every core, a thumbnail of a file with no small level, by 5 to 8 times.
- On every core, BC7 encoded from a game's texture, by 1.7 to 1.9 times, as a block met again is encoded once. A picture
  where none is met again takes a little longer at `Draft`.
