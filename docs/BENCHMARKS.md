# Benchmarks

**Status:** record, 2026-12-27. How fast Tessitura decodes, makes mip levels and encodes, beside two other decoders, and how to measure it yourself.

All numbers come from one Intel Core i9-13900KF with Windows 11 and the Rust version in
[`rust-toolchain.toml`](../rust-toolchain.toml). One-thread programs were pinned to a fast core. Other work was running, so
expect other numbers on another machine. AMD and ARM processors were not measured.

## Decode

Millions of texels a second for a generated 4096² picture, into a buffer that is kept. Higher is better. Each number is
the median of three runs, and each run takes the median of nine calls. A dash means not measured.

| Format | Tessitura | [`dds`](https://crates.io/crates/dds) 0.2.0 | [`bcdec_rs`](https://crates.io/crates/bcdec_rs) 0.2 | Tessitura, 32 threads |
| :--- | ---: | ---: | ---: | ---: |
| BC1 | **3,230** | 1,170 | 1,480 | 5,450 |
| BC2 | **3,540** | 1,000 | 1,090 | 5,210 |
| BC3 | **2,970** | 780 | 1,070 | 5,070 |
| BC4 | **4,170** | 1,350 | – | 5,580 |
| BC4 signed | **2,640** | 1,360 | – | 3,220 |
| BC5 | **2,860** | 720 | – | 5,050 |
| BC5 signed | **1,320** | 660 | – | 4,630 |
| BC6H | **710** | 160 | – | 2,230 |
| BC7 | **1,810** | 850 | 230 | 5,110 |
| RGBA8 | 2,660 | **3,950** | – | 4,210 |
| BGRA8 | **2,080** | 1,340 | – | 3,010 |
| RGBA16F | **1,130** | 270 | – | 2,930 |
| RGBA16 | **1,160** | 1,100 | – | 2,680 |
| RG16 | **2,080** | 1,150 | – | 4,150 |
| RG16 signed | **1,490** | 920 | – | 3,780 |
| RG8 | **2,920** | 1,620 | – | 4,590 |
| R11G11B10F | **1,990** | 300 | – | 3,430 |
| R8 | **2,980** | 2,610 | – | 5,460 |

- **The buffer matters.** Decoding BC7 into a new buffer each time drops to 660 on one thread and 1,030 on 32.
- **On 32 threads, memory is the limit** for most formats, so the gain over one thread is small.
- **`dds` copies RGBA8 faster**, in one piece. Tessitura copies it in bands.
- **The texels match** those of `dds`, except for BC4, R8 and the signed formats. There `dds` shows one channel as grey and
  spreads signed values over the byte, while Tessitura gives what a shader reads, clamped to 0 to 1.
- **Repeated blocks are faster.** Many BC7 blocks in a real texture equal the one on their left, and are copied from it.
  Sixteen game textures decoded 1.3 times as fast with this. Without repeats it costs nothing on a fast core, and up to a
  tenth on an efficiency core.

## Make a thumbnail

A 256² image from a 4096² texture that holds only its full-size level, in milliseconds.

| Format | One thread | 32 threads |
| :--- | ---: | ---: |
| BC1 | 14.1 | 3.1 |
| BC3 | 16.7 | 3.5 |
| BC5 | 17.3 | 5.1 |
| BC6H | 34.8 | 9.9 |
| BC7 | 20.9 | 4.5 |

The texture is decoded and shrunk a few rows at a time, so the full picture is never held in memory.

## Make mip levels

Every level below a 4096² picture, in milliseconds. A [rule](DESIGN.md#mip-rules) says how a channel is averaged.

| Rule | One thread | 32 threads |
| :--- | ---: | ---: |
| `Average` | 8.8 | 8.0 |
| `Linear` colour | 29.9 | 9.3 |
| `Linear` colour, `Opacity` alpha | 32.0 | 10.2 |
| `Linear` colour, `Coverage` alpha | 38.6 | 13.1 |
| `Linear` colour, `Cut` alpha | 38.0 | 16.6 |
| `Normal` | 16.9 | 11.7 |
| `Majority` | 10.0 | 8.1 |

## Encode BC7

Sixteen game textures of 2048² and 4096². The time covers making and encoding every level below the largest, on 32 threads.

| Quality | Total time |
| :--- | ---: |
| `Draft` | 0.51 s |
| `Basic` | 5.5 s |

An identical block is encoded once, which made these sixteen 1.8 to 1.9 times as fast. Of the blocks in 395 game textures, at
least two thirds appear elsewhere in the same texture. A picture without repeats, such as noise, needs up to 20% more
processor time at `Draft` and a few percent more at `Basic`. On 32 threads, `Draft` then takes up to half as long again.

## Measure it yourself

Compare the decoders on one thread, with a count of the texels that differ:

```sh
cargo run --release --manifest-path tools/rivals/Cargo.toml
```

Measure every format and rule on one thread and on every core:

```sh
cargo run --release -p tessitura-encode --example speed
```

Measure your own files, with the time to encode their levels:

```sh
cargo run --release -p tessitura-encode --example speed -- one.dds two.dds
```
