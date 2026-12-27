# Credits and notices

Tessitura is [GPL-3.0-or-later](LICENSE), Copyright 2026 stringwright. It began as the texture code of Overtone, a mod
loader by the same author, and is built on the work of others:

| Crate | What it does here | Licence |
| :--- | :--- | :--- |
| [`bcdec_rs`](https://crates.io/crates/bcdec_rs), a port of [bcdec](https://github.com/iOrange/bcdec) | decodes blocks where the fast paths cannot run | MIT |
| [`intel_tex_2`](https://crates.io/crates/intel_tex_2), with Intel's [ISPC Texture Compressor](https://github.com/GameTechDev/ISPCTextureCompressor) | compresses textures | MIT or Apache-2.0; Intel's part MIT |
| [`png`](https://crates.io/crates/png) | reads and writes PNG | MIT or Apache-2.0 |
| [`zune-jpeg`](https://crates.io/crates/zune-jpeg) | reads JPEG | MIT, Apache-2.0 or Zlib |
| [`rayon`](https://crates.io/crates/rayon), [`rustc-hash`](https://crates.io/crates/rustc-hash), [`serde`](https://crates.io/crates/serde), [`thiserror`](https://crates.io/crates/thiserror) | threads, hashing, saved formats and errors | MIT or Apache-2.0 |

The fast paths in [`crates/tessitura`](crates/tessitura) take BC1's rounding and the layout of BC6H's bits from `bcdec_rs`:

> MIT License. Copyright (c) 2023 SMG. Copyright (c) 2022 Sergii Kudlai.
>
> Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated
> documentation files (the "Software"), to deal in the Software without restriction, including without limitation the
> rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit
> persons to whom the Software is furnished to do so, subject to the following conditions:
>
> The above copyright notice and this permission notice shall be included in all copies or substantial portions of the
> Software.
>
> THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE
> WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR
> COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR
> OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

If you distribute a program with Tessitura in it, include the notices of the crates it links. List them with
`cargo tree -e normal --format "{p} {l}"`. CI checks that every licence is compatible.

DirectX is a trademark of Microsoft, which has no part in Tessitura.
