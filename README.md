# Tessitura

**Status:** partly built, 2026-12-25. Early: it does its work in one program, and its interface will still change.

Reads, decodes, shrinks and encodes the textures games use, quickly and exactly: DDS files, BC1 to BC7, and the plain
formats beside them. In Rust, for tools and renderers that go through textures by the thousand.

- **Fast.** Two to four times the speed of the `dds` crate on every block format, and a 4096² BC7 texture made a
  256² thumbnail in 3 to 5 ms on every core and 23 on one ([BENCHMARKS](docs/BENCHMARKS.md)).
- **Exact.** A block decodes to the texels a GPU's rules give, the same on every processor, with or without its fast path.
- **Safe with any file.** A broken or hostile file is refused with the reason. Every reader has a
  [fuzz target](CONTRIBUTING.md#fuzzing), and is tested on files spoilt at random.
- **Out of your way.** It opens no file and keeps no state. You give it bytes and, where speed matters, the buffer and the
  threads; the short forms make an image and use rayon's pool.

## Use

```toml
[dependencies]
tessitura = { git = "https://github.com/tonewright/tessitura" }
tessitura-encode = { git = "https://github.com/tonewright/tessitura" } # only to write compressed textures
```

It needs Rust 1.88. To read textures without rayon, take `tessitura` with `default-features = false`; `tessitura-encode`
needs rayon.

**Decode a file's top level:**

```rust
use tessitura::{decode, Dds, Image, Refusal};

fn top(file: &[u8]) -> Result<Image, Refusal> {
    decode(&Dds::read(file)?, 0)
}
```

**Decode many into one buffer.** Keeping the buffer matters as much as the decoder does: a new one of 64 MB costs more
to map than to fill. `Pool` in place of `InTurn` works on every core.

```rust
use tessitura::{Dds, InTurn, Refusal, ViewMut};

fn each(files: &[Vec<u8>], mut seen: impl FnMut(u32, u32, &[u8])) -> Result<(), Refusal> {
    let mut texels = Vec::new();
    for file in files {
        let dds = Dds::read(file)?;
        let level = dds.level(0)?; // refused where the file is shorter than it says, before room is made
        let (width, height) = (dds.width(), dds.height());
        texels.resize(width as usize * height as usize * 4, 0);
        dds.format().decode_into(level, ViewMut::of(width, height, &mut texels), &InTurn)?;
        seen(width, height, &texels);
    }
    Ok(())
}
```

**Make a thumbnail.** It takes the smallest level that is large enough, and where the file has none, makes one from the
top without ever holding the whole of it:

```rust
use tessitura::{mips::small, Image, Refusal};

fn thumbnail(file: &[u8]) -> Result<Image, Refusal> {
    small(file, 256) // at least 256 texels on the shorter side, and under 512
}
```

**Make a BC7 texture of a picture, with its mip levels:**

```rust
use tessitura::mips::{chain, picture_rules};
use tessitura::{write_dds, Format, Image};
use tessitura_encode::{encode_levels, Quality, Target};

fn texture(picture: &Image) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let below = chain(picture.view(), &picture_rules(true), u32::MAX); // colour halved as light, not as bytes
    let images = std::iter::once(picture).chain(&below);
    let images: Vec<_> = images.map(|image| (image, Target::for_image(Format::Bc7, Quality::Basic, image))).collect();
    let levels = encode_levels(&images, None)?; // all at once, which keeps every core busy
    let levels: Vec<&[u8]> = levels.iter().map(|encoded| encoded.level.as_slice()).collect();
    Ok(write_dds(Format::Bc7.dxgi(true), picture.width, picture.height, &levels)?)
}
```

`cargo doc --open` has the rest.

## Formats

| Format | Decodes to | Encoded | DXGI |
| :--- | :--- | :---: | :--- |
| BC1, BC3, BC7 | RGBA | yes | 70–72, 76–78, 97–99 |
| BC2 | RGBA | | 73–75 |
| BC4, BC5 | red, or red and green | yes | 79–80, 82–83 |
| BC4 and BC5 signed | the same, cut to 0 to 1 | | 81, 84 |
| BC6H unsigned | RGB, cut to 0 to 1 | | 94–95 |
| RGBA and BGRA, 8 bits a channel | RGBA | yes | 27–29, 87–88, 90–93 |
| R and RG, 8 bits a channel | red, or red and green | yes | 60–61, 48–49 |
| RGBA and RG, 16 bits a channel; RG signed | rounded to 8 bits | | 11, 35, 37 |
| RGBA half floats, R11G11B10 | cut to 0 to 1 | | 9–10, 26 |
| R32_UINT | red, up to 255 | | 42 |

Everything decodes to eight bits a channel. A channel a format lacks reads as a GPU samples it: green and blue 0, alpha
255. DDS files are read with their mip levels, cube faces, array layers and older headers; PNG and JPEG are read as the
pictures a texture is made from.

**Not here**: ASTC, ETC, KTX2, signed BC6H, a volume's slices past the first, and texels as floats.

## Speed

One thread, a 4096² picture into a buffer kept, in millions of texels a second. Higher is better.

| Format | Tessitura | [`dds`](https://crates.io/crates/dds) 0.2.0 | [`bcdec_rs`](https://crates.io/crates/bcdec_rs) 0.2 |
| :--- | ---: | ---: | ---: |
| BC1 | **2,310** | 900 | 1,010 |
| BC3 | **2,090** | 620 | 780 |
| BC5 | **2,290** | 480 | – |
| BC6H | **460** | 99 | – |
| BC7 | **1,720** | 760 | 210 |
| Half floats | **1,280** | 240 | – |
| RGBA8, a plain copy | 2,460 | **3,510** | – |

The three agree on every texel of the formats above but `bcdec_rs` on BC3's alpha, which it cuts down where the others
round. The fast paths need AVX2 and F16C, which x86 processors have had since about 2013; on any other, blocks are
decoded by `bcdec_rs` itself. [BENCHMARKS](docs/BENCHMARKS.md) has every format, every core and how to run it on your own
machine and files.

## Crates

| Crate | Holds |
| :--- | :--- |
| [`tessitura`](crates/tessitura) | formats, DDS, PNG and JPEG, decoding, mip levels and thumbnails, sampling |
| [`tessitura-encode`](crates/tessitura-encode) | encoding a level, or only the blocks that changed, by Intel's ISPC encoder |
| [`dxgi-family`](crates/dxgi-family) | DXGI's formats by name, family and colour space, with no dependency |

## More

[DESIGN](docs/DESIGN.md) says what belongs here, the choices made and what comes next. [CHANGELOG](CHANGELOG.md) says what
changed, and [CONTRIBUTING](CONTRIBUTING.md) how to change it: `cargo test` needs nothing private.

In music, a tessitura is where most of a part's notes lie; in Italian it is texture.

[GPL-3.0-or-later](LICENSE), so a program that ships Tessitura is under the GPL too. What it is built with is in
[NOTICES](NOTICES.md).
