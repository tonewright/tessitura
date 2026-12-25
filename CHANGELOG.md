# Changelog

**Status:** built, 2026-12-25. What changed for a program that uses Tessitura, newest first. Nothing is released yet.

## Unreleased

**Texels that changed** (`READING` is 3)

- Signed BC4 and BC5 were read as unsigned. They are formats of their own, `Bc4Snorm` and `Bc5Snorm`.
- BC3's alpha is rounded to the nearest byte, as BC4's red is. It was cut down, so it may move by one.
- A volume's levels past the first were read from the wrong place.

**Added**

- `Header::layers`, `depth` and `surfaces`: an array's layers are read as a cube's faces are, and an array of cubes'
  faces one by one.
- `image::Refusal`: why a PNG or a JPEG was not read or written.
- The `rayon` feature of `tessitura`, on by default.
- An example for each crate that decodes or encodes, run as a test, and a word on every public item.

**Changed**

- `image::shape_of`, `pixels_of`, `image_of` and `png_of` return a `Result`; `.ok()` gives what they gave.
- `Format`, `Rule`, `image::Kind` and both `Refusal`s are `non_exhaustive`: a `match` on one needs a last arm.

**Faster**, on one thread

- BC1 to BC5 by 3 to 5 times, BC6H by 10, half floats by 5 and R11G11B10 by 7.
- Halving a level by 2 to 8 times, by its rule.
