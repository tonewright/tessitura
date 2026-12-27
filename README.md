<h1 align="center">Tessitura</h1>

<p align="center">Decode, shrink and encode game textures in Rust.</p>

<p align="center">
  <a href="https://github.com/tonewright/tessitura/actions/workflows/check.yml"><img src="https://github.com/tonewright/tessitura/actions/workflows/check.yml/badge.svg?branch=main&amp;event=push" alt="Check Tessitura"></a>
  <img src="https://img.shields.io/badge/Rust-1.88%2B-d9c08a?labelColor=161920" alt="Rust 1.88 or later">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0--or--later-d9c08a?labelColor=161920" alt="GPL-3.0-or-later"></a>
</p>

<p align="center">
  <a href="#install">Install</a> ·
  <a href="#examples">Examples</a> ·
  <a href="#formats">Formats</a> ·
  <a href="#performance">Performance</a> ·
  <a href="docs/DESIGN.md">Design</a>
</p>

Open DDS files, decode BC1 to BC7, make thumbnails and mip levels, and write compressed textures.
Tessitura is for tools and renderers that handle thousands of textures.

- **Fast.** It decodes block formats [2 to 4 times as fast](#performance) as the `dds` crate on one thread.
- **Consistent.** The fast decoders give the same texels as the plain ones, and tests compare the two.
- **Safe with untrusted files.** A damaged file gives an error that says what is wrong. Every reader is fuzzed.
- **Easy to embed.** You pass bytes in and choose the buffer and the threads. The library opens no files.

## Install

```toml
[dependencies]
tessitura = { git = "https://github.com/tonewright/tessitura", tag = "v0.1.0" }
# Only to write compressed textures:
tessitura-encode = { git = "https://github.com/tonewright/tessitura", tag = "v0.1.0" }
```

Give both the same tag. Before 1.0 the interface may change in any minor version, and the [changelog](CHANGELOG.md) says
how. Tessitura is not on crates.io.

It needs Rust 1.88 or later. The fast decoders need an x86-64 processor with AVX2 and F16C, and are chosen while your
program runs. Any other processor uses the plain ones. To read textures without [rayon](https://crates.io/crates/rayon),
set `default-features = false` on `tessitura`; `tessitura-encode` always uses it.

`tessitura-encode` runs on Windows (MSVC), Linux (glibc) and macOS, on x86-64 and ARM64. On Linux it needs `g++` to link.
`tessitura` holds `zune-jpeg` to one exact version, so that a JPEG always gives the same texels.

## Examples

Turn a DDS file into a PNG thumbnail:

```rust,no_run
use tessitura::{image::png_of, mips::small};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let file = std::fs::read("texture.dds")?;
    let thumbnail = small(&file, 256)?;
    std::fs::write("thumbnail.png", png_of(&thumbnail)?)?;
    Ok(())
}
```

The shorter side of the thumbnail is 256 to 511 texels, or the texture's own if that is smaller. `small` uses a mip level
from the file when one fits. Otherwise it shrinks a larger one, a few rows at a time.

| Task | Start with |
| :--- | :--- |
| Read a DDS header without its pixels | `Header::read` |
| Decode a level into a new image | `Dds::read`, `decode` |
| Decode a level into your own buffer | `Format::decode_into` |
| Make a thumbnail | `mips::small`, or `mips::small_read` to read only the part it needs |
| Make mip levels | `mips::chain`, with a `Rule` for each channel |
| Compress a texture | `encode_levels` |
| Compress only what changed | `encode_region`, `encode_over` |
| Read a PNG or a JPEG | `image::kind_in`, `image::image_of` |

Run `cargo doc --open` in a checkout for the full API.

<details>
<summary><strong>Decode many textures</strong> · Reuse one buffer</summary>

A new 64 MB buffer takes longer to set up than to fill, so keep one between files. `InTurn` decodes on the current
thread. Use `Pool` for every core, or implement `Runner` for threads of your own.

```rust
use tessitura::{Dds, InTurn, Refusal, ViewMut};

fn each(files: &[Vec<u8>], mut seen: impl FnMut(u32, u32, &[u8])) -> Result<(), Refusal> {
    let mut texels = Vec::new();
    for file in files {
        let dds = Dds::read(file)?;
        let level = dds.level(0)?; // fails if the file is cut short, before any memory is reserved
        let (width, height) = (dds.width(), dds.height());
        texels.resize(width as usize * height as usize * 4, 0);
        dds.format().decode_into(level, ViewMut::of(width, height, &mut texels), &InTurn)?;
        seen(width, height, &texels);
    }
    Ok(())
}
```

</details>

<details>
<summary><strong>Compress a picture</strong> · BC7 with mip levels, as a DDS file</summary>

`picture_rules(true)` averages colour in linear light, which keeps small levels as bright as the large one. Encode the
levels in one call to keep every core busy.

```rust
use tessitura::mips::{chain, picture_rules};
use tessitura::{write_dds, Format, Image};
use tessitura_encode::{encode_levels, Quality, Target};

fn texture(picture: &Image) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let below = chain(picture.view(), &picture_rules(true), u32::MAX);
    let images = std::iter::once(picture).chain(&below);
    let images: Vec<_> = images.map(|image| (image, Target::for_image(Format::Bc7, Quality::Basic, image))).collect();
    let levels = encode_levels(&images, None)?;
    let levels: Vec<&[u8]> = levels.iter().map(|encoded| encoded.level.as_slice()).collect();
    Ok(write_dds(Format::Bc7.dxgi(true), picture.width, picture.height, &levels)?)
}
```

</details>

## Formats

| Format | Decodes to | Encode |
| :--- | :--- | :---: |
| BC1, BC3, BC7 | RGBA | ✓ |
| BC2 | RGBA | |
| BC4, BC5 | red, or red and green | ✓ |
| BC4 and BC5, signed | red, or red and green, clamped | |
| BC6H, unsigned | RGB, clamped | |
| RGBA8, BGRA8 | RGBA | ✓ |
| R8, RG8 | red, or red and green | ✓ |
| RGBA16, RG16 | rounded to 8 bits | 8 bits only |
| RG16, signed | red and green, clamped | |
| RGBA16F, R11G11B10F | clamped | |
| R32_UINT | red, up to 255 | |

Every format decodes to 8-bit RGBA. *Clamped* means that values below 0 or above 1 are cut off. A missing colour channel
reads as 0 and a missing alpha as 255, as a GPU samples them. BGRX8 is read as BGRA8, so its unused byte becomes the alpha.
*8 bits only* means that [`Target::coarse`](crates/tessitura-encode/src/blocks.rs) allows it.

DDS files can hold mip levels, cube maps, arrays and older headers. PNG and JPEG are read as 8-bit pixels, and
colour profiles are ignored.

Tessitura does not read ASTC, ETC, KTX2 or signed BC6H, any slice but the first of a volume texture, or HDR values as
floats. The [`dds`](https://crates.io/crates/dds) crate covers more formats and has a permissive licence.

## Performance

[![Decoding speed of BC1, BC3, BC5, BC6H and BC7 on one thread, for Tessitura, dds and bcdec_rs](docs/speed.svg)](docs/BENCHMARKS.md)

| Work on a 4096² BC7 texture | One thread | 32 threads |
| :--- | ---: | ---: |
| Decode into a buffer you keep | 9.3 ms | 3.3 ms |
| Make a 256² thumbnail from the full-size level | 21 ms | 4.5 ms |

Each number is the median of three runs on an Intel Core i9-13900KF. The `dds` crate gave the same texels for all five
formats in the chart; `bcdec_rs` rounds BC3's alpha down. [Benchmarks](docs/BENCHMARKS.md) has the other formats, mip levels and encoding, and the commands to measure
your own textures.

## Crates

| Crate | What it does |
| :--- | :--- |
| [`tessitura`](crates/tessitura) | reads DDS, PNG and JPEG, decodes, and makes mip levels and thumbnails |
| [`tessitura-encode`](crates/tessitura-encode) | compresses textures with Intel's ISPC Texture Compressor |
| [`dxgi-family`](crates/dxgi-family) | names DXGI formats and finds their sRGB and typeless relatives, with no dependencies |

## Project

[Changelog](CHANGELOG.md) · [Roadmap](ROADMAP.md) · [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) · [Credits](NOTICES.md)

Licensed under [GPL-3.0-or-later](LICENSE). A program you distribute with Tessitura in it must be under the GPL too.
