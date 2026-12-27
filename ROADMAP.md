# Roadmap

What may come next. None of it is promised, and a pull request for any of it is welcome.

- **Fast decoders for ARM.** NEON versions of the AVX2 code. ARM processors use the plain decoders today.
- **Texels as floats**, for BC6H, half floats and signed formats, without clamping.
- **One table of formats.** Each format becomes a row with its block size, channels and DXGI number, which makes new
  formats easier to add. Blocks that are not 4×4 need this first.
- **Your own threads everywhere.** Mip levels and encoding take a `Runner`, as decoding does.
- **KTX2, ETC and ASTC**, once somebody needs them.

Not planned: resizing by a filter, and sharpening.
