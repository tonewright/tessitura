# Notices

**Status:** built, 2026-12-25. The work of others Tessitura is built with, and what a program that ships it carries.

Tessitura itself is [GPL-3.0-or-later](LICENSE), Copyright 2026 stringwright.

| Crate | For | Licence |
| :--- | :--- | :--- |
| `bcdec_rs`, a port of [bcdec](https://github.com/iOrange/bcdec) | decoding blocks where a processor has no AVX2; BC1's sums and where BC6H keeps its bits are its own | MIT |
| `intel_tex_2`, which carries Intel's [ISPC Texture Compressor](https://github.com/GameTechDev/ISPCTextureCompressor) built | encoding | MIT or Apache-2.0; Intel's part MIT |
| `png`, `zune-jpeg` | PNG and JPEG | MIT or Apache-2.0; Zlib as well for `zune-jpeg` |
| `rayon`, `rustc-hash`, `serde`, `thiserror` | threads, a hash, formats kept, errors | MIT or Apache-2.0 |

They bring crates of their own, among them `ispc_rt` and `simd-adler32`, under the MIT licence alone. A program that
ships Tessitura carries the notice of each: `cargo tree -e normal --format "{p} {l}"` lists them for its build.

`cargo deny --locked check licenses` holds the list. DirectX is a trademark of Microsoft, which had no part in this.
