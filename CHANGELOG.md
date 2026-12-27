# Changelog

What changed for a program that uses Tessitura, newest first.

## 0.1.0, 2026-12-27

The first release.

- **Read** DDS files with their mip levels, cube maps, arrays and older headers, whole or only the part you need. Read PNG
  and JPEG as sources for a texture, and write DDS and PNG.
- **Decode** BC1 to BC7, signed BC4 and BC5, and plain 8-bit, 16-bit and small floating-point formats to 8-bit RGBA, with
  AVX2 where the processor has it.
- **Make** thumbnails and mip levels, with a rule for each channel: colour, normals, alpha or index maps.
- **Encode** BC1, BC3, BC4, BC5 and BC7, a whole texture at once or only the blocks that changed.
- **Look up** DXGI formats by name and number, with `dxgi-family`.

The README lists [the formats](README.md#formats) and what Tessitura does not read.
