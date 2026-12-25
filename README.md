# Tessitura

**Status:** partly built, 2026-12-25. Early and private: it reads, decodes, folds and encodes the textures games use, fast for BC7; its interface will change.

Tessitura turns a texture's bytes into texels, and texels into a texture's bytes. It is a set of small Rust crates: a DDS,
PNG or JPEG read, a compressed level decoded as a GPU rounds it, the levels below it built, and texels encoded again. In
music, tessitura is where most of a part's notes lie; it is Italian for texture.

It opens no file: you hand it bytes, the buffer to write into and the threads to use.

```rust
use tessitura::{Dds, InTurn, Refusal, ViewMut};

fn top_level(file: &[u8]) -> Result<Vec<u8>, Refusal> {
    let dds = Dds::read(file)?;
    let level = dds.level(0)?; // refused where the file is shorter than it claims, before room is made for it
    let (width, height) = (dds.width(), dds.height());
    let mut texels = vec![0; width as usize * height as usize * 4];
    dds.format().decode_into(level, ViewMut::of(width, height, &mut texels), &InTurn)?;
    Ok(texels)
}
```

`Pool` in place of `InTurn` works on every core. A buffer kept from one texture to the next is the larger half of the
speed: a new one of 64 MB costs more to map than to fill.

## Crates

| Crate | Holds |
| :--- | :--- |
| [`tessitura`](crates/tessitura) | formats, DDS, PNG and JPEG, decoding, the levels below an image, sampling |
| [`tessitura-encode`](crates/tessitura-encode) | encoding whole levels or only the blocks that changed, and a small level straight from a large one's blocks |
| [`dxgi-family`](crates/dxgi-family) | DXGI's formats by name, family and colour space |

## Where it stands

- **Formats**: BC1 to BC7, and the uncompressed formats of 8, 16 and packed 11 bits a channel, and
  `R32_UINT`. BC6H and floats decode to bytes, cut to 0 to 1.
- **Speed**: a 4096² BC7 texture is folded to 256² in about 3 ms on a desktop, 22 on one thread
  ([BENCHMARKS](docs/BENCHMARKS.md)).
- **Not yet**: ASTC, ETC, KTX2, volume textures, texels as floats, and kernels of our own for any format but BC7
  ([DESIGN](docs/DESIGN.md)).

[GPL-3.0-or-later](LICENSE). What it is built with is in [NOTICES](NOTICES.md).
