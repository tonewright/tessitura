# Changelog

What changed for a program that uses Tessitura, since its first commit. There is no release yet.

## Unreleased

**Different texels.** `READING` is now 3, so a cache that uses it will decode again.

- Signed BC4 and BC5 were read as unsigned. They are now formats of their own, `Bc4Snorm` and `Bc5Snorm`.
- BC3's alpha is rounded to the nearest value, where it was rounded down. It can differ by 1.
- Mip levels of volume textures were read from the wrong place.
- `mips::small` makes a missing small level straight from the full-size one. Texels can differ by 2, and by more in the
  last row or column of a texture with an odd side.

**Added**

- `encode_levels` encodes several levels in one call, with or without a `Memo`.
- `Header::layers`, `depth` and `surfaces`. The layers of an array are read as the faces of a cube are.
- `image::Refusal` says why a PNG or a JPEG was not read or written.
- The `rayon` feature of `tessitura`, on by default.

**Changed**

- `encode_with` is gone. Call `encode_levels` with a memo.
- A `Memo` holds only BC7 blocks. The other formats encode faster than a block is looked up.
- `image::shape_of`, `pixels_of`, `image_of` and `png_of`, and `mips::small`, `small_read` and `glance`, return a `Result`.
  Add `.ok()` for the old behaviour.
- `tessitura_encode::reduced` moved to `tessitura::mips::reduced`.
- `Format`, `Rule`, `image::Kind` and both `Refusal` types are `non_exhaustive`, so a `match` needs a last arm.

**Faster**

- On one thread, decoding BC1 to BC5 (2.5 to 4 times), BC6H (9 times), half floats (4 times) and R11G11B10F (6 times).
- BC7 decoding of real textures, 1.3 times on one thread, as a block equal to the one on its left is copied.
- Mip levels, 2.5 to 12 times on one thread, depending on the rule.
- Thumbnails of files with no small level, 5 to 8 times on every core.
- BC7 encoding of game textures, 1.8 to 1.9 times on every core, as identical blocks are encoded once. A picture without
  repeats takes a little longer at `Draft`.
