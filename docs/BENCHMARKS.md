# How fast Tessitura is

**Status:** record, 2026-12-25. What decoding and folding a texture costs, beside other decoders, how it was measured, and what was not.

Two programs print these, the median of nine runs each:

- `cargo run --release -p tessitura-encode --example speed` for every format and rule, on one thread and on every core, of
  a picture it makes; with `-- <file.dds>...`, of files of your own.
- `cargo run --release --manifest-path tools/rivals/Cargo.toml` for the same picture beside two other decoders, on one
  thread, with how many texels differ.

## 2026-12-25: every format, and every rule

A made picture of 4096², into a buffer kept, in millions of texels a second. One desktop with an Intel processor, the
program pinned to its fast cores at a high priority beside other work. The library before its kernels, now, and two
others took turns call by call in one program, so that all met the same clock. Each number is the median of 25 calls, and
of three runs of the program; the clock moved by up to a half between the runs, and "times" is each run's own ratio.

| Format | One thread, before | Now | `dds` 0.2.0 | `bcdec_rs` 0.2 | Every core, before | Now |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: |
| BC1 | 860 | **2,310** | 900 | 1,010 | 6,260 | 6,300 |
| BC2 | 610 | **2,510** | 720 | 730 | 5,880 | 5,970 |
| BC3 | 650 | **2,090** | 620 | 780 | 5,600 | 5,770 |
| BC4 | 800 | **2,920** | 1,030 | – | 6,270 | 6,330 |
| BC5 | 570 | **2,290** | 480 | – | 5,760 | 5,860 |
| BC4 signed | – | **1,990** | 870 | – | – | 5,960 |
| BC5 signed | – | **1,050** | 440 | – | – | 5,940 |
| BC6H | 49 | **460** | 99 | – | 520 | 4,890 |
| BC7 | 1,710 | **1,720** | 760 | 210 | 5,660 | 5,680 |
| RGBA8, a copy | 2,470 | 2,460 | **3,510** | – | 7,480 | 7,560 |
| BGRA8 | 1,840 | **1,890** | 1,330 | – | 5,160 | 5,140 |
| RGBA half floats | 360 | **1,280** | 240 | – | 2,670 | 3,670 |
| RGBA16 | 820 | **1,040** | 1,000 | – | 3,310 | 3,450 |
| RG16 | 1,780 | **1,940** | 1,070 | – | 6,480 | 7,100 |
| RG16 signed | 1,420 | **1,420** | 840 | – | 5,510 | 5,480 |
| RG8 | 2,910 | **2,890** | 1,460 | – | 8,160 | 8,020 |
| R11G11B10 | 230 | **1,490** | 220 | – | 2,780 | 6,480 |
| R8 | 2,910 | **2,840** | 2,230 | – | 7,950 | 7,940 |

- **Against before**, on one thread: BC1 to BC5 2.5 to 4.3 times, BC6H 9 to 10, half floats 3.3 to 4.3, R11G11B10 5.3 to
  6.5. BC7 and the byte formats did not change. BC4 and BC5 signed were read as unsigned, so have no number before.
- **Against the `dds` crate**: 2 to 4.7 times on every block format. RGBA8 is copied a band at a time, which its one
  long copy beats.
- **On every core** the formats wait on memory, and only BC6H, half floats and R11G11B10 gained.

The texels equal the `dds` crate's in every format but BC4, R8 and the three signed ones, which it reads otherwise by
choice: one channel as grey, and signed values spread over the byte.

The rules, in ms; on every core measured as above, on one thread by the speed example, old and new builds by turns:

| Every level below 4096² by a rule | One thread, before | Now | Every core, before | Now |
| :--- | ---: | ---: | ---: | ---: |
| Mean | 110 | **17** | 13.7 | **6.7** |
| Colour in linear light | 184 | **63** | 17.1 | **9.1** |
| Alpha with its colour | 150 | **91** | 18.3 | **11.3** |
| Coverage | 148 | **81** | 34.0 | **11.2** |
| Cut | 179 | **75** | 24.9 | **16.5** |
| Normals | 233 | **79** | 22.1 | **11.3** |
| The commonest value | 138 | **38** | 17.0 | **8.0** |

Blocks of random bytes, which hold every mode, take longer than a picture's:

| A 256² thumbnail of a 4096² file with one level, every core | Before | Now |
| :--- | ---: | ---: |
| BC1 | 24 ms | **3 ms** |
| BC7 | 25 ms | **5 ms** |
| BC6H | 44 ms | **7 ms** |

**Not measured**: an AMD or an ARM processor, and a second machine. On ARM the plain decoders run, which
are `bcdec_rs`'s for blocks.

## 2026-12-24: BC7, and a small level

Seven BC7 textures made for a game, most 4096², on one desktop with an Intel processor, pinned to its fast cores beside other
work, its clock moving: the kept buffer's runs on one thread lie between 1,340 and 2,280. Decoding is in millions of
texels a second.

| BC7 decoded | One thread | Every core |
| :--- | ---: | ---: |
| Tessitura, into a buffer kept | **1,670** | **6,360** |
| Tessitura, into a new buffer each time | 604 | 1,430 |
| The `dds` crate | 803 | not offered in the call tried |
| `bcdec_rs`, Tessitura's plain version | 210 | 1,261 |
| `texture2ddecoder` | 59 | not tried |

| A 4096² BC7 texture folded to 256², colour in linear light | One thread | Every core |
| :--- | ---: | ---: |
| `reduced`, in bands | **22.5 ms** | **3.1 ms** |
| Decoded whole by `bcdec_rs`, then folded | 108 ms | 14.8 ms |

Folding holds one band a thread: 4.5 MB in all for this texture on 32 threads.

**The bar**: 2,000 million texels a second for BC7 on one thread, met only at the machine's best clock, and 25 ms for the
small level, met. The kernel and the plain version gave the same texels over 463 million blocks, every mode among them.

**Not measured** then: the other formats beside another library.
